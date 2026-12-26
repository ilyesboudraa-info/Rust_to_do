//! Custom-sound import: background worker, progress reporting and the dialog
//! state shared with the "Add sound" modal.
//!
//! Sources:
//! - a local audio or video file (FFmpeg + FFprobe),
//! - a YouTube link with a Start/End excerpt (yt-dlp + FFmpeg + Deno).
//!
//! The worker is a detached thread communicating through an `mpsc` channel,
//! like `group.rs`. Cancelling sets a flag that kills the helper process tree
//! and removes the temporary folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui;
use serde_json::Value;

use crate::app::FocusTodoApp;
use crate::library::{self, NewSound, SoundKind, SoundSource};
use crate::model;
use crate::tools::{self, InstallError, Tools, Unit};

/// Temporary folder under `%APPDATA%\Rust-To-Do\tmp` (cleared at startup).
pub fn tmp_root() -> PathBuf {
    model::data_dir().join("tmp")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportTab {
    YouTube,
    File,
}

/// What the user picked in the Add-sound dialog.
#[derive(Clone, Debug)]
pub struct SourceInfo {
    /// Video title (YouTube) or file name (File).
    pub title: String,
    /// Channel name (empty for files).
    pub channel: String,
    /// Duration of the whole source, in seconds.
    pub duration: f64,
    /// YouTube link this information belongs to (empty for files).
    pub url: String,
}

impl SourceInfo {
    /// e.g. `Channel · 5:12` or `5:12` for files.
    pub fn detail(&self) -> String {
        let time = library::fmt_time(self.duration);
        let channel = self.channel.trim();
        if channel.is_empty() {
            time
        } else {
            format!("{channel} · {time}")
        }
    }
}

/// Result of a successful import: an OGG clip waiting in the temp folder.
#[derive(Clone, Debug)]
pub struct ImportOutput {
    pub kind: SoundKind,
    pub tmp_ogg: PathBuf,
    pub tmp_dir: PathBuf,
    pub duration_ms: u32,
    pub duration_s: f64,
    pub clip_start_s: f64,
    pub clip_end_s: f64,
    pub source: SoundSource,
    pub title: String,
}

/// A tools download awaiting confirmation (or in progress / failed).
#[derive(Clone, Debug)]
pub struct ToolsConsent {
    pub units: Vec<Unit>,
    /// Continue the pending sound import as soon as the tools are ready.
    pub then_import: bool,
}

/// State of the rename dialog.
#[derive(Clone, Debug)]
pub struct RenameState {
    pub id: String,
    pub text: String,
    pub error: Option<String>,
    pub focus: bool,
}

enum ImportMsg {
    Info { job: u64, result: Result<SourceInfo, String> },
    Progress { job: u64, stage: String, pct: Option<f32> },
    Done { job: u64, result: Result<ImportOutput, String> },
    ToolsProgress { job: u64, label: String, done: u64, total: u64 },
    ToolsDone { job: u64, result: Result<String, InstallError> },
}

/// Dialog and worker state for custom-sound imports and tools downloads.
pub struct ImportRt {
    tx: Sender<ImportMsg>,
    rx: Receiver<ImportMsg>,

    // ----- Add-sound modal -----
    pub open: bool,
    pub kind: SoundKind,
    pub tab: ImportTab,
    pub url: String,
    pub file: Option<PathBuf>,
    pub start: String,
    pub end: String,
    pub name: String,
    pub info: Option<SourceInfo>,
    pub info_loading: bool,
    pub info_error: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
    pub stage: String,
    pub pct: Option<f32>,
    pub cancel_requested: bool,
    info_job: u64,
    import_job: u64,
    seq: u64,
    cancel_import: Option<Arc<AtomicBool>>,
    close_after_cancel: bool,
    auto_name: String,
    auto_end: String,

    // ----- Tools download -----
    pub consent: Option<ToolsConsent>,
    pub tools_busy: bool,
    pub tools_stage: String,
    pub tools_done: u64,
    pub tools_total: u64,
    pub tools_error: Option<String>,
    pub tools_cancel_requested: bool,
    tools_job: u64,
    cancel_tools: Option<Arc<AtomicBool>>,
}

impl ImportRt {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            open: false,
            kind: SoundKind::Alarm,
            tab: ImportTab::YouTube,
            url: String::new(),
            file: None,
            start: "0:00".to_owned(),
            end: "0:15".to_owned(),
            name: String::new(),
            info: None,
            info_loading: false,
            info_error: None,
            error: None,
            busy: false,
            stage: String::new(),
            pct: None,
            cancel_requested: false,
            info_job: 0,
            import_job: 0,
            seq: 0,
            cancel_import: None,
            close_after_cancel: false,
            auto_name: String::new(),
            auto_end: "0:15".to_owned(),
            consent: None,
            tools_busy: false,
            tools_stage: String::new(),
            tools_done: 0,
            tools_total: 0,
            tools_error: None,
            tools_cancel_requested: false,
            tools_job: 0,
            cancel_tools: None,
        }
    }

    fn next_id(&mut self) -> u64 {
        self.seq = self.seq.wrapping_add(1).max(1);
        self.seq
    }

    /// Info that belongs to the current source selection.
    pub fn current_info(&self) -> Option<&SourceInfo> {
        let info = self.info.as_ref()?;
        match self.tab {
            ImportTab::YouTube => {
                if !info.url.is_empty() && info.url == self.url.trim() {
                    Some(info)
                } else {
                    None
                }
            }
            ImportTab::File => {
                if info.url.is_empty() && self.file.is_some() {
                    Some(info)
                } else {
                    None
                }
            }
        }
    }

    /// Default End for the current kind, clamped to a known source duration.
    fn suggested_end(&self) -> String {
        let want = self.kind.default_clip_secs();
        let secs = match self.current_info() {
            Some(info) => want.min(floor_tenth(info.duration)),
            None => want,
        };
        fmt_input(secs)
    }

    pub fn set_kind(&mut self, kind: SoundKind) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        self.error = None;
        let end = self.suggested_end();
        self.end = end.clone();
        self.auto_end = end;
    }

    pub fn set_tab(&mut self, tab: ImportTab) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.error = None;
        self.info_error = None;
        // Information belongs to the other source type: drop it and ignore
        // any probe that is still running.
        self.info = None;
        self.info_loading = false;
        self.info_job = self.next_id();
    }

    /// Called when the YouTube link text changed: any previous probe is stale.
    pub fn on_url_changed(&mut self) {
        self.info = None;
        self.info_loading = false;
        self.info_error = None;
        self.error = None;
        self.info_job = self.next_id();
        if !self.auto_name.is_empty() && self.name == self.auto_name {
            self.name.clear();
            self.auto_name.clear();
        }
    }

    /// Called when the file selection changed.
    pub fn set_file(&mut self, path: PathBuf) {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let auto = library::clean_name(&stem);
        if self.name.trim().is_empty() || self.name == self.auto_name {
            self.name = auto.clone();
            self.auto_name = auto;
        }
        self.file = Some(path);
        self.info = None;
        self.info_error = None;
        self.info_loading = false;
        self.info_job = self.next_id();
        self.error = None;
    }

    /// Fills name / End from freshly probed source information.
    pub fn apply_info(&mut self, info: SourceInfo) {
        if self.name.trim().is_empty() || self.name == self.auto_name {
            let auto = library::clean_name(&info.title);
            self.name = auto.clone();
            self.auto_name = auto;
        }
        if self.end.trim().is_empty() || self.end == self.auto_end {
            let end = {
                let want = self.kind.default_clip_secs();
                fmt_input(want.min(floor_tenth(info.duration)))
            };
            self.end = end.clone();
            self.auto_end = end;
        }
        self.info = Some(info);
    }

    /// Parses and checks Start/End against the kind limits and any known
    /// source duration.
    pub fn parsed_range(&self) -> Result<(f64, f64), String> {
        let (Some(start), Some(end)) = (library::parse_time(&self.start), library::parse_time(&self.end)) else {
            return Err("Enter Start and End like 0:30 or 1:30.".to_owned());
        };
        library::validate_range(self.kind, start, end, f64::INFINITY)?;
        if let Some(info) = self.current_info() {
            if end > info.duration + 0.25 {
                return Err(format!(
                    "End is past the end of the source (it lasts {}).",
                    library::fmt_time(info.duration)
                ));
            }
        }
        Ok((start, end))
    }

    /// Live hint under the Start/End fields: `(text, is_error)`.
    pub fn range_hint(&self) -> (String, bool) {
        match self.parsed_range() {
            Ok((start, end)) => (
                format!(
                    "Length {} · valid {} ({}–{})",
                    library::fmt_time(end - start),
                    self.kind.label(),
                    library::fmt_time(self.kind.min_secs()),
                    library::fmt_time(self.kind.max_secs())
                ),
                false,
            ),
            Err(err) => (err, true),
        }
    }

    pub fn name_ok(&self) -> bool {
        !library::clean_name(&self.name).is_empty()
    }

    /// Whether the primary button can be pressed.
    pub fn can_submit(&self) -> bool {
        if self.busy || self.info_loading {
            return false;
        }
        if !self.name_ok() || self.parsed_range().is_err() {
            return false;
        }
        match self.tab {
            ImportTab::YouTube => is_youtube_url(&self.url),
            ImportTab::File => self.file.as_ref().is_some_and(|p| p.is_file()),
        }
    }

    pub fn cancel_import(&mut self) {
        if !self.busy {
            return;
        }
        self.cancel_requested = true;
        self.close_after_cancel = true;
        if let Some(c) = &self.cancel_import {
            c.store(true, Ordering::Relaxed);
        }
    }
}

/// `m:ss` (or `m:ss.d` when the tenth matters), used for the End field.
fn fmt_input(secs: f64) -> String {
    let secs = floor_tenth(secs);
    let m = (secs / 60.0).floor() as u64;
    let s = secs - m as f64 * 60.0;
    if (s - s.round()).abs() < 0.05 {
        format!("{m}:{:02}", s.round() as u64)
    } else {
        format!("{m}:{s:04.1}")
    }
}

fn floor_tenth(secs: f64) -> f64 {
    if secs.is_finite() && secs > 0.0 {
        (secs * 10.0).floor() / 10.0
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------
// URL / output parsing helpers
// ---------------------------------------------------------------------------

/// Only YouTube links are accepted (never arbitrary URLs for yt-dlp).
pub fn is_youtube_url(raw: &str) -> bool {
    let t = raw.trim();
    let Some(rest) = t
        .strip_prefix("https://")
        .or_else(|| t.strip_prefix("http://"))
    else {
        return false;
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return false;
    }
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let short = host == "youtu.be";
    let yt_host = host == "youtube.com" || host.ends_with(".youtube.com");
    let yt_nocookie =
        host == "youtube-nocookie.com" || host.ends_with(".youtube-nocookie.com");
    if !(short || yt_host || yt_nocookie) {
        return false;
    }
    let tail = &rest[authority_end..];
    let path = tail
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    if short {
        // https://youtu.be/<video id>
        let id = path.strip_prefix('/').unwrap_or("");
        return !id.is_empty() && !id.contains('/');
    }
    let query = tail
        .split_once('?')
        .map(|(_, q)| q.split('#').next().unwrap_or(""))
        .unwrap_or("");
    let has_v = query
        .split('&')
        .any(|kv| kv.strip_prefix("v=").is_some_and(|v| !v.is_empty()));
    if path.is_empty() || path == "/watch" {
        return has_v;
    }
    for prefix in ["/shorts/", "/live/", "/embed/", "/v/"] {
        if let Some(id) = path.strip_prefix(prefix) {
            return !id.is_empty() && !id.contains('/');
        }
    }
    false
}

/// Extracts the download percentage from a `yt-dlp --newline` progress line.
fn parse_ytdlp_percent(line: &str) -> Option<f32> {
    let idx = line.find("[download]")?;
    let rest = line[idx + "[download]".len()..].trim_start();
    let pct = rest.find('%')?;
    let number = rest[..pct].trim();
    let value: f32 = number.parse().ok()?;
    if value.is_finite() {
        Some((value / 100.0).clamp(0.0, 1.0))
    } else {
        None
    }
}

/// `[download]` progress parser exposed for tests.
#[cfg(test)]
pub fn ytdlp_progress(line: &str) -> Option<f32> {
    parse_ytdlp_percent(line)
}

/// Parses `out_time_us=` / `out_time_ms=` (microseconds) or `out_time=` lines
/// produced by `ffmpeg -progress pipe:1`.
fn parse_ffmpeg_out_time(line: &str) -> Option<f64> {
    let line = line.trim();
    if let Some(v) = line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms=")) {
        return v.trim().parse::<f64>().ok().map(|us| us / 1_000_000.0);
    }
    if let Some(v) = line.strip_prefix("out_time=") {
        let v = v.trim();
        let neg = v.starts_with('-');
        let parts: Vec<&str> = v.trim_start_matches('-').split(':').collect();
        if parts.len() == 3 {
            let h: f64 = parts[0].parse().ok()?;
            let m: f64 = parts[1].parse().ok()?;
            let s: f64 = parts[2].parse().ok()?;
            if h.is_finite() && m.is_finite() && s.is_finite() {
                let t = h * 3600.0 + m * 60.0 + s;
                return Some(if neg { -t } else { t });
            }
        }
    }
    None
}

/// `H:MM:SS.mmm` timestamp used in yt-dlp's `--download-sections` argument.
fn yt_timestamp(secs: f64) -> String {
    let total = secs.max(0.0);
    let whole = total.floor() as u64;
    let ms = ((total - whole as f64) * 1000.0).round() as u64;
    let (whole, ms) = if ms >= 1000 { (whole + 1, 0) } else { (whole, ms) };
    format!("{:02}:{:02}:{:02}.{:03}", whole / 3600, (whole % 3600) / 60, whole % 60, ms)
}

/// Reads the JSON printed by `yt-dlp --dump-single-json`.
fn parse_ytdlp_info(stdout: &str, url: &str) -> Result<SourceInfo, String> {
    let start = stdout.find('{').ok_or_else(|| "yt-dlp returned no information for this link.".to_owned())?;
    let end = stdout.rfind('}').ok_or_else(|| "yt-dlp returned no information for this link.".to_owned())?;
    if end < start {
        return Err("Could not read the video information returned by yt-dlp.".to_owned());
    }
    let value: Value = serde_json::from_str(&stdout[start..=end])
        .map_err(|_| "Could not read the video information returned by yt-dlp.".to_owned())?;
    let title = value.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled").trim().to_owned();
    let channel = value
        .get("uploader")
        .or_else(|| value.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let is_live = value.get("is_live").and_then(|v| v.as_bool()).unwrap_or(false)
        || matches!(
            value.get("live_status").and_then(|v| v.as_str()),
            Some("is_live") | Some("is_upcoming")
        );
    if is_live {
        return Err("This is a live stream or premiere — choose a regular video.".to_owned());
    }
    let duration = value
        .get("duration")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or_else(|| "Could not read the video duration — it may be unavailable or region-locked.".to_owned())?;
    Ok(SourceInfo {
        title: if title.is_empty() { "Untitled".to_owned() } else { title },
        channel,
        duration,
        url: url.to_owned(),
    })
}

// ---------------------------------------------------------------------------
// Worker: probes, download, conversion
// ---------------------------------------------------------------------------

/// Reads a YouTube link's title, channel and duration with yt-dlp.
fn probe_youtube_info(url: &str, tools: &Tools, cancel: &AtomicBool) -> Result<SourceInfo, String> {
    if !is_youtube_url(url) {
        return Err("Paste a full YouTube link (for example https://www.youtube.com/watch?v=…).".to_owned());
    }
    let Some(yt) = tools.yt_dlp.as_ref() else {
        return Err("yt-dlp is not installed yet — Rust-To-Do can download it for you.".to_owned());
    };
    let mut cmd = tools::hidden(yt);
    cmd.args(["--dump-single-json", "--no-playlist", "--skip-download"]);
    if let Some(deno) = &tools.deno {
        cmd.arg("--js-runtimes").arg(format!("deno:{}", deno.display()));
    }
    cmd.arg(url);
    let out = tools::run_command(cmd, Duration::from_secs(90), Some(cancel), &mut |_, _| {})?;
    if out.cancelled {
        return Err(tools::CANCELLED.to_owned());
    }
    if out.timed_out {
        return Err("YouTube took too long to answer — check your connection and try again.".to_owned());
    }
    if !out.success {
        let tail = out.failure_summary();
        return Err(if tail.is_empty() {
            "Could not read this YouTube link.".to_owned()
        } else {
            format!("Could not read this YouTube link.\n{tail}")
        });
    }
    parse_ytdlp_info(&out.stdout, url)
}

fn json_duration(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    let d = v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))?;
    (d.is_finite() && d > 0.0).then_some(d)
}

/// Probes a local audio/video file with ffprobe: returns `(duration, file
/// name)` and rejects files without an audio track.
fn probe_file(
    tools: &Tools,
    path: &Path,
    cancel: &AtomicBool,
    on_line: &mut dyn FnMut(bool, &str),
) -> Result<(f64, String), String> {
    let Some(ffprobe) = tools.ffprobe.as_ref() else {
        return Err("FFmpeg tools are not installed yet — Rust-To-Do can download them for you.".to_owned());
    };
    if !path.is_file() {
        return Err(format!("This file no longer exists:\n{}", path.display()));
    }
    let mut cmd = tools::hidden(ffprobe);
    cmd.args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]);
    cmd.arg(path);
    let out = tools::run_command(cmd, Duration::from_secs(25), Some(cancel), on_line)?;
    if out.cancelled {
        return Err(tools::CANCELLED.to_owned());
    }
    if out.timed_out {
        return Err("Reading this file took too long and was stopped.".to_owned());
    }
    if !out.success {
        let tail = out.failure_summary();
        return Err(if tail.is_empty() {
            "This file could not be read as audio or video.".to_owned()
        } else {
            format!("This file could not be read as audio or video.\n{tail}")
        });
    }
    let value: Value = serde_json::from_str(&out.stdout)
        .map_err(|_| "Could not understand the audio information of this file.".to_owned())?;
    let audio_streams: Vec<&Value> = value
        .get("streams")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("audio"))
                .collect()
        })
        .unwrap_or_default();
    if audio_streams.is_empty() {
        return Err("This file has no audio track.".to_owned());
    }
    let duration = json_duration(value.get("format").and_then(|f| f.get("duration")))
        .or_else(|| audio_streams.iter().find_map(|s| json_duration(s.get("duration"))))
        .ok_or_else(|| "Could not read the duration of this file.".to_owned())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((duration, name))
}

/// Downloads `[start, end]` of a YouTube video as audio into `dir` using
/// yt-dlp (`--download-sections`) and returns the downloaded file.
fn download_youtube_section(
    url: &str,
    start: f64,
    end: f64,
    tools: &Tools,
    dir: &Path,
    cancel: &AtomicBool,
    on_frac: &mut dyn FnMut(f32),
) -> Result<PathBuf, String> {
    let Some(yt) = tools.yt_dlp.as_ref() else {
        return Err("yt-dlp is not installed.".to_owned());
    };
    let Some(ffmpeg) = tools.ffmpeg.as_ref() else {
        return Err("FFmpeg is not installed.".to_owned());
    };
    let section = format!("*{}-{}", yt_timestamp(start), yt_timestamp(end));
    let mut cmd = tools::hidden(yt);
    cmd.args([
        "--no-playlist",
        "--newline",
        "-f",
        "bestaudio[ext=m4a]/bestaudio/best",
        "--download-sections",
        &section,
        "--force-keyframes-at-cuts",
        "--retries",
        "3",
        "--fragment-retries",
        "3",
        "--ffmpeg-location",
    ]);
    cmd.arg(ffmpeg.parent().unwrap_or_else(|| Path::new(".")));
    if let Some(deno) = &tools.deno {
        cmd.arg("--js-runtimes").arg(format!("deno:{}", deno.display()));
    }
    cmd.arg("-o").arg(dir.join("src.%(ext)s"));
    cmd.arg(url);
    let out = tools::run_command(cmd, Duration::from_secs(600), Some(cancel), &mut |is_err, line| {
        if !is_err {
            if let Some(frac) = parse_ytdlp_percent(line) {
                on_frac(frac);
            }
        }
    })?;
    if out.cancelled {
        return Err(tools::CANCELLED.to_owned());
    }
    if out.timed_out {
        return Err("Downloading the YouTube excerpt took too long and was stopped.".to_owned());
    }
    if !out.success {
        let tail = out.failure_summary();
        return Err(if tail.is_empty() {
            "yt-dlp could not download this excerpt. Check the link and your connection.".to_owned()
        } else {
            format!("yt-dlp could not download this excerpt. Check the link and your connection.\n{tail}")
        });
    }
    let mut best: Option<(u64, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.starts_with("src.") || name.ends_with(".part") || name.ends_with(".ytdl") {
                continue;
            }
            let Ok(md) = entry.metadata() else { continue };
            if md.is_file() && md.len() > 0 && best.as_ref().map_or(true, |(size, _)| md.len() > *size) {
                best = Some((md.len(), entry.path()));
            }
        }
    }
    best.map(|(_, p)| p).ok_or_else(|| {
        "yt-dlp finished but produced no audio file. The video may be unavailable or age-restricted.".to_owned()
    })
}

/// Converts `[start_s, start_s + len_s]` of `input` to a mono 44.1 kHz OGG
/// Vorbis file (quality 4, metadata stripped) at `out`.
fn convert_to_ogg(
    tools: &Tools,
    input: &Path,
    start_s: f64,
    len_s: f64,
    out: &Path,
    cancel: &AtomicBool,
    on_frac: &mut dyn FnMut(f32),
) -> Result<(), String> {
    let Some(ffmpeg) = tools.ffmpeg.as_ref() else {
        return Err("FFmpeg is not installed.".to_owned());
    };
    let mut cmd = tools::hidden(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y"]);
    cmd.arg("-ss").arg(format!("{:.3}", start_s.max(0.0)));
    cmd.arg("-t").arg(format!("{:.3}", len_s.max(0.0)));
    cmd.arg("-i").arg(input);
    cmd.args([
        "-vn",
        "-map",
        "0:a:0",
        "-map_metadata",
        "-1",
        "-ac",
        "1",
        "-ar",
        "44100",
        "-c:a",
        "libvorbis",
        "-q:a",
        "4",
        "-progress",
        "pipe:1",
        "-nostats",
    ]);
    cmd.arg(out);
    let res = tools::run_command(cmd, Duration::from_secs(240), Some(cancel), &mut |is_err, line| {
        if !is_err {
            if let Some(t) = parse_ffmpeg_out_time(line) {
                if len_s > 0.0 && t >= 0.0 {
                    on_frac((t / len_s).clamp(0.0, 1.0) as f32);
                }
            }
        }
    })?;
    if res.cancelled {
        return Err(tools::CANCELLED.to_owned());
    }
    if res.timed_out {
        return Err("Converting the audio took too long and was stopped.".to_owned());
    }
    if !res.success {
        let tail = res.failure_summary();
        return Err(if tail.is_empty() {
            "FFmpeg could not convert this audio.".to_owned()
        } else {
            format!("FFmpeg could not convert this audio.\n{tail}")
        });
    }
    Ok(())
}

#[derive(Clone)]
struct KnownInfo {
    title: String,
    channel: String,
    duration: f64,
}

enum ImportSource {
    YouTube { url: String, known: Option<KnownInfo> },
    File { path: PathBuf },
}

struct ImportRequest {
    kind: SoundKind,
    source: ImportSource,
    start_s: f64,
    end_s: f64,
}

fn run_import(
    job: u64,
    req: ImportRequest,
    tools: &Tools,
    dir: &Path,
    cancel: &AtomicBool,
    tx: &Sender<ImportMsg>,
) -> Result<ImportOutput, String> {
    let kind = req.kind;
    let len = req.end_s - req.start_s;
    let emit = |stage: &str, pct: Option<f32>| {
        let _ = tx.send(ImportMsg::Progress {
            job,
            stage: stage.to_owned(),
            pct,
        });
    };
    let result = (|| -> Result<ImportOutput, String> {
        // 1. Source details + range validation against the real duration.
        let (source, title) = match &req.source {
            ImportSource::YouTube { url, known } => {
                let info = match known {
                    Some(k) => k.clone(),
                    None => {
                        emit("Reading video info…", None);
                        let info = probe_youtube_info(url, tools, cancel)?;
                        KnownInfo { title: info.title, channel: info.channel, duration: info.duration }
                    }
                };
                library::validate_range(kind, req.start_s, req.end_s, info.duration)?;
                let origin = if info.channel.trim().is_empty() {
                    info.title.clone()
                } else {
                    format!("{} — {}", info.title, info.channel)
                };
                (SoundSource::youtube(url, &origin), info.title)
            }
            ImportSource::File { path } => {
                emit("Reading file…", None);
                let (duration, _name) = probe_file(tools, path, cancel, &mut |_, _| {})?;
                library::validate_range(kind, req.start_s, req.end_s, duration)?;
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                (SoundSource::file(path), stem)
            }
        };

        // 2. Get the audio of the excerpt.
        let (input, from_zero) = match &req.source {
            ImportSource::YouTube { url, .. } => {
                emit("Downloading excerpt…", Some(0.02));
                let path = download_youtube_section(url, req.start_s, req.end_s, tools, dir, cancel, &mut |frac| {
                    emit("Downloading excerpt…", Some(0.02 + 0.73 * frac));
                })?;
                (path, true)
            }
            ImportSource::File { path } => (path.clone(), false),
        };

        // 3. Convert the excerpt to mono 44.1 kHz OGG Vorbis in the temp folder.
        let out = dir.join("clip.ogg");
        let _ = fs::remove_file(&out);
        let (base, span) = if from_zero { (0.75, 0.22) } else { (0.05, 0.88) };
        emit("Converting to OGG…", Some(base));
        convert_to_ogg(tools, &input, if from_zero { 0.0 } else { req.start_s }, len, &out, cancel, &mut |frac| {
            emit("Converting to OGG…", Some(base + span * frac));
        })?;

        // 4. Verify what was produced and measure its real duration.
        emit("Checking the result…", Some(0.97));
        if !out.is_file() {
            return Err("The conversion produced no audio file.".to_owned());
        }
        let (dur, _) = probe_file(tools, &out, cancel, &mut |_, _| {})?;
        if dur + 0.35 < kind.min_secs() {
            return Err(format!(
                "The extracted clip is only {} long — a {} needs at least {}.",
                library::fmt_time(dur),
                kind.label(),
                library::fmt_time(kind.min_secs())
            ));
        }
        if dur > kind.max_secs() + 0.6 {
            return Err(format!(
                "The extracted clip is {} long — the maximum for a {} is {}.",
                library::fmt_time(dur),
                kind.label(),
                library::fmt_time(kind.max_secs())
            ));
        }
        emit("Finishing…", Some(1.0));
        Ok(ImportOutput {
            kind,
            tmp_ogg: out.clone(),
            tmp_dir: dir.to_path_buf(),
            duration_ms: (dur * 1000.0).round().max(1.0) as u32,
            duration_s: dur,
            clip_start_s: req.start_s,
            clip_end_s: req.end_s,
            source,
            title,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    result
}

// ---------------------------------------------------------------------------
// App integration
// ---------------------------------------------------------------------------

impl FocusTodoApp {
    /// Per-frame pump for import / tools messages (called from `logic()`).
    pub fn sound_logic(&mut self, ctx: &egui::Context) {
        let mut changed = false;
        while let Ok(msg) = self.imports.rx.try_recv() {
            changed = true;
            self.on_import_msg(msg);
        }
        let expire = self
            .sound_notice
            .as_ref()
            .is_some_and(|n| n.created.elapsed() > Duration::from_secs_f32(crate::app::SOUND_NOTICE_SECS));
        if expire {
            self.sound_notice = None;
        }
        if changed {
            ctx.request_repaint();
        }
        if self.sound_worker_busy() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    /// True while an import or tools download is running in the background.
    pub fn sound_worker_busy(&self) -> bool {
        let rt = &self.imports;
        rt.busy || rt.info_loading || rt.tools_busy
    }

    /// Opens the Add-sound modal for the given kind, resetting its fields.
    pub fn open_add_sound(&mut self, kind: SoundKind) {
        if self.imports.busy || self.imports.tools_busy {
            return;
        }
        let rt = &mut self.imports;
        rt.open = true;
        rt.consent = None;
        rt.tools_error = None;
        rt.kind = kind;
        rt.tab = ImportTab::YouTube;
        rt.url.clear();
        rt.file = None;
        rt.start = "0:00".to_owned();
        let end = fmt_input(kind.default_clip_secs());
        rt.end = end.clone();
        rt.auto_end = end;
        rt.name.clear();
        rt.auto_name.clear();
        rt.info = None;
        rt.info_loading = false;
        rt.info_error = None;
        rt.error = None;
        rt.busy = false;
        rt.stage.clear();
        rt.pct = None;
        rt.cancel_requested = false;
        rt.close_after_cancel = false;
        rt.info_job = rt.next_id();
        rt.error = None;
    }

    /// Closes the Add-sound modal (cancels a running import first).
    pub fn close_add_sound(&mut self) {
        let rt = &mut self.imports;
        if rt.busy {
            rt.cancel_import();
            return;
        }
        rt.open = false;
        rt.info_loading = false;
        rt.info_job = rt.next_id();
        rt.error = None;
        rt.consent = None;
    }

    /// Probes the current source (YouTube link or chosen file).
    pub fn fetch_import_info(&mut self) {
        let rt = &mut self.imports;
        if rt.busy || rt.tools_busy {
            return;
        }
        rt.error = None;
        rt.info_error = None;
        let tools_detected = Tools::detect();
        self.tools = tools_detected.clone();
        let job = {
            let rt = &mut self.imports;
            rt.info_job = rt.next_id();
            rt.info_job
        };
        let tx = self.imports.tx.clone();
        match self.imports.tab {
            ImportTab::YouTube => {
                let url = self.imports.url.trim().to_owned();
                if url.is_empty() {
                    self.imports.info_error = Some("Paste a YouTube link first.".to_owned());
                    return;
                }
                if !is_youtube_url(&url) {
                    self.imports.info_error = Some("Paste a full YouTube link (for example https://www.youtube.com/watch?v=…).".to_owned());
                    return;
                }
                if tools_detected.yt_dlp.is_none() {
                    self.imports.info = None;
                    self.imports.info_error = Some(
                        "yt-dlp is needed to read YouTube links. Press Add sound and Rust-To-Do will offer to download it."
                            .to_owned(),
                    );
                    return;
                }
                self.imports.info_loading = true;
                thread::spawn(move || {
                    let cancel = AtomicBool::new(false);
                    let result = probe_youtube_info(&url, &tools_detected, &cancel);
                    let _ = tx.send(ImportMsg::Info { job, result });
                });
            }
            ImportTab::File => {
                let Some(path) = self.imports.file.clone() else {
                    self.imports.info_error = Some("Choose an audio or video file first.".to_owned());
                    return;
                };
                if tools_detected.ffprobe.is_none() {
                    self.imports.info = None;
                    self.imports.info_error = Some(
                        "FFmpeg is needed to read audio files. Press Add sound and Rust-To-Do will offer to download it."
                            .to_owned(),
                    );
                    return;
                }
                self.imports.info_loading = true;
                let title = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                thread::spawn(move || {
                    let cancel = AtomicBool::new(false);
                    let result = probe_file(&tools_detected, &path, &cancel, &mut |_, _| {}).map(|(duration, _name)| SourceInfo {
                        title,
                        channel: String::new(),
                        duration,
                        url: String::new(),
                    });
                    let _ = tx.send(ImportMsg::Info { job, result });
                });
            }
        }
    }

    /// Native "choose a file" dialog, then probes the chosen file.
    pub fn pick_import_file(&mut self) {
        if self.imports.busy || self.imports.tools_busy {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Choose an audio or video file")
            .add_filter(
                "Audio and video",
                &[
                    "mp3", "wav", "ogg", "oga", "opus", "flac", "m4a", "aac", "wma", "mp4", "m4v", "webm", "mkv",
                    "mov", "avi",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        self.imports.set_file(path);
        self.fetch_import_info();
    }

    /// "Add sound" pressed: validates the form, offers missing tools or starts
    /// the import.
    pub fn submit_import(&mut self) {
        {
            let rt = &mut self.imports;
            if rt.busy || rt.tools_busy || rt.info_loading {
                return;
            }
            rt.error = None;
            if rt.tab == ImportTab::YouTube {
                if rt.url.trim().is_empty() {
                    rt.error = Some("Paste a YouTube link first.".to_owned());
                    return;
                }
                if !is_youtube_url(&rt.url) {
                    rt.error = Some("Paste a full YouTube link (for example https://www.youtube.com/watch?v=…).".to_owned());
                    return;
                }
            } else if rt.file.as_ref().is_none_or(|p| !p.is_file()) {
                rt.error = Some(match &rt.file {
                    Some(p) => format!("This file no longer exists:\n{}", p.display()),
                    None => "Choose an audio or video file first.".to_owned(),
                });
                return;
            }
            if let Err(err) = rt.parsed_range() {
                rt.error = Some(err);
                return;
            }
            if !rt.name_ok() {
                rt.error = Some("Enter a name for the sound.".to_owned());
                return;
            }
        }
        let need_youtube = self.imports.tab == ImportTab::YouTube;
        let detected = Tools::detect();
        self.tools = detected.clone();
        let missing = detected.missing(need_youtube);
        if !missing.is_empty() {
            self.request_tools(missing, true);
            return;
        }
        self.spawn_import();
    }

    fn spawn_import(&mut self) {
        let tools_detected = Tools::detect();
        self.tools = tools_detected.clone();
        let rt = &mut self.imports;
        let (start_s, end_s) = match rt.parsed_range() {
            Ok(v) => v,
            Err(err) => {
                rt.error = Some(err);
                return;
            }
        };
        let kind = rt.kind;
        let source = match rt.tab {
            ImportTab::YouTube => {
                let url = rt.url.trim().to_owned();
                let known = rt
                    .current_info()
                    .filter(|i| i.url == url)
                    .map(|i| KnownInfo { title: i.title.clone(), channel: i.channel.clone(), duration: i.duration });
                ImportSource::YouTube { url, known }
            }
            ImportTab::File => match &rt.file {
                Some(path) => ImportSource::File { path: path.clone() },
                None => {
                    rt.error = Some("Choose an audio or video file first.".to_owned());
                    return;
                }
            },
        };
        let job = rt.next_id();
        rt.import_job = job;
        rt.busy = true;
        rt.cancel_requested = false;
        rt.close_after_cancel = false;
        rt.stage = "Preparing…".to_owned();
        rt.pct = None;
        rt.error = None;
        rt.info_loading = false;
        rt.info_job = rt.next_id();
        let cancel = Arc::new(AtomicBool::new(false));
        rt.cancel_import = Some(cancel.clone());
        let dir = tmp_root().join(format!("job_{job}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let tx = rt.tx.clone();
        let req = ImportRequest { kind, source, start_s, end_s };
        thread::spawn(move || {
            let result = run_import(job, req, &tools_detected, &dir, &cancel, &tx);
            let _ = tx.send(ImportMsg::Done { job, result });
        });
    }

    fn on_import_msg(&mut self, msg: ImportMsg) {
        match msg {
            ImportMsg::Info { job, result } => {
                let rt = &mut self.imports;
                if job != rt.info_job {
                    return;
                }
                rt.info_loading = false;
                match result {
                    Ok(info) => {
                        rt.info_error = None;
                        rt.apply_info(info);
                    }
                    Err(err) if err == tools::CANCELLED => {}
                    Err(err) => {
                        rt.info = None;
                        rt.info_error = Some(err);
                    }
                }
            }
            ImportMsg::Progress { job, stage, pct } => {
                let rt = &mut self.imports;
                if job == rt.import_job && rt.busy {
                    rt.stage = stage;
                    rt.pct = pct;
                }
            }
            ImportMsg::Done { job, result } => self.on_import_done(job, result),
            ImportMsg::ToolsProgress { job, label, done, total } => {
                let rt = &mut self.imports;
                if job == rt.tools_job && rt.tools_busy {
                    rt.tools_stage = label;
                    rt.tools_done = done;
                    rt.tools_total = total;
                }
            }
            ImportMsg::ToolsDone { job, result } => self.on_tools_done(job, result),
        }
    }

    fn on_import_done(&mut self, job: u64, result: Result<ImportOutput, String>) {
        if job != self.imports.import_job {
            if let Ok(out) = &result {
                let _ = fs::remove_dir_all(&out.tmp_dir);
            }
            return;
        }
        {
            let rt = &mut self.imports;
            rt.busy = false;
            rt.cancel_import = None;
            rt.stage.clear();
            rt.pct = None;
        }
        match result {
            Ok(out) => {
                let cancelled = std::mem::take(&mut self.imports.cancel_requested);
                if cancelled {
                    let _ = fs::remove_dir_all(&out.tmp_dir);
                    let rt = &mut self.imports;
                    rt.error = None;
                    if std::mem::take(&mut rt.close_after_cancel) {
                        rt.open = false;
                    }
                    return;
                }
                let name = {
                    let rt = &self.imports;
                    if rt.name.trim().is_empty() {
                        out.title.clone()
                    } else {
                        rt.name.clone()
                    }
                };
                let crossfade_ms = if out.kind == SoundKind::Calm {
                    ((out.duration_s / 3.0 * 1000.0).floor() as u32).min(3000)
                } else {
                    0
                };
                let new = NewSound {
                    name,
                    kind: out.kind,
                    duration_ms: out.duration_ms,
                    crossfade_ms,
                    clip_start_s: out.clip_start_s,
                    clip_end_s: out.clip_end_s,
                    source: out.source.clone(),
                };
                match self.library.add_import(new, &out.tmp_ogg, model::now_ms().max(0) as u64) {
                    Ok(sound) => {
                        let _ = fs::remove_dir_all(&out.tmp_dir);
                        match sound.kind {
                            SoundKind::Alarm => self.data.settings.alarm_sound = sound.id.clone(),
                            SoundKind::Calm => self.data.settings.calm_sound = sound.id.clone(),
                        }
                        self.dirty = true;
                        {
                            let rt = &mut self.imports;
                            rt.open = false;
                            rt.error = None;
                            rt.info = None;
                            rt.close_after_cancel = false;
                            rt.info_job = rt.next_id();
                        }
                        self.set_sound_notice(format!("“{}” was added to your library and selected.", sound.name), false);
                        self.save();
                    }
                    Err(err) => {
                        let _ = fs::remove_dir_all(&out.tmp_dir);
                        self.imports.error = Some(err);
                    }
                }
            }
            Err(err) => {
                let rt = &mut self.imports;
                let requested = std::mem::take(&mut rt.cancel_requested);
                if err == tools::CANCELLED || requested {
                    rt.error = None;
                    if std::mem::take(&mut rt.close_after_cancel) {
                        rt.open = false;
                        rt.info_job = rt.next_id();
                    }
                } else {
                    rt.error = Some(err);
                }
            }
        }
    }

    // ----- tools downloads ----------------------------------------------------

    /// Shows the tools confirmation dialog (or the error state again).
    pub fn request_tools(&mut self, units: Vec<Unit>, then_import: bool) {
        if self.imports.tools_busy || units.is_empty() {
            return;
        }
        let rt = &mut self.imports;
        rt.consent = Some(ToolsConsent { units, then_import });
        rt.tools_error = None;
        rt.tools_stage.clear();
        rt.tools_done = 0;
        rt.tools_total = 0;
        rt.tools_cancel_requested = false;
    }

    /// Starts downloading the units listed in the consent dialog.
    pub fn confirm_tools_install(&mut self) {
        let Some(consent) = self.imports.consent.clone() else {
            return;
        };
        if self.imports.tools_busy {
            return;
        }
        let rt = &mut self.imports;
        rt.tools_job = rt.next_id();
        let job = rt.tools_job;
        rt.tools_busy = true;
        rt.tools_error = None;
        rt.tools_cancel_requested = false;
        rt.tools_stage = "Starting…".to_owned();
        rt.tools_done = 0;
        rt.tools_total = consent.units.iter().map(|u| u.bytes).sum();
        let cancel = Arc::new(AtomicBool::new(false));
        rt.cancel_tools = Some(cancel.clone());
        let tx = rt.tx.clone();
        let units = consent.units.clone();
        thread::spawn(move || {
            let result = tools::install(&units, &cancel, &mut |label, done, total| {
                let _ = tx.send(ImportMsg::ToolsProgress { job, label, done, total });
            });
            let _ = tx.send(ImportMsg::ToolsDone { job, result });
        });
    }

    pub fn cancel_tools_install(&mut self) {
        let rt = &mut self.imports;
        if !rt.tools_busy {
            return;
        }
        rt.tools_cancel_requested = true;
        if let Some(c) = &rt.cancel_tools {
            c.store(true, Ordering::Relaxed);
        }
    }

    /// Closes the tools dialog (only when no download is running).
    pub fn close_tools_modal(&mut self) {
        let rt = &mut self.imports;
        if rt.tools_busy {
            return;
        }
        let then_import = rt.consent.as_ref().is_some_and(|c| c.then_import);
        let had_error = rt.tools_error.is_some();
        rt.consent = None;
        rt.tools_error = None;
        if then_import && had_error {
            self.imports.error = Some("The tools could not be downloaded. Check your connection and try again.".to_owned());
        }
    }

    fn on_tools_done(&mut self, job: u64, result: Result<String, InstallError>) {
        if job != self.imports.tools_job {
            return;
        }
        let then_import = self.imports.consent.as_ref().is_some_and(|c| c.then_import);
        {
            let rt = &mut self.imports;
            rt.tools_busy = false;
            rt.cancel_tools = None;
            rt.tools_cancel_requested = false;
        }
        match result {
            Ok(summary) => {
                self.tools = Tools::detect();
                {
                    let rt = &mut self.imports;
                    rt.consent = None;
                    rt.tools_error = None;
                }
                self.set_sound_notice(format!("Tools ready: {summary}."), false);
                if then_import {
                    self.spawn_import();
                }
            }
            Err(InstallError::Cancelled) => {
                let rt = &mut self.imports;
                rt.consent = None;
                rt.tools_error = None;
                if !then_import {
                    self.set_sound_notice("Tool download cancelled.".to_owned(), false);
                }
            }
            Err(InstallError::Failed(msg)) => {
                self.imports.tools_error = Some(msg);
            }
        }
    }

    // ----- rename / delete ----------------------------------------------------

    pub fn open_rename_sound(&mut self, id: &str) {
        let Some(sound) = self.library.get(id) else {
            return;
        };
        self.sound_rename = Some(RenameState {
            id: id.to_owned(),
            text: sound.name.clone(),
            error: None,
            focus: true,
        });
    }

    pub fn commit_rename_sound(&mut self) {
        let Some(state) = self.sound_rename.clone() else {
            return;
        };
        match self.library.rename(&state.id, &state.text) {
            Ok(name) => {
                self.sound_rename = None;
                self.set_sound_notice(format!("Renamed to “{name}”."), false);
            }
            Err(err) => {
                if let Some(s) = &mut self.sound_rename {
                    s.error = Some(err);
                }
            }
        }
    }

    /// Deletes an imported sound and repairs the selection if it was in use.
    pub fn delete_custom_sound(&mut self, id: &str) {
        let Some(kind) = self.library.get(id).map(|s| s.kind) else {
            self.sound_delete = None;
            return;
        };
        match self.library.remove(id) {
            Ok(removed) => {
                let mut selection_changed = false;
                match kind {
                    SoundKind::Alarm => {
                        if self.audio.alarm_playing().as_deref() == Some(id) {
                            self.audio.stop_alarm();
                        }
                        if self.data.settings.alarm_sound == id {
                            self.data.settings.alarm_sound = crate::sound::Alarm::default().id().to_owned();
                            selection_changed = true;
                        }
                    }
                    SoundKind::Calm => {
                        if self.audio.calm_playing().as_deref() == Some(id) {
                            self.audio.stop_calm();
                        }
                        if self.data.settings.calm_sound == id {
                            self.data.settings.calm_sound = crate::sound::Calm::default().id().to_owned();
                            selection_changed = true;
                        }
                    }
                }
                if selection_changed {
                    self.dirty = true;
                    self.save();
                }
                self.sound_delete = None;
                if self.sound_rename.as_ref().is_some_and(|r| r.id == id) {
                    self.sound_rename = None;
                }
                let name = removed.map(|s| s.name).unwrap_or_default();
                self.set_sound_notice(format!("“{name}” was removed from your library."), false);
            }
            Err(err) => {
                self.sound_delete = None;
                self.set_sound_notice(err, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_links_only() {
        assert!(is_youtube_url("https://www.youtube.com/watch?v=yIQd2Ya0Ziw"));
        assert!(is_youtube_url("https://youtu.be/yIQd2Ya0Ziw"));
        assert!(is_youtube_url("http://m.youtube.com/watch?v=abc&t=10"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://www.youtube.com/shorts/abc"));
        assert!(is_youtube_url("  https://youtube.com/watch?v=abc  "));
        assert!(!is_youtube_url("https://example.com/watch?v=abc"));
        assert!(!is_youtube_url("https://notyoutube.com/watch?v=abc"));
        assert!(!is_youtube_url("https://youtube.com.evil.example/watch?v=abc"));
        assert!(!is_youtube_url("youtube.com/watch?v=abc"));
        assert!(!is_youtube_url("https://youtu.be"));
        assert!(!is_youtube_url("https://youtu.be/"));
        assert!(!is_youtube_url("ftp://youtu.be/abc"));
        assert!(!is_youtube_url("file:///C:/video.mp4"));
        assert!(!is_youtube_url(""));
    }

    #[test]
    fn progress_and_time_parsing() {
        assert_eq!(parse_ytdlp_percent("[download]  42.5% of 1.23MiB at 25.0KiB/s"), Some(0.425));
        assert_eq!(parse_ytdlp_percent("[download] 100% of 317.44KiB in 00:12"), Some(1.0));
        assert_eq!(parse_ytdlp_percent("[download] Destination: C:\\tmp\\clip.m4a"), None);
        assert_eq!(parse_ytdlp_percent("[info] Downloading 1 format(s): 140"), None);
        assert_eq!(ytdlp_progress("[download]   0.0% of ~ 1.00MiB"), Some(0.0));

        assert_eq!(parse_ffmpeg_out_time("out_time_ms=1500000"), Some(1.5));
        assert_eq!(parse_ffmpeg_out_time("out_time_us=20000000"), Some(20.0));
        assert_eq!(parse_ffmpeg_out_time("out_time=00:01:02.500000"), Some(62.5));
        assert_eq!(parse_ffmpeg_out_time("out_time=N/A"), None);
        assert_eq!(parse_ffmpeg_out_time("progress=continue"), None);

        assert_eq!(yt_timestamp(0.0), "00:00:00.000");
        assert_eq!(yt_timestamp(80.0), "00:01:20.000");
        assert_eq!(yt_timestamp(3723.5), "01:02:03.500");
        assert_eq!(yt_timestamp(59.9996), "00:01:00.000");

        assert_eq!(fmt_input(15.0), "0:15");
        assert_eq!(fmt_input(60.0), "1:00");
        assert_eq!(fmt_input(44.999), "0:44.9");
        assert_eq!(fmt_input(8.74), "0:08.7");
        assert_eq!(fmt_input(-3.0), "0:00");
    }

    #[test]
    fn ytdlp_json_is_parsed() {
        let json = r#"{"id":"x","title":"  Rain Sounds — 1 Hour  ","uploader":"Calm Channel","duration":3600,"is_live":false}"#;
        let info = parse_ytdlp_info(json, "https://youtu.be/x").unwrap();
        assert_eq!(info.title, "Rain Sounds — 1 Hour");
        assert_eq!(info.channel, "Calm Channel");
        assert_eq!(info.duration, 3600.0);
        assert_eq!(info.detail(), "Calm Channel · 1:00:00");
        assert_eq!(info.url, "https://youtu.be/x");

        // Live streams and missing durations are refused.
        let live = r#"{"title":"Live","duration":100,"is_live":true}"#;
        assert!(parse_ytdlp_info(live, "https://youtu.be/x").unwrap_err().contains("live"));
        let upcoming = r#"{"title":"Soon","duration":100,"live_status":"is_upcoming"}"#;
        assert!(parse_ytdlp_info(upcoming, "https://youtu.be/x").is_err());
        let nodur = r#"{"title":"No duration"}"#;
        assert!(parse_ytdlp_info(nodur, "https://youtu.be/x").is_err());
        assert!(parse_ytdlp_info("not json at all", "https://youtu.be/x").is_err());
        // Tolerates extra lines before/after the JSON object.
        let noisy = "WARNING: something\n{\"title\":\"T\",\"channel\":\"C\",\"duration\":\"90.5\"}\n";
        let info = parse_ytdlp_info(noisy, "https://youtu.be/x").unwrap();
        assert_eq!(info.channel, "C");
        assert_eq!(info.detail(), "C · 1:31");
    }

    #[test]
    fn dialog_defaults_and_validation() {
        let mut rt = ImportRt::new();
        assert_eq!(rt.kind, SoundKind::Alarm);
        assert_eq!(rt.parsed_range().unwrap(), (0.0, 15.0));
        rt.set_kind(SoundKind::Calm);
        assert_eq!((rt.start.as_str(), rt.end.as_str()), ("0:00", "1:00"));
        assert_eq!(rt.parsed_range().unwrap(), (0.0, 60.0));
        rt.set_kind(SoundKind::Alarm);
        assert_eq!(rt.end, "0:15");

        // Unknown source duration: a calm sound longer than 2 min is refused.
        rt.set_kind(SoundKind::Calm);
        rt.end = "3:00".to_owned();
        assert!(rt.parsed_range().unwrap_err().contains("2:00"));
        rt.end = "0:05".to_owned();
        assert!(rt.parsed_range().unwrap_err().contains("0:10"));
        rt.end = "0:04".to_owned();
        rt.start = "0:06".to_owned();
        assert!(rt.parsed_range().unwrap_err().contains("after Start"));
        rt.start = "abc".to_owned();
        assert!(rt.parsed_range().is_err());
        rt.start = "0:00".to_owned();
        rt.end = "1:00".to_owned();
        assert!(rt.parsed_range().is_ok());

        // Source information fills the name and clamps End to the duration.
        rt.set_file(PathBuf::from("C:\\Music\\Ma pluie du soir.mp3"));
        assert_eq!(rt.name, "Ma pluie du soir");
        rt.apply_info(SourceInfo { title: "Ma pluie du soir".to_owned(), channel: String::new(), duration: 45.0, url: String::new() });
        assert_eq!(rt.end, "0:45");
        assert_eq!(rt.name, "Ma pluie du soir");
        assert!(rt.parsed_range().is_ok());

        // A shorter source clamps to its own length.
        rt.kind = SoundKind::Calm;
        rt.auto_end = "0:45".to_owned();
        rt.apply_info(SourceInfo { title: "Short.mp3".to_owned(), channel: String::new(), duration: 8.7, url: String::new() });
        assert_eq!(rt.end, "0:08.7");
        let hint = rt.range_hint();
        assert!(hint.1 && hint.0.contains("Too short"), "{}", hint.0);
        // A user-edited End is never overwritten by later info.
        rt.end = "0:20".to_owned();
        rt.auto_end.clear();
        rt.apply_info(SourceInfo { title: "Other.mp3".to_owned(), channel: String::new(), duration: 120.0, url: String::new() });
        assert_eq!(rt.end, "0:20");
        // The user's own name is kept too.
        rt.auto_name.clear();
        rt.name = "My name".to_owned();
        rt.apply_info(SourceInfo { title: "Other.mp3".to_owned(), channel: String::new(), duration: 120.0, url: String::new() });
        assert_eq!(rt.name, "My name");

        // YouTube info only applies while the link is unchanged.
        rt.tab = ImportTab::YouTube;
        rt.url = "https://youtu.be/aaa".to_owned();
        rt.apply_info(SourceInfo { title: "Video".to_owned(), channel: "Chan".to_owned(), duration: 300.0, url: "https://youtu.be/aaa".to_owned() });
        assert!(rt.current_info().is_some());
        rt.url = "https://youtu.be/bbb".to_owned();
        assert!(rt.current_info().is_none());
        rt.on_url_changed();
        assert!(rt.info.is_none());
    }
}

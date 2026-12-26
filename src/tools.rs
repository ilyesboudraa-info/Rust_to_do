//! External tools used by the custom-sound importer: yt-dlp, FFmpeg/FFprobe
//! and Deno.
//!
//! They are deliberately **not** bundled in the executable. At runtime the app
//! looks for them in `%APPDATA%\Rust-To-Do\tools\` and then in `PATH`. When a
//! missing tool is needed the user is asked for consent and the pinned build is
//! downloaded from its official URL, checked against a pinned SHA-256 digest and
//! unpacked into the `tools` folder (recorded in `tools.json`).
//!
//! Every helper process is started with `CREATE_NO_WINDOW`, a timeout and
//! optional cancellation; cancelling kills the whole process tree.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model;

/// Windows flag hiding the console window of helper processes.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Error string used internally for jobs the user cancelled.
pub const CANCELLED: &str = "\u{0}cancelled";

// ---------------------------------------------------------------------------
// Pinned tool builds
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    /// Single executable (`yt-dlp.exe`).
    YtDlp,
    /// Archive with `bin/ffmpeg.exe` and `bin/ffprobe.exe`.
    Ffmpeg,
    /// Archive with `deno.exe` at its root.
    Deno,
}

/// One downloadable artefact with its pinned checksum.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub kind: UnitKind,
    /// Short key used in `tools.json` and temporary file names.
    pub key: &'static str,
    pub label: &'static str,
    pub version: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
}

impl Unit {
    pub fn size_text(&self) -> String {
        fmt_mb(self.bytes)
    }

    pub fn title(&self) -> String {
        format!("{} {}", self.label, self.version)
    }
}

pub const YTDLP: Unit = Unit {
    kind: UnitKind::YtDlp,
    key: "yt-dlp",
    label: "yt-dlp",
    version: "2026.12.12",
    url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe",
    sha256: "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
    bytes: 23_676_803,
};

pub const FFMPEG: Unit = Unit {
    kind: UnitKind::Ffmpeg,
    key: "ffmpeg",
    label: "FFmpeg",
    version: "9.1 essentials",
    url: "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip",
    sha256: "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
    bytes: 119_467_219,
};

pub const DENO: Unit = Unit {
    kind: UnitKind::Deno,
    key: "deno",
    label: "Deno",
    version: "2.9.10",
    url: "https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip",
    sha256: "a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d",
    bytes: 44_231_544,
};

pub const UNITS: [Unit; 3] = [YTDLP, FFMPEG, DENO];

/// Human readable size in decimal megabytes (`187.4 MB`).
pub fn fmt_mb(bytes: u64) -> String {
    if bytes >= 100_000_000 {
        format!("{:.0} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    }
}

/// The tools found on this machine.
#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub yt_dlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
    pub deno: Option<PathBuf>,
}

impl Tools {
    /// `%APPDATA%\Rust-To-Do\tools` — where downloaded tools are stored.
    pub fn managed_dir() -> PathBuf {
        model::data_dir().join("tools")
    }

    /// Looks for each tool in the managed tools folder first, then in `PATH`.
    pub fn detect() -> Self {
        let dir = Self::managed_dir();
        Self {
            yt_dlp: find_tool(&dir, "yt-dlp.exe"),
            ffmpeg: find_tool(&dir, "ffmpeg.exe"),
            ffprobe: find_tool(&dir, "ffprobe.exe"),
            deno: find_tool(&dir, "deno.exe"),
        }
    }

    pub fn ready_for_youtube(&self) -> bool {
        self.yt_dlp.is_some() && self.ffmpeg.is_some() && self.ffprobe.is_some() && self.deno.is_some()
    }

    pub fn ready_for_files(&self) -> bool {
        self.ffmpeg.is_some() && self.ffprobe.is_some()
    }

    /// Units that still have to be downloaded for the given source type.
    pub fn missing(&self, need_youtube: bool) -> Vec<Unit> {
        let mut out = Vec::new();
        if need_youtube && self.yt_dlp.is_none() {
            out.push(YTDLP);
        }
        if self.ffmpeg.is_none() || self.ffprobe.is_none() {
            out.push(FFMPEG);
        }
        if need_youtube && self.deno.is_none() {
            out.push(DENO);
        }
        out
    }

    /// One-line status for the Settings card.
    pub fn status_text(&self) -> String {
        if self.ready_for_youtube() {
            "yt-dlp, FFmpeg and Deno are available.".to_owned()
        } else if self.ready_for_files() {
            "FFmpeg is available. yt-dlp and Deno are needed for YouTube links.".to_owned()
        } else {
            "Not installed — Rust-To-Do can download them when you add a sound.".to_owned()
        }
    }
}

fn find_tool(managed_dir: &Path, exe: &str) -> Option<PathBuf> {
    let local = managed_dir.join(exe);
    if local.is_file() {
        return Some(local);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Installation (download + verify + extract)
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum InstallError {
    Cancelled,
    Failed(String),
}

impl InstallError {
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ToolRecord {
    name: String,
    version: String,
    url: String,
    sha256: String,
    #[serde(default)]
    installed_at: u64,
}

fn records_file(dir: &Path) -> PathBuf {
    dir.join("tools.json")
}

fn load_records(dir: &Path) -> Vec<ToolRecord> {
    fs::read_to_string(records_file(dir))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_records(dir: &Path, records: &[ToolRecord]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(records).map_err(|e| e.to_string())?;
    let tmp = dir.join("tools.json.tmp");
    let dst = records_file(dir);
    fs::write(&tmp, json).map_err(|e| format!("Could not write tools.json: {e}"))?;
    if dst.exists() {
        let _ = fs::remove_file(&dst);
    }
    fs::rename(&tmp, &dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Could not write tools.json: {e}")
    })
}

fn http_agent() -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Rust-To-Do/0.1");
    // Same as `focus_api`: native-tls needs the OS connector handed explicitly.
    match ureq::native_tls::TlsConnector::new() {
        Ok(connector) => builder = builder.tls_connector(Arc::new(connector)),
        Err(err) => eprintln!("Rust-To-Do: TLS setup failed: {err}"),
    }
    builder.build()
}

/// Downloads, verifies and installs the given units. `on_progress` receives a
/// status label and the overall transferred / total byte counts.
pub fn install(
    units: &[Unit],
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(String, u64, u64),
) -> Result<String, InstallError> {
    let dir = Tools::managed_dir();
    fs::create_dir_all(&dir).map_err(|e| {
        InstallError::Failed(format!("Could not create the tools folder: {e}"))
    })?;
    let total: u64 = units.iter().map(|u| u.bytes).sum();
    let mut done_base = 0u64;
    let mut installed: Vec<String> = Vec::new();
    let mut records = load_records(&dir);
    for unit in units {
        if cancel.load(Ordering::Relaxed) {
            return Err(InstallError::Cancelled);
        }
        let tmp_file = dir.join(format!("{}.part", unit.key));
        let label = format!("Downloading {}…", unit.title());
        on_progress(label.clone(), done_base, total);
        download(unit, &tmp_file, cancel, &mut |got| {
            on_progress(label.clone(), done_base + got.min(unit.bytes), total);
        })?;
        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&tmp_file);
            return Err(InstallError::Cancelled);
        }
        on_progress(format!("Installing {}…", unit.title()), done_base + unit.bytes, total);
        let result = match unit.kind {
            UnitKind::YtDlp => replace_file(&tmp_file, &dir.join("yt-dlp.exe")),
            UnitKind::Ffmpeg => {
                let r = extract_from_zip(
                    &tmp_file,
                    &[("ffmpeg.exe", "ffmpeg.exe"), ("ffprobe.exe", "ffprobe.exe")],
                    &dir,
                    cancel,
                );
                let _ = fs::remove_file(&tmp_file);
                r
            }
            UnitKind::Deno => {
                let r = extract_from_zip(&tmp_file, &[("deno.exe", "deno.exe")], &dir, cancel);
                let _ = fs::remove_file(&tmp_file);
                r
            }
        };
        if let Err(err) = result {
            let _ = fs::remove_file(&tmp_file);
            return Err(err);
        }
        done_base += unit.bytes;
        installed.push(unit.title());
        records.retain(|r| r.name != unit.key);
        records.push(ToolRecord {
            name: unit.key.to_owned(),
            version: unit.version.to_owned(),
            url: unit.url.to_owned(),
            sha256: unit.sha256.to_owned(),
            installed_at: model::now_ms().max(0) as u64,
        });
        save_records(&dir, &records).map_err(InstallError::Failed)?;
    }
    on_progress("Tools ready".to_owned(), total, total);
    Ok(installed.join(", "))
}

/// Streams `unit.url` into `dest`, hashing and checking it against the pinned
/// SHA-256. Partial files are removed on failure or cancellation.
fn download(
    unit: &Unit,
    dest: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<(), InstallError> {
    let fail = |msg: String| InstallError::Failed(msg);
    let response = http_agent().get(unit.url).call().map_err(|e| {
        fail(format!(
            "Could not download {} — check your internet connection ({e}).",
            unit.title()
        ))
    })?;
    let mut reader = response.into_reader();
    let mut file = File::create(dest)
        .map_err(|e| fail(format!("Could not write to {}: {e}", dest.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut got = 0u64;
    let max_bytes = unit.bytes + 5_000_000;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(InstallError::Cancelled);
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                drop(file);
                let _ = fs::remove_file(dest);
                return Err(fail(format!("The download of {} was interrupted: {err}", unit.title())));
            }
        };
        if got + n as u64 > max_bytes {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(fail(format!("The downloaded {} file is larger than expected and was discarded.", unit.label)));
        }
        if let Err(err) = file.write_all(&buf[..n]) {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(fail(format!("Could not write to {}: {err}", dest.display())));
        }
        hasher.update(&buf[..n]);
        got += n as u64;
        on_bytes(got);
    }
    drop(file);
    let hash = hex(&hasher.finalize());
    if !hash.eq_ignore_ascii_case(unit.sha256) {
        let _ = fs::remove_file(dest);
        return Err(fail(format!(
            "The downloaded {} file failed its integrity check and was discarded. Please try again later.",
            unit.label
        )));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn replace_file(src: &Path, dst: &Path) -> Result<(), InstallError> {
    if dst.exists() {
        fs::remove_file(dst).map_err(|e| {
            InstallError::Failed(format!(
                "Could not replace {} (is it in use?): {e}",
                dst.display()
            ))
        })?;
    }
    fs::rename(src, dst)
        .map_err(|e| InstallError::Failed(format!("Could not install {}: {e}", dst.display())))
}

/// Extracts `wanted` = `[(entry exe name, destination file name)]` from a zip
/// archive, writing each through a `.new` file before replacing the old one.
fn extract_from_zip(
    zip_path: &Path,
    wanted: &[(&str, &str)],
    out_dir: &Path,
    cancel: &AtomicBool,
) -> Result<(), InstallError> {
    let file = File::open(zip_path)
        .map_err(|e| InstallError::Failed(format!("Could not open the downloaded archive: {e}")))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| InstallError::Failed(format!("Could not read the downloaded archive: {e}")))?;
    let mut found = vec![false; wanted.len()];
    const MAX_ENTRY: u64 = 600_000_000;
    for i in 0..archive.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err(InstallError::Cancelled);
        }
        let mut entry = archive
            .by_index(i)
            .map_err(|e| InstallError::Failed(format!("Could not read the downloaded archive: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/").to_ascii_lowercase();
        let Some(slot) = wanted.iter().position(|(exe, _)| {
            name == *exe || name.ends_with(&format!("/{exe}"))
        }) else {
            continue;
        };
        if entry.size() > MAX_ENTRY {
            return Err(InstallError::Failed("The downloaded archive contains an unexpectedly large file.".to_owned()));
        }
        let dest = out_dir.join(wanted[slot].1);
        let tmp = out_dir.join(format!("{}.new", wanted[slot].1));
        let mut out = File::create(&tmp)
            .map_err(|e| InstallError::Failed(format!("Could not write to {}: {e}", tmp.display())))?;
        let copy = std::io::copy(&mut (&mut entry).take(MAX_ENTRY + 1), &mut out);
        drop(out);
        if let Err(err) = copy {
            let _ = fs::remove_file(&tmp);
            return Err(InstallError::Failed(format!("Could not extract {}: {err}", wanted[slot].1)));
        }
        if let Err(err) = replace_file(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        found[slot] = true;
        if found.iter().all(|f| *f) {
            break;
        }
    }
    if let Some(missing) = wanted.iter().zip(&found).find(|(_, ok)| !**ok).map(|((exe, _), _)| *exe) {
        return Err(InstallError::Failed(format!(
            "The downloaded archive did not contain {missing}. Please try again later."
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Running helper processes
// ---------------------------------------------------------------------------

/// Builds a `Command` that never flashes a console window and has no stdin.
pub fn hidden(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(Stdio::null());
    cmd
}

/// Result of a finished (or stopped) helper process.
#[derive(Clone, Debug, Default)]
pub struct RunOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
    pub timed_out: bool,
    pub cancelled: bool,
}

impl RunOutput {
    /// Short, human-readable explanation of a failure: the last lines the tool
    /// printed (stderr preferred).
    pub fn failure_summary(&self) -> String {
        let src = if self.stderr.trim().is_empty() {
            &self.stdout
        } else {
            &self.stderr
        };
        let text = tail_text(src, 320);
        if text.is_empty() {
            match self.code {
                Some(code) => format!("The tool stopped with exit code {code}."),
                None => "The tool stopped unexpectedly.".to_owned(),
            }
        } else {
            text
        }
    }
}

/// Keeps the last few non-empty lines of `text`, up to about `max_chars`.
pub fn tail_text(text: &str, max_chars: usize) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    let mut out = String::new();
    for line in lines.iter().rev() {
        if out.is_empty() {
            let count = line.chars().count();
            if count > max_chars {
                out = format!("…{}", line.chars().skip(count - max_chars).collect::<String>());
            } else {
                out = (*line).to_owned();
            }
        } else {
            let extra = 1 + line.chars().count();
            if out.chars().count() + extra > max_chars {
                break;
            }
            out = format!("{line}\n{out}");
        }
    }
    out
}

fn kill_tree(child: &mut Child) {
    let pid = child.id();
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs a command hidden, streaming each output line to `on_line(is_stderr,
/// line)`, and stops it (killing its whole process tree) on timeout or when
/// `cancel` is set.
pub fn run_command(
    mut cmd: Command,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
    on_line: &mut dyn FnMut(bool, &str),
) -> Result<RunOutput, String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd.spawn().map_err(|e| format!("Could not start {program}: {e}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (ltx, lrx) = std::sync::mpsc::channel::<(bool, String)>();
    let ltx_err = ltx.clone();
    let t_out = thread::spawn(move || {
        let mut all = String::new();
        if let Some(pipe) = stdout {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if !all.is_empty() {
                    all.push('\n');
                }
                all.push_str(&line);
                let _ = ltx.send((false, line));
            }
        }
        all
    });
    let t_err = thread::spawn(move || {
        let mut all = String::new();
        if let Some(pipe) = stderr {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if !all.is_empty() {
                    all.push('\n');
                }
                all.push_str(&line);
                let _ = ltx_err.send((true, line));
            }
        }
        all
    });

    let start = Instant::now();
    let mut status = None;
    let mut timed_out = false;
    let mut cancelled = false;
    loop {
        while let Ok((is_err, line)) = lrx.try_recv() {
            on_line(is_err, &line);
        }
        match child.try_wait() {
            Ok(Some(st)) => {
                status = Some(st);
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            cancelled = true;
            kill_tree(&mut child);
            break;
        }
        if start.elapsed() > timeout {
            timed_out = true;
            kill_tree(&mut child);
            break;
        }
        match lrx.recv_timeout(Duration::from_millis(40)) {
            Ok((is_err, line)) => on_line(is_err, &line),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
    for _ in 0..8 {
        match lrx.try_recv() {
            Ok((is_err, line)) => on_line(is_err, &line),
            Err(_) => break,
        }
    }
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    Ok(RunOutput {
        success: status.is_some_and(|s| s.success()),
        stdout,
        stderr,
        code: status.and_then(|s| s.code()),
        timed_out,
        cancelled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_units_are_well_formed() {
        for unit in UNITS {
            assert!(unit.url.starts_with("https://"), "{} url", unit.key);
            assert_eq!(unit.sha256.len(), 64, "{} sha256 length", unit.key);
            assert!(unit.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{} sha256 hex", unit.key);
            assert!(unit.bytes > 1_000_000, "{} size", unit.key);
            assert!(!unit.title().is_empty());
        }
        assert_eq!(fmt_mb(187_375_566), "187 MB");
        assert_eq!(fmt_mb(23_676_803), "23.7 MB");
        let total: u64 = UNITS.iter().map(|u| u.bytes).sum();
        assert_eq!(total, 23_676_803 + 119_467_219 + 44_231_544);
    }

    #[test]
    fn sha256_helper_matches_known_vector() {
        // SHA-256("abc")
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn tail_text_keeps_the_end() {
        assert_eq!(tail_text("  \n\n ", 100), "");
        assert_eq!(tail_text("first\nsecond\nthird\n", 100), "first\nsecond\nthird");
        assert_eq!(tail_text("a\nb\nc\nd\n", 3), "c\nd");
        assert_eq!(tail_text("a\nb\nc\nd\n", 6), "b\nc\nd");
        let long = "x".repeat(50);
        let t = tail_text(&long, 10);
        assert!(t.starts_with('…') && t.chars().count() == 11, "{t}");
    }

    #[test]
    fn run_command_streams_and_reports_exit() {
        // `cmd /C echo` is available on every Windows machine.
        let mut cmd = hidden(Path::new("cmd.exe"));
        cmd.args(["/C", "echo hello & echo oops 1>&2 & exit /b 3"]);
        let mut lines = Vec::new();
        let cancelled = AtomicBool::new(false);
        let out = run_command(cmd, Duration::from_secs(10), Some(&cancelled), &mut |is_err, line| {
            lines.push((is_err, line.to_owned()));
        })
        .unwrap();
        assert!(!out.success);
        assert_eq!(out.code, Some(3));
        assert!(out.stdout.contains("hello"));
        assert!(out.stderr.contains("oops"));
        assert!(lines.iter().any(|(e, l)| !*e && l.trim() == "hello"));
        assert!(lines.iter().any(|(e, l)| *e && l.trim() == "oops"));
        assert!(out.failure_summary().contains("oops"));
    }

    #[test]
    fn run_command_stops_on_cancel_and_timeout() {
        // `ping -n 30 127.0.0.1` would take ~30 s; cancel must stop it quickly.
        let cancel = AtomicBool::new(true);
        let mut cmd = hidden(Path::new("cmd.exe"));
        cmd.args(["/C", "ping -n 30 127.0.0.1 > nul"]);
        let start = Instant::now();
        let out = run_command(cmd, Duration::from_secs(60), Some(&cancel), &mut |_, _| {}).unwrap();
        assert!(out.cancelled && !out.success);
        assert!(start.elapsed() < Duration::from_secs(5), "cancel took {:?}", start.elapsed());

        let mut cmd = hidden(Path::new("cmd.exe"));
        cmd.args(["/C", "ping -n 30 127.0.0.1 > nul"]);
        let start = Instant::now();
        let out = run_command(cmd, Duration::from_millis(300), None, &mut |_, _| {}).unwrap();
        assert!(out.timed_out && !out.success);
        assert!(start.elapsed() < Duration::from_secs(5), "timeout took {:?}", start.elapsed());
    }

    #[test]
    fn tools_missing_logic() {
        let none = Tools::default();
        assert_eq!(none.missing(false).len(), 1, "only FFmpeg for files");
        assert_eq!(none.missing(true).len(), 3, "all three for YouTube");
        assert!(!none.ready_for_files() && !none.ready_for_youtube());
        assert!(none.status_text().starts_with("Not installed"));
        let files = Tools {
            ffmpeg: Some(PathBuf::from("ffmpeg.exe")),
            ffprobe: Some(PathBuf::from("ffprobe.exe")),
            ..Tools::default()
        };
        assert!(files.missing(false).is_empty());
        assert_eq!(files.missing(true).len(), 2);
        assert!(files.ready_for_files() && !files.ready_for_youtube());
        let all = Tools {
            yt_dlp: Some(PathBuf::from("yt-dlp.exe")),
            deno: Some(PathBuf::from("deno.exe")),
            ..files
        };
        assert!(all.ready_for_youtube() && all.missing(true).is_empty());
        assert!(all.status_text().contains("available"));
    }

    #[test]
    fn extract_from_zip_matches_real_archive_layouts() {
        use zip::write::SimpleFileOptions;
        let base = std::env::temp_dir().join(format!("rust_to_do_zip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let out = base.join("out");
        fs::create_dir_all(&out).unwrap();
        let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

        // FFmpeg layout: nested `bin/` folder, case-insensitive match, plus a
        // file we do not need. Older executables must be replaced in place.
        let ffmpeg_zip = base.join("ffmpeg.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&ffmpeg_zip).unwrap());
            w.start_file("ffmpeg-9.1-essentials_build/README.txt", opt).unwrap();
            w.write_all(b"readme").unwrap();
            w.start_file("ffmpeg-9.1-essentials_build/bin/FFMPEG.exe", opt).unwrap();
            w.write_all(b"new-ffmpeg").unwrap();
            w.start_file("ffmpeg-9.1-essentials_build/bin/ffprobe.exe", opt).unwrap();
            w.write_all(b"new-ffprobe").unwrap();
            w.finish().unwrap();
        }
        fs::write(out.join("ffmpeg.exe"), b"old-ffmpeg").unwrap();
        fs::write(out.join("ffprobe.exe"), b"old-ffprobe").unwrap();
        let cancel = AtomicBool::new(false);
        extract_from_zip(
            &ffmpeg_zip,
            &[("ffmpeg.exe", "ffmpeg.exe"), ("ffprobe.exe", "ffprobe.exe")],
            &out,
            &cancel,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(out.join("ffmpeg.exe")).unwrap(), "new-ffmpeg");
        assert_eq!(fs::read_to_string(out.join("ffprobe.exe")).unwrap(), "new-ffprobe");
        assert!(!out.join("ffmpeg.exe.new").exists());
        assert!(!out.join("ffprobe.exe.new").exists());
        assert!(!out.join("README.txt").exists());

        // Deno layout: the executable sits at the archive root.
        let deno_zip = base.join("deno.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&deno_zip).unwrap());
            w.start_file("deno.exe", opt).unwrap();
            w.write_all(b"new-deno").unwrap();
            w.finish().unwrap();
        }
        extract_from_zip(&deno_zip, &[("deno.exe", "deno.exe")], &out, &cancel).unwrap();
        assert_eq!(fs::read_to_string(out.join("deno.exe")).unwrap(), "new-deno");

        // A missing member is reported with its name.
        let partial_zip = base.join("partial.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&partial_zip).unwrap());
            w.start_file("bin/ffmpeg.exe", opt).unwrap();
            w.write_all(b"only-ffmpeg").unwrap();
            w.finish().unwrap();
        }
        let err = extract_from_zip(
            &partial_zip,
            &[("ffmpeg.exe", "ffmpeg.exe"), ("ffprobe.exe", "ffprobe.exe")],
            &out,
            &cancel,
        )
        .unwrap_err();
        assert!(format!("{err:?}").contains("ffprobe.exe"), "{err:?}");

        // A corrupted archive and a cancel request are clean errors.
        fs::write(base.join("broken.zip"), b"not a zip").unwrap();
        assert!(
            extract_from_zip(&base.join("broken.zip"), &[("deno.exe", "deno.exe")], &out, &cancel)
                .is_err()
        );
        let stop = AtomicBool::new(true);
        let err = extract_from_zip(&deno_zip, &[("deno.exe", "deno.exe")], &out, &stop).unwrap_err();
        assert!(matches!(err, InstallError::Cancelled));
        let _ = fs::remove_dir_all(&base);
    }
}

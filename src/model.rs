//! Data model, persistence and date helpers.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::sound::{Alarm, Calm};
use crate::theme::FullscreenStyle;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Focus,
    ShortBreak,
    LongBreak,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Focus => "Focus",
            Mode::ShortBreak => "Short Break",
            Mode::LongBreak => "Long Break",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub focus_min: u32,
    pub short_min: u32,
    pub long_min: u32,
    pub long_every: u32,
    pub daily_goal: u32,
    pub auto_start_breaks: bool,
    pub auto_start_focus: bool,
    pub sound: bool,
    /// Ringtone played when a session ends (an [`Alarm::id`]).
    pub alarm_sound: String,
    /// Calm sound used for listening / focus auto-play (a [`Calm::id`]).
    pub calm_sound: String,
    /// Playback volume for ringtones and calm sounds, 0-100.
    pub volume: u8,
    /// Loop the calm sound automatically while a focus session runs.
    pub calm_autoplay: bool,
    /// Focus sessions count up from 00:00 with no automatic end until the
    /// user stops them (breaks always count down). Used by the fullscreen
    /// display's "Count up" option too.
    pub count_up_focus: bool,
    pub dark: bool,
    /// Style of the fullscreen timer display (a [`FullscreenStyle::id`]).
    pub fullscreen_style: String,
    /// Hide the fullscreen controls while a session is active (running or
    /// paused); moving the mouse brings them back. On by default.
    pub fullscreen_autohide: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            focus_min: 25,
            short_min: 5,
            long_min: 15,
            long_every: 4,
            daily_goal: 8,
            auto_start_breaks: true,
            auto_start_focus: false,
            sound: true,
            alarm_sound: Alarm::default().id().to_owned(),
            calm_sound: Calm::default().id().to_owned(),
            volume: 70,
            calm_autoplay: false,
            count_up_focus: false,
            dark: false,
            fullscreen_style: FullscreenStyle::Classic.id().to_owned(),
            fullscreen_autohide: true,
        }
    }
}

/// Longest countdown offered for each mode, in minutes.
pub const FOCUS_MIN_MAX: u32 = 180;
pub const SHORT_MIN_MAX: u32 = 30;
pub const LONG_MIN_MAX: u32 = 60;

impl Settings {
    pub fn sanitize(&mut self) {
        self.focus_min = self.focus_min.clamp(1, FOCUS_MIN_MAX);
        self.short_min = self.short_min.clamp(1, SHORT_MIN_MAX);
        self.long_min = self.long_min.clamp(1, LONG_MIN_MAX);
        self.long_every = self.long_every.clamp(2, 8);
        self.daily_goal = self.daily_goal.clamp(1, 16);
        // Only an empty id is repaired here: any other value may name a
        // user-imported sound (`custom:...`) that lives in the sound library.
        if self.alarm_sound.trim().is_empty() {
            self.alarm_sound = Alarm::default().id().to_owned();
        }
        if self.calm_sound.trim().is_empty() {
            self.calm_sound = Calm::default().id().to_owned();
        }
        self.volume = self.volume.min(100);
        // Unknown or empty fullscreen styles fall back to Classic.
        self.fullscreen_style = self.fullscreen_style().id().to_owned();
    }

    /// Selected fullscreen display style (falls back to Classic).
    pub fn fullscreen_style(&self) -> FullscreenStyle {
        FullscreenStyle::from_id(&self.fullscreen_style).unwrap_or_default()
    }

    /// Currently selected built-in ringtone (falls back to the default).
    /// Imported ids are resolved by the app, not by this helper.
    #[cfg(test)]
    pub fn alarm(&self) -> Alarm {
        Alarm::from_id(&self.alarm_sound).unwrap_or_default()
    }

    /// Currently selected built-in calm sound (falls back to the default).
    #[cfg(test)]
    pub fn calm(&self) -> Calm {
        Calm::from_id(&self.calm_sound).unwrap_or_default()
    }

    pub fn volume_f32(&self) -> f32 {
        self.volume as f32 / 100.0
    }

    pub fn mode_minutes(&self, mode: Mode) -> u32 {
        match mode {
            Mode::Focus => self.focus_min,
            Mode::ShortBreak => self.short_min,
            Mode::LongBreak => self.long_min,
        }
    }

    pub fn mode_minutes_mut(&mut self, mode: Mode) -> &mut u32 {
        match mode {
            Mode::Focus => &mut self.focus_min,
            Mode::ShortBreak => &mut self.short_min,
            Mode::LongBreak => &mut self.long_min,
        }
    }

    pub fn duration_secs(&self, mode: Mode) -> f64 {
        self.mode_minutes(mode) as f64 * 60.0
    }

    /// Count-up (open-ended, stopped manually) applies to Focus sessions.
    pub fn count_up_for(&self, mode: Mode) -> bool {
        mode == Mode::Focus && self.count_up_focus
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub estimate: u32,
    pub done: u32,
    pub completed: bool,
    #[serde(default)]
    pub created: String,
}

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DayStat {
    pub focus_minutes: u32,
    pub sessions: u32,
    pub tasks_done: u32,
}

impl DayStat {
    pub const ZERO: DayStat = DayStat {
        focus_minutes: 0,
        sessions: 0,
        tasks_done: 0,
    };
}

/// Saved Focus To-Do session. Only the token-like session fields issued by the
/// service are kept; the account password is never stored.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FocusAccount {
    /// Sign-in identifier (email) the user typed, kept for convenience.
    pub email: String,
    pub acct: String,
    pub pid: String,
    pub uid: String,
    /// Plain display name as shown on groups / leaderboards.
    pub name: String,
    /// Base64-encoded name exactly as issued by the server (the NAME token).
    pub name_b64: String,
    pub jsession: String,
    /// Stable client id used when updating the profile.
    pub client_id: String,
    /// Completed focus seconds not yet accepted by the score endpoint.
    pub pending_secs: u64,
}

impl FocusAccount {
    pub fn is_valid(&self) -> bool {
        !self.acct.is_empty() && !self.uid.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub settings: Settings,
    pub tasks: Vec<Task>,
    pub stats: BTreeMap<String, DayStat>,
    pub next_id: u64,
    pub active_task: Option<u64>,
    pub focus: Option<FocusAccount>,
    /// Group whose leaderboard was last open in the Groups tab.
    pub selected_group: Option<String>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            tasks: Vec::new(),
            stats: BTreeMap::new(),
            next_id: 1,
            active_task: None,
            focus: None,
            selected_group: None,
        }
    }
}

impl AppData {
    pub fn load() -> Self {
        let path = data_file();
        let mut data: AppData = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        data.settings.sanitize();
        let max_id = data.tasks.iter().map(|t| t.id).max().unwrap_or(0);
        data.next_id = data.next_id.max(max_id + 1).max(1);
        for t in &mut data.tasks {
            t.estimate = t.estimate.clamp(1, 99);
            t.done = t.done.min(t.estimate.max(t.done));
        }
        if let Some(id) = data.active_task {
            let valid = data.tasks.iter().any(|t| t.id == id && !t.completed);
            if !valid {
                data.active_task = None;
            }
        }
        data
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = data_file();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
    }

    /// Stats for a calendar day (zeroed if nothing recorded yet).
    pub fn stat_on(&self, date: NaiveDate) -> DayStat {
        self.stats.get(&date_key(date)).copied().unwrap_or(DayStat::ZERO)
    }

    pub fn task(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// Focus time recorded for a single calendar day, in seconds.
    pub fn day_focus_seconds(&self, date: NaiveDate) -> u64 {
        self.stat_on(date).focus_minutes as u64 * 60
    }

    /// Focus time recorded from Monday through `date` (ISO week), in seconds.
    pub fn week_focus_seconds(&self, date: NaiveDate) -> u64 {
        let offset = date.weekday().num_days_from_monday() as i64;
        let monday = date - ChronoDuration::days(offset);
        (0..=offset)
            .map(|d| self.day_focus_seconds(monday + ChronoDuration::days(d)))
            .sum()
    }
}

/// Directory holding all app data (`%APPDATA%\Rust-To-Do`).
///
/// `RUST_TO_DO_DATA_DIR` overrides it, which is handy for tests and portable
/// setups; everything the app writes (state, sound library, tools, temp files)
/// lives below this directory.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RUST_TO_DO_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    match std::env::var("APPDATA") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir).join("Rust-To-Do"),
        _ => PathBuf::from("."),
    }
}

pub fn data_file() -> PathBuf {
    data_dir().join("state.json")
}

pub fn date_key(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn today_key() -> String {
    date_key(today())
}

/// Milliseconds since the Unix epoch in local time (matches JS `Date.now()`).
pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_without_sound_fields_get_defaults() {
        // State written by an older Rust-To-Do version (before ringtones/calm sounds).
        let json = r#"{
            "settings": {
                "focus_min": 30, "short_min": 6, "long_min": 20, "long_every": 3,
                "daily_goal": 6, "auto_start_breaks": false, "auto_start_focus": true,
                "sound": true, "dark": true
            },
            "tasks": [], "stats": {}, "next_id": 1, "active_task": null,
            "focus": null, "selected_group": null
        }"#;
        let data: AppData = serde_json::from_str(json).expect("old state must still load");
        let s = &data.settings;
        assert_eq!(s.focus_min, 30);
        assert!(s.dark && !s.auto_start_breaks && s.auto_start_focus);
        assert_eq!(s.alarm(), Alarm::Chime);
        assert_eq!(s.calm(), Calm::Rain);
        assert_eq!(s.volume, 70);
        assert!(!s.calm_autoplay);
        assert!(!s.count_up_focus);
    }

    #[test]
    fn sanitize_clamps_durations_and_count_up_mode() {
        let mut s = Settings::default();
        s.focus_min = 999;
        s.short_min = 0;
        s.long_min = 90;
        s.count_up_focus = true;
        s.sanitize();
        assert_eq!(s.focus_min, FOCUS_MIN_MAX);
        assert_eq!(s.short_min, 1);
        assert_eq!(s.long_min, LONG_MIN_MAX);
        assert!(s.count_up_for(Mode::Focus));
        assert!(!s.count_up_for(Mode::ShortBreak));
        assert!(!s.count_up_for(Mode::LongBreak));
        assert_eq!(s.duration_secs(Mode::Focus), FOCUS_MIN_MAX as f64 * 60.0);
    }

    #[test]
    fn sanitize_normalises_sound_settings() {
        // Unknown ids are kept (they may be imported sounds); the builtin
        // accessors still fall back to the defaults.
        let mut s = Settings::default();
        s.alarm_sound = "airhorn".to_owned();
        s.calm_sound = "custom:pluie-bureau".to_owned();
        s.volume = 250;
        s.sanitize();
        assert_eq!(s.alarm(), Alarm::Chime);
        assert_eq!(s.calm(), Calm::Rain);
        assert_eq!(s.alarm_sound, "airhorn");
        assert_eq!(s.calm_sound, "custom:pluie-bureau");
        assert_eq!(s.volume, 100);

        // Empty ids are repaired to the defaults.
        let mut s = Settings::default();
        s.alarm_sound = "  ".to_owned();
        s.calm_sound = "".to_owned();
        s.sanitize();
        assert_eq!(s.alarm_sound, "chime");
        assert_eq!(s.calm_sound, "rain");

        let mut s = Settings::default();
        s.alarm_sound = "gong".to_owned();
        s.calm_sound = "brown".to_owned();
        s.volume = 35;
        s.sanitize();
        assert_eq!(s.alarm(), Alarm::Gong);
        assert_eq!(s.calm(), Calm::Brown);
        assert_eq!(s.volume, 35);
        assert!((s.volume_f32() - 0.35).abs() < 1e-6);
    }

    #[test]
    fn sound_settings_round_trip_through_json() {
        let mut data = AppData::default();
        data.settings.alarm_sound = "harp".to_owned();
        data.settings.calm_sound = "ocean".to_owned();
        data.settings.volume = 42;
        data.settings.calm_autoplay = true;
        let json = serde_json::to_string(&data).unwrap();
        let back: AppData = serde_json::from_str(&json).unwrap();
        assert_eq!(back.settings.alarm(), Alarm::Harp);
        assert_eq!(back.settings.calm(), Calm::Ocean);
        assert_eq!(back.settings.volume, 42);
        assert!(back.settings.calm_autoplay);
    }

    #[test]
    fn official_focus_todo_sound_ids_resolve_and_persist() {
        let mut s = Settings::default();
        s.alarm_sound = "alm_timer".to_owned();
        s.calm_sound = "bgm_rain".to_owned();
        s.sanitize();
        assert_eq!(s.alarm(), Alarm::FtTimer);
        assert_eq!(s.calm(), Calm::FtRain);
        assert_eq!(s.alarm_sound, "alm_timer");
        assert_eq!(s.calm_sound, "bgm_rain");
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.alarm(), Alarm::FtTimer);
        assert_eq!(back.calm(), Calm::FtRain);
        assert!(Alarm::from_id("alm_fanfare").is_some_and(|a| a.name() == "Victory Trumpets"));
        assert!(Calm::from_id("bgm_cofficeshop").is_some_and(|c| c.name() == "Cafe"));
    }

    #[test]
    fn fullscreen_style_defaults_backfills_and_sanitises() {
        // Old state.json files have no fullscreen_style: they load as Classic.
        let old = r#"{"focus_min":30,"dark":true}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.focus_min, 30);
        assert_eq!(s.fullscreen_style, "classic");
        assert_eq!(s.fullscreen_style(), FullscreenStyle::Classic);
        // Older states also get auto-hiding fullscreen controls (on by default).
        assert!(s.fullscreen_autohide);
        assert!(Settings::default().fullscreen_autohide);

        // Valid styles persist through JSON; unknown or empty ids become classic.
        for style in FullscreenStyle::ALL {
            let mut s = Settings::default();
            s.fullscreen_style = style.id().to_owned();
            s.sanitize();
            assert_eq!(s.fullscreen_style(), style);
            let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
            assert_eq!(back.fullscreen_style(), style);
        }
        let mut s = Settings::default();
        s.fullscreen_style = "neon".to_owned();
        s.sanitize();
        assert_eq!(s.fullscreen_style, "classic");
        s.fullscreen_style = "  ".to_owned();
        s.sanitize();
        assert_eq!(s.fullscreen_style(), FullscreenStyle::Classic);

        // Turning the auto-hide setting off survives a JSON round trip.
        let mut s = Settings::default();
        s.fullscreen_autohide = false;
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(!back.fullscreen_autohide);
    }
}

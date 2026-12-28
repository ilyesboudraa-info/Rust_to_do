//! Application state, timer engine and persistence glue for Rust-To-Do.

use std::time::{Duration, Instant};

use eframe::egui::{self, CornerRadius, IconData};

use crate::group::GroupRt;
use crate::icons::Icon;
use crate::import::{tmp_root, ImportRt, RenameState};
use crate::library::{SoundKind, SoundLibrary};
use crate::model::{self, AppData, Mode, Settings, Task};
use crate::sound::{Alarm, Audio, Calm};
use crate::theme::{self, FullscreenStyle, Palette};
use crate::tools::Tools;
use crate::views;

pub const TOAST_SECS: f32 = 4.2;
pub const SOUND_NOTICE_SECS: f32 = 8.0;

/// Short-lived inline message in the Settings sound card.
pub struct SoundNotice {
    pub text: String,
    pub error: bool,
    pub created: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Timer,
    Tasks,
    Group,
    Stats,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Timer, Tab::Tasks, Tab::Group, Tab::Stats, Tab::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Timer => "Timer",
            Tab::Tasks => "Tasks",
            Tab::Group => "Groups",
            Tab::Stats => "Statistics",
            Tab::Settings => "Settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tab::Timer => Icon::Timer,
            Tab::Tasks => Icon::Tasks,
            Tab::Group => Icon::Group,
            Tab::Stats => Icon::Stats,
            Tab::Settings => Icon::Settings,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Tab::Timer => "timer",
            Tab::Tasks => "tasks",
            Tab::Group => "groups",
            Tab::Stats => "stats",
            Tab::Settings => "settings",
        }
    }
}

/// Runtime timer state. `remaining` is in seconds and updated from an
/// `Instant` clock so it never drifts. In countdown sessions it is the time
/// left; in count-up (open-ended) sessions it is the time elapsed from 00:00.
pub struct TimerRt {
    pub mode: Mode,
    pub running: bool,
    pub remaining: f64,
    /// Countdown length in seconds (`0.0` for count-up sessions).
    pub total: f64,
    /// Open-ended session: counts up from 00:00 and never ends by itself.
    pub count_up: bool,
    pub last: Instant,
}

impl TimerRt {
    fn from_settings(settings: &Settings) -> Self {
        let mut timer = Self {
            mode: Mode::Focus,
            running: false,
            remaining: 0.0,
            total: 0.0,
            count_up: false,
            last: Instant::now(),
        };
        timer.reset_for(Mode::Focus, settings);
        timer
    }

    /// Resets the timer to the idle state of `mode` using the current settings.
    pub fn reset_for(&mut self, mode: Mode, settings: &Settings) {
        self.mode = mode;
        self.running = false;
        self.count_up = settings.count_up_for(mode);
        if self.count_up {
            self.total = 0.0;
            self.remaining = 0.0;
        } else {
            self.total = settings.duration_secs(mode);
            self.remaining = self.total;
        }
        self.last = Instant::now();
    }

    /// Advances the timer. Returns `true` exactly when a countdown reaches zero
    /// (count-up sessions never finish on their own).
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        if !self.running {
            return false;
        }
        if self.count_up {
            self.remaining += dt;
            return false;
        }
        self.remaining = (self.remaining - dt).max(0.0);
        self.remaining <= 0.0
    }

    /// Remaining fraction of a countdown (`0.0` for count-up sessions, which
    /// have no end to measure against).
    pub fn fraction(&self) -> f32 {
        if self.count_up || self.total <= 0.0 {
            0.0
        } else {
            (self.remaining / self.total).clamp(0.0, 1.0) as f32
        }
    }

    /// Seconds spent in the current session so far.
    pub fn elapsed(&self) -> f64 {
        if self.count_up {
            self.remaining.max(0.0)
        } else {
            (self.total - self.remaining).max(0.0)
        }
    }

    pub fn started(&self) -> bool {
        self.running || self.elapsed() > 0.25
    }

    /// Whole minutes focused in a count-up session.
    pub fn count_up_minutes(&self) -> u32 {
        (self.remaining.max(0.0) / 60.0).floor() as u32
    }

    pub fn time_text(&self) -> String {
        let secs = if self.count_up {
            self.remaining.max(0.0).floor() as u64
        } else {
            self.remaining.ceil().max(0.0) as u64
        };
        if secs >= 3600 {
            format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
        } else {
            format!("{:02}:{:02}", secs / 60, secs % 60)
        }
    }
}

pub struct Toast {
    pub title: String,
    pub body: String,
    /// Mode that just finished; drives the badge color.
    pub mode: Mode,
    pub created: Instant,
}

pub struct FocusTodoApp {
    pub data: AppData,
    pub timer: TimerRt,
    pub tab: Tab,
    pub new_title: String,
    pub new_est: u32,
    pub focus_input: bool,
    pub toast: Option<Toast>,
    pub confirm_reset: bool,
    pub dirty: bool,
    pub last_save: Instant,
    pub last_dark: bool,
    pub last_day: String,
    pub groups: GroupRt,
    pub audio: Audio,
    /// User-imported ringtones and calm sounds (`%APPDATA%\Rust-To-Do\sounds`).
    pub library: SoundLibrary,
    /// Import / tools dialogs and their background jobs.
    pub imports: ImportRt,
    /// External tools detected at startup / after a download.
    pub tools: Tools,
    pub sound_notice: Option<SoundNotice>,
    pub sound_rename: Option<RenameState>,
    pub sound_delete: Option<String>,
    /// "Reset all data" checkbox: also delete imported sounds.
    pub reset_delete_sounds: bool,
    /// Minimal distraction-free timer display (real fullscreen window).
    pub fullscreen: bool,
    /// Set once the window manager confirmed fullscreen, so leaving it (F11,
    /// OS shortcut…) also leaves the minimal display.
    fullscreen_ack: bool,
}

impl FocusTodoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_fonts(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx);

        let data = AppData::load();
        let dark = data.settings.dark;
        theme::set_theme(&cc.egui_ctx, dark);
        let timer = TimerRt::from_settings(&data.settings);
        let groups = GroupRt::new(data.focus.as_ref());
        let audio = Audio::new();
        let library = SoundLibrary::load();
        let library_warnings = library.warnings().to_vec();
        let tools = Tools::detect();
        // Stale temporary clips from a previous run are never needed.
        let _ = std::fs::remove_dir_all(tmp_root());

        let mut app = Self {
            data,
            timer,
            tab: Tab::Timer,
            new_title: String::new(),
            new_est: 1,
            focus_input: false,
            toast: None,
            confirm_reset: false,
            dirty: false,
            last_save: Instant::now(),
            last_dark: dark,
            last_day: model::today_key(),
            groups,
            audio,
            library,
            imports: ImportRt::new(),
            tools,
            sound_notice: None,
            sound_rename: None,
            sound_delete: None,
            reset_delete_sounds: false,
            fullscreen: false,
            fullscreen_ack: false,
        };
        app.repair_sound_settings();
        if let Some(warning) = library_warnings.into_iter().next() {
            app.set_sound_notice(warning, true);
        }
        app.group_startup();
        app
    }

    pub fn pal(&self) -> Palette {
        theme::palette(self.data.settings.dark)
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    // ----- timer control ---------------------------------------------------

    /// Replaces the timer with the idle state of `mode` (used by mode switches,
    /// resets and auto-advance after a session). Credits an in-progress
    /// count-up focus session first when there is one to save.
    pub fn apply_mode(&mut self, mode: Mode) {
        let was_focus_active = self.timer.mode == Mode::Focus && (self.timer.running || self.timer.started());
        // An auto-started calm sound belongs to the focus session that started it.
        self.audio.stop_auto_calm();
        self.timer.reset_for(mode, &self.data.settings);
        self.dirty = true;
        if was_focus_active {
            self.group_sync_focus_state();
        }
    }

    /// Manual mode selection from the timer chips or the fullscreen display:
    /// switches and resets (saving an active count-up focus session first).
    pub fn switch_mode(&mut self, mode: Mode) {
        if mode == self.timer.mode {
            return;
        }
        if self.timer.running {
            let _ = self.timer.tick();
        }
        self.finish_count_up_focus(false);
        self.apply_mode(mode);
    }

    pub fn start_timer(&mut self) {
        if self.timer.running {
            return;
        }
        if self.timer.count_up {
            // Keep elapsed time when resuming; a fresh session restarts at 00:00.
            if self.timer.remaining <= 0.02 {
                self.timer.remaining = 0.0;
            }
        } else if self.timer.remaining <= 0.02 {
            self.timer.remaining = self.timer.total;
        }
        self.timer.running = true;
        self.timer.last = Instant::now();
        self.dirty = true;
        if self.timer.mode == Mode::Focus {
            self.group_sync_focus_state();
            // Start the selected calm sound with the focus session when enabled.
            if self.data.settings.calm_autoplay && self.audio.calm_playing().is_none() {
                let calm = self.resolve_calm();
                let vol = self.volume();
                self.audio.play_calm(&calm, vol, true, &self.library);
            }
        }
    }

    pub fn pause_timer(&mut self) {
        if self.timer.running {
            let _ = self.timer.tick();
            self.timer.running = false;
            self.audio.stop_auto_calm();
            self.dirty = true;
            if self.timer.mode == Mode::Focus {
                self.group_sync_focus_state();
            }
        }
    }

    pub fn toggle_timer(&mut self) {
        if self.timer.running {
            self.pause_timer();
        } else {
            self.start_timer();
        }
    }

    /// Reset button / R key / fullscreen Stop button. For an open-ended
    /// count-up focus session this stops the session and saves the time
    /// focused (switching to the next break); otherwise it restarts the
    /// current mode from its full duration.
    pub fn reset_timer(&mut self) {
        if self.finish_count_up_focus(true) {
            return;
        }
        self.apply_mode(self.timer.mode);
    }

    /// Credits `minutes` of focused time to today's statistics, the Focus
    /// To-Do groups and the active task. Returns today's session count.
    fn credit_focus(&mut self, minutes: u32, count_session: bool) -> u32 {
        let stat = self.data.stats.entry(model::today_key()).or_default();
        stat.focus_minutes = stat.focus_minutes.saturating_add(minutes);
        if count_session {
            stat.sessions = stat.sessions.saturating_add(1);
        }
        let sessions = stat.sessions;

        // Queue the completed focus time for the Focus To-Do account/groups.
        self.group_on_focus_completed(minutes as u64 * 60);

        // Credit the active task with one pomodoro.
        if let Some(id) = self.data.active_task {
            if let Some(task) = self.data.tasks.iter_mut().find(|t| t.id == id && !t.completed) {
                task.done = task.done.saturating_add(1);
                if task.estimate < task.done {
                    task.estimate = task.done;
                }
            }
        }
        sessions
    }

    /// Ends an open-ended (count-up) focus session manually. When at least one
    /// full minute was focused it is saved like a completed session; with
    /// `advance_to_break` the timer then moves on to the earned break.
    fn finish_count_up_focus(&mut self, advance_to_break: bool) -> bool {
        if !(self.timer.mode == Mode::Focus && self.timer.count_up) {
            return false;
        }
        if self.timer.running {
            let _ = self.timer.tick();
        }
        let minutes = self.timer.count_up_minutes();
        if minutes == 0 {
            return false;
        }
        let settings = self.data.settings.clone();
        let sessions_today = self.credit_focus(minutes, true);
        self.dirty = true;
        self.save();
        if advance_to_break {
            let every = settings.long_every.max(1);
            let next = if sessions_today % every == 0 {
                Mode::LongBreak
            } else {
                Mode::ShortBreak
            };
            self.apply_mode(next);
            self.notify(
                "Count-up session saved",
                format!(
                    "{minutes} min of focus added to your statistics and group score. Time for a {} ({} min).",
                    next.label().to_lowercase(),
                    settings.mode_minutes(next)
                ),
                Mode::Focus,
            );
            if settings.auto_start_breaks {
                self.start_timer();
            }
        }
        true
    }

    // ----- fullscreen / minimal display ---------------------------------------

    pub fn enter_fullscreen(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            return;
        }
        self.fullscreen = true;
        self.fullscreen_ack = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
    }

    pub fn exit_fullscreen(&mut self, ctx: &egui::Context) {
        if !self.fullscreen {
            return;
        }
        self.fullscreen = false;
        self.fullscreen_ack = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
    }

    /// Settings → Appearance: choose how the fullscreen timer display looks.
    pub fn set_fullscreen_style(&mut self, style: FullscreenStyle) {
        if self.data.settings.fullscreen_style != style.id() {
            self.data.settings.fullscreen_style = style.id().to_owned();
            self.mark_dirty();
        }
    }

    /// Fullscreen display: the style pill or the `T` key cycles Classic → Calm → Night →
    /// Minimal → Flip → Time only → Classic.
    pub fn cycle_fullscreen_style(&mut self) {
        let next = self.data.settings.fullscreen_style().next();
        self.set_fullscreen_style(next);
    }

    pub fn skip_session(&mut self) {
        if self.timer.running {
            let _ = self.timer.tick();
        }
        self.finish_count_up_focus(false);
        let next = if self.timer.mode == Mode::Focus {
            Mode::ShortBreak
        } else {
            Mode::Focus
        };
        self.apply_mode(next);
        self.notify("Session skipped", format!("Switched to {}.", next.label()), next);
    }

    fn notify(&mut self, title: &str, body: String, mode: Mode) {
        self.toast = Some(Toast {
            title: title.to_owned(),
            body,
            mode,
            created: Instant::now(),
        });
    }

    // ----- sounds -------------------------------------------------------------

    pub fn volume(&self) -> f32 {
        self.data.settings.volume_f32()
    }

    /// Shows a short inline message in the Settings sound card.
    pub fn set_sound_notice(&mut self, text: impl Into<String>, error: bool) {
        self.sound_notice = Some(SoundNotice {
            text: text.into(),
            error,
            created: Instant::now(),
        });
    }

    /// True when the id names a sound the app can play for `kind`
    /// (a built-in sound or an imported one still present in the library).
    pub fn sound_exists(&self, kind: SoundKind, id: &str) -> bool {
        let builtin = match kind {
            SoundKind::Alarm => Alarm::from_id(id).is_some(),
            SoundKind::Calm => Calm::from_id(id).is_some(),
        };
        builtin || self.library.get(id).is_some_and(|s| s.kind == kind)
    }

    /// Repairs selections that point at an imported sound that no longer
    /// exists (for example after an update or a damaged library).
    pub fn repair_sound_settings(&mut self) {
        let mut changed = false;
        let alarm = self.data.settings.alarm_sound.clone();
        if !self.sound_exists(SoundKind::Alarm, &alarm) {
            self.data.settings.alarm_sound = Alarm::default().id().to_owned();
            changed = true;
        }
        let calm = self.data.settings.calm_sound.clone();
        if !self.sound_exists(SoundKind::Calm, &calm) {
            self.data.settings.calm_sound = Calm::default().id().to_owned();
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
    }

    /// Id of the ringtone to play, falling back to the default when needed.
    pub fn resolve_alarm(&self) -> String {
        let id = &self.data.settings.alarm_sound;
        if self.sound_exists(SoundKind::Alarm, id) {
            id.clone()
        } else {
            Alarm::default().id().to_owned()
        }
    }

    /// Id of the calm sound to play, falling back to the default when needed.
    pub fn resolve_calm(&self) -> String {
        let id = &self.data.settings.calm_sound;
        if self.sound_exists(SoundKind::Calm, id) {
            id.clone()
        } else {
            Calm::default().id().to_owned()
        }
    }

    /// Display name of any sound id (built-in name, imported name or `Missing`).
    pub fn sound_name(&self, id: &str) -> String {
        if let Some(alarm) = Alarm::from_id(id) {
            return alarm.name().to_owned();
        }
        if let Some(calm) = Calm::from_id(id) {
            return calm.name().to_owned();
        }
        self.library
            .get(id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Missing sound".to_owned())
    }

    /// True while the given sound id is being previewed / played.
    pub fn ringtone_playing(&self, id: &str) -> bool {
        self.audio.alarm_playing().as_deref() == Some(id)
    }

    /// True while the given calm sound id is looping.
    pub fn calm_playing(&self, id: &str) -> bool {
        self.audio.calm_playing().as_deref() == Some(id)
    }

    /// Timer page pill: play/stop the selected calm sound.
    pub fn toggle_calm_quick(&mut self) {
        let id = self.resolve_calm();
        let vol = self.volume();
        let was_playing = self.calm_playing(&id);
        let playing = self.audio.toggle_calm(&id, vol, &self.library);
        if !was_playing && !playing {
            self.set_sound_notice(
                format!("“{}” could not be played. Choose another sound in Settings.", self.sound_name(&id)),
                true,
            );
        }
    }

    /// Settings ringtone card clicked: select it.
    pub fn select_ringtone(&mut self, id: &str) {
        if self.data.settings.alarm_sound != id {
            self.data.settings.alarm_sound = id.to_owned();
            self.dirty = true;
        }
    }

    /// Settings Listen button: select the ringtone and preview / stop it.
    pub fn listen_ringtone(&mut self, id: &str) {
        self.data.settings.alarm_sound = id.to_owned();
        let vol = self.volume();
        let was_playing = self.ringtone_playing(id);
        let playing = self.audio.toggle_alarm(id, vol, &self.library);
        self.dirty = true;
        if !was_playing && !playing {
            self.set_sound_notice(
                format!("“{}” could not be played. The file may be damaged — try adding it again.", self.sound_name(id)),
                true,
            );
        }
    }

    /// Settings calm card clicked: select it and make sure it is playing.
    pub fn listen_calm(&mut self, id: &str) {
        self.data.settings.calm_sound = id.to_owned();
        if !self.calm_playing(id) {
            let vol = self.volume();
            if !self.audio.play_calm(id, vol, false, &self.library) {
                self.set_sound_notice(
                    format!("“{}” could not be played. The file may be damaged — try adding it again.", self.sound_name(id)),
                    true,
                );
            }
        }
        self.dirty = true;
    }

    /// Settings Play / Stop button on a calm card.
    pub fn toggle_calm_sound(&mut self, id: &str) {
        self.data.settings.calm_sound = id.to_owned();
        let vol = self.volume();
        let was_playing = self.calm_playing(id);
        let playing = self.audio.toggle_calm(id, vol, &self.library);
        self.dirty = true;
        if !was_playing && !playing {
            self.set_sound_notice(
                format!("“{}” could not be played. The file may be damaged — try adding it again.", self.sound_name(id)),
                true,
            );
        }
    }

    /// Called after the "Calm sound during focus" toggle changes.
    pub fn calm_autoplay_changed(&mut self) {
        if self.data.settings.calm_autoplay {
            if self.timer.running && self.timer.mode == Mode::Focus && self.audio.calm_playing().is_none() {
                let calm = self.resolve_calm();
                let vol = self.volume();
                self.audio.play_calm(&calm, vol, true, &self.library);
            }
        } else {
            self.audio.stop_auto_calm();
        }
    }

    fn finish_session(&mut self, ctx: &egui::Context) {
        self.timer.running = false;
        let finished = self.timer.mode;
        let settings = self.data.settings.clone();

        let toast_mode = finished;
        let (title, body) = match finished {
            Mode::Focus => {
                let minutes = (self.timer.total / 60.0).round().max(1.0) as u32;
                let sessions_today = self.credit_focus(minutes, true);

                let every = settings.long_every.max(1);
                let next = if sessions_today % every == 0 {
                    Mode::LongBreak
                } else {
                    Mode::ShortBreak
                };
                self.apply_mode(next);

                let plural = |m: u32| if m == 1 { "minute" } else { "minutes" };
                let (title, body) = if next == Mode::LongBreak {
                    (
                        "Focus session complete",
                        format!(
                            "You earned a long break — {} {} to recharge.",
                            settings.long_min,
                            plural(settings.long_min)
                        ),
                    )
                } else {
                    (
                        "Focus session complete",
                        format!(
                            "Nice work! Take a short break — {} {}.",
                            settings.short_min,
                            plural(settings.short_min)
                        ),
                    )
                };

                if settings.auto_start_breaks {
                    self.start_timer();
                }
                (title, body)
            }
            Mode::ShortBreak | Mode::LongBreak => {
                self.apply_mode(Mode::Focus);
                if settings.auto_start_focus {
                    self.start_timer();
                }
                ("Break finished", "Ready to focus again? Start your next pomodoro.".to_owned())
            }
        };

        if settings.sound {
            let alarm = self.resolve_alarm();
            let vol = self.volume();
            self.audio.play_alarm(&alarm, vol, &self.library);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
            egui::UserAttentionType::Informational,
        ));
        self.notify(title, body, toast_mode);
        self.dirty = true;
    }

    // ----- task operations ---------------------------------------------------

    pub fn add_task(&mut self) {
        let title = self.new_title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let id = self.data.next_id.max(1);
        self.data.next_id = id + 1;
        self.data.tasks.push(Task {
            id,
            title,
            estimate: self.new_est.clamp(1, 12),
            done: 0,
            completed: false,
            created: model::today_key(),
        });
        if self.data.active_task.is_none() {
            self.data.active_task = Some(id);
        }
        self.new_title.clear();
        self.new_est = 1;
        self.focus_input = true;
        self.dirty = true;
    }

    pub fn toggle_task(&mut self, id: u64) {
        let today_key = model::today_key();
        let mut completed_now = false;
        let mut reopened = false;
        if let Some(t) = self.data.tasks.iter_mut().find(|t| t.id == id) {
            t.completed = !t.completed;
            if t.completed {
                completed_now = true;
            } else {
                reopened = true;
            }
        }
        if completed_now {
            let stat = self.data.stats.entry(today_key).or_default();
            stat.tasks_done = stat.tasks_done.saturating_add(1);
            if self.data.active_task == Some(id) {
                self.data.active_task = None;
            }
            self.dirty = true;
        } else if reopened {
            let stat = self.data.stats.entry(today_key).or_default();
            stat.tasks_done = stat.tasks_done.saturating_sub(1);
            self.dirty = true;
        }
    }

    pub fn delete_task(&mut self, id: u64) {
        let before = self.data.tasks.len();
        self.data.tasks.retain(|t| t.id != id);
        if self.data.tasks.len() != before {
            if self.data.active_task == Some(id) {
                self.data.active_task = None;
            }
            self.dirty = true;
        }
    }

    pub fn clear_completed(&mut self) {
        let before = self.data.tasks.len();
        self.data.tasks.retain(|t| !t.completed);
        if self.data.tasks.len() != before {
            self.dirty = true;
        }
    }

    /// Makes a task the active one and jumps to the timer.
    pub fn focus_task(&mut self, id: u64) {
        let valid = self.data.tasks.iter().any(|t| t.id == id && !t.completed);
        if valid {
            if self.data.active_task != Some(id) {
                self.data.active_task = Some(id);
                self.dirty = true;
            }
            self.tab = Tab::Timer;
        }
    }

    // ----- settings -----------------------------------------------------------

    /// Called after any setting changes: clamps values and refreshes an idle timer.
    pub fn settings_changed(&mut self) {
        self.data.settings.sanitize();
        if !self.timer.running && !self.timer.started() {
            let mode = self.timer.mode;
            self.timer.reset_for(mode, &self.data.settings);
        }
        self.dirty = true;
    }

    pub fn toggle_theme(&mut self) {
        self.data.settings.dark = !self.data.settings.dark;
        self.dirty = true;
    }

    pub fn reset_all(&mut self) {
        // Keep the Focus To-Do connection: it is a login, not app data.
        // Imported sounds are kept too unless the user ticked the checkbox.
        self.audio.stop_all();
        let delete_sounds = self.reset_delete_sounds;
        let mut body = "All tasks, statistics and settings were restored to defaults.".to_owned();
        let focus = self.data.focus.clone();
        let selected_group = self.data.selected_group.clone();
        self.data = AppData::default();
        self.data.focus = focus;
        self.data.selected_group = selected_group;
        self.timer = TimerRt::from_settings(&self.data.settings);
        self.tab = Tab::Timer;
        self.new_title.clear();
        self.new_est = 1;
        if delete_sounds {
            match self.library.clear() {
                Ok(n) => {
                    body = if n == 0 {
                        "All tasks, statistics and settings were restored to defaults.".to_owned()
                    } else if n == 1 {
                        "All tasks, statistics, settings and 1 imported sound were deleted.".to_owned()
                    } else {
                        format!("All tasks, statistics, settings and {n} imported sounds were deleted.")
                    };
                }
                Err(err) => {
                    self.set_sound_notice(format!("Could not delete the imported sounds: {err}"), true);
                }
            }
        } else if !self.library.is_empty() {
            body = "All tasks, statistics and settings were restored to defaults. Your imported sounds were kept.".to_owned();
        }
        self.reset_delete_sounds = false;
        self.toast = Some(Toast {
            title: "Data reset".to_owned(),
            body,
            mode: Mode::Focus,
            created: Instant::now(),
        });
        self.confirm_reset = false;
        self.dirty = true;
        self.save();
    }

    // ----- persistence -----------------------------------------------------------

    pub fn save(&mut self) {
        if let Err(err) = self.data.save() {
            eprintln!("Rust-To-Do: could not save state: {err}");
        }
        self.dirty = false;
        self.last_save = Instant::now();
    }

    pub fn today_stat(&self) -> model::DayStat {
        self.data.stat_on(model::today())
    }

    /// True while any modal dialog (import, tools, rename, delete) is open.
    pub fn modal_open(&self) -> bool {
        self.imports.consent.is_some()
            || self.imports.open
            || self.sound_rename.is_some()
            || self.sound_delete.is_some()
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            // Minimal display: only timer keys apply; Esc or F returns to the app.
            let (exit, space, reset, skip, style) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::F),
                    i.key_pressed(egui::Key::Space),
                    i.key_pressed(egui::Key::R),
                    i.key_pressed(egui::Key::S),
                    i.key_pressed(egui::Key::T),
                )
            });
            if exit {
                self.exit_fullscreen(ctx);
            }
            if space {
                self.toggle_timer();
            }
            if reset {
                self.reset_timer();
            }
            if skip {
                self.skip_session();
            }
            if style {
                self.cycle_fullscreen_style();
            }
            return;
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if typing || self.modal_open() {
            return;
        }
        let (space, reset, skip, full, number) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::R),
                i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::F),
                [
                    egui::Key::Num1,
                    egui::Key::Num2,
                    egui::Key::Num3,
                    egui::Key::Num4,
                    egui::Key::Num5,
                ]
                .iter()
                .position(|k| i.key_pressed(*k)),
            )
        });

        if self.tab == Tab::Timer {
            if full {
                self.enter_fullscreen(ctx);
            }
            if space {
                self.toggle_timer();
            }
            if reset {
                self.reset_timer();
            }
            if skip {
                self.skip_session();
            }
        }
        if let Some(idx) = number {
            self.tab = Tab::ALL[idx];
            self.confirm_reset = false;
        }
    }
}

impl eframe::App for FocusTodoApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.data.settings.dark != self.last_dark {
            self.last_dark = self.data.settings.dark;
            theme::set_theme(ctx, self.last_dark);
        }

        // Leaving fullscreen from outside (F11, OS shortcut) also leaves the
        // minimal display, so the app never gets stuck without its sidebar.
        if self.fullscreen {
            match ctx.input(|i| i.viewport().fullscreen) {
                Some(true) => self.fullscreen_ack = true,
                Some(false) if self.fullscreen_ack => {
                    self.fullscreen = false;
                    self.fullscreen_ack = false;
                }
                _ => {}
            }
        }

        let today = model::today_key();
        if today != self.last_day {
            self.last_day = today;
            self.dirty = true;
        }

        // Sound housekeeping: forget finished ringtones, follow the volume setting.
        self.audio.tick();
        self.audio.set_volume(self.data.settings.volume_f32());

        if self.timer.tick() {
            self.finish_session(ctx);
        }

        if self.timer.running {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.toast.is_some() || self.audio.is_active() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if let Some(toast) = &self.toast {
            if toast.created.elapsed().as_secs_f32() > TOAST_SECS {
                self.toast = None;
            }
        }

        self.group_logic(ctx);
        self.sound_logic(ctx);
        // Keep repainting while a sound is audible or a dialog is animating.
        if self.audio.is_active() && !self.timer.running {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if self.dirty {
            if self.last_save.elapsed() >= Duration::from_millis(450) {
                self.save();
            } else {
                // Flush the debounced save even when no further input arrives
                // (e.g. a style change made with `T` in the idle fullscreen view).
                ctx.request_repaint_after(
                    Duration::from_millis(450).saturating_sub(self.last_save.elapsed()),
                );
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);

        let pal = self.pal();
        let full = ui.max_rect();
        let top_left = full.left_top();
        let sidebar = egui::Rect::from_min_max(top_left, egui::pos2(full.left() + theme::SIDEBAR_W, full.bottom()));
        let content = egui::Rect::from_min_max(egui::pos2(sidebar.right(), full.top()), full.right_bottom());

        let painter = ui.painter().clone();
        painter.rect_filled(full, CornerRadius::ZERO, pal.bg);

        if self.fullscreen {
            views::fullscreen::show(self, ui, full, &pal);
            return;
        }

        views::sidebar::show(self, ui, sidebar);
        views::show_page(self, ui, content);
        views::toast::show(self, ui, content, &pal);
        views::add_sound::show(self, ui, &pal);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Closing the window mid count-up session keeps the minutes focused
        // (same rule as stopping it manually: at least one full minute).
        self.finish_count_up_focus(false);
        self.audio.stop_all();
        self.save();
    }
}

// ---------------------------------------------------------------------------
// App icon
// ---------------------------------------------------------------------------

/// Procedurally drawn tomato app icon (64x64 RGBA, supersampled).
pub fn make_icon() -> IconData {
    const SIZE: u32 = 64;
    const SS: u32 = 4;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    let in_circle = |x: f32, y: f32, cx: f32, cy: f32, r: f32| {
        let (dx, dy) = (x - cx, y - cy);
        dx * dx + dy * dy <= r * r
    };

    // Leaf as a rotated ellipse: ((x-cx)cos + (y-cy)sin)/a, (-(x-cx)sin + (y-cy)cos)/b
    let in_leaf = |x: f32, y: f32, cx: f32, cy: f32, a: f32, b: f32, ang: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let (s, c) = ang.sin_cos();
        let u = (dx * c + dy * s) / a;
        let v = (-dx * s + dy * c) / b;
        u * u + v * v <= 1.0
    };

    let sample = |x: f32, y: f32| -> Option<[f32; 3]> {
        let body = [0.949, 0.349, 0.302];
        let leaf = [0.184, 0.659, 0.373];
        let stem = [0.122, 0.525, 0.294];

        // Body
        if in_circle(x, y, 32.0, 37.5, 23.0) {
            let mut col = body;
            // soft highlight
            if in_circle(x, y, 23.5, 30.0, 7.5) {
                let dx = x - 23.5;
                let dy = y - 30.0;
                let d = (dx * dx + dy * dy).sqrt();
                let a = (1.0 - d / 7.5).clamp(0.0, 1.0) * 0.38;
                for k in 0..3 {
                    col[k] = col[k] + (1.0 - col[k]) * a;
                }
            }
            return Some(col);
        }
        // Leaves
        if in_leaf(x, y, 24.5, 16.0, 9.5, 4.4, -0.55) || in_leaf(x, y, 39.5, 16.0, 9.5, 4.4, 0.55) {
            return Some(leaf);
        }
        // Stem
        if in_circle(x, y, 32.0, 14.0, 3.8) || in_leaf(x, y, 32.0, 10.5, 2.2, 4.5, 0.0) {
            return Some(stem);
        }
        None
    };

    for py in 0..SIZE {
        for px in 0..SIZE {
            let mut sum = [0.0_f32; 3];
            let mut covered = 0.0_f32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32;
                    if let Some(c) = sample(x, y) {
                        sum[0] += c[0];
                        sum[1] += c[1];
                        sum[2] += c[2];
                        covered += 1.0;
                    }
                }
            }
            let total = (SS * SS) as f32;
            let idx = ((py * SIZE + px) * 4) as usize;
            if covered > 0.0 {
                rgba[idx] = ((sum[0] / covered) * 255.0).round() as u8;
                rgba[idx + 1] = ((sum[1] / covered) * 255.0).round() as u8;
                rgba[idx + 2] = ((sum[2] / covered) * 255.0).round() as u8;
                rgba[idx + 3] = ((covered / total) * 255.0).round() as u8;
            }
        }
    }

    IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_and_count_up_timers_format_and_measure_correctly() {
        let mut settings = Settings::default();
        settings.focus_min = 25;
        let mut t = TimerRt::from_settings(&settings);
        assert_eq!(t.mode, Mode::Focus);
        assert!(!t.count_up);
        assert_eq!(t.time_text(), "25:00");
        assert_eq!(t.elapsed(), 0.0);
        t.remaining = 65.2;
        // Countdown rounds up (never shows 00:00 while time is left).
        assert_eq!(t.time_text(), "01:06");
        assert!((t.fraction() - 65.2 / 1500.0).abs() < 1e-6);
        assert!(t.started());

        // Open-ended focus: counts up from 00:00 with no end.
        settings.count_up_focus = true;
        t.reset_for(Mode::Focus, &settings);
        assert!(t.count_up);
        assert_eq!(t.time_text(), "00:00");
        assert_eq!(t.count_up_minutes(), 0);
        assert_eq!(t.elapsed(), 0.0);
        assert_eq!(t.fraction(), 0.0);
        assert!(!t.started());
        t.remaining = 59.9;
        assert_eq!(t.time_text(), "00:59");
        assert_eq!(t.count_up_minutes(), 0);
        t.remaining = 60.0;
        assert_eq!(t.time_text(), "01:00");
        assert_eq!(t.count_up_minutes(), 1);
        t.remaining = 3605.0;
        assert_eq!(t.time_text(), "1:00:05");
        assert_eq!(t.count_up_minutes(), 60);
        assert_eq!(t.elapsed(), 3605.0);

        // Breaks always count down, even when focus counts up.
        t.reset_for(Mode::ShortBreak, &settings);
        assert!(!t.count_up);
        assert_eq!(t.time_text(), format!("{:02}:00", settings.short_min));
        assert!(t.fraction() > 0.999);

        t.reset_for(Mode::LongBreak, &settings);
        assert!(!t.count_up);
        assert_eq!(t.total, settings.long_min as f64 * 60.0);

        // Tick: a running count-up session grows and never signals completion.
        t.reset_for(Mode::Focus, &settings);
        t.running = false;
        assert!(!t.tick());
        assert_eq!(t.remaining, 0.0);
        t.running = true;
        t.last = Instant::now() - Duration::from_millis(1250);
        assert!(!t.tick());
        assert!(t.remaining >= 1.2 && t.remaining < 3.0, "elapsed {}", t.remaining);
        let before = t.remaining;
        t.running = false;
        assert!(!t.tick());
        assert_eq!(t.remaining, before);
    }
}

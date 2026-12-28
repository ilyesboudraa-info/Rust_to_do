//! Settings page: timer durations, behavior toggles, theme and data management.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Painter, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

use super::{HEADER_H, card, header, icon_text_centered, id, toggle, truncate};
use crate::app::{FocusTodoApp, Tab};
use crate::icons::{self, Icon};
use crate::library::{self, SoundKind};
use crate::model::{Mode, Settings, FOCUS_MIN_MAX, LONG_MIN_MAX, SHORT_MIN_MAX};
use crate::sound::{Alarm, Calm};
use crate::theme::{self, FullscreenStyle, Palette};

const PAD: f32 = 22.0;
const ROW_H: f32 = 56.0;
const BEHAVIOR_ROW_H: f32 = 58.0;
const STEP_W: f32 = 132.0;
const STEP_H: f32 = 38.0;

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, col: Rect, pal_in: &Palette) {
    let pal = *pal_in;
    let accent = theme::mode_accent(Mode::Focus, pal.dark);

    {
        let p = ui.painter().clone();
        header(
            &p,
            col,
            &pal,
            "Settings",
            "Make Rust-To-Do work the way you do.",
            None,
        );
    }

    let body = Rect::from_min_max(pos2(col.left(), col.top() + HEADER_H), col.right_bottom());
    ui.scope_builder(
        UiBuilder::new().id_salt("settings_scroll_host").max_rect(body),
        |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("settings_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    timer_section(app, ui, &pal, accent);
                    behavior_section(app, ui, &pal, accent);
                    sound_section(app, ui, &pal, accent);
                    appearance_section(app, ui, &pal, accent);
                    data_section(app, ui, &pal, accent);
                });
        },
    );
}

fn section_head(p: &Painter, rect: Rect, pal: &Palette, title: &str, icon: Icon, accent: Color32) {
    let ic = pos2(rect.left() + 36.0, rect.top() + 35.0);
    p.circle_filled(ic, 14.0, theme::mix(pal.card, accent, if pal.dark { 0.22 } else { 0.12 }));
    icons::draw(
        p,
        icon,
        Rect::from_center_size(ic, vec2(13.0, 13.0)),
        accent,
        1.7,
        pal.card,
    );
    p.text(
        pos2(rect.left() + 58.0, rect.top() + 35.0),
        Align2::LEFT_CENTER,
        title,
        theme::font_semibold(16.5),
        pal.text,
    );
}

// ---------------------------------------------------------------------------
// Timer durations
// ---------------------------------------------------------------------------

fn timer_section(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let width = ui.available_width();
    let h = 20.0 + 30.0 + 8.0 + 6.0 * ROW_H + 10.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(ui.painter(), rect, pal, 22);
    section_head(ui.painter(), rect, pal, "Timer", Icon::Timer, accent);

    let rows_top = rect.top() + 20.0 + 30.0 + 8.0;
    stepper_row(app, ui, row_rect(rect, rows_top, 0, ROW_H), pal, accent, "focus",
        "Focus duration", "Length of a countdown focus session", |s| &mut s.focus_min, 1, FOCUS_MIN_MAX, "min", false);
    stepper_row(app, ui, row_rect(rect, rows_top, 1, ROW_H), pal, accent, "short",
        "Short break", "Quick rest between focus sessions", |s| &mut s.short_min, 1, SHORT_MIN_MAX, "min", true);
    stepper_row(app, ui, row_rect(rect, rows_top, 2, ROW_H), pal, accent, "long",
        "Long break", "Longer rest after a full cycle", |s| &mut s.long_min, 1, LONG_MIN_MAX, "min", true);
    stepper_row(app, ui, row_rect(rect, rows_top, 3, ROW_H), pal, accent, "every",
        "Long break interval", "Focus sessions before a long break", |s| &mut s.long_every, 2, 8, "rounds", true);
    stepper_row(app, ui, row_rect(rect, rows_top, 4, ROW_H), pal, accent, "goal",
        "Daily goal", "Focus sessions you aim to finish each day", |s| &mut s.daily_goal, 1, 16, "sessions", true);
    toggle_row(app, ui, row_rect(rect, rows_top, 5, ROW_H), pal, accent, "count_up",
        "Count up focus", "Open-ended focus: counts up from 00:00 until you stop it. Breaks still count down.", |s| &mut s.count_up_focus, true);
}

fn row_rect(card_rect: Rect, rows_top: f32, index: usize, row_h: f32) -> Rect {
    Rect::from_min_size(
        pos2(card_rect.left(), rows_top + index as f32 * row_h),
        vec2(card_rect.width(), row_h),
    )
}

#[allow(clippy::too_many_arguments)]
fn stepper_row(
    app: &mut FocusTodoApp,
    ui: &mut Ui,
    row: Rect,
    pal: &Palette,
    accent: Color32,
    key: &'static str,
    title: &str,
    desc: &str,
    get: fn(&mut Settings) -> &mut u32,
    min: u32,
    max: u32,
    unit: &str,
    divider: bool,
) {
    let p = ui.painter().clone();
    if divider {
        p.hline(
            (row.left() + PAD)..=(row.right() - PAD),
            row.top(),
            Stroke::new(1.0, pal.border),
        );
    }
    p.text(
        pos2(row.left() + PAD, row.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        theme::font_semibold(14.5),
        pal.text,
    );
    p.text(
        pos2(row.left() + PAD, row.center().y + 10.0),
        Align2::LEFT_CENTER,
        desc,
        theme::font_regular(12.0),
        pal.text_secondary,
    );

    let srect = Rect::from_min_size(
        pos2(row.right() - PAD - STEP_W, row.center().y - STEP_H / 2.0),
        vec2(STEP_W, STEP_H),
    );
    let value = *get(&mut app.data.settings);
    let (dec, inc) = super::stepper(
        ui,
        srect,
        id(("set", key)),
        value,
        unit,
        value > min,
        value < max,
        accent,
        pal,
    );
    if dec || inc {
        let target = get(&mut app.data.settings);
        *target = if dec {
            value.saturating_sub(1).max(min)
        } else {
            (value + 1).min(max)
        };
        app.settings_changed();
    }
}

// ---------------------------------------------------------------------------
// Behavior toggles
// ---------------------------------------------------------------------------

fn behavior_section(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let width = ui.available_width();
    let h = 20.0 + 30.0 + 8.0 + 2.0 * BEHAVIOR_ROW_H + 10.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(ui.painter(), rect, pal, 22);
    section_head(ui.painter(), rect, pal, "Behavior", Icon::Settings, accent);

    let rows_top = rect.top() + 20.0 + 30.0 + 8.0;
    toggle_row(app, ui, row_rect(rect, rows_top, 0, BEHAVIOR_ROW_H), pal, accent, "auto_breaks",
        "Auto-start breaks", "Begin the break timer as soon as focus ends", |s| &mut s.auto_start_breaks, false);
    toggle_row(app, ui, row_rect(rect, rows_top, 1, BEHAVIOR_ROW_H), pal, accent, "auto_focus",
        "Auto-start focus", "Begin focusing as soon as a break ends", |s| &mut s.auto_start_focus, true);
}

#[allow(clippy::too_many_arguments)]
fn toggle_row(
    app: &mut FocusTodoApp,
    ui: &mut Ui,
    row: Rect,
    pal: &Palette,
    accent: Color32,
    key: &'static str,
    title: &str,
    desc: &str,
    get: fn(&mut Settings) -> &mut bool,
    divider: bool,
) {
    let p = ui.painter().clone();
    if divider {
        p.hline(
            (row.left() + PAD)..=(row.right() - PAD),
            row.top(),
            Stroke::new(1.0, pal.border),
        );
    }
    p.text(
        pos2(row.left() + PAD, row.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        theme::font_semibold(14.5),
        pal.text,
    );
    p.text(
        pos2(row.left() + PAD, row.center().y + 10.0),
        Align2::LEFT_CENTER,
        desc,
        theme::font_regular(12.0),
        pal.text_secondary,
    );

    let on = *get(&mut app.data.settings);
    let center = pos2(row.right() - PAD - 30.0, row.center().y);
    if toggle(ui, center, on, id(("set", key)), accent, pal) {
        let target = get(&mut app.data.settings);
        *target = !*target;
        app.settings_changed();
    }
}

// ---------------------------------------------------------------------------
// Sound: ringtones and calm loops (with listen / play previews)
// ---------------------------------------------------------------------------

const SOUND_ITEM_H: f32 = 56.0;
const SOUND_GAP: f32 = 8.0;
const SOUND_LABEL_H: f32 = 24.0;
const SOUND_HINT_H: f32 = 22.0;
const SOUND_SUB_H: f32 = 30.0;
const SOUND_ADD_H: f32 = 38.0;
const TOOLS_ROW_H: f32 = 50.0;

/// One card in the ringtone / calm grids (built-in or imported).
struct SoundCard {
    id: String,
    name: String,
    desc: String,
    tooltip: Option<String>,
    custom: bool,
}

struct CardClicks {
    row: bool,
    btn: bool,
    rename: bool,
    delete: bool,
}

enum SoundEvent {
    Row { id: String, kind: SoundKind },
    Btn { id: String, kind: SoundKind },
    Rename(String),
    Delete(String),
}

fn sound_grid_h(items: usize) -> f32 {
    let rows = items.div_ceil(2).max(1);
    rows as f32 * SOUND_ITEM_H + (rows - 1) as f32 * SOUND_GAP
}

fn notice_box_h(p: &Painter, text: &str, inner_w: f32) -> f32 {
    let g = p.layout(
        text.to_owned(),
        theme::font_medium(12.5),
        Color32::WHITE,
        inner_w - 46.0,
    );
    g.size().y + 18.0
}

/// Tooltip describing where an imported sound came from.
fn custom_tooltip(sound: &crate::library::CustomSound) -> String {
    let src = &sound.source;
    let origin = match src.kind.as_str() {
        "youtube" => {
            if src.url.is_empty() {
                src.origin.clone()
            } else if src.origin.is_empty() {
                src.url.clone()
            } else {
                format!("{}\n{}", src.origin, src.url)
            }
        }
        _ => {
            if src.origin.is_empty() {
                "Local file".to_owned()
            } else {
                format!("Local file · {}", src.origin)
            }
        }
    };
    format!(
        "{}\nImported from {} · {}\n{}",
        sound.name,
        src.label().to_ascii_lowercase(),
        library::fmt_time(sound.seconds()),
        origin
    )
}

fn card_from_custom(sound: &crate::library::CustomSound) -> SoundCard {
    SoundCard {
        id: sound.id.clone(),
        name: sound.name.clone(),
        desc: sound.summary(),
        tooltip: Some(custom_tooltip(sound)),
        custom: true,
    }
}

fn alarm_card(alarm: Alarm) -> SoundCard {
    SoundCard {
        id: alarm.id().to_owned(),
        name: alarm.name().to_owned(),
        desc: alarm.desc().to_owned(),
        tooltip: None,
        custom: false,
    }
}

fn calm_card(calm: Calm) -> SoundCard {
    SoundCard {
        id: calm.id().to_owned(),
        name: calm.name().to_owned(),
        desc: calm.desc().to_owned(),
        tooltip: None,
        custom: false,
    }
}

/// Small caption above a group of sound cards (official Focus To-Do set or
/// the Rust-To-Do classics and imported sounds).
fn sound_caption(p: &Painter, x: f32, y: f32, text: &str, color: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        theme::font_semibold(11.5),
        color,
    );
}

/// Paints a group of sound cards in the two-column grid and records clicks.
#[allow(clippy::too_many_arguments)]
fn sound_cards(
    ui: &mut Ui,
    rect: Rect,
    grid_top: f32,
    col_w: f32,
    gap: f32,
    pal: &Palette,
    accent: Color32,
    kind: SoundKind,
    cards: &[SoundCard],
    selected: &str,
    playing: Option<&str>,
    idle_label: &str,
    active_label: &str,
    idle_icon: Icon,
    active_icon: Icon,
    events: &mut Vec<SoundEvent>,
) {
    for (i, card_data) in cards.iter().enumerate() {
        let r = sound_item_rect(rect, grid_top, i, col_w, gap);
        let clicks = sound_item(
            ui,
            r,
            pal,
            accent,
            kind,
            card_data,
            card_data.id == selected,
            playing == Some(card_data.id.as_str()),
            idle_label,
            active_label,
            idle_icon,
            active_icon,
        );
        if clicks.btn {
            events.push(SoundEvent::Btn { id: card_data.id.clone(), kind });
        } else if clicks.row {
            events.push(SoundEvent::Row { id: card_data.id.clone(), kind });
        }
        if clicks.rename {
            events.push(SoundEvent::Rename(card_data.id.clone()));
        }
        if clicks.delete {
            events.push(SoundEvent::Delete(card_data.id.clone()));
        }
    }
}

fn sound_section(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;
    let col_gap = 12.0;
    let col_w = (inner_w - col_gap) / 2.0;
    // Each picker shows the official Focus To-Do set first, then the
    // Rust-To-Do classics followed by the user's imported sounds.
    let n_off_alarm = Alarm::FOCUS_TODO.len();
    let n_loc_alarm = Alarm::CLASSIC.len() + app.library.count(SoundKind::Alarm);
    let n_off_calm = Calm::FOCUS_TODO.len();
    let n_loc_calm = Calm::CLASSIC.len() + app.library.count(SoundKind::Calm);
    let head_h = 20.0 + 30.0 + 8.0;
    let toggles_h = 3.0 * BEHAVIOR_ROW_H;

    let probe_p = ui.painter().clone();
    let notice_info = app.sound_notice.as_ref().map(|n| (n.text.clone(), n.error));
    let notice_h = notice_info
        .as_ref()
        .map(|(text, _)| notice_box_h(&probe_p, text, inner_w) + 12.0)
        .unwrap_or(0.0);

    let h = head_h + toggles_h + 14.0
        + SOUND_LABEL_H + SOUND_HINT_H
        + SOUND_SUB_H + sound_grid_h(n_off_alarm)
        + SOUND_SUB_H + sound_grid_h(n_loc_alarm)
        + 8.0 + SOUND_ADD_H + 18.0
        + SOUND_LABEL_H + SOUND_HINT_H
        + SOUND_SUB_H + sound_grid_h(n_off_calm)
        + SOUND_SUB_H + sound_grid_h(n_loc_calm)
        + 8.0 + SOUND_ADD_H
        + notice_h
        + 16.0 + TOOLS_ROW_H + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(ui.painter(), rect, pal, 22);
    section_head(ui.painter(), rect, pal, "Sound", Icon::Speaker, accent);

    let mut y = rect.top() + head_h;

    // --- Sound alerts toggle
    toggle_row(
        app,
        ui,
        row_rect(rect, y, 0, BEHAVIOR_ROW_H),
        pal,
        accent,
        "sound",
        "Sound alerts",
        "Play the selected ringtone when a session ends",
        |s| &mut s.sound,
        false,
    );
    y += BEHAVIOR_ROW_H;

    // --- Volume slider
    volume_row(app, ui, row_rect(rect, y, 0, BEHAVIOR_ROW_H), pal, accent);
    y += BEHAVIOR_ROW_H;

    // --- Calm sound during focus toggle
    {
        let row = row_rect(rect, y, 0, BEHAVIOR_ROW_H);
        let p = ui.painter().clone();
        p.hline(
            (row.left() + PAD)..=(row.right() - PAD),
            row.top(),
            Stroke::new(1.0, pal.border),
        );
        p.text(
            pos2(row.left() + PAD, row.center().y - 9.0),
            Align2::LEFT_CENTER,
            "Calm sound during focus",
            theme::font_semibold(14.5),
            pal.text,
        );
        p.text(
            pos2(row.left() + PAD, row.center().y + 10.0),
            Align2::LEFT_CENTER,
            "Loop the selected calm sound while a focus session runs",
            theme::font_regular(12.0),
            pal.text_secondary,
        );
        let on = app.data.settings.calm_autoplay;
        let center = pos2(row.right() - PAD - 30.0, row.center().y);
        if toggle(ui, center, on, id(("set", "calm_autoplay")), accent, pal) {
            app.data.settings.calm_autoplay = !on;
            app.calm_autoplay_changed();
            app.mark_dirty();
        }
    }
    y += BEHAVIOR_ROW_H + 14.0;

    let muted = pal.text_muted;
    let font_title = theme::font_semibold(13.0);
    let font_hint = theme::font_regular(11.5);
    let mut events: Vec<SoundEvent> = Vec::new();

    // --- Ringtones
    {
        let p = ui.painter().clone();
        icons::draw(
            &p,
            Icon::Note,
            Rect::from_center_size(pos2(rect.left() + PAD + 6.0, y + 11.0), vec2(13.0, 13.0)),
            accent,
            1.7,
            pal.card,
        );
        p.text(
            pos2(rect.left() + PAD + 19.0, y + 11.0),
            Align2::LEFT_CENTER,
            "Ringtones",
            font_title.clone(),
            pal.text,
        );
        p.text(
            pos2(rect.left() + PAD, y + SOUND_LABEL_H + 10.0),
            Align2::LEFT_CENTER,
            truncate(
                &p,
                "Preview with Listen — the selected ringtone plays when a session ends.",
                font_hint.clone(),
                inner_w,
            ),
            font_hint.clone(),
            muted,
        );
    }
    y += SOUND_LABEL_H + SOUND_HINT_H;
    {
        let selected = app.data.settings.alarm_sound.clone();
        let playing = app.audio.alarm_playing();

        let official: Vec<SoundCard> = Alarm::FOCUS_TODO.into_iter().map(alarm_card).collect();
        sound_caption(
            ui.painter(),
            rect.left() + PAD,
            y + 18.0,
            "Focus To-Do official ringtones",
            accent,
        );
        y += SOUND_SUB_H;
        sound_cards(
            ui,
            rect,
            y,
            col_w,
            col_gap,
            pal,
            accent,
            SoundKind::Alarm,
            &official,
            &selected,
            playing.as_deref(),
            "Listen",
            "Stop",
            Icon::Speaker,
            Icon::Stop,
            &mut events,
        );
        y += sound_grid_h(official.len());

        let mut local: Vec<SoundCard> = Alarm::CLASSIC.into_iter().map(alarm_card).collect();
        local.extend(
            app.library
                .by_kind(SoundKind::Alarm)
                .into_iter()
                .map(card_from_custom),
        );
        sound_caption(
            ui.painter(),
            rect.left() + PAD,
            y + 18.0,
            "Rust-To-Do classics & imported",
            muted,
        );
        y += SOUND_SUB_H;
        sound_cards(
            ui,
            rect,
            y,
            col_w,
            col_gap,
            pal,
            accent,
            SoundKind::Alarm,
            &local,
            &selected,
            playing.as_deref(),
            "Listen",
            "Stop",
            Icon::Speaker,
            Icon::Stop,
            &mut events,
        );
        y += sound_grid_h(local.len());
    }
    y += 8.0;
    if sound_add_button(
        ui,
        Rect::from_min_size(pos2(rect.left() + PAD, y), vec2(inner_w, SOUND_ADD_H)),
        "add_ringtone",
        "Add ringtone",
        "Import 1 to 15 seconds from a YouTube link or a local audio/video file",
        pal,
        accent,
    ) {
        app.open_add_sound(SoundKind::Alarm);
    }
    y += SOUND_ADD_H + 18.0;

    // --- Calm sounds
    {
        let p = ui.painter().clone();
        icons::draw(
            &p,
            Icon::Wave,
            Rect::from_center_size(pos2(rect.left() + PAD + 6.0, y + 11.0), vec2(13.0, 13.0)),
            accent,
            1.7,
            pal.card,
        );
        p.text(
            pos2(rect.left() + PAD + 19.0, y + 11.0),
            Align2::LEFT_CENTER,
            "Calm sounds",
            font_title,
            pal.text,
        );
        let (hint, color) = if app.audio.available() {
            ("Tap a sound to listen — calm loops play until you press Stop.", muted)
        } else {
            ("Audio output is unavailable on this device, so sounds cannot be played.", pal.danger)
        };
        p.text(
            pos2(rect.left() + PAD, y + SOUND_LABEL_H + 10.0),
            Align2::LEFT_CENTER,
            hint,
            font_hint.clone(),
            color,
        );
    }
    y += SOUND_LABEL_H + SOUND_HINT_H;
    {
        let selected = app.data.settings.calm_sound.clone();
        let playing = app.audio.calm_playing();

        let official: Vec<SoundCard> = Calm::FOCUS_TODO.into_iter().map(calm_card).collect();
        sound_caption(
            ui.painter(),
            rect.left() + PAD,
            y + 18.0,
            "Focus To-Do official calm loops",
            accent,
        );
        y += SOUND_SUB_H;
        sound_cards(
            ui,
            rect,
            y,
            col_w,
            col_gap,
            pal,
            accent,
            SoundKind::Calm,
            &official,
            &selected,
            playing.as_deref(),
            "Play",
            "Stop",
            Icon::Play,
            Icon::Stop,
            &mut events,
        );
        y += sound_grid_h(official.len());

        let mut local: Vec<SoundCard> = Calm::CLASSIC.into_iter().map(calm_card).collect();
        local.extend(
            app.library
                .by_kind(SoundKind::Calm)
                .into_iter()
                .map(card_from_custom),
        );
        sound_caption(
            ui.painter(),
            rect.left() + PAD,
            y + 18.0,
            "Rust-To-Do classics & imported",
            muted,
        );
        y += SOUND_SUB_H;
        sound_cards(
            ui,
            rect,
            y,
            col_w,
            col_gap,
            pal,
            accent,
            SoundKind::Calm,
            &local,
            &selected,
            playing.as_deref(),
            "Play",
            "Stop",
            Icon::Play,
            Icon::Stop,
            &mut events,
        );
        y += sound_grid_h(local.len());
    }
    y += 8.0;
    if sound_add_button(
        ui,
        Rect::from_min_size(pos2(rect.left() + PAD, y), vec2(inner_w, SOUND_ADD_H)),
        "add_calm",
        "Add calm sound",
        "Import 10 seconds to 2 minutes from a YouTube link or a local audio/video file",
        pal,
        accent,
    ) {
        app.open_add_sound(SoundKind::Calm);
    }
    y += SOUND_ADD_H;

    // --- Inline notice (added / renamed / removed / errors)
    if let Some((text, is_err)) = notice_info {
        y += 12.0;
        let tint = if is_err { pal.danger } else { theme::mode_accent(Mode::ShortBreak, pal.dark) };
        let bg = theme::mix(pal.card, tint, if pal.dark { 0.16 } else { 0.08 });
        let fg = if pal.dark { tint } else { theme::mix(tint, pal.text, 0.35) };
        let box_h = notice_box_h(ui.painter(), &text, inner_w);
        let nr = Rect::from_min_size(pos2(rect.left() + PAD, y), vec2(inner_w, box_h));
        let p = ui.painter().clone();
        p.rect_filled(nr, CornerRadius::same(12), bg);
        p.rect_stroke(
            nr,
            CornerRadius::same(12),
            Stroke::new(1.0, theme::mix(bg, tint, 0.30)),
            StrokeKind::Inside,
        );
        let galley = p.layout(text.clone(), theme::font_medium(12.5), fg, inner_w - 46.0);
        p.galley(pos2(nr.left() + 14.0, nr.top() + 9.0), galley, fg);
        let close = Rect::from_center_size(pos2(nr.right() - 18.0, nr.top() + 18.0), vec2(24.0, 24.0));
        let cbase = id("sound_notice_close");
        let cresp = ui
            .interact(close, cbase, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Dismiss");
        let ch = ui
            .ctx()
            .animate_bool_with_time(cbase.with("h"), cresp.hovered(), 0.1);
        icons::draw(
            &p,
            Icon::Close,
            Rect::from_center_size(close.center(), vec2(11.0, 11.0)),
            theme::mix(fg, tint, ch * 0.5),
            1.8,
            bg,
        );
        if cresp.clicked() {
            app.sound_notice = None;
        }
        y += box_h;
    }

    // --- Import tools status
    y += 16.0;
    {
        let p = ui.painter().clone();
        p.hline(
            (rect.left() + PAD)..=(rect.right() - PAD),
            y,
            Stroke::new(1.0, pal.border),
        );
        let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), TOOLS_ROW_H));
        let tools = app.tools.clone();
        let ic = pos2(rect.left() + PAD + 14.0, row.center().y);
        let tint = if pal.dark { 0.22 } else { 0.12 };
        let disc = theme::mix(pal.card, accent, tint);
        p.circle_filled(ic, 15.0, disc);
        icons::draw(
            &p,
            Icon::Download,
            Rect::from_center_size(ic, vec2(13.0, 13.0)),
            accent,
            1.7,
            disc,
        );
        let btn_w = 132.0;
        let text_x = rect.left() + PAD + 38.0;
        let text_max = (rect.right() - PAD - btn_w - 10.0 - text_x).max(40.0);
        p.text(
            pos2(text_x, row.center().y - 8.0),
            Align2::LEFT_CENTER,
            "Import tools",
            theme::font_semibold(13.0),
            pal.text,
        );
        p.text(
            pos2(text_x, row.center().y + 8.5),
            Align2::LEFT_CENTER,
            truncate(&p, &tools.status_text(), theme::font_regular(11.25), text_max),
            theme::font_regular(11.25),
            pal.text_secondary,
        );
        let all_ready = tools.ready_for_youtube() && tools.ready_for_files();
        let label = if all_ready { "Update tools" } else { "Install tools…" };
        let btn = Rect::from_center_size(
            pos2(rect.right() - PAD - btn_w / 2.0, row.center().y),
            vec2(btn_w, 34.0),
        );
        if sound_soft_button(ui, btn, "tools_btn", label, Some(Icon::Download), pal, accent).clicked() {
            let missing = tools.missing(true);
            let units: Vec<crate::tools::Unit> = if missing.is_empty() {
                crate::tools::UNITS.to_vec()
            } else {
                missing
            };
            app.request_tools(units, false);
        }
    }

    for ev in events {
        match ev {
            SoundEvent::Row { id, kind: SoundKind::Alarm } => app.select_ringtone(&id),
            SoundEvent::Row { id, kind: SoundKind::Calm } => app.listen_calm(&id),
            SoundEvent::Btn { id, kind: SoundKind::Alarm } => app.listen_ringtone(&id),
            SoundEvent::Btn { id, kind: SoundKind::Calm } => app.toggle_calm_sound(&id),
            SoundEvent::Rename(id) => app.open_rename_sound(&id),
            SoundEvent::Delete(id) => app.sound_delete = Some(id),
        }
    }
}

/// Small pill button used inside the sound card. Returns the raw response.
fn sound_soft_button(
    ui: &mut Ui,
    rect: Rect,
    key: &'static str,
    label: &str,
    icon: Option<Icon>,
    pal: &Palette,
    accent: Color32,
) -> egui::Response {
    let base = id(("sound_soft", key));
    let resp = ui
        .interact(rect, base, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hov = ui
        .ctx()
        .animate_bool_with_time(base.with("h"), resp.hovered() || resp.is_pointer_button_down_on(), 0.1);
    let fill = theme::mix(pal.card_alt, accent, 0.10 + 0.12 * hov);
    let fg = accent;
    let radius = CornerRadius::same((rect.height() * 0.47).min(16.0) as u8);
    let p = ui.painter();
    p.rect_filled(rect, radius, fill);
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, theme::mix(pal.border, accent, 0.35 + 0.35 * hov)),
        StrokeKind::Inside,
    );
    match icon {
        Some(ic) => icon_text_centered(
            p,
            rect.center().x,
            rect.center().y,
            ic,
            label,
            theme::font_semibold(12.0),
            fg,
            13.0,
            6.0,
            fill,
        ),
        None => {
            p.text(rect.center(), Align2::CENTER_CENTER, label, theme::font_semibold(12.0), fg);
        }
    }
    resp
}

/// Full-width "+ Add ringtone / + Add calm sound" row under a grid.
fn sound_add_button(
    ui: &mut Ui,
    rect: Rect,
    key: &'static str,
    label: &str,
    tip: &str,
    pal: &Palette,
    accent: Color32,
) -> bool {
    let rr = sound_soft_button(ui, rect, key, label, Some(Icon::Plus), pal, accent)
        .on_hover_text(tip);
    rr.clicked()
}

fn sound_item_rect(card_rect: Rect, grid_top: f32, index: usize, col_w: f32, gap: f32) -> Rect {
    let col = index % 2;
    let row = index / 2;
    let x = card_rect.left() + PAD + col as f32 * (col_w + gap);
    let yy = grid_top + row as f32 * (SOUND_ITEM_H + SOUND_GAP);
    Rect::from_min_size(pos2(x, yy), vec2(col_w, SOUND_ITEM_H))
}

/// Paints one selectable sound card with its Listen / Play / Stop pill button
/// (plus Rename / Remove icons for imported sounds).
#[allow(clippy::too_many_arguments)]
fn sound_item(
    ui: &mut Ui,
    rect: Rect,
    pal: &Palette,
    accent: Color32,
    kind: SoundKind,
    card_data: &SoundCard,
    selected: bool,
    playing: bool,
    idle_label: &str,
    active_label: &str,
    idle_icon: Icon,
    active_icon: Icon,
) -> CardClicks {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let id_str = card_data.id.as_str();

    let btn_w = if card_data.custom { 76.0 } else { 82.0 };
    let btn_h = 32.0;
    let btn = Rect::from_min_size(
        pos2(rect.right() - 10.0 - btn_w, rect.center().y - btn_h / 2.0),
        vec2(btn_w, btn_h),
    );
    let (ren_rect, del_rect) = if card_data.custom {
        let del = Rect::from_center_size(pos2(btn.left() - 6.0 - 12.0, rect.center().y), vec2(24.0, 24.0));
        let ren = Rect::from_center_size(pos2(del.left() - 4.0 - 12.0, rect.center().y), vec2(24.0, 24.0));
        (Some(ren), Some(del))
    } else {
        (None, None)
    };
    let first_ctrl_left = ren_rect.map(|r| r.left()).unwrap_or(btn.left());
    let hit = Rect::from_min_max(rect.min, pos2(first_ctrl_left - 2.0, rect.bottom()));

    let row_resp = ui
        .interact(hit, id(("sound_row", kind.id(), id_str)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let row_resp = if let Some(tip) = &card_data.tooltip {
        row_resp.on_hover_text(tip)
    } else {
        row_resp
    };
    let btn_resp = ui
        .interact(btn, id(("sound_btn", kind.id(), id_str)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    let rh = ctx.animate_bool_with_time(row_resp.id.with("h"), row_resp.hovered() && !selected, 0.1);
    let bh = ctx.animate_bool_with_time(
        btn_resp.id.with("h"),
        btn_resp.hovered() || btn_resp.is_pointer_button_down_on(),
        0.1,
    );

    // Card background + border
    let fill = if selected {
        theme::mix(pal.card_alt, accent, if pal.dark { 0.16 } else { 0.09 })
    } else {
        theme::mix(pal.card_alt, pal.text, 0.04 * rh)
    };
    let border = if selected {
        theme::mix(pal.border, accent, 0.55 + 0.25 * rh)
    } else {
        theme::mix(pal.border, pal.border_strong, rh)
    };
    p.rect_filled(rect, CornerRadius::same(14), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    // Radio dot
    let dot = pos2(rect.left() + 20.0, rect.center().y);
    if selected {
        p.circle_stroke(dot, 7.5, Stroke::new(1.8, accent));
        p.circle_filled(dot, 4.0, accent);
    } else {
        p.circle_stroke(
            dot,
            7.5,
            Stroke::new(1.8, theme::mix(pal.border_strong, pal.text_muted, 0.35)),
        );
    }

    // Name + short description
    let text_x = rect.left() + 36.0;
    let text_max = (first_ctrl_left - 8.0 - text_x).max(16.0);
    let name_font = theme::font_semibold(13.5);
    let desc_font = theme::font_regular(11.5);
    p.text(
        pos2(text_x, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        truncate(&p, &card_data.name, name_font.clone(), text_max),
        name_font,
        if selected {
            pal.text
        } else {
            theme::mix(pal.text, pal.text_secondary, 0.25 * (1.0 - rh))
        },
    );
    p.text(
        pos2(text_x, rect.center().y + 9.5),
        Align2::LEFT_CENTER,
        truncate(&p, &card_data.desc, desc_font.clone(), text_max),
        desc_font,
        pal.text_secondary,
    );

    // Rename / Remove icons for imported sounds
    let mut rename_clicked = false;
    let mut delete_clicked = false;
    if let (Some(rr), Some(dr)) = (ren_rect, del_rect) {
        let r_resp = ui
            .interact(rr, id(("sound_ren", id_str)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Rename");
        let d_resp = ui
            .interact(dr, id(("sound_del", id_str)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Remove from library");
        let r_h = ctx.animate_bool_with_time(r_resp.id.with("h"), r_resp.hovered(), 0.1);
        let d_h = ctx.animate_bool_with_time(d_resp.id.with("h"), d_resp.hovered(), 0.1);
        if r_h > 0.01 {
            p.rect_filled(rr, CornerRadius::same(8), theme::mix(fill, accent, 0.16 * r_h));
        }
        if d_h > 0.01 {
            p.rect_filled(dr, CornerRadius::same(8), theme::mix(fill, pal.danger, 0.16 * d_h));
        }
        icons::draw(
            &p,
            Icon::Pencil,
            Rect::from_center_size(rr.center(), vec2(13.0, 13.0)),
            theme::mix(pal.text_muted, accent, r_h),
            1.7,
            fill,
        );
        icons::draw(
            &p,
            Icon::Trash,
            Rect::from_center_size(dr.center(), vec2(13.0, 13.0)),
            theme::mix(pal.text_muted, pal.danger, d_h),
            1.7,
            fill,
        );
        rename_clicked = r_resp.clicked();
        delete_clicked = d_resp.clicked();
    }

    // Listen / Play / Stop pill
    let bfill = if playing {
        accent
    } else {
        theme::mix(pal.card_alt, accent, 0.10 + 0.12 * bh)
    };
    let bfg = if playing { Color32::WHITE } else { accent };
    p.rect_filled(btn, CornerRadius::same(16), bfill);
    if !playing {
        p.rect_stroke(
            btn,
            CornerRadius::same(16),
            Stroke::new(1.0, theme::mix(pal.border, accent, 0.35 + 0.35 * bh)),
            StrokeKind::Inside,
        );
    }
    let (icon, label) = if playing {
        (active_icon, active_label)
    } else {
        (idle_icon, idle_label)
    };
    icon_text_centered(
        &p,
        btn.center().x,
        btn.center().y,
        icon,
        label,
        theme::font_semibold(12.0),
        bfg,
        11.0,
        5.0,
        bfill,
    );

    CardClicks {
        row: row_resp.clicked(),
        btn: btn_resp.clicked(),
        rename: rename_clicked,
        delete: delete_clicked,
    }
}

fn volume_row(app: &mut FocusTodoApp, ui: &mut Ui, row: Rect, pal: &Palette, accent: Color32) {
    let p = ui.painter().clone();
    p.hline(
        (row.left() + PAD)..=(row.right() - PAD),
        row.top(),
        Stroke::new(1.0, pal.border),
    );
    p.text(
        pos2(row.left() + PAD, row.center().y - 9.0),
        Align2::LEFT_CENTER,
        "Volume",
        theme::font_semibold(14.5),
        pal.text,
    );
    p.text(
        pos2(row.left() + PAD, row.center().y + 10.0),
        Align2::LEFT_CENTER,
        "Loudness of ringtones and calm sounds",
        theme::font_regular(12.0),
        pal.text_secondary,
    );

    let slider_w = 170.0;
    let pct_w = 42.0;
    let pct_rect = Rect::from_min_size(
        pos2(row.right() - PAD - pct_w, row.center().y - 12.0),
        vec2(pct_w, 24.0),
    );
    let slider = Rect::from_min_size(
        pos2(pct_rect.left() - 10.0 - slider_w, row.center().y - 14.0),
        vec2(slider_w, 28.0),
    );
    let resp = ui
        .interact(
            slider.expand2(vec2(4.0, 8.0)),
            id("set_volume_slider"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("h"), resp.hovered() || resp.dragged(), 0.1);

    let mut value = app.data.settings.volume;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let x0 = slider.left() + 9.0;
            let x1 = slider.right() - 9.0;
            let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            let v = ((t * 20.0).round() as u8) * 5;
            if v != value {
                value = v;
                app.data.settings.volume = v;
                app.mark_dirty();
            }
        }
    }

    let cy = slider.center().y;
    let x0 = slider.left() + 9.0;
    let x1 = slider.right() - 9.0;
    let kx = x0 + (x1 - x0) * (value as f32 / 100.0);
    let track = Rect::from_min_max(pos2(x0, cy - 3.0), pos2(x1, cy + 3.0));
    p.rect_filled(track, CornerRadius::same(3), theme::mix(pal.card_alt, pal.text, 0.15));
    if kx > x0 + 0.5 {
        let filled = Rect::from_min_max(pos2(x0, cy - 3.0), pos2(kx, cy + 3.0));
        p.rect_filled(filled, CornerRadius::same(3), accent);
    }
    let kr = 6.5 + 1.5 * hover;
    p.circle_filled(pos2(kx, cy + 1.0), kr, Color32::from_black_alpha(30));
    p.circle_filled(pos2(kx, cy), kr, accent);
    p.circle_filled(pos2(kx, cy), 2.6, Color32::WHITE);

    p.text(
        pos2(pct_rect.right(), row.center().y - 0.5),
        Align2::RIGHT_CENTER,
        format!("{value}%"),
        theme::font_semibold(13.0),
        pal.text,
    );
}

// ---------------------------------------------------------------------------
// Appearance
// ---------------------------------------------------------------------------

fn appearance_section(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let width = ui.available_width();
    let row_h = 66.0;
    let h = 20.0 + 30.0 + 8.0 + 3.0 * row_h + 10.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(ui.painter(), rect, pal, 22);
    section_head(ui.painter(), rect, pal, "Appearance", Icon::Sun, accent);

    let rows_top = rect.top() + 20.0 + 30.0 + 8.0;
    let row = row_rect(rect, rows_top, 0, row_h);
    let p = ui.painter().clone();
    p.text(
        pos2(row.left() + PAD, row.center().y - 9.0),
        Align2::LEFT_CENTER,
        "Theme",
        theme::font_semibold(14.5),
        pal.text,
    );
    p.text(
        pos2(row.left() + PAD, row.center().y + 10.0),
        Align2::LEFT_CENTER,
        "Choose how Rust-To-Do looks",
        theme::font_regular(12.0),
        pal.text_secondary,
    );

    let seg_w = 190.0;
    let seg_h = 40.0;
    let seg = Rect::from_min_size(pos2(row.right() - PAD - seg_w, row.center().y - seg_h / 2.0), vec2(seg_w, seg_h));
    p.rect_filled(seg, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        seg,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    let seg_w_in = (seg_w - 6.0) / 2.0;
    let options: [(bool, &str, Icon); 2] = [(false, "Light", Icon::Sun), (true, "Dark", Icon::Moon)];
    for (i, (dark_opt, label, icon)) in options.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(seg.left() + 3.0 + i as f32 * seg_w_in, seg.top() + 3.0),
            vec2(seg_w_in, seg_h - 6.0),
        );
        let resp = ui
            .interact(r, id(("theme_seg", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = app.data.settings.dark == *dark_opt;
        let hov = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("h"), resp.hovered() && !selected, 0.1);
        let bg = if selected {
            accent
        } else {
            theme::mix(pal.card_alt, pal.text, 0.07 * hov)
        };
        if selected || hov > 0.01 {
            p.rect_filled(r, CornerRadius::same(9), bg);
        }
        let fg = if selected {
            Color32::WHITE
        } else {
            theme::mix(pal.text_secondary, pal.text, hov)
        };
        icon_text_centered(
            &p,
            r.center().x,
            r.center().y,
            *icon,
            label,
            theme::font_semibold(13.0),
            fg,
            14.0,
            6.0,
            bg,
        );
        if resp.clicked() && !selected {
            app.data.settings.dark = *dark_opt;
            app.mark_dirty();
        }
    }

    // ----- Fullscreen display style (six styles, 2 x 3 grid) ---------------
    let row2 = row_rect(rect, rows_top, 1, row_h);
    p.hline(
        (row2.left() + PAD)..=(row2.right() - PAD),
        row2.top(),
        Stroke::new(1.0, pal.border),
    );
    let fs_w = 300.0;
    let fs_h = 60.0;
    let current = app.data.settings.fullscreen_style();
    p.text(
        pos2(row2.left() + PAD, row2.center().y - 9.0),
        Align2::LEFT_CENTER,
        "Fullscreen display",
        theme::font_semibold(14.5),
        pal.text,
    );
    let hint_font = theme::font_regular(12.0);
    p.text(
        pos2(row2.left() + PAD, row2.center().y + 10.0),
        Align2::LEFT_CENTER,
        truncate(&p, current.desc(), hint_font.clone(), row2.width() - PAD * 2.0 - fs_w - 16.0),
        hint_font,
        pal.text_secondary,
    );

    let fs_seg = Rect::from_min_size(
        pos2(row2.right() - PAD - fs_w, row2.center().y - fs_h / 2.0),
        vec2(fs_w, fs_h),
    );
    p.rect_filled(fs_seg, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        fs_seg,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    let cols = 3usize;
    let gap = 4.0;
    let inner_pad = 3.0;
    let grid_rows = FullscreenStyle::ALL.len().div_ceil(cols);
    let opt_w = (fs_w - 2.0 * inner_pad - gap * (cols as f32 - 1.0)) / cols as f32;
    let opt_h = (fs_h - 2.0 * inner_pad - gap * (grid_rows as f32 - 1.0)) / grid_rows as f32;
    for (i, style) in FullscreenStyle::ALL.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(
                fs_seg.left() + inner_pad + (i % cols) as f32 * (opt_w + gap),
                fs_seg.top() + inner_pad + (i / cols) as f32 * (opt_h + gap),
            ),
            vec2(opt_w, opt_h),
        );
        let resp = ui
            .interact(r, id(("fs_style_seg", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(style.desc());
        let selected = current == *style;
        let hov = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("h"), resp.hovered() && !selected, 0.1);
        let bg = if selected {
            accent
        } else {
            theme::mix(pal.card_alt, pal.text, 0.07 * hov)
        };
        if selected || hov > 0.01 {
            p.rect_filled(r, CornerRadius::same(8), bg);
        }
        let fg = if selected {
            Color32::WHITE
        } else {
            theme::mix(pal.text_secondary, pal.text, hov)
        };
        p.text(r.center(), Align2::CENTER_CENTER, style.label(), theme::font_semibold(12.0), fg);
        if resp.clicked() && !selected {
            app.set_fullscreen_style(*style);
        }
    }

    // ----- Auto-hide the fullscreen controls during a session ---------------
    toggle_row(
        app,
        ui,
        row_rect(rect, rows_top, 2, row_h),
        pal,
        accent,
        "fs_autohide",
        "Hide controls while running",
        "Fullscreen buttons fade out during a session — move the mouse to show them",
        |s| &mut s.fullscreen_autohide,
        true,
    );
}

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

fn data_section(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let width = ui.available_width();
    // Imported sounds are kept on reset by default; the confirmation offers to
    // delete them too when the library is not empty.
    let sounds_opt = app.confirm_reset && !app.library.is_empty();
    let h = if sounds_opt { 142.0 } else { 136.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let p = ui.painter().clone();
    card(&p, rect, pal, 22);
    section_head(&p, rect, pal, "Data", Icon::Target, accent);

    let path_text = crate::model::data_file().display().to_string();
    let status = if app.confirm_reset {
        "This erases every task, statistic and setting. This cannot be undone."
    } else {
        "Tasks, statistics and settings are saved automatically to:"
    };
    p.text(
        pos2(rect.left() + PAD, rect.top() + 66.0),
        Align2::LEFT_CENTER,
        status,
        theme::font_regular(12.0),
        if app.confirm_reset { pal.danger } else { pal.text_secondary },
    );

    if sounds_opt {
        let row = Rect::from_min_size(
            pos2(rect.left() + PAD, rect.top() + 78.0),
            vec2(rect.width() - PAD * 2.0, 28.0),
        );
        let cbase = id("reset_delete_sounds");
        let cresp = ui
            .interact(row, cbase, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let ch = ui
            .ctx()
            .animate_bool_with_time(cbase.with("h"), cresp.hovered(), 0.1);
        let box_rect = Rect::from_center_size(pos2(row.left() + 10.0, row.center().y), vec2(18.0, 18.0));
        if app.reset_delete_sounds {
            let fill = theme::mix(pal.danger, Color32::WHITE, 0.10 * ch);
            p.rect_filled(box_rect, CornerRadius::same(5), fill);
            icons::draw(&p, Icon::Check, box_rect.shrink(3.0), Color32::WHITE, 2.0, fill);
        } else {
            p.rect_filled(box_rect, CornerRadius::same(5), theme::mix(pal.card_alt, pal.danger, 0.10 * ch));
            p.rect_stroke(
                box_rect,
                CornerRadius::same(5),
                Stroke::new(1.3, theme::mix(pal.border_strong, pal.danger, 0.45 + 0.3 * ch)),
                StrokeKind::Inside,
            );
        }
        p.text(
            pos2(row.left() + 28.0, row.center().y),
            Align2::LEFT_CENTER,
            "Also delete my imported sounds",
            theme::font_medium(12.5),
            pal.text,
        );
        if cresp.clicked() {
            app.reset_delete_sounds = !app.reset_delete_sounds;
        }
    }

    let btn_zone_w = 236.0;
    let path_max = rect.width() - PAD * 2.0 - btn_zone_w;
    let path_font = theme::font_regular(12.0);
    let path_short = truncate(&p, &path_text, path_font.clone(), path_max);
    p.text(
        pos2(rect.left() + PAD, if sounds_opt { rect.top() + 118.0 } else { rect.top() + 92.0 }),
        Align2::LEFT_CENTER,
        path_short,
        path_font,
        pal.text_muted,
    );

    let by = rect.top() + 62.0;
    if !app.confirm_reset {
        let r = Rect::from_min_size(pos2(rect.right() - PAD - 158.0, by), vec2(158.0, 40.0));
        let resp = ui
            .interact(r, id("reset_request"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let hov = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let fill = theme::mix(pal.card, pal.danger, 0.06 + 0.10 * hov);
        p.rect_filled(r, CornerRadius::same(12), fill);
        p.rect_stroke(
            r,
            CornerRadius::same(12),
            Stroke::new(1.0, theme::mix(pal.border, pal.danger, 0.35 + 0.25 * hov)),
            StrokeKind::Inside,
        );
        icons::draw(
            &p,
            Icon::Trash,
            Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(15.0, 15.0)),
            pal.danger,
            1.7,
            fill,
        );
        p.text(
            pos2(r.left() + 40.0, r.center().y),
            Align2::LEFT_CENTER,
            "Reset all data",
            theme::font_semibold(13.0),
            pal.danger,
        );
        if resp.clicked() {
            app.confirm_reset = true;
        }
    } else {
        // Cancel
        let cancel = Rect::from_min_size(pos2(rect.right() - PAD - 86.0, by), vec2(86.0, 40.0));
        let c_resp = ui
            .interact(cancel, id("reset_cancel"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let ch = ui
            .ctx()
            .animate_bool_with_time(c_resp.id.with("h"), c_resp.hovered(), 0.1);
        p.rect_filled(cancel, CornerRadius::same(12), pal.card_alt);
        p.rect_stroke(
            cancel,
            CornerRadius::same(12),
            Stroke::new(1.0, theme::mix(pal.border, pal.border_strong, ch)),
            StrokeKind::Inside,
        );
        p.text(
            cancel.center(),
            Align2::CENTER_CENTER,
            "Cancel",
            theme::font_semibold(13.0),
            pal.text_secondary,
        );
        if c_resp.clicked() {
            app.confirm_reset = false;
            app.reset_delete_sounds = false;
        }

        // Confirm
        let confirm = Rect::from_min_size(pos2(cancel.left() - 10.0 - 142.0, by), vec2(142.0, 40.0));
        let cf_resp = ui
            .interact(confirm, id("reset_confirm"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let cfh = ui
            .ctx()
            .animate_bool_with_time(cf_resp.id.with("h"), cf_resp.hovered(), 0.1);
        let fill = theme::mix(pal.danger, Color32::WHITE, 0.12 * cfh);
        p.rect_filled(confirm, CornerRadius::same(12), fill);
        p.text(
            confirm.center(),
            Align2::CENTER_CENTER,
            "Yes, reset everything",
            theme::font_semibold(13.0),
            Color32::WHITE,
        );
        if cf_resp.clicked() {
            app.reset_all();
            app.tab = Tab::Settings;
        }
    }
}

//! Minimal fullscreen timer display ("plan d'écran"): only the ring, the time
//! and the current mode stay visible. While the timer is idle it also offers
//! on-screen controls for the mode, its duration and countdown / count-up.
//!
//! Six visual styles are available (Settings → Appearance → Fullscreen
//! display, the style pill in the top-right corner, or the `T` key):
//!
//! * **Classic** — the original ring with the mode accent, Light or Dark.
//! * **Calm** — warm paper, sage accents, a thin ring and light digits.
//! * **Night** — midnight blue, soft moonlit digits and a thin ring.
//! * **Minimal** — monochrome: just the time, the mode and a hairline
//!   progress line instead of the ring.
//! * **Flip** — black screen, two flip-clock cards (minutes / seconds) with a
//!   seam through the middle, and round white icon buttons.
//! * **Time only** — black screen showing nothing but the digits while a
//!   session runs.
//!
//! In every style, while a session is active (running or paused) the controls
//! — top bar, status line, buttons and key hints — fade out after a short
//! delay and come back when the pointer moves, when the screen is clicked, or
//! when the pointer rests near the top / bottom edge. The first click only
//! reveals them, so a hidden button can never be triggered by accident. This
//! can be turned off in Settings → Appearance → *Hide controls while running*.
//!
//! Leaving fullscreen always works with `Esc` or `F`; the *Exit fullscreen*
//! pill (and the round ✕ button of Flip) do the same with the mouse once the
//! overlay is visible.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use chrono::Local;
use eframe::egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Id, Mesh, Painter, Rect, Response,
    Sense, Shadow, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::{id, measure, stepper, truncate};
use crate::app::FocusTodoApp;
use crate::icons::{self, Icon};
use crate::model::{Mode, FOCUS_MIN_MAX, LONG_MIN_MAX, SHORT_MIN_MAX};
use crate::theme::{self, FullscreenStyle, Palette};

/// Height reserved under the ring for the status line, buttons and key hints.
const CONTROLS_H: f32 = 142.0;
/// Height of the mode / duration / interval selector shown while idle.
const SETUP_H: f32 = 150.0;
const TOP_H: f32 = 72.0;
/// How long the auto-hiding controls stay fully visible after the last
/// pointer movement (seconds), and how long they then take to fade out.
const OVERLAY_HOLD: f32 = 2.4;
const OVERLAY_FADE: f32 = 0.55;
/// Top / bottom edge strips (in px from the window edge) where a resting
/// pointer keeps the controls visible. They are deliberately thin, so a
/// pointer left on a control button does not stop the overlay from hiding.
const HOT_TOP: f32 = 64.0;
const HOT_BOTTOM: f32 = 36.0;

fn mode_limits(mode: Mode) -> (u32, u32, u32) {
    // (minimum, maximum, stepper step), in minutes.
    match mode {
        Mode::Focus => (1, FOCUS_MIN_MAX, 5),
        Mode::ShortBreak => (1, SHORT_MIN_MAX, 1),
        Mode::LongBreak => (1, LONG_MIN_MAX, 5),
    }
}

fn mode_presets(mode: Mode) -> &'static [u32] {
    match mode {
        Mode::Focus => &[15, 25, 45, 60, 90],
        Mode::ShortBreak => &[3, 5, 10, 15],
        Mode::LongBreak => &[10, 15, 20, 30],
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RingKind {
    /// Original thick ring with a soft halo and a tip marker.
    Classic,
    /// Thin, quiet ring with round caps and no halo.
    Thin,
    /// No ring: a hairline progress line under the mode caption.
    Line,
    /// Two flip-clock cards instead of the ring and the digits.
    Flip,
    /// Nothing but the digits (controls only as a fading overlay).
    Solo,
}

/// Resolved colours and drawing choices for one fullscreen style.
struct Look {
    bg_top: Color32,
    bg_bottom: Color32,
    text: Color32,
    secondary: Color32,
    muted: Color32,
    accent: Color32,
    progress: Color32,
    track: Color32,
    halo: Option<Color32>,
    panel: Color32,
    field: Color32,
    border: Color32,
    border_strong: Color32,
    primary_fill: Color32,
    primary_text: Color32,
    glow: Option<Color32>,
    button_fill: Color32,
    preset_sel_bg: Color32,
    preset_sel_border: Color32,
    /// Card colour of the Flip style's digits (unused by the other styles).
    flip_card: Color32,
    ring: RingKind,
    /// Light digits instead of bold ones.
    light_time: bool,
    /// Whether the style is dark overall (used by the shared stepper widget).
    dark: bool,
}

impl Look {
    fn new(style: FullscreenStyle, pal: &Palette, mode: Mode) -> Self {
        let mode_accent = theme::mode_accent(mode, pal.dark);
        let rgb = Color32::from_rgb;
        match style {
            FullscreenStyle::Classic => Look {
                bg_top: pal.bg,
                bg_bottom: pal.bg,
                text: pal.text,
                secondary: pal.text_secondary,
                muted: pal.text_muted,
                accent: mode_accent,
                progress: mode_accent,
                track: theme::mix(pal.bg, mode_accent, if pal.dark { 0.22 } else { 0.14 }),
                halo: Some(theme::mix(pal.bg, mode_accent, if pal.dark { 0.08 } else { 0.045 })),
                panel: pal.card,
                field: pal.card_alt,
                border: pal.border,
                border_strong: pal.border_strong,
                primary_fill: mode_accent,
                primary_text: Color32::WHITE,
                glow: Some(theme::with_alpha(mode_accent, if pal.dark { 0.30 } else { 0.34 })),
                button_fill: pal.card_alt,
                preset_sel_bg: theme::mix(pal.card, mode_accent, if pal.dark { 0.30 } else { 0.16 }),
                preset_sel_border: theme::mix(pal.border, mode_accent, 0.55),
                flip_card: Color32::TRANSPARENT,
                ring: RingKind::Classic,
                light_time: false,
                dark: pal.dark,
            },
            FullscreenStyle::Calm => {
                let accent = rgb(0x5C, 0x80, 0x76);
                let panel = rgb(0xF3, 0xEE, 0xE4);
                let border = rgb(0xDC, 0xD4, 0xC4);
                Look {
                    bg_top: rgb(0xF8, 0xF4, 0xED),
                    bg_bottom: rgb(0xEE, 0xE7, 0xDA),
                    text: rgb(0x3B, 0x49, 0x4A),
                    secondary: rgb(0x63, 0x73, 0x72),
                    muted: rgb(0x7E, 0x8C, 0x88),
                    accent,
                    progress: rgb(0x7F, 0x9F, 0x95),
                    track: theme::mix(rgb(0xF4, 0xEF, 0xE6), accent, 0.20),
                    halo: None,
                    panel,
                    field: rgb(0xEB, 0xE4, 0xD7),
                    border,
                    border_strong: rgb(0xC6, 0xBC, 0xA8),
                    primary_fill: rgb(0x62, 0x86, 0x7C),
                    primary_text: Color32::WHITE,
                    glow: None,
                    button_fill: rgb(0xEA, 0xE3, 0xD6),
                    preset_sel_bg: theme::mix(panel, accent, 0.20),
                    preset_sel_border: theme::mix(border, accent, 0.55),
                    flip_card: Color32::TRANSPARENT,
                    ring: RingKind::Thin,
                    light_time: true,
                    dark: false,
                }
            }
            FullscreenStyle::Night => {
                let accent = rgb(0x82, 0x99, 0xC4);
                let panel = rgb(0x11, 0x19, 0x27);
                let border = rgb(0x1E, 0x2A, 0x3E);
                Look {
                    bg_top: rgb(0x0B, 0x10, 0x1B),
                    bg_bottom: rgb(0x07, 0x0A, 0x12),
                    text: rgb(0xC8, 0xD3, 0xE5),
                    secondary: rgb(0x8D, 0x9B, 0xB3),
                    muted: rgb(0x63, 0x71, 0x8B),
                    accent,
                    progress: rgb(0x80, 0x98, 0xC4),
                    track: theme::mix(rgb(0x09, 0x0D, 0x16), accent, 0.16),
                    halo: None,
                    panel,
                    field: rgb(0x0D, 0x14, 0x20),
                    border,
                    border_strong: rgb(0x2C, 0x3B, 0x56),
                    primary_fill: rgb(0x4F, 0x6C, 0x9F),
                    primary_text: rgb(0xF2, 0xF6, 0xFC),
                    glow: None,
                    button_fill: rgb(0x11, 0x1A, 0x2A),
                    preset_sel_bg: theme::mix(panel, accent, 0.22),
                    preset_sel_border: theme::mix(border, accent, 0.55),
                    flip_card: Color32::TRANSPARENT,
                    ring: RingKind::Thin,
                    light_time: true,
                    dark: true,
                }
            }
            FullscreenStyle::Minimal => {
                let border = theme::mix(pal.bg, pal.text, if pal.dark { 0.14 } else { 0.10 });
                let accent = theme::mix(pal.text_secondary, pal.text, 0.30);
                let panel = theme::mix(pal.bg, pal.text, 0.04);
                Look {
                    bg_top: pal.bg,
                    bg_bottom: if pal.dark {
                        theme::mix(pal.bg, Color32::BLACK, 0.35)
                    } else {
                        theme::mix(pal.bg, pal.text, 0.035)
                    },
                    text: theme::mix(pal.text, pal.bg, 0.05),
                    secondary: pal.text_secondary,
                    muted: pal.text_muted,
                    accent,
                    progress: theme::mix(pal.text, pal.bg, 0.20),
                    track: theme::mix(pal.bg, pal.text, if pal.dark { 0.10 } else { 0.09 }),
                    halo: None,
                    panel,
                    field: theme::mix(pal.bg, pal.text, 0.05),
                    border,
                    border_strong: theme::mix(pal.bg, pal.text, 0.20),
                    primary_fill: pal.text,
                    primary_text: pal.bg,
                    glow: None,
                    button_fill: theme::mix(pal.bg, pal.text, 0.055),
                    preset_sel_bg: theme::mix(pal.bg, pal.text, 0.10),
                    preset_sel_border: theme::mix(border, accent, 0.55),
                    flip_card: Color32::TRANSPARENT,
                    ring: RingKind::Line,
                    light_time: true,
                    dark: pal.dark,
                }
            }
            FullscreenStyle::Flip => Look {
                bg_top: rgb(0x00, 0x00, 0x00),
                bg_bottom: rgb(0x00, 0x00, 0x00),
                text: rgb(0xAB, 0xAB, 0xAB),
                secondary: rgb(0x9C, 0x9C, 0x9C),
                muted: rgb(0x66, 0x66, 0x66),
                accent: rgb(0xB4, 0xB4, 0xB4),
                progress: rgb(0xAB, 0xAB, 0xAB),
                track: rgb(0x16, 0x16, 0x16),
                halo: None,
                panel: rgb(0x12, 0x12, 0x12),
                field: rgb(0x1D, 0x1D, 0x1D),
                border: rgb(0x26, 0x26, 0x26),
                border_strong: rgb(0x3C, 0x3C, 0x3C),
                primary_fill: rgb(0xF1, 0xF1, 0xF1),
                primary_text: rgb(0x10, 0x10, 0x10),
                glow: None,
                button_fill: rgb(0x1C, 0x1C, 0x1C),
                preset_sel_bg: rgb(0x2A, 0x2A, 0x2A),
                preset_sel_border: rgb(0x80, 0x80, 0x80),
                flip_card: rgb(0x1F, 0x1F, 0x1F),
                ring: RingKind::Flip,
                light_time: false,
                dark: true,
            },
            FullscreenStyle::TimeOnly => Look {
                bg_top: rgb(0x00, 0x00, 0x00),
                bg_bottom: rgb(0x00, 0x00, 0x00),
                text: rgb(0xF2, 0xF2, 0xF2),
                secondary: rgb(0xA6, 0xA6, 0xA6),
                muted: rgb(0x6B, 0x6B, 0x6B),
                accent: rgb(0xDA, 0xDA, 0xDA),
                progress: rgb(0xE6, 0xE6, 0xE6),
                track: rgb(0x22, 0x22, 0x22),
                halo: None,
                panel: rgb(0x10, 0x10, 0x10),
                field: rgb(0x1A, 0x1A, 0x1A),
                border: rgb(0x26, 0x26, 0x26),
                border_strong: rgb(0x3C, 0x3C, 0x3C),
                primary_fill: rgb(0xED, 0xED, 0xED),
                primary_text: rgb(0x0D, 0x0D, 0x0D),
                glow: None,
                button_fill: rgb(0x1C, 0x1C, 0x1C),
                preset_sel_bg: rgb(0x26, 0x26, 0x26),
                preset_sel_border: rgb(0x76, 0x76, 0x76),
                flip_card: Color32::TRANSPARENT,
                ring: RingKind::Solo,
                light_time: true,
                dark: true,
            },
        }
    }

    /// Palette handed to the shared stepper widget so it blends with the style.
    fn stepper_palette(&self, base: &Palette) -> Palette {
        Palette {
            dark: self.dark,
            bg: self.bg_bottom,
            sidebar: self.panel,
            card: self.panel,
            card_alt: self.field,
            border: self.border,
            border_strong: self.border_strong,
            text: self.text,
            text_secondary: self.secondary,
            text_muted: self.muted,
            shadow: base.shadow,
            danger: base.danger,
        }
    }
}

/// Paints the style background: a soft vertical gradient, or a flat fill when
/// both stops are equal (Classic, Flip, Time only).
fn paint_background(p: &Painter, full: Rect, look: &Look) {
    if look.bg_top == look.bg_bottom {
        p.rect_filled(full, CornerRadius::ZERO, look.bg_top);
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(full.left_top(), look.bg_top);
    mesh.colored_vertex(full.right_top(), look.bg_top);
    mesh.colored_vertex(full.right_bottom(), look.bg_bottom);
    mesh.colored_vertex(full.left_bottom(), look.bg_bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// Largest font (up to `base`) with which `text` fits into `max_w`.
fn fit_font(p: &Painter, text: &str, make: impl Fn(f32) -> FontId, base: f32, max_w: f32) -> FontId {
    let base = base.max(8.0);
    let w = measure(p, text, make(base));
    if w <= max_w || w <= 0.0 || max_w <= 0.0 {
        make(base)
    } else {
        make((base * max_w / w).max(8.0))
    }
}

/// Splits a clock text (`MM:SS` or `H:MM:SS`) into the two flip-card faces:
/// minutes (with hours when present) and seconds.
fn split_flip(text: &str) -> (String, String) {
    let parts: Vec<&str> = text.split(':').collect();
    match parts.as_slice() {
        [h, m, s] => (format!("{h}:{m}"), (*s).to_owned()),
        [m, s] => ((*m).to_owned(), (*s).to_owned()),
        _ => (text.to_owned(), String::new()),
    }
}

/// One flip-clock card: rounded dark card, big bold digits and a seam line
/// across the middle.
fn paint_flip_card(p: &Painter, rect: Rect, text: &str, fill: Color32, seam: Color32, digit: Color32) {
    let radius = CornerRadius::same((rect.height() * 0.075).clamp(8.0, 44.0) as u8);
    p.rect_filled(rect, radius, fill);
    // A whisper of shading on the lower leaf gives the card some depth.
    let lower = Rect::from_min_max(
        pos2(rect.left(), rect.center().y),
        pos2(rect.right(), rect.bottom()),
    );
    let lower_radius = CornerRadius {
        nw: 0,
        ne: 0,
        sw: radius.sw,
        se: radius.se,
    };
    p.rect_filled(lower, lower_radius, theme::mix(fill, Color32::BLACK, 0.16));
    let base = rect.height() * 0.80;
    let font = fit_font(p, text, theme::font_bold, base, rect.width() * 0.84);
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, digit);
    let seam_h = (rect.height() * 0.018).clamp(2.0, 8.0);
    p.rect_filled(
        Rect::from_min_size(
            pos2(rect.left(), rect.center().y - seam_h / 2.0),
            vec2(rect.width(), seam_h),
        ),
        CornerRadius::ZERO,
        seam,
    );
}

/// Two flip-clock cards (minutes / seconds) with the mode caption above.
#[allow(clippy::too_many_arguments)]
fn paint_flip_clock(
    p: &Painter,
    full: Rect,
    look: &Look,
    cx: f32,
    zone_top: f32,
    zone_bottom: f32,
    time_text: &str,
    caption: &str,
    caption_alpha: f32,
) {
    // The mode caption belongs to the chrome: it fades with the controls so
    // that only the two cards remain while a session runs.
    p.text(
        pos2(cx, zone_top + 9.0),
        Align2::CENTER_CENTER,
        caption,
        theme::font_semibold(12.0),
        theme::with_alpha(look.accent, caption_alpha),
    );
    let top = zone_top + 26.0;
    let bottom = zone_bottom - 2.0;
    let avail_h = (bottom - top).max(80.0);
    let mut card_h = avail_h;
    let mut card_w = card_h * 1.07;
    let max_total = (full.width() * 0.86).max(200.0);
    let total = 2.0 * card_w + card_w * 0.085;
    if total > max_total {
        let k = max_total / total;
        card_w *= k;
        card_h *= k;
    }
    let gap = card_w * 0.085;
    let cy = (top + bottom) / 2.0;
    let left = Rect::from_center_size(pos2(cx - gap / 2.0 - card_w / 2.0, cy), vec2(card_w, card_h));
    let right = Rect::from_center_size(pos2(cx + gap / 2.0 + card_w / 2.0, cy), vec2(card_w, card_h));
    let (min_text, sec_text) = split_flip(time_text);
    paint_flip_card(p, left, &min_text, look.flip_card, look.bg_top, look.text);
    paint_flip_card(p, right, &sec_text, look.flip_card, look.bg_top, look.text);
}

/// Opacity of the active-session controls for a given time since the last
/// activity: fully visible for [`OVERLAY_HOLD`] seconds, then a linear fade
/// over [`OVERLAY_FADE`] seconds down to zero.
fn overlay_opacity(age: f32) -> f32 {
    let raw: f32 = 1.0 - (age - OVERLAY_HOLD) / OVERLAY_FADE;
    raw.clamp(0.0, 1.0)
}

/// Whether a pointer resting at `y` is in the thin top / bottom edge strip
/// that keeps the controls visible (so they do not hide while being aimed at).
fn in_hot_zone(y: f32, top: f32, bottom: f32) -> bool {
    y < top + HOT_TOP || y > bottom - HOT_BOTTOM
}

/// Click guard for the auto-hiding controls. Returns `(swallow, live)`:
/// `live` tells whether the controls may react to the pointer this frame, and
/// `swallow` is the guard state to carry to the next frame.
///
/// A press that begins while the controls are not live (hidden, or still
/// fading out) is a *wake-up click*: the whole click — press, hold and
/// release, even when they land on different frames — belongs to the overlay
/// and only brings the controls back. The guard is released after a frame
/// without any press, click or held button, so the next click works normally.
fn wake_click_state(
    prev_live: bool,
    swallow: bool,
    pressed: bool,
    clicked: bool,
    down: bool,
) -> (bool, bool) {
    let live = prev_live && !swallow;
    let busy = pressed || clicked || down;
    let next = if busy {
        swallow || (!prev_live && pressed)
    } else {
        false
    };
    (next, live)
}

/// Auto-hide state of the fullscreen chrome while a session is active: fully
/// visible while the pointer moves, a click arrives, or the pointer rests in
/// the top / bottom edge strip, then fades out after [`OVERLAY_HOLD`] seconds.
///
/// Returns `(opacity, live)` where `live` is true only when the chrome was
/// already visible at the start of this frame and no wake-up click is in
/// progress (see [`wake_click_state`]).
fn overlay_reveal(ctx: &Context, ui: &Ui, full: Rect) -> (f32, bool) {
    let last_key = id("fs_overlay_last");
    let prev_key = id("fs_overlay_prev");
    let swallow_key = id("fs_overlay_swallow");
    let now = ctx.input(|i| i.time);
    let (moved, pos) = ctx.input(|i| {
        let moved =
            i.pointer.delta() != Vec2::ZERO || i.pointer.any_click() || i.pointer.any_pressed();
        (moved, i.pointer.hover_pos())
    });
    let in_hot = pos
        .map(|q| in_hot_zone(q.y, full.top(), full.bottom()))
        .unwrap_or(false);
    let last: f64 = ui
        .data(|d| d.get_temp::<f64>(last_key))
        .unwrap_or(f64::NEG_INFINITY);
    let last = if moved || in_hot { now } else { last };
    if moved || in_hot {
        ui.data_mut(|d| d.insert_temp(last_key, now));
    }
    let age = (now - last) as f32;
    if age < OVERLAY_HOLD + OVERLAY_FADE {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
    let opacity = overlay_opacity(age);
    let prev: f32 = ui.data(|d| d.get_temp::<f32>(prev_key)).unwrap_or(1.0);
    ui.data_mut(|d| d.insert_temp(prev_key, opacity));
    let swallow: bool = ui
        .data(|d| d.get_temp::<bool>(swallow_key))
        .unwrap_or(false);
    let (pressed, clicked, down) = ctx.input(|i| {
        (
            i.pointer.any_pressed(),
            i.pointer.any_click(),
            i.pointer.any_down(),
        )
    });
    let (swallow, live) = wake_click_state(prev > 0.25, swallow, pressed, clicked, down);
    ui.data_mut(|d| d.insert_temp(swallow_key, swallow));
    (opacity, live)
}

/// Standard controls (round reset / skip buttons and the big pill button) for
/// every style except Flip. Returns `true` when a button was clicked and the
/// caller should stop drawing this frame.
#[allow(clippy::too_many_arguments)]
fn standard_controls(
    app: &mut FocusTodoApp,
    ui: &Ui,
    p: &Painter,
    ctx: &Context,
    look: &Look,
    cx: f32,
    btn_cy: f32,
    active: bool,
    alpha: f32,
    live: bool,
) -> bool {
    let accent = look.accent;
    let can_save =
        app.timer.mode == Mode::Focus && app.timer.count_up && app.timer.count_up_minutes() >= 1;
    let edged = look.ring != RingKind::Classic;

    // Reset / Stop & save
    let reset_c = pos2(cx - 148.0, btn_cy);
    let reset_rect = Rect::from_center_size(reset_c, vec2(56.0, 56.0));
    let reset_resp: Option<Response> = if live {
        Some(
            ui.interact(reset_rect, id("fs_reset"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if can_save {
                    format!("Stop and save {} min of focus  ·  R", app.timer.count_up_minutes())
                } else {
                    "Reset timer  ·  R".to_owned()
                }),
        )
    } else {
        None
    };
    let rh = reset_resp
        .as_ref()
        .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
        .unwrap_or(0.0);
    let reset_fill = theme::mix(look.button_fill, accent, 0.16 * rh);
    p.circle_filled(reset_c, 27.0, theme::with_alpha(reset_fill, alpha));
    if edged {
        p.circle_stroke(
            reset_c,
            27.0,
            Stroke::new(1.0, theme::with_alpha(theme::mix(look.border, accent, 0.55 * rh), alpha)),
        );
    }
    icons::draw(
        p,
        if can_save { Icon::Stop } else { Icon::Reset },
        Rect::from_center_size(reset_c, vec2(18.0, 18.0)),
        theme::with_alpha(theme::mix(look.secondary, accent, rh), alpha),
        1.9,
        theme::with_alpha(reset_fill, alpha),
    );
    if reset_resp.as_ref().is_some_and(|r| r.clicked()) {
        app.reset_timer();
        return true;
    }

    // Skip
    let skip_c = pos2(cx + 148.0, btn_cy);
    let skip_rect = Rect::from_center_size(skip_c, vec2(56.0, 56.0));
    let skip_resp: Option<Response> = if live {
        Some(
            ui.interact(skip_rect, id("fs_skip"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Skip session  ·  S"),
        )
    } else {
        None
    };
    let skh = skip_resp
        .as_ref()
        .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
        .unwrap_or(0.0);
    let skip_fill = theme::mix(look.button_fill, accent, 0.16 * skh);
    p.circle_filled(skip_c, 27.0, theme::with_alpha(skip_fill, alpha));
    if edged {
        p.circle_stroke(
            skip_c,
            27.0,
            Stroke::new(1.0, theme::with_alpha(theme::mix(look.border, accent, 0.55 * skh), alpha)),
        );
    }
    icons::draw(
        p,
        Icon::Skip,
        Rect::from_center_size(skip_c, vec2(17.0, 17.0)),
        theme::with_alpha(theme::mix(look.secondary, accent, skh), alpha),
        1.9,
        theme::with_alpha(skip_fill, alpha),
    );
    if skip_resp.as_ref().is_some_and(|r| r.clicked()) {
        app.skip_session();
        return true;
    }

    // Primary start / pause
    let primary = Rect::from_center_size(pos2(cx, btn_cy), vec2(204.0, 56.0));
    let pr_resp: Option<Response> = if live {
        Some(
            ui.interact(primary, id("fs_primary"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Start / pause  ·  Space"),
        )
    } else {
        None
    };
    let ph = pr_resp
        .as_ref()
        .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
        .unwrap_or(0.0);
    let mut pfill = look.primary_fill;
    if ph > 0.0 {
        pfill = theme::mix(pfill, Color32::WHITE, 0.12 * ph);
    }
    if pr_resp.as_ref().is_some_and(|r| r.is_pointer_button_down_on()) {
        pfill = theme::mix(pfill, Color32::BLACK, 0.10);
    }
    if let Some(glow_color) = look.glow {
        let glow = Shadow {
            offset: [0, 10],
            blur: 26,
            spread: 0,
            color: glow_color,
        };
        p.add(glow.as_shape(primary, CornerRadius::same(28)));
    }
    p.rect_filled(primary, CornerRadius::same(28), theme::with_alpha(pfill, alpha));
    let (label, icon) = if app.timer.running {
        ("Pause", Icon::Pause)
    } else if active {
        ("Resume", Icon::Play)
    } else {
        ("Start", Icon::Play)
    };
    super::icon_text_centered(
        p,
        cx,
        btn_cy,
        icon,
        label,
        theme::font_semibold(16.5),
        theme::with_alpha(look.primary_text, alpha),
        18.0,
        9.0,
        theme::with_alpha(pfill, alpha),
    );
    if pr_resp.as_ref().is_some_and(|r| r.clicked()) {
        app.toggle_timer();
        return true;
    }
    false
}

/// Flip style controls: round white icon buttons (reset, play / pause, skip,
/// ✕ exit) like a flip-clock app. They fade with `alpha` and only react to
/// clicks while `live` (the auto-hide overlay is visible). Returns `true`
/// when a button was clicked.
#[allow(clippy::too_many_arguments)]
fn flip_controls(
    app: &mut FocusTodoApp,
    ui: &Ui,
    p: &Painter,
    ctx: &Context,
    cx: f32,
    btn_cy: f32,
    active: bool,
    alpha: f32,
    live: bool,
) -> bool {
    let can_save =
        app.timer.mode == Mode::Focus && app.timer.count_up && app.timer.count_up_minutes() >= 1;
    let (play_icon, play_tip) = if app.timer.running {
        (Icon::Pause, "Pause  ·  Space")
    } else if active {
        (Icon::Play, "Resume  ·  Space")
    } else {
        (Icon::Play, "Start  ·  Space")
    };
    let reset_tip = if can_save {
        format!("Stop and save {} min of focus  ·  R", app.timer.count_up_minutes())
    } else {
        "Reset timer  ·  R".to_owned()
    };
    // (x offset from cx, radius, id, icon, icon size, icon stroke, tooltip)
    let buttons: [(f32, f32, Id, Icon, f32, f32, String); 4] = [
        (
            -126.0,
            28.0,
            id("fs_reset"),
            if can_save { Icon::Stop } else { Icon::Reset },
            20.0,
            2.2,
            reset_tip,
        ),
        (-42.0, 34.0, id("fs_primary"), play_icon, 26.0, 2.2, play_tip.to_owned()),
        (42.0, 28.0, id("fs_skip"), Icon::Skip, 20.0, 2.2, "Skip session  ·  S".to_owned()),
        (126.0, 28.0, id("fs_exit"), Icon::Close, 18.0, 2.6, "Exit fullscreen  ·  Esc".to_owned()),
    ];
    let mut clicked: Option<Id> = None;
    for (dx, r, bid, icon, isz, isw, tip) in buttons {
        let c = pos2(cx + dx, btn_cy);
        let rect = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
        let resp: Option<Response> = if live {
            Some(
                ui.interact(rect, bid, Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip),
            )
        } else {
            None
        };
        let h = resp
            .as_ref()
            .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
            .unwrap_or(0.0);
        let mut fill = theme::mix(Color32::from_rgb(0xE9, 0xE9, 0xE9), Color32::WHITE, h);
        if resp.as_ref().is_some_and(|r| r.is_pointer_button_down_on()) {
            fill = Color32::from_rgb(0xD2, 0xD2, 0xD2);
        }
        p.circle_filled(c, r, theme::with_alpha(fill, alpha));
        icons::draw(
            p,
            icon,
            Rect::from_center_size(c, vec2(isz, isz)),
            theme::with_alpha(Color32::from_rgb(0x1B, 0x1B, 0x1B), alpha),
            isw,
            theme::with_alpha(fill, alpha),
        );
        if resp.as_ref().is_some_and(|r| r.clicked()) {
            clicked = Some(bid);
        }
    }
    match clicked {
        Some(b) if b == id("fs_reset") => {
            app.reset_timer();
            true
        }
        Some(b) if b == id("fs_primary") => {
            app.toggle_timer();
            true
        }
        Some(b) if b == id("fs_skip") => {
            app.skip_session();
            true
        }
        Some(b) if b == id("fs_exit") => {
            app.exit_fullscreen(ctx);
            true
        }
        _ => false,
    }
}

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, full: Rect, pal: &Palette) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let mut mode = app.timer.mode;
    let style = app.data.settings.fullscreen_style();
    let look = Look::new(style, pal, mode);
    let count_up = app.timer.count_up;
    let active = app.timer.started();
    let cx = full.center().x;
    // Auto-hide in every style while a session runs (or is paused), unless the
    // user turned it off in Settings → Appearance.
    let overlay_active = active && app.data.settings.fullscreen_autohide;

    paint_background(&p, full, &look);

    let (chrome_alpha, chrome_live) = if overlay_active {
        overlay_reveal(&ctx, ui, full)
    } else {
        // Not auto-hiding: keep the hold timer fresh so a session started from
        // here gets the full visible period before the controls first fade.
        let now = ctx.input(|i| i.time);
        ui.data_mut(|d| {
            d.insert_temp(id("fs_overlay_last"), now);
            d.insert_temp(id("fs_overlay_prev"), 1.0_f32);
            d.insert_temp(id("fs_overlay_swallow"), false);
        });
        (1.0, true)
    };
    let chrome_visible = chrome_alpha > 0.02;

    // ----- Top bar: brand, transient toast, style + exit buttons ----------
    if chrome_visible {
        let a = chrome_alpha;
        icons::draw_tomato_alpha(&p, pos2(full.left() + 40.0, full.top() + 36.0), 12.0, a);
        p.text(
            pos2(full.left() + 62.0, full.top() + 36.0),
            Align2::LEFT_CENTER,
            "Rust-To-Do",
            theme::font_bold(16.0),
            theme::with_alpha(look.secondary, a),
        );

        if let Some(toast) = &app.toast {
            let tint = if look.ring == RingKind::Classic {
                theme::mode_accent(toast.mode, pal.dark)
            } else {
                look.accent
            };
            let line = format!("{}  ·  {}", toast.title, toast.body);
            let max_w = (full.width() - 640.0).max(180.0);
            let font = theme::font_medium(13.0);
            let text = truncate(&p, &line, font.clone(), max_w);
            let tw = measure(&p, &text, font.clone());
            let x0 = cx - tw / 2.0;
            p.circle_filled(pos2(x0 - 12.0, full.top() + 36.0), 4.0, theme::with_alpha(tint, a));
            p.text(
                pos2(x0, full.top() + 36.0),
                Align2::LEFT_CENTER,
                text,
                font,
                theme::with_alpha(look.text, a),
            );
        }

        let exit_label = "Exit fullscreen";
        let exit_hint = "Esc";
        let lf = theme::font_semibold(13.0);
        let hf = theme::font_regular(11.5);
        let lw = measure(&p, exit_label, lf.clone());
        let hw = measure(&p, exit_hint, hf.clone());
        let pill_w = 16.0 + lw + 10.0 + hw + 16.0;
        let exit_rect = Rect::from_min_size(
            pos2(full.right() - 24.0 - pill_w, full.top() + 18.0),
            vec2(pill_w, 36.0),
        );
        let exit_resp: Option<Response> = if chrome_live {
            Some(
                ui.interact(exit_rect, id("fs_exit"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand),
            )
        } else {
            None
        };
        let eh = exit_resp
            .as_ref()
            .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
            .unwrap_or(0.0);
        p.rect_filled(
            exit_rect,
            CornerRadius::same(18),
            theme::with_alpha(theme::mix(look.panel, look.text, 0.05 + 0.05 * eh), a),
        );
        p.rect_stroke(
            exit_rect,
            CornerRadius::same(18),
            Stroke::new(
                1.0,
                theme::with_alpha(theme::mix(look.border, look.border_strong, eh), a),
            ),
            StrokeKind::Inside,
        );
        p.text(
            pos2(exit_rect.left() + 16.0, exit_rect.center().y),
            Align2::LEFT_CENTER,
            exit_label,
            lf,
            theme::with_alpha(theme::mix(look.secondary, look.text, eh), a),
        );
        p.text(
            pos2(exit_rect.right() - 16.0, exit_rect.center().y + 0.5),
            Align2::RIGHT_CENTER,
            exit_hint,
            hf,
            theme::with_alpha(look.muted, a),
        );
        if exit_resp.as_ref().is_some_and(|r| r.clicked()) {
            app.exit_fullscreen(&ctx);
            return;
        }

        // Style pill (left of Exit): click or press T to cycle through the styles.
        let style_font = theme::font_semibold(13.0);
        let style_label = format!("Style · {}", style.label());
        let style_pill_w = 16.0 + measure(&p, &style_label, style_font.clone()) + 16.0;
        let style_rect = Rect::from_min_size(
            pos2(exit_rect.left() - 10.0 - style_pill_w, full.top() + 18.0),
            vec2(style_pill_w, 36.0),
        );
        let style_resp: Option<Response> = if chrome_live {
            Some(
                ui.interact(style_rect, id("fs_style"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Fullscreen style · click or press T to switch"),
            )
        } else {
            None
        };
        let sh_style = style_resp
            .as_ref()
            .map(|r| ctx.animate_bool_with_time(r.id.with("h"), r.hovered(), 0.1))
            .unwrap_or(0.0);
        p.rect_filled(
            style_rect,
            CornerRadius::same(18),
            theme::with_alpha(theme::mix(look.panel, look.text, 0.05 + 0.05 * sh_style), a),
        );
        p.rect_stroke(
            style_rect,
            CornerRadius::same(18),
            Stroke::new(
                1.0,
                theme::with_alpha(theme::mix(look.border, look.border_strong, sh_style), a),
            ),
            StrokeKind::Inside,
        );
        p.text(
            style_rect.center(),
            Align2::CENTER_CENTER,
            style_label,
            style_font,
            theme::with_alpha(theme::mix(look.secondary, look.text, sh_style), a),
        );
        if style_resp.as_ref().is_some_and(|r| r.clicked()) {
            app.cycle_fullscreen_style();
        }
    }

    // ----- Geometry ---------------------------------------------------------
    let setup_h = if active { 0.0 } else { SETUP_H };
    let zone_top = full.top() + TOP_H;
    let zone_bottom = full.bottom() - 22.0 - setup_h - CONTROLS_H;
    let zone_h = (zone_bottom - zone_top).max(180.0);
    let d = (zone_h - 14.0).clamp(160.0, 600.0).min((full.width() * 0.62).max(160.0));
    let ring_r = d / 2.0 - 10.0;
    let sw = (d * 0.036).clamp(8.0, 18.0);
    let center = pos2(cx, zone_top + zone_h / 2.0);
    let time_text = app.timer.time_text();
    let caption = match mode {
        Mode::Focus if count_up => "FOCUS · COUNT UP",
        Mode::Focus => "FOCUS",
        Mode::ShortBreak => "SHORT BREAK",
        Mode::LongBreak => "LONG BREAK",
    };

    // ----- Ring (Classic / Thin) or nothing (Line, Flip, Solo) --------------
    match look.ring {
        RingKind::Classic => {
            p.circle_filled(
                center,
                (ring_r - sw / 2.0 + 1.0).max(0.0),
                look.halo.unwrap_or(look.bg_top),
            );
            p.circle_stroke(center, ring_r, Stroke::new(sw, look.track));

            if count_up {
                // No end to count down to: a slowly orbiting arc shows the session is
                // alive and open-ended.
                let sweep = 1.35_f32;
                let start = if app.timer.running {
                    let t = ctx.input(|i| i.time) as f32;
                    (t * 0.9) % TAU
                } else {
                    -FRAC_PI_2 - sweep / 2.0
                };
                let steps = 36;
                let pts: Vec<_> = (0..=steps)
                    .map(|i| {
                        let a = start + sweep * (i as f32 / steps as f32);
                        pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin())
                    })
                    .collect();
                p.line(pts, Stroke::new(sw, look.progress));
                for a in [start, start + sweep] {
                    let c = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
                    p.circle_filled(c, sw / 2.0, look.progress);
                }
            } else {
                let frac = app.timer.fraction();
                if frac > 0.9995 {
                    p.circle_stroke(center, ring_r, Stroke::new(sw, look.progress));
                } else if frac > 0.0008 {
                    let sweep = frac * TAU;
                    let steps = ((sweep / (TAU / 180.0)).ceil() as usize).clamp(2, 180);
                    let mut pts = Vec::with_capacity(steps + 1);
                    for i in 0..=steps {
                        let a = -FRAC_PI_2 + sweep * (i as f32 / steps as f32);
                        pts.push(pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin()));
                    }
                    p.line(pts, Stroke::new(sw, look.progress));
                    p.circle_filled(pos2(center.x, center.y - ring_r), sw / 2.0, look.progress);
                    let a = -FRAC_PI_2 + sweep;
                    let tip = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
                    p.circle_filled(tip, sw / 2.0 + 2.5, look.progress);
                    p.circle_filled(tip, 3.6, look.bg_top);
                }
            }
        }
        RingKind::Thin => {
            // A quiet hairline ring: dim track, soft arc with round ends, no halo.
            let thin = (d * 0.010).clamp(3.0, 6.0);
            p.circle_stroke(center, ring_r, Stroke::new((thin * 0.75).max(2.0), look.track));
            if count_up {
                let sweep = 0.95_f32;
                let start = if app.timer.running {
                    let t = ctx.input(|i| i.time) as f32;
                    -FRAC_PI_2 + (t * 0.55) % TAU
                } else {
                    -FRAC_PI_2 - sweep / 2.0
                };
                let steps = 28;
                let pts: Vec<_> = (0..=steps)
                    .map(|i| {
                        let a = start + sweep * (i as f32 / steps as f32);
                        pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin())
                    })
                    .collect();
                p.line(pts, Stroke::new(thin, look.progress));
                for a in [start, start + sweep] {
                    let c = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
                    p.circle_filled(c, thin / 2.0, look.progress);
                }
            } else {
                let frac = app.timer.fraction();
                if frac > 0.9995 {
                    p.circle_stroke(center, ring_r, Stroke::new(thin, look.progress));
                } else if frac > 0.0008 {
                    let sweep = frac * TAU;
                    let steps = ((sweep / (TAU / 180.0)).ceil() as usize).clamp(2, 180);
                    let mut pts = Vec::with_capacity(steps + 1);
                    for i in 0..=steps {
                        let a = -FRAC_PI_2 + sweep * (i as f32 / steps as f32);
                        pts.push(pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin()));
                    }
                    p.line(pts, Stroke::new(thin, look.progress));
                    let a = -FRAC_PI_2 + sweep;
                    let tip = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
                    p.circle_filled(tip, thin / 2.0, look.progress);
                }
            }
        }
        RingKind::Line | RingKind::Flip | RingKind::Solo => {}
    }

    // ----- Time + mode (only these stay visible while the timer runs) ------
    if look.ring == RingKind::Flip {
        // Flip clock: two cards (minutes / seconds) with the mode caption above.
        paint_flip_clock(
            &p,
            full,
            &look,
            cx,
            zone_top,
            zone_bottom,
            &time_text,
            caption,
            chrome_alpha,
        );
    } else if look.ring == RingKind::Solo {
        // Time only: the digits alone, in the middle of the window while a
        // session runs and in the middle of the clock zone while idle.
        let (base, at) = if active {
            (
                (full.height() * 0.40).clamp(48.0, 460.0),
                pos2(cx, full.center().y - full.height() * 0.01),
            )
        } else {
            ((d * 0.30).clamp(44.0, 240.0), pos2(cx, center.y - d * 0.02))
        };
        let font = fit_font(&p, &time_text, theme::font_light, base, full.width() * 0.84);
        p.text(at, Align2::CENTER_CENTER, time_text, font, look.text);
    } else {
        let time_size = if look.light_time {
            let k = if time_text.chars().count() > 5 { 0.20 } else { 0.265 };
            (d * k).clamp(44.0, 176.0)
        } else {
            let k = if time_text.chars().count() > 5 { 0.185 } else { 0.24 };
            (d * k).clamp(36.0, 150.0)
        };
        let time_font = if look.light_time {
            theme::font_light(time_size)
        } else {
            theme::font_bold(time_size)
        };
        p.text(
            pos2(cx, center.y - d * 0.035),
            Align2::CENTER_CENTER,
            &time_text,
            time_font,
            look.text,
        );
        let caption_y = center.y + (d * 0.20).clamp(26.0, 84.0);
        let (caption_font, caption_size) = if look.light_time {
            let size = (d * 0.030).clamp(11.5, 16.0);
            (theme::font_medium(size), size)
        } else {
            let size = (d * 0.036).clamp(11.0, 19.0);
            (theme::font_semibold(size), size)
        };
        let _ = caption_size;
        p.text(
            pos2(cx, caption_y),
            Align2::CENTER_CENTER,
            caption,
            caption_font,
            look.accent,
        );

        // Minimal style: a hairline progress line replaces the ring.
        if look.ring == RingKind::Line {
            let bar_w = (d * 0.62).clamp(180.0, 300.0);
            let bar_h = 3.0;
            let bar_cy = caption_y + 26.0;
            let track_rect = Rect::from_center_size(pos2(cx, bar_cy), vec2(bar_w, bar_h));
            p.rect_filled(track_rect, CornerRadius::same(2), look.track);
            if count_up {
                // Open-ended: a short segment drifts slowly left and right while
                // running, and rests in the middle when idle or paused.
                let seg_w = bar_w * 0.26;
                let left = if app.timer.running {
                    let t = ctx.input(|i| i.time) as f32;
                    let phase = (t * 0.16).rem_euclid(1.0);
                    let tri = 1.0 - (2.0 * phase - 1.0).abs();
                    let smooth = tri * tri * (3.0 - 2.0 * tri);
                    (bar_w - seg_w) * smooth
                } else {
                    (bar_w - seg_w) / 2.0
                };
                let fill_rect = Rect::from_min_size(
                    pos2(track_rect.left() + left, bar_cy - bar_h / 2.0),
                    vec2(seg_w, bar_h),
                );
                p.rect_filled(fill_rect, CornerRadius::same(2), look.progress);
            } else {
                let frac = app.timer.fraction();
                if frac > 0.0008 {
                    let w = (bar_w * frac).clamp(bar_h, bar_w);
                    let fill_rect = Rect::from_min_size(
                        pos2(track_rect.left(), bar_cy - bar_h / 2.0),
                        vec2(w, bar_h),
                    );
                    p.rect_filled(fill_rect, CornerRadius::same(2), look.progress);
                }
            }
        }
    }

    // ----- Status, controls and key hints (auto-hiding while active) -------
    if chrome_visible {
        let a = chrome_alpha;
        let minutes = app.data.settings.mode_minutes(mode);
        let status = if app.timer.running {
            if count_up {
                let m = app.timer.count_up_minutes();
                if m == 0 {
                    "Counting up · no limit".to_owned()
                } else {
                    format!("Counting up · no limit · {m} min so far")
                }
            } else {
                let secs = app.timer.remaining.max(0.0).ceil() as i64;
                let end = Local::now() + chrono::Duration::seconds(secs);
                format!("Ends at {}", end.format("%H:%M"))
            }
        } else if active {
            if count_up {
                format!("Paused · {} elapsed", app.timer.time_text())
            } else {
                format!("Paused · {} left", app.timer.time_text())
            }
        } else if count_up {
            "Count up from 00:00 — no limit, stop whenever you like".to_owned()
        } else {
            format!("{minutes} min countdown — ready when you are")
        };
        let status_y = zone_bottom + 14.0;
        p.text(
            pos2(cx, status_y),
            Align2::CENTER_CENTER,
            truncate(&p, &status, theme::font_medium(15.0), full.width() - 80.0),
            theme::font_medium(15.0),
            theme::with_alpha(if active { look.secondary } else { look.muted }, a),
        );

        let btn_cy = zone_bottom + 76.0;
        let stop = if look.ring == RingKind::Flip {
            flip_controls(app, ui, &p, &ctx, cx, btn_cy, active, a, chrome_live)
        } else {
            standard_controls(app, ui, &p, &ctx, &look, cx, btn_cy, active, a, chrome_live)
        };
        if stop {
            return;
        }

        // Keyboard hints
        let can_save =
            mode == Mode::Focus && count_up && app.timer.count_up_minutes() >= 1;
        let reset_hint = if can_save { "R  stop & save" } else { "R  reset" };
        let hint = if active {
            format!("Space  start / pause     ·     {reset_hint}     ·     S  skip     ·     T  style     ·     Esc  exit fullscreen")
        } else {
            format!("Space  start     ·     {reset_hint}     ·     S  skip     ·     T  style     ·     Esc  exit fullscreen")
        };
        p.text(
            pos2(cx, zone_bottom + 124.0),
            Align2::CENTER_CENTER,
            hint,
            theme::font_regular(12.0),
            theme::with_alpha(look.muted, a),
        );
    }

    // ----- Setup rows (idle only): mode, duration, countdown / count-up ----
    if active {
        return;
    }
    let setup_top = full.bottom() - 22.0 - SETUP_H;

    // Row A: mode selector chips
    let chip_h = 38.0;
    let chip_gap = 10.0;
    let chip_font = theme::font_semibold(13.5);
    let modes = [Mode::Focus, Mode::ShortBreak, Mode::LongBreak];
    let chip_ws: Vec<f32> = modes
        .iter()
        .map(|m| measure(&p, m.label(), chip_font.clone()) + 44.0)
        .collect();
    let total = chip_ws.iter().sum::<f32>() + chip_gap * (modes.len() as f32 - 1.0);
    let mut x = cx - total / 2.0;
    for (i, m) in modes.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, setup_top), vec2(chip_ws[i], chip_h));
        let resp = ui
            .interact(r, id(("fs_mode", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = *m == mode;
        let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered() && !selected, 0.1);
        let (fill, fg) = if selected {
            (look.primary_fill, look.primary_text)
        } else {
            (
                theme::mix(look.panel, look.text, 0.05 + 0.07 * hov),
                theme::mix(look.secondary, look.text, hov),
            )
        };
        p.rect_filled(r, CornerRadius::same(19), fill);
        if !selected {
            p.rect_stroke(
                r,
                CornerRadius::same(19),
                Stroke::new(1.0, theme::mix(look.border, look.border_strong, hov)),
                StrokeKind::Inside,
            );
        }
        p.text(r.center(), Align2::CENTER_CENTER, m.label(), chip_font.clone(), fg);
        if resp.clicked() && !selected {
            app.switch_mode(*m);
            mode = app.timer.mode;
        }
        x += chip_ws[i] + chip_gap;
    }

    // Row B: duration stepper + quick presets
    let row_b_y = setup_top + 50.0;
    let row_h = 40.0;
    let (min, max, step) = mode_limits(mode);
    let value = app.data.settings.mode_minutes(mode);
    let presets = mode_presets(mode);
    let step_w = 150.0;
    let preset_font = theme::font_semibold(12.5);
    let preset_ws: Vec<f32> = presets
        .iter()
        .map(|v| measure(&p, &format!("{v} min"), preset_font.clone()) + 26.0)
        .collect();
    let preset_gap = 8.0;
    let gap_b = 14.0;
    let total_b = step_w
        + gap_b
        + preset_ws.iter().sum::<f32>()
        + preset_gap * (presets.len() as f32 - 1.0);
    let bx0 = cx - total_b / 2.0;
    let step_rect = Rect::from_min_size(pos2(bx0, row_b_y + (row_h - 40.0) / 2.0), vec2(step_w, 40.0));
    let step_pal = look.stepper_palette(pal);
    let (dec, inc) = stepper(
        ui,
        step_rect,
        id("fs_duration"),
        value,
        "min",
        value > min,
        value < max,
        look.accent,
        &step_pal,
    );
    if dec || inc {
        let target = app.data.settings.mode_minutes_mut(mode);
        *target = if dec {
            value.saturating_sub(step).max(min)
        } else {
            (value + step).min(max)
        };
        app.settings_changed();
    }
    let value_now = app.data.settings.mode_minutes(mode);
    let mut px = bx0 + step_w + gap_b;
    for (i, preset) in presets.iter().enumerate() {
        let r = Rect::from_min_size(pos2(px, row_b_y + 3.0), vec2(preset_ws[i], 34.0));
        let resp = ui
            .interact(r, id(("fs_preset", mode as u8, i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = *preset == value_now;
        let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered() && !selected, 0.1);
        let fill = if selected {
            look.preset_sel_bg
        } else {
            theme::mix(look.panel, look.text, 0.05 + 0.06 * hov)
        };
        let fg = if selected {
            look.accent
        } else {
            theme::mix(look.secondary, look.text, hov)
        };
        p.rect_filled(r, CornerRadius::same(17), fill);
        p.rect_stroke(
            r,
            CornerRadius::same(17),
            Stroke::new(
                1.0,
                if selected {
                    look.preset_sel_border
                } else {
                    theme::mix(look.border, look.border_strong, hov)
                },
            ),
            StrokeKind::Inside,
        );
        p.text(r.center(), Align2::CENTER_CENTER, format!("{preset} min"), preset_font.clone(), fg);
        if resp.clicked() && !selected {
            *app.data.settings.mode_minutes_mut(mode) = *preset;
            app.settings_changed();
        }
        px += preset_ws[i] + preset_gap;
    }

    // Row C: countdown vs count-up (focus), or an explanatory note for breaks
    let row_c_y = setup_top + 100.0;
    if mode == Mode::Focus {
        let seg_w = 300.0;
        let seg_h = 40.0;
        let seg = Rect::from_center_size(pos2(cx, row_c_y + seg_h / 2.0), vec2(seg_w, seg_h));
        p.rect_filled(seg, CornerRadius::same(13), look.panel);
        p.rect_stroke(
            seg,
            CornerRadius::same(13),
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        let options = [(false, "Countdown"), (true, "Count up  ∞")];
        let inner_w = (seg_w - 8.0) / 2.0;
        for (i, (opt_count_up, text)) in options.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(seg.left() + 4.0 + i as f32 * inner_w, seg.top() + 4.0),
                vec2(inner_w, seg_h - 8.0),
            );
            let resp = ui
                .interact(r, id(("fs_interval", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let selected = app.data.settings.count_up_focus == *opt_count_up;
            let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered() && !selected, 0.1);
            let fill = if selected {
                look.primary_fill
            } else {
                theme::mix(look.panel, look.text, 0.05 + 0.07 * hov)
            };
            p.rect_filled(r, CornerRadius::same(10), fill);
            let fg = if selected {
                look.primary_text
            } else {
                theme::mix(look.secondary, look.text, hov)
            };
            p.text(r.center(), Align2::CENTER_CENTER, *text, theme::font_semibold(13.0), fg);
            if resp.clicked() && !selected {
                app.data.settings.count_up_focus = *opt_count_up;
                app.settings_changed();
            }
        }
    } else {
        p.text(
            pos2(cx, row_c_y + 20.0),
            Align2::CENTER_CENTER,
            "Breaks always count down — pick how long to rest above.",
            theme::font_regular(12.5),
            look.muted,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        OVERLAY_FADE, OVERLAY_HOLD, in_hot_zone, overlay_opacity, split_flip, wake_click_state,
    };

    #[test]
    fn flip_cards_split_minutes_and_seconds() {
        assert_eq!(split_flip("25:00"), ("25".to_owned(), "00".to_owned()));
        assert_eq!(split_flip("00:59"), ("00".to_owned(), "59".to_owned()));
        assert_eq!(split_flip("180:00"), ("180".to_owned(), "00".to_owned()));
        // Sessions of an hour or more are shown as H:MM on the minutes card.
        assert_eq!(split_flip("1:00:00"), ("1:00".to_owned(), "00".to_owned()));
        assert_eq!(split_flip("12:34:56"), ("12:34".to_owned(), "56".to_owned()));
        assert_eq!(split_flip("oops"), ("oops".to_owned(), String::new()));
    }

    #[test]
    fn overlay_holds_then_fades_linearly() {
        assert_eq!(overlay_opacity(0.0), 1.0);
        assert_eq!(overlay_opacity(OVERLAY_HOLD), 1.0);
        let half = overlay_opacity(OVERLAY_HOLD + OVERLAY_FADE / 2.0);
        assert!((half - 0.5).abs() < 1e-4, "half fade was {half}");
        assert!(overlay_opacity(OVERLAY_HOLD + OVERLAY_FADE) < 0.001);
        assert_eq!(overlay_opacity(100.0), 0.0);
    }

    #[test]
    fn hot_zones_are_only_thin_edges() {
        // 1280 x 720 fullscreen window.
        let (top, bottom) = (0.0_f32, 720.0_f32);
        // Top bar pills and the very bottom edge keep the controls visible.
        assert!(in_hot_zone(36.0, top, bottom));
        assert!(in_hot_zone(700.0, top, bottom));
        // Resting on the control row (y = 482 in Flip / Standard) does not,
        // so the buttons still fade out after Start was clicked.
        assert!(!in_hot_zone(482.0, top, bottom));
        assert!(!in_hot_zone(600.0, top, bottom));
        assert!(!in_hot_zone(360.0, top, bottom));
    }

    #[test]
    fn wake_click_only_reveals_and_never_presses() {
        // Press while the controls are hidden: swallowed, and the guard is set.
        let (swallow, live) = wake_click_state(false, false, true, false, true);
        assert!(swallow);
        assert!(!live);
        // Button still held while the controls fade back in: guard holds.
        let (swallow, live) = wake_click_state(true, swallow, false, false, true);
        assert!(swallow);
        assert!(!live);
        // Release completes the click on a later frame: still swallowed.
        let (swallow, live) = wake_click_state(true, swallow, false, true, false);
        assert!(swallow);
        assert!(!live);
        // First idle frame: the guard blocks once more, then drops.
        let (swallow, live) = wake_click_state(true, swallow, false, false, false);
        assert!(!swallow);
        assert!(!live);
        // Next click, made while the controls are visible, goes through.
        let (swallow, live) = wake_click_state(true, swallow, true, false, true);
        assert!(!swallow);
        assert!(live);
        // Press and release landing in the very same frame also count as one
        // wake-up click: no button fires, the guard clears on the next frame.
        let (swallow, live) = wake_click_state(false, false, true, true, false);
        assert!(swallow);
        assert!(!live);
        let (swallow, live) = wake_click_state(true, swallow, false, false, false);
        assert!(!swallow);
        assert!(!live);
        // Revealing by hovering alone leaves the next press fully live.
        let (swallow, live) = wake_click_state(false, false, false, false, false);
        assert!(!swallow);
        assert!(!live);
        let (swallow, live) = wake_click_state(true, swallow, true, false, true);
        assert!(!swallow);
        assert!(live);
    }
}

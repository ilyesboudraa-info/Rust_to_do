//! Main Pomodoro timer page.

use std::f32::consts::{FRAC_PI_2, TAU};

use chrono::{Datelike, Local};
use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, Rect, Sense, Shadow, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::{HEADER_H, card, card_with, format_minutes, header, icon_text_centered, id, measure, truncate};
use crate::app::{FocusTodoApp, Tab};
use crate::icons::{self, Icon};
use crate::model::Mode;
use crate::theme::{self, Palette};

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, col: Rect, pal_in: &Palette) {
    let pal = *pal_in;
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    // ----- Page header -----------------------------------------------------
    let now = Local::now();
    let date_chip = format!("{}, {} {}", now.format("%a"), now.format("%b"), now.day());
    header(
        &p,
        col,
        &pal,
        "Pomodoro",
        "Stay focused, one session at a time.",
        Some(&date_chip),
    );

    // ----- Layout ------------------------------------------------------------
    let gap = 14.0;
    let bottom_h = 130.0;
    let timer_h = (col.height() - HEADER_H - gap - bottom_h).max(316.0);
    let timer_rect = Rect::from_min_size(pos2(col.left(), col.top() + HEADER_H), vec2(col.width(), timer_h));
    let bottom_top = timer_rect.bottom() + gap;
    let half = (col.width() - gap) / 2.0;
    let now_rect = Rect::from_min_size(pos2(col.left(), bottom_top), vec2(half, bottom_h));
    let today_rect = Rect::from_min_size(pos2(col.left() + half + gap, bottom_top), vec2(half, bottom_h));

    // ----- Timer card ----------------------------------------------------------
    let mode = app.timer.mode;
    let accent = theme::mode_accent(mode, pal.dark);
    card(&p, timer_rect, &pal, 26);
    let cx = timer_rect.center().x;

    // Mode chips
    let chip_h = 34.0;
    let chip_gap = 8.0;
    let chip_y = timer_rect.top() + 20.0;
    let chips: [(Mode, &str, f32); 3] = [
        (Mode::Focus, "Focus", 92.0),
        (Mode::ShortBreak, "Short Break", 122.0),
        (Mode::LongBreak, "Long Break", 120.0),
    ];
    let total_chips: f32 = chips.iter().map(|c| c.2).sum::<f32>() + chip_gap * 2.0;
    let mut chip_x = cx - total_chips / 2.0;
    for (m, label, w) in chips {
        let r = Rect::from_min_size(pos2(chip_x, chip_y), vec2(w, chip_h));
        let resp = ui
            .interact(r, id(("mode_chip", m as u8)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = m == mode;
        let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered() && !active, 0.1);
        let (fill, fg, font) = if active {
            (accent, Color32::WHITE, theme::font_semibold(13.5))
        } else {
            (
                theme::mix(pal.card_alt, pal.text, 0.07 * hov),
                theme::mix(pal.text_secondary, pal.text, hov),
                theme::font_medium(13.5),
            )
        };
        p.rect_filled(r, CornerRadius::same(18), fill);
        if !active {
            p.rect_stroke(
                r,
                CornerRadius::same(18),
                Stroke::new(1.0, theme::mix(pal.border, pal.border_strong, hov)),
                StrokeKind::Inside,
            );
        }
        p.text(r.center(), Align2::CENTER_CENTER, label, font, fg);
        if resp.clicked() && !active {
            app.switch_mode(m);
        }
        chip_x += w + chip_gap;
    }

    // Calm sound quick toggle (top-right of the timer card)
    {
        let playing = app.audio.calm_playing();
        let playing_name = playing.as_deref().map(|id| app.sound_name(id));
        let selected_name = app.sound_name(&app.resolve_calm());
        let pill_w = 104.0;
        let chips_right = chip_x - chip_gap;
        let pill_left = (timer_rect.right() - 20.0 - pill_w).max(chips_right + 8.0);
        let pill = Rect::from_min_max(
            pos2(pill_left, chip_y),
            pos2(timer_rect.right() - 20.0, chip_y + chip_h),
        );
        let tip = match &playing_name {
            Some(name) => format!("Stop calm sound · {name}"),
            None => format!("Play calm sound · {selected_name} (more in Settings)"),
        };
        let resp = ui
            .interact(pill, id("timer_calm"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tip);
        let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let active = playing.is_some();
        let fill = if active {
            theme::mix(pal.card_alt, accent, 0.18 + 0.06 * hov)
        } else {
            theme::mix(pal.card_alt, pal.text, 0.07 + 0.04 * hov)
        };
        let border = if active {
            theme::mix(pal.border, accent, 0.5 + 0.2 * hov)
        } else {
            theme::mix(pal.border, pal.border_strong, hov)
        };
        p.rect_filled(pill, CornerRadius::same(17), fill);
        p.rect_stroke(
            pill,
            CornerRadius::same(17),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );

        if let Some(name) = &playing_name {
            // Animated mini equalizer + the name of the looping sound.
            let name_font = theme::font_semibold(12.5);
            let name_max = (pill.width() - 41.0).max(24.0);
            let label = truncate(&p, name, name_font.clone(), name_max);
            let lw = measure(&p, &label, name_font.clone());
            let total = 20.0 + 7.0 + lw;
            let x0 = pill.center().x - total / 2.0;
            let t = ctx.input(|i| i.time) as f32;
            for b in 0..4 {
                let phase = b as f32 * 1.37;
                let speed = 5.2 + b as f32 * 0.9;
                let hgt = 4.0 + 10.0 * (0.5 + 0.5 * (t * speed + phase).sin());
                let bx = x0 + 1.5 + b as f32 * 5.0;
                let bar = Rect::from_min_max(
                    pos2(bx, pill.center().y + 9.0 - hgt),
                    pos2(bx + 3.0, pill.center().y + 9.0),
                );
                p.rect_filled(bar, CornerRadius::same(2), accent);
            }
            p.text(
                pos2(x0 + 27.0, pill.center().y),
                Align2::LEFT_CENTER,
                label,
                name_font,
                accent,
            );
        } else {
            icon_text_centered(
                &p,
                pill.center().x,
                pill.center().y,
                Icon::Wave,
                "Calm",
                theme::font_medium(13.0),
                theme::mix(pal.text_secondary, pal.text, hov),
                15.0,
                6.0,
                fill,
            );
        }
        if resp.clicked() {
            app.toggle_calm_quick();
        }

        // Fullscreen / minimal display button, right next to the calm pill.
        let fs_size = 34.0;
        let fs_rect = Rect::from_min_size(
            pos2(pill.left() - 8.0 - fs_size, chip_y + (chip_h - fs_size) / 2.0),
            vec2(fs_size, fs_size),
        );
        let fs_resp = ui
            .interact(fs_rect, id("timer_fullscreen"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Minimal fullscreen display (countdown or count up)  ·  F");
        let fh = ctx.animate_bool_with_time(fs_resp.id.with("h"), fs_resp.hovered(), 0.1);
        let fs_fill = theme::mix(pal.card_alt, pal.text, 0.07 + 0.05 * fh);
        p.circle_filled(fs_rect.center(), fs_size / 2.0, fs_fill);
        p.circle_stroke(
            fs_rect.center(),
            fs_size / 2.0 - 0.5,
            Stroke::new(1.0, theme::mix(pal.border, pal.border_strong, fh)),
        );
        icons::draw(
            &p,
            Icon::Expand,
            Rect::from_center_size(fs_rect.center(), vec2(16.0, 16.0)),
            theme::mix(pal.text_secondary, accent, fh),
            1.8,
            fs_fill,
        );
        if fs_resp.clicked() {
            app.enter_fullscreen(&ctx);
        }
    }

    // Ring geometry (all values below are relative to the timer card's top)
    let controls_h = 48.0;
    let dots_h = 20.0;
    let bottom_pad = 16.0;
    let controls_top = timer_rect.height() - bottom_pad - dots_h - 10.0 - controls_h;
    let mid_top = 20.0 + chip_h + 10.0;
    let mid_bottom = controls_top - 10.0;
    let mid_h = (mid_bottom - mid_top).max(120.0);
    let d = mid_h.clamp(120.0, 284.0);
    let center = pos2(cx, timer_rect.top() + mid_top + mid_h / 2.0);
    let ring_r = d / 2.0 - 9.0;
    let sw = 14.0;

    // Inner soft disc + track
    p.circle_filled(
        center,
        (ring_r - sw / 2.0 + 1.0).max(0.0),
        theme::mix(pal.card, accent, if pal.dark { 0.07 } else { 0.035 }),
    );
    let track = theme::mix(pal.card, accent, if pal.dark { 0.24 } else { 0.14 });
    p.circle_stroke(center, ring_r, Stroke::new(sw, track));

    // Progress arc (remaining time, depleting clockwise from 12 o'clock).
    // Open-ended count-up sessions have no end, so they show a slowly orbiting
    // arc instead (still while paused) to signal the session keeps going.
    if app.timer.count_up {
        let sweep = 1.35_f32;
        let start = if app.timer.running {
            let t = ctx.input(|i| i.time) as f32;
            (t * 0.9) % TAU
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
        p.line(pts, Stroke::new(sw, accent));
        for a in [start, start + sweep] {
            let c = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
            p.circle_filled(c, sw / 2.0, accent);
        }
    } else {
        let frac = app.timer.fraction();
        if frac > 0.9995 {
            p.circle_stroke(center, ring_r, Stroke::new(sw, accent));
        } else if frac > 0.0008 {
            let sweep = frac * TAU;
            let steps = ((sweep / (TAU / 120.0)).ceil() as usize).clamp(2, 120);
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = -FRAC_PI_2 + sweep * (i as f32 / steps as f32);
                pts.push(pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin()));
            }
            p.line(pts, Stroke::new(sw, accent));
            // Rounded caps + handle at the moving tip
            p.circle_filled(pos2(center.x, center.y - ring_r), sw / 2.0, accent);
            let a = -FRAC_PI_2 + sweep;
            let tip = pos2(center.x + ring_r * a.cos(), center.y + ring_r * a.sin());
            p.circle_filled(tip, sw / 2.0 + 2.5, accent);
            p.circle_filled(tip, 3.6, pal.card);
        }
    }

    // Time + caption (scales with the ring so it always fits on small windows)
    let time_size = (d * 0.29).clamp(34.0, 62.0);
    p.text(
        pos2(cx, center.y - d * 0.04),
        Align2::CENTER_CENTER,
        app.timer.time_text(),
        theme::font_bold(time_size),
        pal.text,
    );
    let caption = match mode {
        Mode::Focus if app.timer.count_up => "FOCUS · COUNT UP",
        Mode::Focus => "FOCUS",
        Mode::ShortBreak => "SHORT BREAK",
        Mode::LongBreak => "LONG BREAK",
    };
    p.text(
        pos2(cx, center.y + (d * 0.19).clamp(28.0, 46.0)),
        Align2::CENTER_CENTER,
        caption,
        theme::font_semibold(11.0),
        accent,
    );

    // Controls
    let ccy = timer_rect.top() + controls_top + controls_h / 2.0;
    let dots_cy = timer_rect.bottom() - bottom_pad - dots_h / 2.0;
    let side = 42.0;

    // Reset (or "Stop & save" during an open-ended count-up focus session)
    let can_save = mode == Mode::Focus && app.timer.count_up && app.timer.count_up_minutes() >= 1;
    let reset_c = pos2(cx - 125.0, ccy);
    let reset_rect = Rect::from_center_size(reset_c, vec2(side, side));
    let reset_resp = ui
        .interact(reset_rect, id("timer_reset"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if can_save {
            format!("Stop and save {} min of focus  ·  R", app.timer.count_up_minutes())
        } else {
            "Reset timer  ·  R".to_owned()
        });
    let rh = ctx.animate_bool_with_time(reset_resp.id.with("h"), reset_resp.hovered(), 0.1);
    p.circle_filled(
        reset_c,
        side / 2.0,
        theme::mix(pal.card_alt, accent, 0.16 * rh),
    );
    icons::draw(
        &p,
        if can_save { Icon::Stop } else { Icon::Reset },
        Rect::from_center_size(reset_c, vec2(19.0, 19.0)),
        theme::mix(pal.text_secondary, accent, rh),
        1.9,
        pal.card_alt,
    );
    if reset_resp.clicked() {
        app.reset_timer();
    }

    // Skip
    let skip_c = pos2(cx + 125.0, ccy);
    let skip_rect = Rect::from_center_size(skip_c, vec2(side, side));
    let skip_resp = ui
        .interact(skip_rect, id("timer_skip"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Skip session  ·  S");
    let sh = ctx.animate_bool_with_time(skip_resp.id.with("h"), skip_resp.hovered(), 0.1);
    p.circle_filled(skip_c, side / 2.0, theme::mix(pal.card_alt, accent, 0.16 * sh));
    icons::draw(
        &p,
        Icon::Skip,
        Rect::from_center_size(skip_c, vec2(18.0, 18.0)),
        theme::mix(pal.text_secondary, accent, sh),
        1.9,
        pal.card_alt,
    );
    if skip_resp.clicked() {
        app.skip_session();
    }

    // Primary start / pause button
    let primary = Rect::from_center_size(pos2(cx, ccy), vec2(166.0, 48.0));
    let pr_resp = ui
        .interact(primary, id("timer_primary"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Start / Pause  ·  Space");
    let ph = ctx.animate_bool_with_time(pr_resp.id.with("h"), pr_resp.hovered(), 0.1);
    let mut pfill = accent;
    if ph > 0.0 {
        pfill = theme::mix(pfill, Color32::WHITE, 0.12 * ph);
    }
    if pr_resp.is_pointer_button_down_on() {
        pfill = theme::mix(pfill, Color32::BLACK, 0.10);
    }
    let glow = Shadow {
        offset: [0, 8],
        blur: 20,
        spread: 0,
        color: theme::with_alpha(accent, if pal.dark { 0.30 } else { 0.36 }),
    };
    p.add(glow.as_shape(primary, CornerRadius::same(24)));
    p.rect_filled(primary, CornerRadius::same(24), pfill);
    let (label, icon) = if app.timer.running {
        ("Pause", Icon::Pause)
    } else if app.timer.started() {
        ("Resume", Icon::Play)
    } else {
        ("Start", Icon::Play)
    };
    icon_text_centered(
        &p,
        cx,
        ccy,
        icon,
        label,
        theme::font_semibold(15.5),
        Color32::WHITE,
        18.0,
        9.0,
        pfill,
    );
    if pr_resp.clicked() {
        app.toggle_timer();
    }

    // Cycle progress dots
    let every = app.data.settings.long_every.max(1) as usize;
    let sessions_today = app.today_stat().sessions as usize;
    let on_long_break = app.timer.mode == Mode::LongBreak;
    let rem = sessions_today % every;
    let filled = if on_long_break && rem == 0 && sessions_today > 0 {
        every
    } else {
        rem
    };
    let label = if filled == every {
        "Long break earned".to_owned()
    } else {
        format!("Round {} of {}", rem + 1, every)
    };
    let lf = theme::font_medium(12.5);
    let lw = measure(&p, &label, lf.clone());
    let dot_r = 4.2;
    let dot_step = 15.0;
    let dots_w = (every as f32 - 1.0) * dot_step + dot_r * 2.0;
    let total_w = lw + 12.0 + dots_w;
    let x0 = cx - total_w / 2.0;
    p.text(pos2(x0, dots_cy), Align2::LEFT_CENTER, label, lf, pal.text_secondary);
    let dx0 = x0 + lw + 12.0 + dot_r;
    for i in 0..every {
        let dc = pos2(dx0 + i as f32 * dot_step, dots_cy);
        if i < filled {
            p.circle_filled(dc, dot_r, accent);
        } else if i == rem {
            p.circle_stroke(dc, dot_r - 0.6, Stroke::new(1.7, accent));
        } else {
            p.circle_filled(dc, dot_r, theme::mix(pal.card, pal.text, if pal.dark { 0.22 } else { 0.15 }));
        }
    }

    // ----- "Now focusing" card --------------------------------------------------
    let focus_accent = theme::mode_accent(Mode::Focus, pal.dark);
    let active = app
        .data
        .active_task
        .and_then(|id| app.data.task(id))
        .filter(|t| !t.completed)
        .cloned();
    let (now_fill, now_border) = if active.is_some() {
        (
            theme::mix(pal.card, focus_accent, if pal.dark { 0.10 } else { 0.045 }),
            theme::mix(pal.border, focus_accent, 0.28),
        )
    } else {
        (pal.card, pal.border)
    };
    card_with(&p, now_rect, &pal, 22, now_fill, now_border);
    let now_resp = ui
        .interact(now_rect, id("now_card"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if now_resp.hovered() {
        p.rect_stroke(
            now_rect,
            CornerRadius::same(22),
            Stroke::new(1.0, theme::mix(now_border, focus_accent, 0.55)),
            StrokeKind::Inside,
        );
    }
    p.text(
        pos2(now_rect.left() + 22.0, now_rect.top() + 22.0),
        Align2::LEFT_CENTER,
        "NOW FOCUSING",
        theme::font_semibold(10.0),
        pal.text_muted,
    );
    icons::draw(
        &p,
        Icon::ChevronRight,
        Rect::from_center_size(pos2(now_rect.right() - 24.0, now_rect.top() + 23.0), vec2(15.0, 15.0)),
        pal.text_muted,
        1.7,
        now_fill,
    );

    match &active {
        Some(task) => {
            let title = truncate(
                &p,
                &task.title,
                theme::font_semibold(17.0),
                now_rect.width() - 44.0 - 26.0,
            );
            p.text(
                pos2(now_rect.left() + 22.0, now_rect.top() + 52.0),
                Align2::LEFT_CENTER,
                title,
                theme::font_semibold(17.0),
                pal.text,
            );

            let est = task.estimate.clamp(1, 12) as usize;
            let done = (task.done as usize).min(est);
            let pip_r = 4.6;
            let pip_step = 14.0;
            let py = now_rect.bottom() - 26.0;
            let mut px = now_rect.left() + 22.0 + pip_r;
            for i in 0..est {
                let c = pos2(px, py);
                if i < done {
                    p.circle_filled(c, pip_r, focus_accent);
                } else {
                    p.circle_stroke(
                        c,
                        pip_r - 0.7,
                        Stroke::new(1.6, theme::mix(now_fill, focus_accent, 0.5)),
                    );
                }
                px += pip_step;
            }
            let pips_w = (est as f32 - 1.0) * pip_step + pip_r * 2.0;
            p.text(
                pos2(now_rect.left() + 22.0 + pips_w + 10.0, py),
                Align2::LEFT_CENTER,
                format!(
                    "{} of {} pomodoro{}",
                    task.done,
                    task.estimate,
                    if task.estimate == 1 { "" } else { "s" }
                ),
                theme::font_medium(12.5),
                pal.text_secondary,
            );
        }
        None => {
            p.text(
                pos2(now_rect.left() + 22.0, now_rect.top() + 52.0),
                Align2::LEFT_CENTER,
                "No task selected",
                theme::font_semibold(17.0),
                pal.text,
            );
            p.text(
                pos2(now_rect.left() + 22.0, now_rect.top() + 79.0),
                Align2::LEFT_CENTER,
                "Pick a task to track your pomodoros.",
                theme::font_regular(12.5),
                pal.text_secondary,
            );
        }
    }
    if now_resp.clicked() {
        app.tab = Tab::Tasks;
    }

    // ----- "Today" summary card ---------------------------------------------------
    card(&p, today_rect, &pal, 22);
    p.text(
        pos2(today_rect.left() + 22.0, today_rect.top() + 22.0),
        Align2::LEFT_CENTER,
        "TODAY",
        theme::font_semibold(10.0),
        pal.text_muted,
    );
    let today = app.today_stat();
    let cw = today_rect.width() / 3.0;
    let values = [
        today.sessions.to_string(),
        format_minutes(today.focus_minutes),
        today.tasks_done.to_string(),
    ];
    let labels = ["sessions", "focus time", "tasks done"];
    for i in 0..3 {
        let cx_i = today_rect.left() + cw * (i as f32 + 0.5);
        p.text(
            pos2(cx_i, today_rect.top() + 65.0),
            Align2::CENTER_CENTER,
            &values[i],
            theme::font_bold(23.0),
            pal.text,
        );
        p.text(
            pos2(cx_i, today_rect.top() + 94.0),
            Align2::CENTER_CENTER,
            labels[i],
            theme::font_regular(12.0),
            pal.text_secondary,
        );
    }
    for i in 1..3 {
        let x = today_rect.left() + cw * i as f32;
        p.vline(
            x,
            (today_rect.top() + 46.0)..=(today_rect.top() + 108.0),
            Stroke::new(1.0, pal.border),
        );
    }
}

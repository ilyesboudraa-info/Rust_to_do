//! Statistics page: summary cards and a 7-day focus chart.

use chrono::{Datelike, Duration as ChronoDuration, Local};
use eframe::egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::{HEADER_H, card, format_minutes, header, id, measure, truncate};
use crate::app::FocusTodoApp;
use crate::icons::{self, Icon};
use crate::model::Mode;
use crate::theme::{self, Palette};

struct Summary {
    label: &'static str,
    value: String,
    unit: String,
    sub: String,
    icon: Icon,
    accent: Color32,
}

fn nice_max(v: u32) -> u32 {
    match v {
        0 => 60,
        1..=30 => 30,
        31..=60 => 60,
        61..=90 => 90,
        91..=120 => 120,
        121..=180 => 180,
        181..=240 => 240,
        241..=300 => 300,
        301..=360 => 360,
        361..=480 => 480,
        _ => v.div_ceil(120) * 120,
    }
}

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, col: Rect, pal_in: &Palette) {
    let pal = *pal_in;
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    header(
        &p,
        col,
        &pal,
        "Statistics",
        "A look at your focus over the last seven days.",
        None,
    );

    let today_date = Local::now().date_naive();
    let today = app.data.stat_on(today_date);
    let goal = app.data.settings.daily_goal.max(1);
    let accent = theme::mode_accent(Mode::Focus, pal.dark);

    let days: Vec<chrono::NaiveDate> = (0..7)
        .rev()
        .map(|i| today_date - ChronoDuration::days(i))
        .collect();
    let values: Vec<u32> = days.iter().map(|d| app.data.stat_on(*d).focus_minutes).collect();
    let sessions_by_day: Vec<u32> = days.iter().map(|d| app.data.stat_on(*d).sessions).collect();
    let week_total: u32 = values.iter().sum();
    let week_sessions: u32 = sessions_by_day.iter().sum();

    // Consecutive-day streak (today counts only if a session was completed).
    let mut streak = 0u32;
    let mut cursor = if today.sessions > 0 {
        today_date
    } else {
        today_date - ChronoDuration::days(1)
    };
    loop {
        if app.data.stat_on(cursor).sessions > 0 {
            streak += 1;
            cursor -= ChronoDuration::days(1);
            if streak > 3650 {
                break;
            }
        } else {
            break;
        }
    }

    // ----- Summary cards ------------------------------------------------------
    let cards_top = col.top() + HEADER_H;
    let cards_h = 118.0;
    let gap = 14.0;
    let cw = (col.width() - gap * 3.0) / 4.0;

    let plural = |n: u32| if n == 1 { "" } else { "s" };
    let summaries = [
        Summary {
            label: "FOCUS TODAY",
            value: today.focus_minutes.to_string(),
            unit: "min".to_owned(),
            sub: if today.sessions == 0 {
                "No sessions yet".to_owned()
            } else {
                format!("{} session{} today", today.sessions, plural(today.sessions))
            },
            icon: Icon::Timer,
            accent,
        },
        Summary {
            label: "DAILY GOAL",
            value: today.sessions.to_string(),
            unit: format!("/ {goal} sessions"),
            sub: if today.sessions >= goal {
                "Goal reached — great job!".to_owned()
            } else {
                let left = goal - today.sessions;
                format!("{left} session{} to go", plural(left))
            },
            icon: Icon::Target,
            accent: theme::mode_accent(Mode::ShortBreak, pal.dark),
        },
        Summary {
            label: "THIS WEEK",
            value: week_total.to_string(),
            unit: "min".to_owned(),
            sub: format!("{} session{} · avg {}m/day", week_sessions, plural(week_sessions), week_total / 7),
            icon: Icon::Stats,
            accent: theme::mode_accent(Mode::LongBreak, pal.dark),
        },
        Summary {
            label: "STREAK",
            value: streak.to_string(),
            unit: if streak == 1 { "day".to_owned() } else { "days".to_owned() },
            sub: format!("{} task{} done today", today.tasks_done, plural(today.tasks_done)),
            icon: Icon::Check,
            accent: theme::amber(pal.dark),
        },
    ];

    for (i, s) in summaries.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(col.left() + (cw + gap) * i as f32, cards_top),
            vec2(cw, cards_h),
        );
        card(&p, r, &pal, 20);
        p.text(
            pos2(r.left() + 18.0, r.top() + 24.0),
            Align2::LEFT_CENTER,
            s.label,
            theme::font_semibold(10.0),
            pal.text_muted,
        );
        let ic = pos2(r.right() - 30.0, r.top() + 25.0);
        p.circle_filled(ic, 15.0, theme::mix(pal.card, s.accent, if pal.dark { 0.22 } else { 0.12 }));
        icons::draw(
            &p,
            s.icon,
            Rect::from_center_size(ic, vec2(15.0, 15.0)),
            s.accent,
            1.8,
            pal.card,
        );

        let vf = theme::font_bold(27.0);
        let vw = measure(&p, &s.value, vf.clone());
        p.text(
            pos2(r.left() + 18.0, r.top() + 64.0),
            Align2::LEFT_CENTER,
            &s.value,
            vf,
            pal.text,
        );
        p.text(
            pos2(r.left() + 18.0 + vw + 6.0, r.top() + 69.0),
            Align2::LEFT_CENTER,
            &s.unit,
            theme::font_medium(12.5),
            pal.text_secondary,
        );

        let sub = truncate(&p, &s.sub, theme::font_regular(11.5), r.width() - 34.0);
        p.text(
            pos2(r.left() + 18.0, r.bottom() - 21.0),
            Align2::LEFT_CENTER,
            sub,
            theme::font_regular(11.5),
            pal.text_secondary,
        );
    }

    // ----- Chart card -----------------------------------------------------------
    let chart_card = Rect::from_min_max(
        pos2(col.left(), cards_top + cards_h + 16.0),
        col.right_bottom(),
    );
    card(&p, chart_card, &pal, 22);

    p.text(
        pos2(chart_card.left() + 24.0, chart_card.top() + 29.0),
        Align2::LEFT_CENTER,
        "Focus minutes",
        theme::font_semibold(17.0),
        pal.text,
    );
    p.text(
        pos2(chart_card.left() + 24.0, chart_card.top() + 52.0),
        Align2::LEFT_CENTER,
        "Last 7 days",
        theme::font_regular(12.0),
        pal.text_muted,
    );

    let total_txt = format!("Total {}", format_minutes(week_total));
    let tf = theme::font_semibold(13.5);
    let tw = measure(&p, &total_txt, tf.clone());
    let pill = Rect::from_min_size(
        pos2(chart_card.right() - 24.0 - tw - 28.0, chart_card.top() + 20.0),
        vec2(tw + 28.0, 32.0),
    );
    p.rect_filled(
        pill,
        CornerRadius::same(16),
        theme::mix(pal.card, accent, if pal.dark { 0.20 } else { 0.10 }),
    );
    p.text(pill.center(), Align2::CENTER_CENTER, &total_txt, tf, accent);

    let chart_left = chart_card.left() + 68.0;
    let chart_right = chart_card.right() - 22.0;
    let chart_top = chart_card.top() + 104.0;
    let chart_bottom = chart_card.bottom() - 58.0;
    let chart_h = (chart_bottom - chart_top).max(80.0);

    let nice = nice_max(values.iter().copied().max().unwrap_or(0));

    // Grid + y labels
    for k in 0..=3u32 {
        let val = nice * k / 3;
        let y = chart_bottom - chart_h * (k as f32 / 3.0);
        let line_col = if k == 0 {
            pal.border_strong
        } else {
            theme::mix(pal.card, pal.border_strong, 0.55)
        };
        p.hline(chart_left..=chart_right, y, Stroke::new(1.0, line_col));
        p.text(
            pos2(chart_left - 12.0, y),
            Align2::RIGHT_CENTER,
            format!("{val}m"),
            theme::font_regular(11.0),
            pal.text_muted,
        );
    }

    // Bars
    let slot = (chart_right - chart_left) / 7.0;
    let bw = (slot * 0.36).clamp(14.0, 40.0);
    for i in 0..7 {
        let cx_i = chart_left + slot * (i as f32 + 0.5);
        let v = values[i];
        let is_today = i == 6;
        let day_name = format!("{}, {} {}", days[i].format("%a"), days[i].format("%b"), days[i].day());

        let hit = Rect::from_min_max(
            pos2(cx_i - slot / 2.0, chart_top - 6.0),
            pos2(cx_i + slot / 2.0, chart_bottom + 6.0),
        );
        let bar_id = id(("stat_bar", i));
        let resp = ui.interact(hit, bar_id, Sense::hover()).on_hover_text(format!(
            "{}  ·  {} focus  ·  {} session{}",
            day_name,
            format_minutes(v),
            sessions_by_day[i],
            plural(sessions_by_day[i])
        ));
        let hov = ctx.animate_bool_with_time(bar_id.with("h"), resp.hovered() && v > 0, 0.1);

        if v > 0 {
            let bar_top = chart_bottom - chart_h * (v as f32 / nice as f32);
            let bar = Rect::from_min_max(
                pos2(cx_i - bw / 2.0, bar_top),
                pos2(cx_i + bw / 2.0, chart_bottom),
            );
            let base = if is_today {
                accent
            } else {
                theme::mix(pal.card, accent, if pal.dark { 0.52 } else { 0.38 })
            };
            let fill = if is_today {
                theme::mix(base, Color32::WHITE, 0.10 * hov)
            } else {
                theme::mix(base, accent, 0.45 * hov)
            };
            let corners = CornerRadius { nw: 8, ne: 8, sw: 2, se: 2 };
            p.rect_filled(bar, corners, fill);
            p.text(
                pos2(cx_i, bar_top - 10.0),
                Align2::CENTER_BOTTOM,
                v.to_string(),
                if is_today {
                    theme::font_semibold(12.5)
                } else {
                    theme::font_medium(12.0)
                },
                if is_today { accent } else { pal.text_secondary },
            );
        }

        if is_today {
            p.text(
                pos2(cx_i, chart_bottom + 24.0),
                Align2::CENTER_CENTER,
                "Today",
                theme::font_semibold(12.5),
                accent,
            );
        } else {
            p.text(
                pos2(cx_i, chart_bottom + 24.0),
                Align2::CENTER_CENTER,
                days[i].format("%a").to_string(),
                theme::font_medium(12.5),
                pal.text_secondary,
            );
        }
    }

    if week_total == 0 {
        let cx_mid = (chart_left + chart_right) / 2.0;
        let cy_mid = (chart_top + chart_bottom) / 2.0;
        let bg = pal.card;
        let box_rect = Rect::from_center_size(pos2(cx_mid, cy_mid), vec2(330.0, 74.0));
        p.rect_filled(box_rect, CornerRadius::same(16), bg);
        p.text(
            pos2(cx_mid, cy_mid - 12.0),
            Align2::CENTER_CENTER,
            "No focus sessions yet",
            theme::font_semibold(15.0),
            pal.text_secondary,
        );
        p.text(
            pos2(cx_mid, cy_mid + 13.0),
            Align2::CENTER_CENTER,
            "Start a pomodoro and your progress will show up here.",
            theme::font_regular(12.5),
            pal.text_muted,
        );
    }
}

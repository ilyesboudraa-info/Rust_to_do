//! Left navigation sidebar: brand, tabs, today summary and theme switch.

use eframe::egui::{Align2, Color32, CornerRadius, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{format_minutes, id, measure};
use crate::app::{FocusTodoApp, Tab};
use crate::icons::{self, Icon};
use crate::model::Mode;
use crate::theme;

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, rect: Rect) {
    let pal = app.pal();
    let p = ui.painter().clone();
    let accent = theme::mode_accent(Mode::Focus, pal.dark);
    let ctx = ui.ctx().clone();

    p.rect_filled(rect, CornerRadius::ZERO, pal.sidebar);
    p.vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, pal.border));

    // Brand -----------------------------------------------------------------
    icons::draw_tomato(&p, pos2(rect.left() + 38.0, rect.top() + 42.0), 14.0);
    p.text(
        pos2(rect.left() + 62.0, rect.top() + 35.0),
        Align2::LEFT_CENTER,
        "Rust-To-Do",
        theme::font_bold(19.0),
        pal.text,
    );
    p.text(
        pos2(rect.left() + 62.0, rect.top() + 54.0),
        Align2::LEFT_CENTER,
        "Pomodoro · Tasks",
        theme::font_regular(11.0),
        pal.text_muted,
    );

    // Navigation --------------------------------------------------------------
    p.text(
        pos2(rect.left() + 28.0, rect.top() + 100.0),
        Align2::LEFT_CENTER,
        "MENU",
        theme::font_semibold(10.0),
        pal.text_muted,
    );

    let open_tasks = app.data.tasks.iter().filter(|t| !t.completed).count();
    let mut y = rect.top() + 118.0;
    for tab in Tab::ALL {
        let r = Rect::from_min_size(pos2(rect.left() + 14.0, y), vec2(rect.width() - 28.0, 44.0));
        let resp = ui
            .interact(r, id(("nav", tab.key())), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = app.tab == tab;
        let hover = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered() && !active, 0.12);

        let fill = if active {
            theme::mix(pal.sidebar, accent, if pal.dark { 0.22 } else { 0.10 })
        } else {
            theme::mix(pal.sidebar, pal.text, 0.05 * hover)
        };
        p.rect_filled(r, CornerRadius::same(12), fill);

        let fg = if active {
            accent
        } else {
            theme::mix(pal.text_secondary, pal.text, hover)
        };
        icons::draw(
            &p,
            tab.icon(),
            Rect::from_center_size(pos2(r.left() + 27.0, r.center().y), vec2(18.0, 18.0)),
            fg,
            1.8,
            fill,
        );
        let font = if active {
            theme::font_semibold(14.5)
        } else {
            theme::font_medium(14.5)
        };
        p.text(
            pos2(r.left() + 47.0, r.center().y - 0.5),
            Align2::LEFT_CENTER,
            tab.label(),
            font,
            fg,
        );

        if tab == Tab::Tasks && open_tasks > 0 {
            let label = open_tasks.to_string();
            let tw = measure(&p, &label, theme::font_semibold(11.5));
            let bw = (tw + 14.0).max(22.0);
            let br = Rect::from_min_size(pos2(r.right() - 12.0 - bw, r.center().y - 10.0), vec2(bw, 20.0));
            let (bfill, btext) = if active {
                (accent, Color32::WHITE)
            } else {
                (pal.card_alt, pal.text_secondary)
            };
            p.rect_filled(br, CornerRadius::same(10), bfill);
            p.text(br.center(), Align2::CENTER_CENTER, label, theme::font_semibold(11.5), btext);
        }

        if resp.clicked() {
            app.tab = tab;
            app.confirm_reset = false;
        }
        y += 48.0;
    }

    // Theme toggle --------------------------------------------------------------
    let t_rect = Rect::from_min_size(pos2(rect.left() + 14.0, rect.bottom() - 18.0 - 44.0), vec2(rect.width() - 28.0, 44.0));
    let t_resp = ui
        .interact(t_rect, id("theme_toggle"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Switch between light and dark theme");
    let t_hover = ctx.animate_bool_with_time(t_resp.id.with("h"), t_resp.hovered(), 0.12);
    let t_fill = theme::mix(pal.card_alt, pal.text, 0.05 * t_hover);
    p.rect_filled(t_rect, CornerRadius::same(12), t_fill);
    p.rect_stroke(
        t_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    let t_fg = theme::mix(pal.text_secondary, pal.text, t_hover);
    let (t_icon, t_label) = if pal.dark {
        (Icon::Sun, "Light mode")
    } else {
        (Icon::Moon, "Dark mode")
    };
    icons::draw(
        &p,
        t_icon,
        Rect::from_center_size(pos2(t_rect.left() + 25.0, t_rect.center().y), vec2(17.0, 17.0)),
        t_fg,
        1.7,
        t_fill,
    );
    p.text(
        pos2(t_rect.left() + 44.0, t_rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        t_label,
        theme::font_medium(13.5),
        t_fg,
    );
    if t_resp.clicked() {
        app.toggle_theme();
    }

    // Today summary -------------------------------------------------------------
    let today = app.today_stat();
    let goal = app.data.settings.daily_goal.max(1);
    let m_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, t_rect.top() - 12.0 - 98.0),
        vec2(rect.width() - 28.0, 98.0),
    );
    p.rect_filled(m_rect, CornerRadius::same(16), pal.bg);
    p.rect_stroke(
        m_rect,
        CornerRadius::same(16),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    p.text(
        pos2(m_rect.left() + 16.0, m_rect.top() + 21.0),
        Align2::LEFT_CENTER,
        "TODAY'S FOCUS",
        theme::font_semibold(10.0),
        pal.text_muted,
    );
    let sessions_label = format!("{} session{}", today.sessions, if today.sessions == 1 { "" } else { "s" });
    p.text(
        pos2(m_rect.left() + 16.0, m_rect.top() + 46.0),
        Align2::LEFT_CENTER,
        sessions_label,
        theme::font_semibold(16.0),
        pal.text,
    );
    p.text(
        pos2(m_rect.right() - 16.0, m_rect.top() + 46.5),
        Align2::RIGHT_CENTER,
        format_minutes(today.focus_minutes),
        theme::font_semibold(13.0),
        accent,
    );

    let bar = Rect::from_min_size(pos2(m_rect.left() + 16.0, m_rect.top() + 64.0), vec2(m_rect.width() - 32.0, 6.0));
    p.rect_filled(bar, CornerRadius::same(3), theme::mix(pal.bg, pal.text, 0.10));
    let ratio = (today.sessions as f32 / goal as f32).clamp(0.0, 1.0);
    if ratio > 0.0 {
        let fw = (bar.width() * ratio).max(6.0);
        let fr = Rect::from_min_size(bar.min, vec2(fw, bar.height()));
        p.rect_filled(fr, CornerRadius::same(3), accent);
    }
    p.text(
        pos2(m_rect.left() + 16.0, m_rect.top() + 83.0),
        Align2::LEFT_CENTER,
        format!("Daily goal {}/{}", today.sessions, goal),
        theme::font_regular(11.0),
        pal.text_muted,
    );
}

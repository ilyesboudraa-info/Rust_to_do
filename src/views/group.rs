//! Groups page: sign in, manage display name, join Focus To-Do groups and
//! follow a group's live focus leaderboard.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Galley, Key, Margin, Modifiers,
    Painter, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use super::{HEADER_H, card, header, icon_text_centered, id, measure, truncate};
use crate::app::FocusTodoApp;
use crate::focus_api::{ChatMessage, GroupInfo, GroupUser};
use crate::group::{
    chat_threads, chat_time_label, member_today_week, Notice, NoticeKind, CHAT_MAX_CHARS,
    CHAT_THREAD_LIMIT, MAX_GROUPS,
};
use crate::icons::{self, Icon};
use crate::model::{self, Mode};
use crate::theme::{self, Palette};

const PAD: f32 = 22.0;
/// Vertical padding above a card's section heading and height of that heading row.
const TOP: f32 = 18.0;
const HEAD_H: f32 = 30.0;
const FIELD_H: f32 = 44.0;
/// One member row in the leaderboard.
const MEMBER_ROW: f32 = 54.0;
/// One group row in the "My groups" / "Recommended" lists.
const GROUP_ROW: f32 = 62.0;

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, col: Rect, pal_in: &Palette) {
    let pal = *pal_in;
    let accent = theme::mode_accent(Mode::Focus, pal.dark);

    {
        let p = ui.painter().clone();
        header(
            &p,
            col,
            &pal,
            "Groups",
            "Join real Focus To-Do groups and compare your focus score.",
            Some("Unofficial integration"),
        );
    }

    let body = Rect::from_min_max(pos2(col.left(), col.top() + HEADER_H), col.right_bottom());
    ui.scope_builder(
        UiBuilder::new().id_salt("groups_scroll_host").max_rect(body),
        |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("groups_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 14.0);
                    if !app.group_logged_in() {
                        sign_in(app, ui, &pal, accent);
                        how_card(ui, &pal, accent);
                    } else if app.data.selected_group.is_some() {
                        detail(app, ui, &pal, accent);
                    } else {
                        list(app, ui, &pal, accent);
                    }
                    ui.add_space(8.0);
                });
        },
    );
}

// ---------------------------------------------------------------------------
// Small building blocks
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Btn {
    Primary,
    Secondary,
    Danger,
    DangerSolid,
    Ghost,
}

#[allow(clippy::too_many_arguments)]
fn button(
    ui: &mut Ui,
    rect: Rect,
    key: impl Hash + std::fmt::Debug,
    label: &str,
    icon: Option<Icon>,
    kind: Btn,
    enabled: bool,
    pal: &Palette,
    accent: Color32,
) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let resp = ui.interact(
        rect,
        id(("btn", key)),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    let hov = ctx.animate_bool_with_time(resp.id.with("h"), enabled && resp.hovered(), 0.1);
    let down = enabled && resp.is_pointer_button_down_on();

    let mut border: Option<Color32> = None;
    let (fill, fg): (Color32, Color32) = match kind {
        Btn::Primary => {
            if enabled {
                let base = theme::mix(accent, Color32::WHITE, 0.13 * hov);
                let base = if down {
                    theme::mix(base, Color32::BLACK, 0.08)
                } else {
                    base
                };
                (base, Color32::WHITE)
            } else {
                border = Some(pal.border);
                (pal.card_alt, pal.text_muted)
            }
        }
        Btn::Secondary => {
            let fill = if enabled {
                theme::mix(pal.card_alt, pal.text, 0.06 * hov)
            } else {
                pal.card_alt
            };
            border = Some(if enabled {
                theme::mix(pal.border, pal.border_strong, hov)
            } else {
                pal.border
            });
            let fg = if enabled {
                theme::mix(pal.text_secondary, pal.text, hov)
            } else {
                pal.text_muted
            };
            (fill, fg)
        }
        Btn::Danger => {
            let fill = theme::mix(pal.card, pal.danger, 0.07 + 0.09 * hov);
            border = Some(theme::mix(pal.border, pal.danger, 0.35 + 0.30 * hov));
            (fill, pal.danger)
        }
        Btn::DangerSolid => {
            if enabled {
                let base = theme::mix(pal.danger, Color32::WHITE, 0.12 * hov);
                let base = if down {
                    theme::mix(base, Color32::BLACK, 0.08)
                } else {
                    base
                };
                (base, Color32::WHITE)
            } else {
                border = Some(pal.border);
                (pal.card_alt, pal.text_muted)
            }
        }
        Btn::Ghost => {
            let fill = Color32::from_rgba_unmultiplied(
                pal.text.r(),
                pal.text.g(),
                pal.text.b(),
                (255.0 * 0.07 * hov).round() as u8,
            );
            let fg = if enabled {
                theme::mix(pal.text_secondary, pal.text, hov)
            } else {
                pal.text_muted
            };
            (fill, fg)
        }
    };

    p.rect_filled(rect, CornerRadius::same(12), fill);
    if let Some(b) = border {
        p.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, b),
            StrokeKind::Inside,
        );
    }
    let font = theme::font_semibold(13.0);
    match icon {
        Some(ic) => icon_text_centered(
            &p,
            rect.center().x,
            rect.center().y,
            ic,
            label,
            font,
            fg,
            14.0,
            6.0,
            fill,
        ),
        None => {
            p.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
        }
    }
    enabled && resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn text_field(
    ui: &mut Ui,
    rect: Rect,
    key: impl Hash + std::fmt::Debug,
    value: &mut String,
    hint: &str,
    password: bool,
    pal: &Palette,
    accent: Color32,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let base = id(("field", &key));
    let hit = ui
        .interact(rect, base.with("hit"), Sense::click())
        .on_hover_cursor(CursorIcon::Text);
    let hover = ctx.animate_bool_with_time(base.with("hover"), hit.hovered(), 0.1);
    p.rect_filled(rect, CornerRadius::same(12), pal.card_alt);

    let text_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - 11.0),
        vec2(rect.width() - 28.0, 22.0),
    );
    let edit = egui::TextEdit::singleline(value)
        .id(base.with("edit"))
        .hint_text(RichText::new(hint).color(pal.text_muted))
        .frame(Frame::NONE)
        .desired_width(text_rect.width())
        .font(theme::font_regular(14.0))
        .text_color(pal.text)
        .password(password);
    // `ui.put` lays the edit out in a temporary child scope, which makes the
    // parent layout cursor jump back up to the put rect. Remember where the
    // next widget belongs and restore the cursor afterwards, otherwise every
    // card that follows this one is stacked on top of it.
    let cursor_before = ui.next_widget_position().y;
    let resp = ui.put(text_rect, edit);
    let cursor_after = ui.next_widget_position().y;
    if cursor_before > cursor_after {
        ui.add_space(cursor_before - cursor_after);
    }
    if hit.clicked() && !resp.has_focus() {
        resp.request_focus();
    }
    let focused = resp.has_focus();
    let border = if focused {
        accent
    } else {
        theme::mix(pal.border, pal.border_strong, 0.55 * hover)
    };
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(if focused { 1.6 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    resp
}

fn section_head(p: &Painter, rect: Rect, pal: &Palette, title: &str, icon: Icon, accent: Color32) {
    let c = pos2(rect.left() + PAD + 14.0, rect.top() + TOP + 15.0);
    let tint = if pal.dark { 0.24 } else { 0.12 };
    let bg = theme::mix(pal.card, accent, tint);
    p.circle_filled(c, 15.0, bg);
    icons::draw(
        p,
        icon,
        Rect::from_center_size(c, vec2(15.0, 15.0)),
        accent,
        1.7,
        bg,
    );
    p.text(
        pos2(rect.left() + PAD + 38.0, c.y),
        Align2::LEFT_CENTER,
        title,
        theme::font_semibold(16.0),
        pal.text,
    );
}

fn notice_font() -> FontId {
    theme::font_medium(12.5)
}

fn notice_text_w(box_w: f32) -> f32 {
    (box_w - 58.0).max(80.0)
}

/// Height of a notice box for `text` inside a column of `width`.
fn notice_h(p: &Painter, text: &str, width: f32) -> f32 {
    let g = p.layout(text.to_owned(), notice_font(), Color32::WHITE, notice_text_w(width));
    g.size().y + 20.0
}

fn notice_tint(notice: &Notice, pal: &Palette) -> Color32 {
    match notice.kind {
        NoticeKind::Info => theme::mode_accent(Mode::Focus, pal.dark),
        NoticeKind::Success => theme::mode_accent(Mode::ShortBreak, pal.dark),
        NoticeKind::Error => pal.danger,
    }
}

fn paint_notice(p: &Painter, rect: Rect, notice: &Notice, pal: &Palette) {
    let color = notice_tint(notice, pal);
    let fill = theme::mix(pal.card, color, if pal.dark { 0.14 } else { 0.08 });
    p.rect_filled(rect, CornerRadius::same(12), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, theme::with_alpha(color, 0.38)),
        StrokeKind::Inside,
    );
    let badge_c = pos2(rect.left() + 22.0, rect.center().y);
    p.circle_filled(badge_c, 8.5, color);
    match notice.kind {
        NoticeKind::Success => icons::draw(
            p,
            Icon::Check,
            Rect::from_center_size(badge_c, vec2(11.0, 11.0)),
            Color32::WHITE,
            2.0,
            color,
        ),
        NoticeKind::Error => {
            p.text(
                badge_c + vec2(0.0, -0.5),
                Align2::CENTER_CENTER,
                "!",
                theme::font_bold(11.5),
                Color32::WHITE,
            );
        }
        NoticeKind::Info => {
            p.text(
                badge_c + vec2(0.0, -0.5),
                Align2::CENTER_CENTER,
                "i",
                theme::font_bold(11.5),
                Color32::WHITE,
            );
        }
    }
    let galley = p.layout(
        notice.text.clone(),
        notice_font(),
        pal.text,
        notice_text_w(rect.width()),
    );
    p.galley(
        pos2(rect.left() + 40.0, rect.center().y - galley.size().y / 2.0),
        galley,
        pal.text,
    );
}

fn count_chip(p: &Painter, x: f32, center_y: f32, text: &str, pal: &Palette) -> f32 {
    let font = theme::font_semibold(11.0);
    let w = measure(p, text, font.clone()) + 20.0;
    let r = Rect::from_center_size(pos2(x + w / 2.0, center_y), vec2(w, 22.0));
    p.rect_filled(r, CornerRadius::same(11), pal.card_alt);
    p.rect_stroke(
        r,
        CornerRadius::same(11),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    p.text(r.center(), Align2::CENTER_CENTER, text, font, pal.text_secondary);
    w
}

#[allow(clippy::too_many_arguments)]
fn pill_chip(
    p: &Painter,
    x: f32,
    y: f32,
    text: &str,
    font: FontId,
    fg: Color32,
    bg: Color32,
    border: Option<Color32>,
) -> f32 {
    let w = measure(p, text, font.clone()) + 20.0;
    let rect = Rect::from_min_size(pos2(x, y), vec2(w, 26.0));
    p.rect_filled(rect, CornerRadius::same(13), bg);
    if let Some(b) = border {
        p.rect_stroke(
            rect,
            CornerRadius::same(13),
            Stroke::new(1.0, b),
            StrokeKind::Inside,
        );
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    w
}

// ---------------------------------------------------------------------------
// Formatting + avatars
// ---------------------------------------------------------------------------

fn format_secs(secs: u64) -> String {
    let total_min = ((secs as f64) / 60.0).round() as u64;
    let h = total_min / 60;
    let m = total_min % 60;
    if h == 0 {
        format!("{m}m")
    } else if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m}m")
    }
}

fn members_label(n: u64) -> String {
    if n == 1 {
        "1 member".to_owned()
    } else {
        format!("{n} members")
    }
}

fn group_meta(g: &GroupInfo) -> String {
    format!(
        "Code {}  ·  {}  ·  {} total focus",
        g.id,
        members_label(g.member_num),
        format_secs(g.total_pomodoro_time)
    )
}

fn last_focus_label(u: &GroupUser, now_ms: i64) -> String {
    let Some(ms) = u.updated_ms.filter(|&ms| ms > 0) else {
        return "No focus yet".to_owned();
    };
    let diff = (now_ms - ms).max(0) / 1000;
    let when = if diff < 60 {
        "just now".to_owned()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    };
    format!("Last focus {when}")
}

fn updated_label(loading: bool, elapsed: Option<Duration>) -> String {
    if loading {
        return "Refreshing…".to_owned();
    }
    match elapsed {
        None => String::new(),
        Some(d) if d.as_secs() < 5 => "Updated just now".to_owned(),
        Some(d) if d.as_secs() < 60 => format!("Updated {}s ago", d.as_secs()),
        Some(d) => format!("Updated {}m ago", (d.as_secs() / 60).max(1)),
    }
}

fn avatar_color(seed: &str, pal: &Palette) -> Color32 {
    let light = [
        Color32::from_rgb(0xF2, 0x59, 0x4D),
        Color32::from_rgb(0x1A, 0xA8, 0x7E),
        Color32::from_rgb(0x35, 0x7B, 0xF0),
        Color32::from_rgb(0xE8, 0x93, 0x0E),
        Color32::from_rgb(0x8B, 0x5C, 0xF6),
    ];
    let dark = [
        Color32::from_rgb(0xFF, 0x6B, 0x5F),
        Color32::from_rgb(0x2E, 0xCC, 0x99),
        Color32::from_rgb(0x5B, 0x9B, 0xFF),
        Color32::from_rgb(0xFF, 0xB4, 0x4D),
        Color32::from_rgb(0xA7, 0x8B, 0xFA),
    ];
    let h = seed.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let palette = if pal.dark { dark } else { light };
    palette[(h % 5) as usize]
}

fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == '.')
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .collect();
    let mut out = String::new();
    match words.len() {
        0 => {}
        1 => {
            for c in words[0].chars().filter(|c| c.is_alphanumeric()).take(2) {
                out.extend(c.to_uppercase());
            }
        }
        _ => {
            for w in words.iter().take(2) {
                if let Some(c) = w.chars().find(|c| c.is_alphanumeric()) {
                    out.extend(c.to_uppercase());
                }
            }
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

fn avatar(p: &Painter, center: egui::Pos2, r: f32, name: &str, seed: &str, square: bool, pal: &Palette) {
    let color = avatar_color(seed, pal);
    let bg = theme::mix(pal.card, color, if pal.dark { 0.26 } else { 0.15 });
    let fg = if pal.dark {
        theme::mix(color, Color32::WHITE, 0.35)
    } else {
        theme::mix(color, Color32::BLACK, 0.18)
    };
    if square {
        let rect = Rect::from_center_size(center, vec2(r * 2.0, r * 2.0));
        p.rect_filled(rect, CornerRadius::same((r * 0.55) as u8), bg);
    } else {
        p.circle_filled(center, r, bg);
    }
    let text = initials(name);
    let size = if text.chars().count() > 1 { r * 0.76 } else { r * 0.92 };
    p.text(
        center + vec2(0.0, -0.5),
        Align2::CENTER_CENTER,
        text,
        theme::font_bold(size),
        fg,
    );
}

// ---------------------------------------------------------------------------
// Signed-out state
// ---------------------------------------------------------------------------

fn sign_in(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let intro = "Sign in with your existing Focus To-Do account to join groups by invite code, appear on real leaderboards and sync the focus sessions you complete here.";
    let legal = "Unofficial integration: Rust-To-Do is not affiliated with Focus To-Do. Your password is sent only to Focus To-Do to sign in and is never saved on this device.";
    let intro_galley = p.layout(intro.to_owned(), theme::font_regular(13.0), pal.text_secondary, inner_w - 4.0);
    let legal_galley = p.layout(legal.to_owned(), theme::font_regular(11.5), pal.text_muted, inner_w - 4.0);
    let auth_notice = app.groups.auth_notice.clone();
    let n_h = auth_notice
        .as_ref()
        .map_or(0.0, |n| notice_h(&p, &n.text, inner_w));
    let notice_block = if auth_notice.is_some() { 12.0 + n_h } else { 0.0 };

    let hero_top = 22.0;
    let hero_h = 46.0;
    let mut y = hero_top + hero_h + 12.0;
    let intro_y = y;
    y += intro_galley.size().y + 6.0;
    let legal_y = y;
    y += legal_galley.size().y + 16.0;
    let email_label_y = y + 7.0;
    y += 22.0;
    let email_rel = Rect::from_min_size(pos2(0.0, y), vec2(inner_w, FIELD_H));
    y += FIELD_H + 12.0;
    let pass_label_y = y + 7.0;
    y += 22.0;
    let pass_rel = Rect::from_min_size(pos2(0.0, y), vec2(inner_w, FIELD_H));
    y += FIELD_H + 16.0;
    let btn_rel = Rect::from_min_size(pos2(0.0, y), vec2(inner_w, 46.0));
    y += 46.0;
    let notice_top = y + 12.0;
    y += notice_block + 22.0;
    let h = y;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    let left = rect.left() + PAD;
    let top = rect.top();

    let bc = pos2(left + 22.0, top + hero_top + 22.0);
    let tint = if pal.dark { 0.24 } else { 0.12 };
    let badge_bg = theme::mix(pal.card, accent, tint);
    p.circle_filled(bc, 22.0, badge_bg);
    icons::draw(
        &p,
        Icon::Group,
        Rect::from_center_size(bc, vec2(22.0, 22.0)),
        accent,
        1.8,
        badge_bg,
    );
    p.text(
        pos2(left + 56.0, top + hero_top + 15.0),
        Align2::LEFT_CENTER,
        "Join Focus To-Do groups",
        theme::font_bold(19.0),
        pal.text,
    );
    p.text(
        pos2(left + 56.0, top + hero_top + 35.0),
        Align2::LEFT_CENTER,
        "Connect Rust-To-Do to the real community leaderboards.",
        theme::font_regular(12.5),
        pal.text_secondary,
    );
    p.galley(pos2(left, top + intro_y), intro_galley, pal.text_secondary);
    p.galley(pos2(left, top + legal_y), legal_galley, pal.text_muted);

    p.text(
        pos2(left, top + email_label_y),
        Align2::LEFT_CENTER,
        "Focus To-Do email",
        theme::font_semibold(12.0),
        pal.text_secondary,
    );
    let email_rect = email_rel.translate(vec2(left, top));
    let email_resp = text_field(
        ui,
        email_rect,
        "group_email",
        &mut app.groups.email_input,
        "you@example.com",
        false,
        pal,
        accent,
    );

    p.text(
        pos2(left, top + pass_label_y),
        Align2::LEFT_CENTER,
        "Password",
        theme::font_semibold(12.0),
        pal.text_secondary,
    );
    let pass_rect = pass_rel.translate(vec2(left, top));
    let pass_resp = text_field(
        ui,
        pass_rect,
        "group_password",
        &mut app.groups.password_input,
        "Your Focus To-Do password",
        true,
        pal,
        accent,
    );

    let enter = (email_resp.lost_focus() || pass_resp.lost_focus())
        && ui.input(|i| i.key_pressed(Key::Enter));
    let btn_rect = btn_rel.translate(vec2(left, top));
    let busy = app.groups.login_pending;
    let clicked = button(
        ui,
        btn_rect,
        "group_signin",
        if busy { "Signing in…" } else { "Sign in" },
        None,
        Btn::Primary,
        !busy,
        pal,
        accent,
    );
    if !busy && (clicked || enter) {
        app.group_start_login();
    }
    if let Some(n) = &auth_notice {
        paint_notice(
            &p,
            Rect::from_min_size(pos2(left, top + notice_top), vec2(inner_w, n_h)),
            n,
            pal,
        );
    }
}

fn how_card(ui: &mut Ui, pal: &Palette, accent: Color32) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;
    let steps: [(&str, &str); 3] = [
        (
            "Join a group",
            "Enter an invite code from its owner, or pick a recommended public group.",
        ),
        (
            "Become Rust-To-Do",
            "Set your display name to “Rust-To-Do” in one click so friends recognise you.",
        ),
        (
            "Sync your score",
            "Finished focus sessions upload automatically and update your group leaderboard.",
        ),
    ];
    let row_h = 46.0;
    let foot = "After signing in, the session token issued by Focus To-Do is stored locally so you stay connected between launches. Sign out at any time.";
    let foot_galley = p.layout(foot.to_owned(), theme::font_regular(11.5), pal.text_muted, inner_w - 4.0);
    let top = TOP + HEAD_H + 10.0;
    let foot_top = top + steps.len() as f32 * row_h + 6.0;
    let h = foot_top + foot_galley.size().y + 20.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    section_head(&p, rect, pal, "How it works", Icon::Target, accent);
    let left = rect.left() + PAD;
    let desc_font = theme::font_regular(12.0);
    for (i, step) in steps.iter().enumerate() {
        let (title, desc) = *step;
        let ry = rect.top() + top + i as f32 * row_h;
        let cy = ry + row_h / 2.0 - 2.0;
        let badge = pos2(left + 13.0, cy);
        p.circle_filled(
            badge,
            13.0,
            theme::mix(pal.card, accent, if pal.dark { 0.24 } else { 0.12 }),
        );
        p.text(
            badge + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            format!("{}", i + 1),
            theme::font_bold(12.0),
            accent,
        );
        p.text(
            pos2(left + 38.0, cy - 8.0),
            Align2::LEFT_CENTER,
            title,
            theme::font_semibold(13.5),
            pal.text,
        );
        let desc_fit = truncate(&p, desc, desc_font.clone(), inner_w - 40.0);
        p.text(
            pos2(left + 38.0, cy + 9.0),
            Align2::LEFT_CENTER,
            desc_fit,
            desc_font.clone(),
            pal.text_secondary,
        );
    }
    p.galley(pos2(left, rect.top() + foot_top), foot_galley, pal.text_muted);
}

// ---------------------------------------------------------------------------
// Signed-in list view
// ---------------------------------------------------------------------------

fn list(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    if let Some(notice) = app.groups.page_notice.clone() {
        let p = ui.painter().clone();
        let width = ui.available_width();
        let h = notice_h(&p, &notice.text, width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        paint_notice(&p, rect, &notice, pal);
    }
    account_card(app, ui, pal, accent);
    join_card(app, ui, pal, accent);
    my_groups_card(app, ui, pal, accent);
    discover_card(app, ui, pal, accent);
}

fn account_card(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let Some(acc) = app.group_account().cloned() else {
        return;
    };
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let helper = "Shown on every Focus To-Do group leaderboard. Click “Save name” to apply it to your account.";
    let helper_galley = p.layout(helper.to_owned(), theme::font_regular(12.0), pal.text_secondary, inner_w - 4.0);
    let account_notice = app.groups.account_notice.clone();
    let n_h = account_notice
        .as_ref()
        .map_or(0.0, |n| notice_h(&p, &n.text, inner_w));
    let notice_block = if account_notice.is_some() { 10.0 + n_h } else { 0.0 };

    let top = 20.0;
    let header_h = 48.0;
    let divider_y = top + header_h + 8.0;
    let label_y = divider_y + 18.0;
    let field_top = label_y + 12.0;
    let helper_y = field_top + FIELD_H + 8.0;
    let notice_top = helper_y + helper_galley.size().y + 10.0;
    let strip_top = helper_y + helper_galley.size().y + notice_block + 14.0;
    let h = strip_top + 42.0 + 20.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    let left = rect.left() + PAD;
    let top_abs = rect.top();

    // Identity row -----------------------------------------------------------
    avatar(&p, pos2(left + 24.0, top_abs + top + 24.0), 24.0, &acc.name, &acc.uid, false, pal);
    let name_max = (inner_w - 62.0 - 118.0).max(60.0);
    let name_font = theme::font_semibold(16.0);
    let display_name = if acc.name.trim().is_empty() {
        "Focus To-Do user"
    } else {
        acc.name.as_str()
    };
    let name_text = truncate(&p, display_name, name_font.clone(), name_max);
    p.text(
        pos2(left + 60.0, top_abs + top + 15.0),
        Align2::LEFT_CENTER,
        name_text,
        name_font,
        pal.text,
    );
    let email_font = theme::font_regular(12.0);
    let email_text = truncate(&p, &acc.email, email_font.clone(), name_max);
    p.text(
        pos2(left + 60.0, top_abs + top + 35.0),
        Align2::LEFT_CENTER,
        email_text,
        email_font,
        pal.text_secondary,
    );

    let green = theme::mode_accent(Mode::ShortBreak, pal.dark);
    let pill_font = theme::font_semibold(11.5);
    let connected = "Connected";
    let pill_w = 12.0 + 7.0 + 6.0 + measure(&p, connected, pill_font.clone()) + 12.0;
    let pill = Rect::from_min_size(
        pos2(left + inner_w - pill_w, top_abs + top + 4.0),
        vec2(pill_w, 26.0),
    );
    p.rect_filled(
        pill,
        CornerRadius::same(13),
        theme::mix(pal.card, green, if pal.dark { 0.18 } else { 0.11 }),
    );
    p.rect_stroke(
        pill,
        CornerRadius::same(13),
        Stroke::new(1.0, theme::with_alpha(green, 0.35)),
        StrokeKind::Inside,
    );
    p.circle_filled(pos2(pill.left() + 14.0, pill.center().y), 3.5, green);
    p.text(
        pos2(pill.left() + 24.0, pill.center().y),
        Align2::LEFT_CENTER,
        connected,
        pill_font,
        theme::mix(green, pal.text, if pal.dark { 0.15 } else { 0.0 }),
    );
    let signout_rect = Rect::from_min_size(
        pos2(left + inner_w - 78.0, top_abs + top + 32.0),
        vec2(78.0, 26.0),
    );
    let signout = button(ui, signout_rect, "group_signout", "Sign out", None, Btn::Ghost, true, pal, accent);

    p.hline(
        left..=(left + inner_w),
        top_abs + divider_y,
        Stroke::new(1.0, pal.border),
    );
    p.text(
        pos2(left, top_abs + label_y),
        Align2::LEFT_CENTER,
        "Display name",
        theme::font_semibold(12.0),
        pal.text_secondary,
    );

    // Display-name editor ------------------------------------------------------
    let save_w = 120.0;
    let field_rect = Rect::from_min_size(
        pos2(left, top_abs + field_top),
        vec2(inner_w - save_w - 10.0, FIELD_H),
    );
    let save_rect = Rect::from_min_size(
        pos2(left + inner_w - save_w, top_abs + field_top),
        vec2(save_w, FIELD_H),
    );
    let edit_resp = text_field(
        ui,
        field_rect,
        "group_name",
        &mut app.groups.name_input,
        "Display name",
        false,
        pal,
        accent,
    );
    let enter = edit_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let busy = app.groups.rename_pending;
    let save = button(
        ui,
        save_rect,
        "group_save_name",
        if busy { "Saving…" } else { "Save name" },
        None,
        Btn::Primary,
        !busy,
        pal,
        accent,
    );

    p.galley(pos2(left, top_abs + helper_y), helper_galley, pal.text_secondary);
    if let Some(n) = &account_notice {
        paint_notice(
            &p,
            Rect::from_min_size(pos2(left, top_abs + notice_top), vec2(inner_w, n_h)),
            n,
            pal,
        );
    }

    // Local score strip ---------------------------------------------------------
    let strip = Rect::from_min_size(pos2(left, top_abs + strip_top), vec2(inner_w, 42.0));
    p.rect_filled(strip, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        strip,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    icons::draw_tomato(&p, pos2(strip.left() + 18.0, strip.center().y + 0.5), 6.5);
    let lf = theme::font_regular(12.0);
    let vf = theme::font_semibold(12.5);
    let today = model::today();
    let mut x = strip.left() + 32.0;
    p.text(
        pos2(x, strip.center().y),
        Align2::LEFT_CENTER,
        "Today",
        lf.clone(),
        pal.text_secondary,
    );
    x += measure(&p, "Today", lf.clone()) + 6.0;
    let today_s = format_secs(app.data.day_focus_seconds(today));
    p.text(
        pos2(x, strip.center().y),
        Align2::LEFT_CENTER,
        &today_s,
        vf.clone(),
        pal.text,
    );
    x += measure(&p, &today_s, vf.clone()) + 18.0;
    p.text(
        pos2(x, strip.center().y),
        Align2::LEFT_CENTER,
        "This week",
        lf.clone(),
        pal.text_secondary,
    );
    x += measure(&p, "This week", lf.clone()) + 6.0;
    let week_s = format_secs(app.data.week_focus_seconds(today));
    p.text(
        pos2(x, strip.center().y),
        Align2::LEFT_CENTER,
        &week_s,
        vf.clone(),
        pal.text,
    );

    let (status, status_color) = if acc.pending_secs > 0 {
        if app.groups.upload_pending {
            ("Syncing score…".to_owned(), theme::amber(pal.dark))
        } else {
            (
                format!("{} waiting to sync", format_secs(acc.pending_secs)),
                theme::amber(pal.dark),
            )
        }
    } else {
        ("Score in sync".to_owned(), pal.text_muted)
    };
    p.text(
        pos2(strip.right() - 14.0, strip.center().y),
        Align2::RIGHT_CENTER,
        status,
        theme::font_medium(11.5),
        status_color,
    );

    if signout {
        app.group_logout();
    } else if !busy && (save || enter) {
        app.group_save_name();
    }
}

fn join_card(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let desc = "Enter the invite code your group owner shared (for example SSZ5C).";
    let desc_galley = p.layout(desc.to_owned(), theme::font_regular(12.0), pal.text_secondary, inner_w - 4.0);
    let hint = format!("Focus To-Do lets each account join up to {MAX_GROUPS} groups at the same time.");
    let hint_galley = p.layout(hint, theme::font_regular(11.5), pal.text_muted, inner_w - 4.0);
    let join_notice = app.groups.join_notice.clone();
    let n_h = join_notice
        .as_ref()
        .map_or(0.0, |n| notice_h(&p, &n.text, inner_w));
    let notice_block = if join_notice.is_some() { 10.0 + n_h } else { 0.0 };

    let top = TOP + HEAD_H + 10.0;
    let desc_y = top;
    let row_y = desc_y + desc_galley.size().y + 10.0;
    let btn_w = 96.0;
    let field_rel = Rect::from_min_size(pos2(0.0, row_y), vec2(inner_w - btn_w - 10.0, FIELD_H));
    let btn_rel = Rect::from_min_size(pos2(inner_w - btn_w, row_y), vec2(btn_w, FIELD_H));
    let hint_y = row_y + FIELD_H + 8.0;
    let notice_top = hint_y + hint_galley.size().y + 10.0;
    let h = hint_y + hint_galley.size().y + notice_block + 20.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    section_head(&p, rect, pal, "Join a group", Icon::Plus, accent);
    let left = rect.left() + PAD;
    let top_abs = rect.top();
    p.galley(pos2(left, top_abs + desc_y), desc_galley, pal.text_secondary);

    let field_abs = field_rel.translate(vec2(left, top_abs));
    let enter = {
        let resp = text_field(
            ui,
            field_abs,
            "group_join_code",
            &mut app.groups.join_input,
            "Invite code",
            false,
            pal,
            accent,
        );
        if resp.changed() {
            let cleaned: String = app
                .groups
                .join_input
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_uppercase())
                .take(16)
                .collect();
            if cleaned != app.groups.join_input {
                app.groups.join_input = cleaned;
            }
        }
        resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
    };

    let code = app.groups.join_input.trim().to_ascii_uppercase();
    let pending = app.groups.join_pending;
    let code_pending = pending
        && app
            .groups
            .join_target
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case(&code));
    let can_join = !code.is_empty() && !pending;
    let btn_abs = btn_rel.translate(vec2(left, top_abs));
    let label = if code_pending { "Joining…" } else { "Join" };
    let clicked = button(ui, btn_abs, "group_join_btn", label, None, Btn::Primary, can_join, pal, accent);

    p.galley(pos2(left, top_abs + hint_y), hint_galley, pal.text_muted);
    if let Some(n) = &join_notice {
        paint_notice(
            &p,
            Rect::from_min_size(pos2(left, top_abs + notice_top), vec2(inner_w, n_h)),
            n,
            pal,
        );
    }

    if can_join && (clicked || enter) {
        app.group_join_code();
    }
}

fn my_groups_card(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let groups = app.groups.my_groups.clone();
    let pending = app.groups.groups_pending;
    let error = app.groups.groups_error.clone();

    let initial_loading = pending && groups.is_empty();
    let err_h = error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w));
    let empty_text = "You haven't joined any group yet. Enter an invite code above, or join one of the recommended groups below.";
    let empty_galley = p.layout(empty_text.to_owned(), theme::font_regular(12.5), pal.text_secondary, inner_w - 4.0);

    let top = TOP + HEAD_H + 10.0;
    let err_y = top;
    let show_err = error.is_some() && !groups.is_empty();
    let body_y = if show_err { err_y + err_h + 8.0 } else { top };
    let body_h = if initial_loading {
        46.0
    } else if groups.is_empty() {
        if error.is_some() {
            err_h + 12.0 + 38.0
        } else {
            empty_galley.size().y + 2.0
        }
    } else {
        groups.len() as f32 * GROUP_ROW
    };
    let h = body_y + body_h + 18.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    section_head(&p, rect, pal, "My groups", Icon::Group, accent);
    let left = rect.left() + PAD;
    let top_abs = rect.top();

    let title_w = measure(&p, "My groups", theme::font_semibold(16.0));
    count_chip(
        &p,
        left + 38.0 + title_w + 10.0,
        top_abs + TOP + 15.0,
        &format!("{} / {}", groups.len(), MAX_GROUPS),
        pal,
    );

    let refresh_w = 120.0;
    let refresh_rect = Rect::from_min_size(
        pos2(left + inner_w - refresh_w, top_abs + TOP),
        vec2(refresh_w, 30.0),
    );
    let refresh = button(
        ui,
        refresh_rect,
        "groups_refresh",
        if pending { "Refreshing…" } else { "Refresh" },
        Some(Icon::Reset),
        Btn::Secondary,
        !pending,
        pal,
        accent,
    );

    if show_err {
        if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, top_abs + err_y), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
        }
    }

    let body_abs = top_abs + body_y;
    let mut clicked: Option<String> = None;
    let mut retry = false;
    let name_font = theme::font_semibold(14.5);
    let meta_font = theme::font_regular(12.0);
    if initial_loading {
        p.text(
            pos2(left, body_abs + 22.0),
            Align2::LEFT_CENTER,
            "Loading your groups…",
            theme::font_regular(12.5),
            pal.text_secondary,
        );
    } else if groups.is_empty() {
        if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, body_abs), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
            let retry_rect = Rect::from_min_size(
                pos2(left, body_abs + err_h + 12.0),
                vec2(112.0, 38.0),
            );
            if button(
                ui,
                retry_rect,
                "groups_retry",
                "Try again",
                Some(Icon::Reset),
                Btn::Primary,
                !pending,
                pal,
                accent,
            ) {
                retry = true;
            }
        } else {
            p.galley(pos2(left, body_abs), empty_galley, pal.text_secondary);
        }
    } else {
        for (i, g) in groups.iter().enumerate() {
            let row = Rect::from_min_size(
                pos2(left, body_abs + i as f32 * GROUP_ROW),
                vec2(inner_w, GROUP_ROW),
            );
            let hit_rect = Rect::from_min_size(
                pos2(left - 8.0, row.top()),
                vec2(inner_w + 16.0, GROUP_ROW),
            );
            let resp = ui
                .interact(hit_rect, id(("mygroup", &g.id)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
            if hov > 0.01 {
                let hr = Rect::from_min_size(
                    pos2(left - 8.0, row.top() + 1.0),
                    vec2(inner_w + 16.0, GROUP_ROW - 2.0),
                );
                p.rect_filled(hr, CornerRadius::same(12), theme::mix(pal.card, pal.text, 0.045 * hov));
            }
            avatar(&p, pos2(left + 22.0, row.center().y), 18.0, &g.name, &g.id, true, pal);
            let text_x = left + 52.0;
            let text_max = (inner_w - 52.0 - 26.0).max(40.0);
            let raw_name = if g.name.trim().is_empty() { g.id.as_str() } else { g.name.as_str() };
            let name_text = truncate(&p, raw_name, name_font.clone(), text_max);
            p.text(
                pos2(text_x, row.center().y - 9.5),
                Align2::LEFT_CENTER,
                name_text,
                name_font.clone(),
                pal.text,
            );
            let meta_text = truncate(&p, &group_meta(g), meta_font.clone(), text_max);
            p.text(
                pos2(text_x, row.center().y + 9.5),
                Align2::LEFT_CENTER,
                meta_text,
                meta_font.clone(),
                pal.text_secondary,
            );
            icons::draw(
                &p,
                Icon::ChevronRight,
                Rect::from_center_size(pos2(left + inner_w - 12.0, row.center().y), vec2(16.0, 16.0)),
                theme::mix(pal.text_muted, accent, hov),
                1.8,
                pal.card,
            );
            if i + 1 < groups.len() {
                p.hline(
                    (left + 2.0)..=(left + inner_w - 2.0),
                    row.bottom(),
                    Stroke::new(1.0, pal.border),
                );
            }
            if resp.clicked() {
                clicked = Some(g.id.clone());
            }
        }
    }

    if retry || refresh {
        app.group_refresh();
    } else if let Some(id) = clicked {
        app.group_select(&id);
    }
}

fn discover_card(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let groups = app.groups.discover.clone();
    let pending = app.groups.discover_pending;
    let loaded = app.groups.discover_loaded;
    let error = app.groups.discover_error.clone();
    let join_pending = app.groups.join_pending;
    let join_target = app.groups.join_target.clone();
    let joined: HashSet<String> = app.groups.my_groups.iter().map(|g| g.id.clone()).collect();

    let desc = "Public groups suggested by Focus To-Do. Join with one click — no code needed.";
    let desc_galley = p.layout(desc.to_owned(), theme::font_regular(12.0), pal.text_secondary, inner_w - 4.0);
    let loading_empty = groups.is_empty() && error.is_none() && (pending || !loaded);
    let err_h = error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w));
    let empty_text = "No more groups to suggest right now. Check back a little later.";
    let empty_galley = p.layout(empty_text.to_owned(), theme::font_regular(12.5), pal.text_secondary, inner_w - 4.0);

    let top = TOP + HEAD_H + 10.0;
    let desc_y = top;
    let err_y = desc_y + desc_galley.size().y + 10.0;
    let show_err = error.is_some() && !groups.is_empty();
    let body_y = if show_err { err_y + err_h + 8.0 } else { err_y };
    let body_h = if !groups.is_empty() {
        groups.len() as f32 * GROUP_ROW
    } else if loading_empty {
        46.0
    } else if error.is_some() {
        err_h + 12.0 + 38.0
    } else {
        empty_galley.size().y + 2.0
    };
    let h = body_y + body_h + 18.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    section_head(&p, rect, pal, "Recommended groups", Icon::Globe, accent);
    let left = rect.left() + PAD;
    let top_abs = rect.top();
    p.galley(pos2(left, top_abs + desc_y), desc_galley, pal.text_secondary);

    let more_w = 132.0;
    let more_rect = Rect::from_min_size(
        pos2(left + inner_w - more_w, top_abs + TOP),
        vec2(more_w, 30.0),
    );
    let more_label = if pending && !groups.is_empty() { "Loading…" } else { "Show others" };
    let more = button(
        ui,
        more_rect,
        "discover_more",
        more_label,
        Some(Icon::Reset),
        Btn::Secondary,
        !pending,
        pal,
        accent,
    );

    if show_err {
        if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, top_abs + err_y), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
        }
    }

    let body_abs = top_abs + body_y;
    let mut retry = false;
    let mut join: Option<(String, String)> = None;
    let name_font = theme::font_semibold(14.5);
    let meta_font = theme::font_regular(12.0);

    if groups.is_empty() {
        if loading_empty {
            p.text(
                pos2(left, body_abs + 22.0),
                Align2::LEFT_CENTER,
                "Finding suggested groups…",
                theme::font_regular(12.5),
                pal.text_secondary,
            );
        } else if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, body_abs), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
            let retry_rect = Rect::from_min_size(
                pos2(left, body_abs + err_h + 12.0),
                vec2(112.0, 38.0),
            );
            if button(
                ui,
                retry_rect,
                "discover_retry",
                "Try again",
                Some(Icon::Reset),
                Btn::Primary,
                !pending,
                pal,
                accent,
            ) {
                retry = true;
            }
        } else {
            p.galley(pos2(left, body_abs), empty_galley, pal.text_secondary);
        }
    } else {
        let btn_w = 96.0;
        for (i, g) in groups.iter().enumerate() {
            let row = Rect::from_min_size(
                pos2(left, body_abs + i as f32 * GROUP_ROW),
                vec2(inner_w, GROUP_ROW),
            );
            avatar(&p, pos2(left + 22.0, row.center().y), 18.0, &g.name, &g.id, true, pal);
            let text_x = left + 52.0;
            let text_max = (inner_w - 52.0 - btn_w - 18.0).max(40.0);
            let raw_name = if g.name.trim().is_empty() { g.id.as_str() } else { g.name.as_str() };
            let name_text = truncate(&p, raw_name, name_font.clone(), text_max);
            p.text(
                pos2(text_x, row.center().y - 9.5),
                Align2::LEFT_CENTER,
                name_text,
                name_font.clone(),
                pal.text,
            );
            let meta_text = truncate(&p, &group_meta(g), meta_font.clone(), text_max);
            p.text(
                pos2(text_x, row.center().y + 9.5),
                Align2::LEFT_CENTER,
                meta_text,
                meta_font.clone(),
                pal.text_secondary,
            );

            let btn_rect = Rect::from_min_size(
                pos2(left + inner_w - btn_w, row.center().y - 17.0),
                vec2(btn_w, 34.0),
            );
            if joined.contains(&g.id) {
                let green = theme::mode_accent(Mode::ShortBreak, pal.dark);
                p.rect_filled(
                    btn_rect,
                    CornerRadius::same(12),
                    theme::mix(pal.card, green, if pal.dark { 0.16 } else { 0.10 }),
                );
                p.text(
                    btn_rect.center(),
                    Align2::CENTER_CENTER,
                    "Joined",
                    theme::font_semibold(12.5),
                    pal.text_secondary,
                );
            } else {
                let is_target = join_target.as_deref() == Some(g.id.as_str());
                let label = if is_target { "Joining…" } else { "Join" };
                if button(
                    ui,
                    btn_rect,
                    ("discover_join", &g.id),
                    label,
                    None,
                    Btn::Primary,
                    !join_pending,
                    pal,
                    accent,
                ) {
                    join = Some((g.id.clone(), g.name.clone()));
                }
            }
            if i + 1 < groups.len() {
                p.hline(
                    (left + 2.0)..=(left + inner_w - 2.0),
                    row.bottom(),
                    Stroke::new(1.0, pal.border),
                );
            }
        }
    }

    if retry || more {
        app.group_show_more();
    } else if let Some((id, name)) = join {
        app.group_join_recommended(&id, &name);
    }
}

// ---------------------------------------------------------------------------
// Group detail + leaderboard
// ---------------------------------------------------------------------------

fn detail(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32) {
    let Some(group_id) = app.data.selected_group.clone() else {
        return;
    };
    let Some(acc) = app.group_account().cloned() else {
        return;
    };
    let p = ui.painter().clone();
    let width = ui.available_width();

    let (back_row, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    let back_rect = Rect::from_min_size(pos2(back_row.left() - 10.0, back_row.top()), vec2(146.0, 32.0));
    if button(ui, back_rect, "group_back", "←  All groups", None, Btn::Ghost, true, pal, accent) {
        app.group_back();
        return;
    }

    if let Some(notice) = app.groups.page_notice.clone() {
        let h = notice_h(&p, &notice.text, width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        paint_notice(&p, rect, &notice, pal);
    }

    group_header(app, ui, pal, accent, &group_id);
    leaderboard(app, ui, pal, accent, &group_id, &acc.uid);
    chat_card(app, ui, pal, accent, &group_id, &acc.uid);
}

fn group_header(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32, group_id: &str) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let d = app.groups.detail.as_ref().filter(|d| d.id == group_id);
    let info: Option<GroupInfo> = d
        .and_then(|d| d.group.clone())
        .or_else(|| app.groups.my_groups.iter().find(|g| g.id == group_id).cloned());
    let loading = d.map_or(true, |d| d.loading);
    let confirm = app.groups.confirm_leave;
    let leave_pending = app.groups.leave_pending;
    let leave_error = app.groups.leave_error.clone();

    let name = info
        .as_ref()
        .map(|g| g.name.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| group_id.to_owned());
    let profile = match &info {
        Some(g) if !g.profile.trim().is_empty() => g.profile.trim().to_owned(),
        Some(_) => "No group description.".to_owned(),
        None if loading => "Loading group details…".to_owned(),
        None => "No group description.".to_owned(),
    };

    let top = 20.0;
    let row_h = 48.0;
    let chips_y = top + row_h + 10.0;
    let confirm_hline_y = chips_y + 26.0 + 12.0;
    let confirm_row_y = confirm_hline_y + 12.0;
    let confirm_h = 36.0;
    let err_h = leave_error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w));
    let err_top = confirm_row_y + confirm_h + 10.0;

    let mut h = chips_y + 26.0 + 18.0;
    if confirm {
        h = confirm_row_y + confirm_h + if leave_error.is_some() { 10.0 + err_h } else { 0.0 } + 18.0;
    }

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    let left = rect.left() + PAD;
    let top_abs = rect.top();

    // Avatar, name and description -------------------------------------------
    avatar(&p, pos2(left + 24.0, top_abs + top + 24.0), 24.0, &name, group_id, true, pal);
    let name_max = (inner_w - 62.0 - 118.0 - 12.0).max(60.0);
    let name_font = theme::font_bold(19.0);
    let name_text = truncate(&p, &name, name_font.clone(), name_max);
    p.text(
        pos2(left + 64.0, top_abs + top + 16.0),
        Align2::LEFT_CENTER,
        name_text,
        name_font,
        pal.text,
    );
    let profile_font = theme::font_regular(12.5);
    let profile_text = truncate(&p, &profile, profile_font.clone(), name_max);
    p.text(
        pos2(left + 64.0, top_abs + top + 37.0),
        Align2::LEFT_CENTER,
        profile_text,
        profile_font,
        pal.text_secondary,
    );

    // Chips --------------------------------------------------------------------
    let chip_font = theme::font_medium(11.5);
    let accent_fg = if pal.dark {
        theme::mix(accent, Color32::WHITE, 0.22)
    } else {
        accent
    };
    let accent_bg = theme::mix(pal.card, accent, if pal.dark { 0.20 } else { 0.10 });
    let mut cx = left;
    let code_text = truncate(&p, &format!("Code {group_id}"), chip_font.clone(), inner_w - 20.0);
    cx += pill_chip(&p, cx, top_abs + chips_y, &code_text, chip_font.clone(), accent_fg, accent_bg, None) + 8.0;
    if let Some(g) = &info {
        let members = members_label(g.member_num);
        if cx + measure(&p, &members, chip_font.clone()) + 20.0 <= left + inner_w {
            cx += pill_chip(
                &p,
                cx,
                top_abs + chips_y,
                &members,
                chip_font.clone(),
                pal.text_secondary,
                pal.card_alt,
                Some(pal.border),
            ) + 8.0;
        }
        let total = format!("{} total focus", format_secs(g.total_pomodoro_time));
        if cx + measure(&p, &total, chip_font.clone()) + 20.0 <= left + inner_w {
            pill_chip(
                &p,
                cx,
                top_abs + chips_y,
                &total,
                chip_font.clone(),
                pal.text_secondary,
                pal.card_alt,
                Some(pal.border),
            );
        }
    }

    // Leave button / inline confirmation -------------------------------------
    let mut set_confirm = false;
    let mut cancel = false;
    let mut do_leave = false;
    if !confirm {
        let r = Rect::from_min_size(
            pos2(left + inner_w - 112.0, top_abs + top + (row_h - 36.0) / 2.0),
            vec2(112.0, 36.0),
        );
        if button(ui, r, "group_leave", "Leave group", None, Btn::Danger, !leave_pending, pal, accent) {
            set_confirm = true;
        }
    } else {
        p.hline(
            left..=(left + inner_w),
            top_abs + confirm_hline_y,
            Stroke::new(1.0, pal.border),
        );
        let cy = top_abs + confirm_row_y;
        let cancel_r = Rect::from_min_size(pos2(left + inner_w - 86.0 - 10.0 - 96.0, cy), vec2(86.0, confirm_h));
        let leave_r = Rect::from_min_size(pos2(left + inner_w - 96.0, cy), vec2(96.0, confirm_h));
        let text_max = (inner_w - 86.0 - 10.0 - 96.0 - 16.0).max(60.0);
        let t1 = format!("Leave {name}?");
        let t1_font = theme::font_semibold(14.0);
        let t1_fit = truncate(&p, &t1, t1_font.clone(), text_max);
        p.text(pos2(left, cy + 11.0), Align2::LEFT_CENTER, t1_fit, t1_font, pal.text);
        let t2 = "You'll stop appearing on this leaderboard. You can rejoin with the code if there is room.";
        let t2_font = theme::font_regular(11.5);
        let t2_fit = truncate(&p, t2, t2_font.clone(), text_max);
        p.text(pos2(left, cy + 27.0), Align2::LEFT_CENTER, t2_fit, t2_font, pal.text_secondary);
        if button(ui, cancel_r, "group_leave_cancel", "Cancel", None, Btn::Secondary, !leave_pending, pal, accent) {
            cancel = true;
        }
        if button(
            ui,
            leave_r,
            "group_leave_confirm",
            if leave_pending { "Leaving…" } else { "Leave" },
            None,
            Btn::DangerSolid,
            !leave_pending,
            pal,
            accent,
        ) {
            do_leave = true;
        }
        if let Some(e) = &leave_error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, top_abs + err_top), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
        }
    }

    if set_confirm {
        app.groups.confirm_leave = true;
        app.groups.leave_error = None;
    } else if cancel {
        app.groups.confirm_leave = false;
        app.groups.leave_error = None;
    } else if do_leave {
        app.group_leave();
    }
}

fn leaderboard(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32, group_id: &str, my_uid: &str) {
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let d = app.groups.detail.as_ref().filter(|d| d.id == group_id);
    let users: Vec<GroupUser> = d.map(|d| d.users.clone()).unwrap_or_default();
    let loading = d.map_or(true, |d| d.loading);
    let error = d.and_then(|d| d.error.clone());
    let fetched_at = d.map(|d| d.fetched_at);
    let local_focus = app.timer.mode == Mode::Focus && app.timer.running;
    let now_ms = model::now_ms();

    let top = TOP;
    let head_h = HEAD_H;
    let col_h = 28.0;
    let content_y0 = top + head_h + col_h;

    let err_h = error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w));
    let err_block = if error.is_some() { 10.0 + err_h + 10.0 } else { 0.0 };
    let list_y = content_y0 + err_block;
    let list_h = if users.is_empty() {
        86.0
    } else {
        users.len() as f32 * MEMBER_ROW
    };
    let footer_text = "Scores update as members finish focus sessions. This leaderboard refreshes automatically every 30 seconds while you are focusing, otherwise every minute.";
    let footer_galley = p.layout(footer_text.to_owned(), theme::font_regular(11.5), pal.text_muted, inner_w - 4.0);
    let footer_top = list_y + list_h + 8.0;
    let h = footer_top + 10.0 + footer_galley.size().y + 14.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    let left = rect.left() + PAD;
    let top_abs = rect.top();

    section_head(&p, rect, pal, "Leaderboard", Icon::Stats, accent);
    let mut retry = false;
    if error.is_some() && users.is_empty() {
        let r = Rect::from_min_size(
            pos2(left + inner_w - 96.0, top_abs + TOP + 2.0),
            vec2(96.0, 26.0),
        );
        if button(ui, r, "leaderboard_retry", "Try again", Some(Icon::Reset), Btn::Secondary, !loading, pal, accent) {
            retry = true;
        }
    } else {
        let updated = updated_label(loading, fetched_at.map(|t| t.elapsed()));
        p.text(
            pos2(left + inner_w, top_abs + TOP + 15.0),
            Align2::RIGHT_CENTER,
            updated,
            theme::font_regular(11.5),
            pal.text_muted,
        );
    }

    // Column geometry: rank | member | today | week
    let col_w = 68.0;
    let week_right = left + inner_w - 4.0;
    let today_right = week_right - col_w - 10.0;
    let name_x = left + 78.0;
    let name_max = (today_right - col_w + 8.0 - name_x - 10.0).max(80.0);

    let header_cy = top_abs + top + head_h + col_h / 2.0;
    let col_font = theme::font_semibold(10.5);
    p.text(pos2(left + 24.0, header_cy), Align2::CENTER_CENTER, "RANK", col_font.clone(), pal.text_muted);
    p.text(pos2(left + 78.0, header_cy), Align2::LEFT_CENTER, "MEMBER", col_font.clone(), pal.text_muted);
    p.text(pos2(today_right, header_cy), Align2::RIGHT_CENTER, "TODAY", col_font.clone(), pal.text_muted);
    p.text(pos2(week_right, header_cy), Align2::RIGHT_CENTER, "WEEK", col_font.clone(), pal.text_muted);
    p.hline(
        left..=(left + inner_w),
        top_abs + top + head_h + col_h,
        Stroke::new(1.0, pal.border),
    );

    if let Some(e) = &error {
        paint_notice(
            &p,
            Rect::from_min_size(pos2(left, top_abs + content_y0 + 10.0), vec2(inner_w, err_h)),
            &Notice::error(e.clone()),
            pal,
        );
    }

    let list_abs = top_abs + list_y;
    if users.is_empty() {
        let (msg, sub): (&str, &str) = if loading {
            ("Loading leaderboard…", "Fetching members' focus scores from Focus To-Do.")
        } else if error.is_some() {
            ("Couldn't load the leaderboard", "Check your connection, then try again.")
        } else {
            (
                "No members to show yet",
                "Invite teammates with the group code — their scores will appear here.",
            )
        };
        p.text(
            pos2(left, list_abs + 30.0),
            Align2::LEFT_CENTER,
            msg,
            theme::font_semibold(14.0),
            pal.text,
        );
        p.text(
            pos2(left, list_abs + 52.0),
            Align2::LEFT_CENTER,
            sub,
            theme::font_regular(12.0),
            pal.text_secondary,
        );
    } else {
        let green = theme::mode_accent(Mode::ShortBreak, pal.dark);
        let green_text = if pal.dark {
            green
        } else {
            theme::mix(green, Color32::BLACK, 0.18)
        };
        for (i, u) in users.iter().enumerate() {
            let row = Rect::from_min_size(
                pos2(left, list_abs + i as f32 * MEMBER_ROW),
                vec2(inner_w, MEMBER_ROW),
            );
            let is_me = u.id == my_uid;
            if is_me {
                let bg = theme::mix(pal.card, accent, if pal.dark { 0.14 } else { 0.07 });
                let hr = Rect::from_min_size(
                    pos2(left - 8.0, row.top() + 1.0),
                    vec2(inner_w + 16.0, MEMBER_ROW - 2.0),
                );
                p.rect_filled(hr, CornerRadius::same(12), bg);
            }

            // Rank
            let rank_color = if i < 3 { theme::amber(pal.dark) } else { pal.text_secondary };
            p.text(
                pos2(left + 24.0, row.center().y),
                Align2::CENTER_CENTER,
                format!("#{}", i + 1),
                theme::font_semibold(13.0),
                rank_color,
            );

            // Avatar
            let display = if u.name.trim().is_empty() { "?" } else { u.name.trim() };
            avatar(&p, pos2(left + 56.0, row.center().y), 16.0, display, &u.id, false, pal);

            // Name + "YOU" pill
            let name_font = if is_me {
                theme::font_semibold(14.0)
            } else {
                theme::font_medium(14.0)
            };
            let pill_w = 32.0;
            let reserve = if is_me { pill_w + 8.0 } else { 0.0 };
            let name_text = truncate(&p, display, name_font.clone(), (name_max - reserve).max(24.0));
            let name_w = measure(&p, &name_text, name_font.clone());
            p.text(
                pos2(name_x, row.center().y - 9.5),
                Align2::LEFT_CENTER,
                &name_text,
                name_font,
                pal.text,
            );
            if is_me {
                let pr = Rect::from_min_size(
                    pos2(name_x + name_w + 7.0, row.center().y - 9.5 - 8.5),
                    vec2(pill_w, 17.0),
                );
                p.rect_filled(pr, CornerRadius::same(9), accent);
                p.text(
                    pr.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    "YOU",
                    theme::font_bold(9.5),
                    Color32::WHITE,
                );
            }

            // Presence line
            let focusing = if is_me {
                local_focus
            } else {
                u.focus_end_ms.is_some_and(|end| end > now_ms)
            };
            if focusing {
                p.circle_filled(pos2(name_x + 3.5, row.center().y + 10.5), 3.2, green);
                p.text(
                    pos2(name_x + 12.0, row.center().y + 10.0),
                    Align2::LEFT_CENTER,
                    "Focusing now",
                    theme::font_medium(11.5),
                    green_text,
                );
            } else {
                p.text(
                    pos2(name_x, row.center().y + 10.0),
                    Align2::LEFT_CENTER,
                    last_focus_label(u, now_ms),
                    theme::font_regular(11.5),
                    pal.text_muted,
                );
            }

            // Today + week totals
            let (today_s, week_s) = member_today_week(u, now_ms);
            let tf = if is_me {
                theme::font_semibold(13.5)
            } else {
                theme::font_medium(13.0)
            };
            p.text(
                pos2(today_right, row.center().y),
                Align2::RIGHT_CENTER,
                format_secs(today_s),
                tf,
                if today_s > 0 { pal.text } else { pal.text_muted },
            );
            p.text(
                pos2(week_right, row.center().y),
                Align2::RIGHT_CENTER,
                format_secs(week_s),
                theme::font_semibold(14.0),
                if week_s > 0 { pal.text } else { pal.text_muted },
            );

            if i + 1 < users.len() {
                p.hline(
                    (left + 2.0)..=(left + inner_w - 2.0),
                    row.bottom(),
                    Stroke::new(1.0, pal.border),
                );
            }
        }
    }

    p.hline(
        rect.left()..=rect.right(),
        top_abs + footer_top,
        Stroke::new(1.0, pal.border),
    );
    p.galley(
        pos2(left, top_abs + footer_top + 10.0),
        footer_galley,
        pal.text_muted,
    );

    if retry {
        app.group_refresh();
    }
}

// ---------------------------------------------------------------------------
// Discussion (group chat)
// ---------------------------------------------------------------------------

/// Width of the avatar column on the left of a top-level message.
const CHAT_AV_COL: f32 = 42.0;
const CHAT_BUBBLE_PAD_X: f32 = 12.0;
const CHAT_BUBBLE_PAD_TOP: f32 = 8.0;
const CHAT_BUBBLE_HEAD: f32 = 17.0;
const CHAT_BUBBLE_REPLY: f32 = 16.0;
const CHAT_BUBBLE_PAD_BOTTOM: f32 = 9.0;
/// Replies are indented under their thread root.
const CHAT_REPLY_INDENT: f32 = 26.0;
const CHAT_THREAD_GAP: f32 = 10.0;
const CHAT_REPLY_GAP: f32 = 6.0;
const CHAT_INPUT_H: f32 = 68.0;

/// One chat bubble measured ahead of painting so the card height is exact.
struct BubbleLayout {
    msg: ChatMessage,
    is_reply: bool,
    /// Left edge and width relative to the card's inner column.
    x: f32,
    w: f32,
    h: f32,
    content: Arc<Galley>,
}

/// Replaces tabs and stray control characters by spaces (newlines are kept so
/// multi-line messages display as written).
fn chat_display_text(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\n' || !c.is_control() { c } else { ' ' })
        .collect()
}

fn bubble_layout(p: &Painter, msg: &ChatMessage, is_reply: bool, inner_w: f32, pal: &Palette) -> BubbleLayout {
    let x = if is_reply {
        CHAT_AV_COL + CHAT_REPLY_INDENT
    } else {
        CHAT_AV_COL
    };
    let w = (inner_w - x).max(120.0);
    let text_w = (w - CHAT_BUBBLE_PAD_X * 2.0).max(60.0);
    let galley = p.layout(
        chat_display_text(&msg.content),
        theme::font_regular(13.5),
        pal.text,
        text_w,
    );
    let tag = if is_reply && msg.reply_author().is_some() {
        CHAT_BUBBLE_REPLY
    } else {
        0.0
    };
    let h = CHAT_BUBBLE_PAD_TOP + CHAT_BUBBLE_HEAD + tag + 2.0 + galley.size().y + CHAT_BUBBLE_PAD_BOTTOM;
    BubbleLayout {
        msg: msg.clone(),
        is_reply,
        x,
        w,
        h,
        content: galley,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_bubble(
    ctx: &egui::Context,
    ui: &mut Ui,
    p: &Painter,
    left: f32,
    top: f32,
    b: &BubbleLayout,
    pal: &Palette,
    accent: Color32,
    my_uid: &str,
    sending: bool,
    reply_to: Option<&ChatMessage>,
    picked: &mut Option<ChatMessage>,
) {
    let msg = &b.msg;
    let mine = !msg.user_id.is_empty() && msg.user_id == my_uid;
    let author = msg.author();
    let bx = left + b.x;
    let rect = Rect::from_min_size(pos2(bx, top), vec2(b.w, b.h));
    let clickable = !mine && !sending;
    let resp = ui.interact(
        rect,
        id(("chat_msg", msg.id.as_str())),
        if clickable { Sense::click() } else { Sense::hover() },
    );
    let resp = if clickable {
        resp.on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Reply to {author}"))
    } else {
        resp
    };
    let hov = ctx.animate_bool_with_time(resp.id.with("h"), clickable && resp.hovered(), 0.1);
    let selected = reply_to.is_some_and(|r| r.id == msg.id);

    if !b.is_reply {
        let seed = if msg.user_id.trim().is_empty() {
            author.as_str()
        } else {
            msg.user_id.as_str()
        };
        avatar(p, pos2(left + 15.0, top + 17.0), 14.0, &author, seed, false, pal);
    }

    // Bubble surface
    let mut fill = if mine {
        theme::mix(pal.card_alt, accent, if pal.dark { 0.17 } else { 0.10 })
    } else {
        theme::mix(pal.card_alt, pal.text, 0.05 * hov)
    };
    if selected {
        fill = theme::mix(pal.card_alt, accent, if pal.dark { 0.24 } else { 0.16 });
    }
    p.rect_filled(rect, CornerRadius::same(14), fill);
    let border = if selected {
        accent
    } else if mine {
        theme::mix(pal.border, accent, 0.32 + 0.22 * hov)
    } else {
        theme::mix(pal.border, accent, 0.55 * hov)
    };
    p.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(if selected { 1.4 } else { 1.0 }, border),
        StrokeKind::Inside,
    );

    // Header: name (+ YOU pill) on the left, time on the right. Hovering a
    // member's message swaps the time for a "Reply" hint.
    let hx = bx + CHAT_BUBBLE_PAD_X;
    let hy = top + CHAT_BUBBLE_PAD_TOP + CHAT_BUBBLE_HEAD / 2.0;
    let reply_hint = clickable && hov > 0.45;
    let (right_text, right_font, right_color) = if reply_hint {
        ("Reply".to_owned(), theme::font_semibold(11.5), accent)
    } else {
        (
            chat_time_label(msg.creation_date, model::now_ms()),
            theme::font_regular(11.0),
            pal.text_muted,
        )
    };
    let rw = measure(p, &right_text, right_font.clone());
    if !right_text.is_empty() {
        p.text(
            pos2(bx + b.w - CHAT_BUBBLE_PAD_X, hy + 0.5),
            Align2::RIGHT_CENTER,
            &right_text,
            right_font,
            right_color,
        );
    }

    let name_font = theme::font_semibold(12.5);
    let you_w = if mine { 30.0 } else { 0.0 };
    let name_room = (b.w - CHAT_BUBBLE_PAD_X * 2.0 - rw - 10.0 - if mine { you_w + 6.0 } else { 0.0 }).max(24.0);
    let name = truncate(p, &author, name_font.clone(), name_room);
    let nw = measure(p, &name, name_font.clone());
    p.text(pos2(hx, hy), Align2::LEFT_CENTER, &name, name_font, pal.text);
    if mine {
        let pr = Rect::from_min_size(pos2(hx + nw + 6.0, hy - 8.0), vec2(you_w, 16.0));
        p.rect_filled(pr, CornerRadius::same(8), accent);
        p.text(
            pr.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            "YOU",
            theme::font_bold(9.0),
            Color32::WHITE,
        );
    }

    // "Replying to …" tag on answers, then the message itself.
    let mut cy = top + CHAT_BUBBLE_PAD_TOP + CHAT_BUBBLE_HEAD;
    if b.is_reply {
        if let Some(target) = msg.reply_author() {
            let tag_font = theme::font_medium(11.5);
            let tag = truncate(p, &format!("↩ Replying to {target}"), tag_font.clone(), b.w - CHAT_BUBBLE_PAD_X * 2.0);
            let tag_color = if pal.dark {
                theme::mix(accent, pal.text, 0.20)
            } else {
                theme::mix(accent, pal.text_secondary, 0.35)
            };
            p.text(pos2(hx, cy + CHAT_BUBBLE_REPLY / 2.0), Align2::LEFT_CENTER, tag, tag_font, tag_color);
            cy += CHAT_BUBBLE_REPLY;
        }
    }
    cy += 2.0;
    p.galley(pos2(hx, cy), b.content.clone(), pal.text);

    if clickable && resp.clicked() {
        *picked = Some(msg.clone());
    }
}

fn chat_card(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette, accent: Color32, group_id: &str, my_uid: &str) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let width = ui.available_width();
    let inner_w = width - PAD * 2.0;

    let ok = app.groups.chat.group_id.as_deref() == Some(group_id);
    let messages: Vec<ChatMessage> = if ok { app.groups.chat.messages.clone() } else { Vec::new() };
    let loaded = ok && app.groups.chat.loaded;
    let loading = ok && app.groups.chat.loading;
    let error: Option<String> = if ok { app.groups.chat.error.clone() } else { None };
    let sending = ok && app.groups.chat.sending;
    let send_error: Option<String> = if ok { app.groups.chat.send_error.clone() } else { None };
    let reply_to: Option<ChatMessage> = if ok { app.groups.chat.reply_to.clone() } else { None };
    let now_ms = model::now_ms();
    let tree = chat_threads(&messages, now_ms, CHAT_THREAD_LIMIT);

    // Measure everything up-front so the card height is exact.
    let mut layouts: Vec<(BubbleLayout, Vec<BubbleLayout>)> = Vec::with_capacity(tree.threads.len());
    for t in &tree.threads {
        let root = bubble_layout(&p, &t.root, false, inner_w, pal);
        let replies: Vec<BubbleLayout> = t
            .replies
            .iter()
            .map(|r| bubble_layout(&p, r, true, inner_w, pal))
            .collect();
        layouts.push((root, replies));
    }
    let mut list_h = 0.0_f32;
    for (i, (root, replies)) in layouts.iter().enumerate() {
        if i > 0 {
            list_h += CHAT_THREAD_GAP;
        }
        list_h += root.h;
        for r in replies {
            list_h += CHAT_REPLY_GAP + r.h;
        }
    }

    let hidden_threads = tree.total_threads.saturating_sub(layouts.len());
    let note_galley = if hidden_threads > 0 {
        let text = format!(
            "Showing the {} most recent threads ({hidden_threads} older {} not shown). Focus To-Do keeps about 14 days of discussion.",
            layouts.len(),
            if hidden_threads == 1 { "thread" } else { "threads" }
        );
        Some(p.layout(text, theme::font_regular(11.5), pal.text_muted, inner_w - 4.0))
    } else {
        None
    };

    let empty = layouts.is_empty();
    let err_h = error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w));
    let stale_err = !empty && error.is_some();

    let body_top = TOP + HEAD_H + 10.0;
    let mut y = body_top;
    if let Some(g) = &note_galley {
        y += g.size().y + 8.0;
    }
    let list_top = y;
    let list_block_h = if empty {
        if error.is_some() {
            err_h + 10.0 + 38.0
        } else if !loaded {
            52.0
        } else {
            64.0
        }
    } else {
        list_h + if stale_err { err_h + 10.0 } else { 0.0 }
    };
    y = list_top + list_block_h + 14.0;

    let reply_block_h = if reply_to.is_some() { 46.0 + 10.0 } else { 0.0 };
    let send_err_h = send_error.as_ref().map_or(0.0, |e| notice_h(&p, e, inner_w) + 10.0);
    let composer_top = y + reply_block_h + send_err_h;
    let hint_gap = 7.0;
    let hint_h = 16.0;
    let h = composer_top + CHAT_INPUT_H + hint_gap + hint_h + 18.0;

    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    card(&p, rect, pal, 22);
    let left = rect.left() + PAD;
    let top_abs = rect.top();

    // ----- Heading -------------------------------------------------------------
    section_head(&p, rect, pal, "Discussion", Icon::Chat, accent);
    let title_w = measure(&p, "Discussion", theme::font_semibold(16.0));
    let chip_text = if !loaded && layouts.is_empty() {
        "Loading…".to_owned()
    } else if tree.shown_messages == 0 {
        "No messages".to_owned()
    } else {
        format!(
            "{} message{}",
            tree.shown_messages,
            if tree.shown_messages == 1 { "" } else { "s" }
        )
    };
    count_chip(&p, left + 38.0 + title_w + 10.0, top_abs + TOP + 15.0, &chip_text, pal);

    let refresh_w = 108.0;
    let refresh_rect = Rect::from_min_size(pos2(left + inner_w - refresh_w, top_abs + TOP + 1.0), vec2(refresh_w, 28.0));
    let refresh = button(
        ui,
        refresh_rect,
        "chat_refresh",
        if loading { "Refreshing…" } else { "Refresh" },
        Some(Icon::Reset),
        Btn::Secondary,
        !loading,
        pal,
        accent,
    );

    if let Some(g) = &note_galley {
        p.galley(pos2(left, top_abs + body_top), g.clone(), pal.text_muted);
    }

    // ----- Messages / empty states ---------------------------------------------
    let list_abs = top_abs + list_top;
    let mut retry = false;
    let mut picked: Option<ChatMessage> = None;
    if empty {
        if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, list_abs), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
            let r = Rect::from_min_size(pos2(left, list_abs + err_h + 10.0), vec2(124.0, 38.0));
            if button(
                ui,
                r,
                "chat_retry",
                if loading { "Loading…" } else { "Try again" },
                Some(Icon::Reset),
                Btn::Primary,
                !loading,
                pal,
                accent,
            ) {
                retry = true;
            }
        } else if !loaded {
            p.text(
                pos2(left, list_abs + 24.0),
                Align2::LEFT_CENTER,
                "Loading discussion…",
                theme::font_regular(12.5),
                pal.text_secondary,
            );
        } else {
            p.text(
                pos2(left, list_abs + 18.0),
                Align2::LEFT_CENTER,
                "No messages yet",
                theme::font_semibold(14.0),
                pal.text,
            );
            p.text(
                pos2(left, list_abs + 40.0),
                Align2::LEFT_CENTER,
                "Start the conversation — say hello to your group.",
                theme::font_regular(12.5),
                pal.text_secondary,
            );
        }
    } else {
        let mut ty = list_abs;
        if let Some(e) = &error {
            paint_notice(
                &p,
                Rect::from_min_size(pos2(left, ty), vec2(inner_w, err_h)),
                &Notice::error(e.clone()),
                pal,
            );
            ty += err_h + 10.0;
        }
        for (root, replies) in &layouts {
            let root_y = ty;
            // Vertical line tying a thread's replies to its root.
            if !replies.is_empty() {
                let mut yy = root_y + root.h;
                let mut last_center = yy;
                for r in replies {
                    yy += CHAT_REPLY_GAP;
                    last_center = yy + r.h / 2.0;
                    yy += r.h;
                }
                let line_x = left + CHAT_AV_COL + 9.0;
                p.vline(
                    line_x,
                    ((root_y + root.h - 2.0).max(root_y))..=last_center.max(root_y + root.h),
                    Stroke::new(1.5, pal.border),
                );
            }
            paint_bubble(
                &ctx,
                ui,
                &p,
                left,
                root_y,
                root,
                pal,
                accent,
                my_uid,
                sending,
                reply_to.as_ref(),
                &mut picked,
            );
            let mut ry = root_y + root.h;
            for r in replies {
                ry += CHAT_REPLY_GAP;
                paint_bubble(
                    &ctx,
                    ui,
                    &p,
                    left,
                    ry,
                    r,
                    pal,
                    accent,
                    my_uid,
                    sending,
                    reply_to.as_ref(),
                    &mut picked,
                );
                ry += r.h;
            }
            ty = ry + CHAT_THREAD_GAP;
        }
    }

    // ----- Composer ------------------------------------------------------------
    let mut cy = top_abs + composer_top;
    let mut cancel_reply = false;
    if let Some(target) = &reply_to {
        let br = Rect::from_min_size(pos2(left, cy), vec2(inner_w, 46.0));
        let bg = theme::mix(pal.card, accent, if pal.dark { 0.20 } else { 0.11 });
        p.rect_filled(br, CornerRadius::same(12), bg);
        p.rect_stroke(
            br,
            CornerRadius::same(12),
            Stroke::new(1.0, theme::mix(pal.border, accent, 0.40)),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_size(pos2(br.left(), br.top() + 9.0), vec2(3.0, 28.0)),
            CornerRadius::same(2),
            accent,
        );
        let text_x = br.left() + 14.0;
        let text_max = (br.width() - 14.0 - 48.0).max(60.0);
        let target_name = target.author();
        let first = truncate(&p, &format!("Replying to {target_name}"), theme::font_semibold(12.0), text_max);
        p.text(
            pos2(text_x, br.top() + 14.0),
            Align2::LEFT_CENTER,
            first,
            theme::font_semibold(12.0),
            if pal.dark { theme::mix(accent, Color32::WHITE, 0.15) } else { accent },
        );
        let preview = target.content.replace('\n', " ");
        let second = truncate(&p, &preview, theme::font_regular(11.5), text_max);
        p.text(
            pos2(text_x, br.top() + 32.0),
            Align2::LEFT_CENTER,
            second,
            theme::font_regular(11.5),
            pal.text_secondary,
        );
        let cr = Rect::from_center_size(pos2(br.right() - 22.0, br.center().y), vec2(26.0, 26.0));
        let cresp = ui
            .interact(cr, id("chat_reply_cancel"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Cancel reply");
        let ch = ctx.animate_bool_with_time(cresp.id.with("h"), cresp.hovered(), 0.1);
        p.circle_filled(cr.center(), 13.0, theme::mix(pal.card, pal.text, 0.06 + 0.08 * ch));
        icons::draw(
            &p,
            Icon::Close,
            Rect::from_center_size(cr.center(), vec2(11.0, 11.0)),
            theme::mix(pal.text_secondary, pal.text, ch),
            1.7,
            pal.card,
        );
        if cresp.clicked() {
            cancel_reply = true;
        }
        cy += 46.0 + 10.0;
    }
    if let Some(e) = &send_error {
        let eh = notice_h(&p, e, inner_w);
        paint_notice(
            &p,
            Rect::from_min_size(pos2(left, cy), vec2(inner_w, eh)),
            &Notice::error(e.clone()),
            pal,
        );
        cy += eh + 10.0;
    }

    let send_w = 92.0;
    let field_w = inner_w - send_w - 10.0;
    let field_rect = Rect::from_min_size(pos2(left, cy), vec2(field_w, CHAT_INPUT_H));
    let base = id("chat_composer");
    let hit = ui.interact(field_rect, base.with("hit"), Sense::click());
    let edit_id = base.with("edit");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let hover = ctx.animate_bool_with_time(base.with("hover"), hit.hovered(), 0.1);
    p.rect_filled(field_rect, CornerRadius::same(13), pal.card_alt);
    p.rect_stroke(
        field_rect,
        CornerRadius::same(13),
        Stroke::new(
            if focused { 1.5 } else { 1.0 },
            if focused {
                accent
            } else {
                theme::mix(pal.border, pal.border_strong, 0.5 * hover)
            },
        ),
        StrokeKind::Inside,
    );

    // Enter sends; Shift+Enter adds a new line. The Enter press is consumed
    // before the text box sees it so no stray newline is inserted.
    let enter = ui.input(|i| {
        i.key_pressed(Key::Enter)
            && !i.modifiers.shift
            && !i.modifiers.command
            && !i.modifiers.ctrl
            && !i.modifiers.alt
    });
    let mut submit = false;
    if focused && enter {
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        submit = true;
    }

    let edit_rect = field_rect.shrink2(vec2(2.0, 2.0));
    let edit = egui::TextEdit::multiline(&mut app.groups.chat.draft)
        .id(edit_id)
        .hint_text(RichText::new("Write a message to your group…").color(pal.text_muted))
        .frame(Frame::NONE)
        .desired_width(edit_rect.width())
        .desired_rows(2)
        .margin(Margin::symmetric(12, 10))
        .font(theme::font_regular(13.5))
        .text_color(pal.text)
        .char_limit(CHAT_MAX_CHARS);
    // Same cursor-restore trick as the single-line fields above.
    let cursor_before = ui.next_widget_position().y;
    let edit_resp = ui.put(edit_rect, edit);
    let cursor_after = ui.next_widget_position().y;
    if cursor_before > cursor_after {
        ui.add_space(cursor_before - cursor_after);
    }
    if hit.clicked() && !edit_resp.has_focus() {
        edit_resp.request_focus();
    }

    let send_rect = Rect::from_min_size(
        pos2(left + inner_w - send_w, cy + CHAT_INPUT_H - 44.0),
        vec2(send_w, 44.0),
    );
    let draft_ready = !app.groups.chat.draft.trim().is_empty();
    let can_send = !sending && draft_ready;
    let send_clicked = button(
        ui,
        send_rect,
        "chat_send",
        if sending { "Sending…" } else { "Send" },
        None,
        Btn::Primary,
        can_send,
        pal,
        accent,
    );

    let hint_y = cy + CHAT_INPUT_H + hint_gap + hint_h / 2.0;
    let hint = if focused {
        "Enter to send  ·  Shift+Enter for a new line"
    } else {
        "Click the box to write  ·  Enter sends  ·  Shift+Enter adds a line"
    };
    p.text(
        pos2(left + 2.0, hint_y),
        Align2::LEFT_CENTER,
        hint,
        theme::font_regular(11.5),
        pal.text_muted,
    );
    let count = app.groups.chat.draft.chars().count();
    p.text(
        pos2(left + inner_w - 2.0, hint_y),
        Align2::RIGHT_CENTER,
        format!("{count}/{CHAT_MAX_CHARS}"),
        theme::font_medium(11.5),
        if count >= CHAT_MAX_CHARS { accent } else { pal.text_muted },
    );

    if cancel_reply {
        app.group_chat_cancel_reply();
    }
    if refresh || retry {
        app.group_chat_retry();
    } else if let Some(m) = picked {
        app.group_chat_reply(&m);
    } else if submit || (send_clicked && can_send) {
        app.group_chat_send();
    }
}

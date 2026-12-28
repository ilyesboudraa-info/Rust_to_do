//! Views and shared painting helpers.

pub mod add_sound;
pub mod fullscreen;
pub mod group;
pub mod settings;
pub mod sidebar;
pub mod stats;
pub mod tasks;
pub mod timer;
pub mod toast;

use std::hash::Hash;

use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Painter, Pos2, Rect, Sense, Shadow,
    Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use crate::app::{FocusTodoApp, Tab};
use crate::icons::{self, Icon};
use crate::theme::{self, Palette};

/// Header block height used at the top of every page.
pub const HEADER_H: f32 = 66.0;

pub fn id(key: impl Hash + std::fmt::Debug) -> Id {
    Id::unique(key)
}

/// Standard content card with a soft shadow and hairline border.
pub fn card(painter: &Painter, rect: Rect, pal: &Palette, radius: u8) {
    card_with(painter, rect, pal, radius, pal.card, pal.border);
}

pub fn card_with(painter: &Painter, rect: Rect, pal: &Palette, radius: u8, fill: Color32, border: Color32) {
    if !pal.dark {
        let shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: pal.shadow,
        };
        painter.add(shadow.as_shape(rect, CornerRadius::same(radius)));
    }
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
}

pub fn measure(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// Shortens `text` with an ellipsis so it fits in `max_w`.
pub fn truncate(painter: &Painter, text: &str, font: FontId, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if measure(painter, text, font.clone()) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if measure(painter, &candidate, font.clone()) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

pub fn format_minutes(mins: u32) -> String {
    if mins < 60 {
        format!("{mins}m")
    } else {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    }
}

/// Page title + subtitle (+ optional chip on the right).
pub fn header(painter: &Painter, col: Rect, pal: &Palette, title: &str, subtitle: &str, right_chip: Option<&str>) {
    painter.text(
        pos2(col.left(), col.top() + 15.0),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(25.0),
        pal.text,
    );
    painter.text(
        pos2(col.left(), col.top() + 43.0),
        Align2::LEFT_CENTER,
        subtitle,
        theme::font_regular(13.5),
        pal.text_secondary,
    );
    if let Some(chip) = right_chip {
        let font = theme::font_medium(12.5);
        let w = measure(painter, chip, font.clone()) + 28.0;
        let rect = Rect::from_min_size(pos2(col.right() - w, col.top() + 8.0), vec2(w, 30.0));
        painter.rect_filled(rect, CornerRadius::same(15), pal.card);
        painter.rect_stroke(
            rect,
            CornerRadius::same(15),
            Stroke::new(1.0, pal.border),
            StrokeKind::Inside,
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, chip, font, pal.text_secondary);
    }
}

/// Icon + label centered horizontally around `center_x`, returns nothing.
pub fn icon_text_centered(
    painter: &Painter,
    center_x: f32,
    center_y: f32,
    icon: Icon,
    text: &str,
    font: FontId,
    color: Color32,
    icon_size: f32,
    gap: f32,
    cut: Color32,
) {
    let tw = measure(painter, text, font.clone());
    let total = icon_size + gap + tw;
    let x0 = center_x - total / 2.0;
    icons::draw(
        painter,
        icon,
        Rect::from_center_size(pos2(x0 + icon_size / 2.0, center_y), vec2(icon_size, icon_size)),
        color,
        1.9,
        cut,
    );
    painter.text(
        pos2(x0 + icon_size + gap, center_y),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
}

/// Page dispatch with a centered content column.
pub fn show_page(app: &mut FocusTodoApp, ui: &mut Ui, area: Rect) {
    let pal = app.pal();
    let width = (area.width() - 72.0).clamp(420.0, 720.0);
    let x = area.left() + (area.width() - width) / 2.0;
    let col = Rect::from_min_max(
        pos2(x, area.top() + 24.0),
        pos2(x + width, area.bottom() - 22.0),
    );
    let page = app.tab;

    ui.scope_builder(
        UiBuilder::new().id_salt(("page", page.key())).max_rect(col),
        |ui| {
            ui.set_clip_rect(col.intersect(ui.clip_rect()));
            match page {
                Tab::Timer => timer::show(app, ui, col, &pal),
                Tab::Tasks => tasks::show(app, ui, col, &pal),
                Tab::Group => group::show(app, ui, col, &pal),
                Tab::Stats => stats::show(app, ui, col, &pal),
                Tab::Settings => settings::show(app, ui, col, &pal),
            }
        },
    );
}

/// A compact `[- value unit +]` number picker. Returns `(decrement, increment)`.
#[allow(clippy::too_many_arguments)]
pub fn stepper(
    ui: &mut Ui,
    rect: Rect,
    base: Id,
    value: u32,
    unit: &str,
    can_dec: bool,
    can_inc: bool,
    accent: Color32,
    pal: &Palette,
) -> (bool, bool) {
    let ctx = ui.ctx().clone();
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    let btn = 36.0;
    let minus = Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 4.0), vec2(btn, rect.height() - 8.0));
    let plus = Rect::from_min_size(pos2(rect.right() - 4.0 - btn, rect.top() + 4.0), vec2(btn, rect.height() - 8.0));

    let r_minus = ui
        .interact(minus, base.with("dec"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let r_plus = ui
        .interact(plus, base.with("inc"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    let hm = ctx.animate_bool_with_time(r_minus.id.with("h"), r_minus.hovered() && can_dec, 0.1);
    let hp = ctx.animate_bool_with_time(r_plus.id.with("h"), r_plus.hovered() && can_inc, 0.1);

    if hm > 0.01 {
        p.rect_filled(minus, CornerRadius::same(9), mix_over(pal.card_alt, accent, 0.15 * hm));
    }
    if hp > 0.01 {
        p.rect_filled(plus, CornerRadius::same(9), mix_over(pal.card_alt, accent, 0.15 * hp));
    }

    let muted = mix_over(pal.card_alt, pal.text_muted, 0.55);
    let cm = if can_dec { theme::mix(pal.text_secondary, accent, hm) } else { muted };
    let cp = if can_inc { theme::mix(pal.text_secondary, accent, hp) } else { muted };
    icons::draw(
        p,
        Icon::Minus,
        Rect::from_center_size(minus.center(), vec2(14.0, 14.0)),
        cm,
        1.8,
        pal.card_alt,
    );
    icons::draw(
        p,
        Icon::Plus,
        Rect::from_center_size(plus.center(), vec2(14.0, 14.0)),
        cp,
        1.8,
        pal.card_alt,
    );

    let num = value.to_string();
    let nf = theme::font_semibold(14.5);
    let uf = theme::font_medium(11.5);
    let nw = measure(p, &num, nf.clone());
    let uw = measure(p, unit, uf.clone());
    let total = nw + 4.0 + uw;
    let x0 = rect.center().x - total / 2.0;
    p.text(pos2(x0, rect.center().y - 0.5), Align2::LEFT_CENTER, num, nf, pal.text);
    p.text(pos2(x0 + nw + 4.0, rect.center().y + 0.5), Align2::LEFT_CENTER, unit, uf, pal.text_secondary);

    (r_minus.clicked() && can_dec, r_plus.clicked() && can_inc)
}

fn mix_over(bg: Color32, fg: Color32, t: f32) -> Color32 {
    theme::mix(bg, fg, t)
}

/// Animated pill toggle switch. Returns `true` when clicked.
pub fn toggle(ui: &mut Ui, center: Pos2, on: bool, base: Id, accent: Color32, pal: &Palette) -> bool {
    let ctx = ui.ctx().clone();
    let track = Rect::from_center_size(center, vec2(46.0, 26.0));
    let resp = ui
        .interact(track.expand2(vec2(4.0, 7.0)), base.with("toggle"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let t = ctx.animate_bool_with_time(resp.id.with("t"), on, 0.14);

    let p = ui.painter();
    let off = theme::mix(pal.card_alt, pal.text, 0.12);
    p.rect_filled(track, CornerRadius::same(13), theme::mix(off, accent, t));
    if resp.hovered() {
        p.rect_stroke(
            track,
            CornerRadius::same(13),
            Stroke::new(1.0, theme::with_alpha(accent, 0.5)),
            StrokeKind::Inside,
        );
    }
    let x = track.left() + 13.0 + (track.width() - 26.0) * t;
    p.circle_filled(pos2(x, center.y + 1.0), 10.5, Color32::from_rgba_unmultiplied(0, 0, 0, 28));
    p.circle_filled(pos2(x, center.y), 10.0, Color32::from_rgb(0xFF, 0xFF, 0xFF));
    resp.clicked()
}

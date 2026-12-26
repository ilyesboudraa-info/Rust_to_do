//! In-app toast notification shown when a session ends.

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Shadow, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::FocusTodoApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Palette};

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, content: Rect, pal: &Palette) {
    let Some(toast) = &app.toast else {
        return;
    };

    let age = toast.created.elapsed().as_secs_f32();
    let appear = (age / 0.22).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - appear).powi(3);

    let accent = theme::mode_accent(toast.mode, pal.dark);
    let w = 340.0;
    let h = 78.0;
    let x = content.right() - 22.0 - w;
    let y = content.top() + 16.0 - (1.0 - ease) * 14.0;
    let rect = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let radius = CornerRadius::same(18);

    let p = ui.painter();
    let shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: if pal.dark {
            Color32::from_black_alpha(150)
        } else {
            Color32::from_rgba_unmultiplied(23, 43, 77, 44)
        },
    };
    p.add(shadow.as_shape(rect, radius));
    p.rect_filled(rect, radius, pal.card);
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, theme::mix(pal.border, accent, 0.4)),
        StrokeKind::Inside,
    );

    let badge_center = pos2(rect.left() + 40.0, rect.center().y);
    p.circle_filled(badge_center, 20.0, theme::mix(pal.card, accent, 0.16));
    icons::icon_badge(p, badge_center, 15.0, accent, Icon::Check, Color32::WHITE);

    p.text(
        pos2(rect.left() + 70.0, rect.top() + 27.0),
        Align2::LEFT_CENTER,
        &toast.title,
        theme::font_semibold(14.5),
        pal.text,
    );
    let galley = p.layout(
        toast.body.clone(),
        theme::font_regular(12.5),
        pal.text_secondary,
        w - 70.0 - 16.0,
    );
    p.galley(pos2(rect.left() + 70.0, rect.top() + 39.0), galley, pal.text_secondary);
}

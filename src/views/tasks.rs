//! Tasks page: add tasks with pomodoro estimates, complete them, or focus on one.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Key, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use super::{HEADER_H, card, card_with, header, icon_text_centered, id, measure, truncate};
use crate::app::FocusTodoApp;
use crate::icons::{self, Icon};
use crate::model::Mode;
use crate::theme::{self, Palette};

#[derive(Clone, Copy)]
enum Action {
    Toggle(u64),
    Delete(u64),
    Focus(u64),
}

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, col: Rect, pal_in: &Palette) {
    let pal = *pal_in;
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let focus_accent = theme::mode_accent(Mode::Focus, pal.dark);
    let accent = focus_accent;

    let open_count = app.data.tasks.iter().filter(|t| !t.completed).count();
    let chip_text = if open_count > 0 {
        format!("{open_count} open")
    } else if !app.data.tasks.is_empty() {
        "All done".to_owned()
    } else {
        String::new()
    };
    let chip_opt = if chip_text.is_empty() { None } else { Some(chip_text.as_str()) };
    header(
        &p,
        col,
        &pal,
        "Tasks",
        "Plan your work, then focus on one task at a time.",
        chip_opt,
    );

    // ----- Add-task card ---------------------------------------------------------
    let add_rect = Rect::from_min_size(pos2(col.left(), col.top() + HEADER_H), vec2(col.width(), 68.0));
    card(&p, add_rect, &pal, 20);

    let inner_y = add_rect.top() + 12.0;
    let inner_h = 44.0;
    let btn_w = 112.0;
    let est_w = 112.0;
    let gap = 10.0;
    let input_rect = Rect::from_min_size(
        pos2(add_rect.left() + 12.0, inner_y),
        vec2(add_rect.width() - 24.0 - est_w - btn_w - gap * 2.0, inner_h),
    );
    let est_rect = Rect::from_min_size(pos2(input_rect.right() + gap, inner_y), vec2(est_w, inner_h));
    let add_btn = Rect::from_min_size(pos2(est_rect.right() + gap, inner_y), vec2(btn_w, inner_h));

    // Input field
    let input_hit = ui
        .interact(input_rect, id("task_input_hit"), Sense::click())
        .on_hover_cursor(CursorIcon::Text);
    let input_hover = ctx.animate_bool_with_time(input_hit.id.with("h"), input_hit.hovered(), 0.1);
    p.rect_filled(input_rect, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        input_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, theme::mix(pal.border, pal.border_strong, 0.55 * input_hover)),
        StrokeKind::Inside,
    );

    let text_rect = Rect::from_min_size(
        pos2(input_rect.left() + 14.0, input_rect.center().y - 12.0),
        vec2(input_rect.width() - 28.0, 24.0),
    );
    let edit = egui::TextEdit::singleline(&mut app.new_title)
        .id(id("task_input"))
        .hint_text(RichText::new("Add a task — e.g. Write project report").color(pal.text_muted))
        .frame(Frame::NONE)
        .desired_width(text_rect.width())
        .font(theme::font_regular(14.5))
        .text_color(pal.text);
    let edit_resp = ui.put(text_rect, edit);

    if app.focus_input {
        edit_resp.request_focus();
        app.focus_input = false;
    }
    if input_hit.clicked() && !edit_resp.has_focus() {
        edit_resp.request_focus();
    }
    let focused = edit_resp.has_focus();
    if focused {
        p.rect_stroke(
            input_rect,
            CornerRadius::same(12),
            Stroke::new(1.6, accent),
            StrokeKind::Inside,
        );
    }
    let submitted = edit_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

    // Estimate stepper
    p.rect_filled(est_rect, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(
        est_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    let minus_r = Rect::from_min_size(pos2(est_rect.left() + 4.0, est_rect.top() + 4.0), vec2(32.0, est_rect.height() - 8.0));
    let plus_r = Rect::from_min_size(pos2(est_rect.right() - 36.0, est_rect.top() + 4.0), vec2(32.0, est_rect.height() - 8.0));
    let can_dec = app.new_est > 1;
    let can_inc = app.new_est < 12;
    let r_minus = ui
        .interact(minus_r, id("new_est_dec"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let r_plus = ui
        .interact(plus_r, id("new_est_inc"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hm = ctx.animate_bool_with_time(r_minus.id.with("h"), r_minus.hovered() && can_dec, 0.1);
    let hp = ctx.animate_bool_with_time(r_plus.id.with("h"), r_plus.hovered() && can_inc, 0.1);
    if hm > 0.01 {
        p.rect_filled(minus_r, CornerRadius::same(9), theme::mix(pal.card_alt, accent, 0.15 * hm));
    }
    if hp > 0.01 {
        p.rect_filled(plus_r, CornerRadius::same(9), theme::mix(pal.card_alt, accent, 0.15 * hp));
    }
    let muted = theme::mix(pal.card_alt, pal.text_muted, 0.55);
    let cm = if can_dec { theme::mix(pal.text_secondary, accent, hm) } else { muted };
    let cp = if can_inc { theme::mix(pal.text_secondary, accent, hp) } else { muted };
    icons::draw(&p, Icon::Minus, Rect::from_center_size(minus_r.center(), vec2(14.0, 14.0)), cm, 1.8, pal.card_alt);
    icons::draw(&p, Icon::Plus, Rect::from_center_size(plus_r.center(), vec2(14.0, 14.0)), cp, 1.8, pal.card_alt);

    let est_val = app.new_est.to_string();
    let evf = theme::font_semibold(14.5);
    let evw = measure(&p, &est_val, evf.clone());
    let group_w = 11.0 + 5.0 + evw;
    let gx = est_rect.center().x - group_w / 2.0;
    icons::draw_tomato(&p, pos2(gx + 5.5, est_rect.center().y + 1.0), 5.5);
    p.text(pos2(gx + 16.0, est_rect.center().y), Align2::LEFT_CENTER, est_val, evf, pal.text);
    let est_mid = Rect::from_min_max(pos2(minus_r.right(), est_rect.top()), pos2(plus_r.left(), est_rect.bottom()));
    ui.interact(est_mid, id("new_est_tip"), Sense::hover())
        .on_hover_text("Estimated pomodoros for this task");

    if r_minus.clicked() && can_dec {
        app.new_est -= 1;
    }
    if r_plus.clicked() && can_inc {
        app.new_est += 1;
    }

    // Add button
    let enabled = !app.new_title.trim().is_empty();
    let add_resp = ui.interact(
        add_btn,
        id("task_add"),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let add_hov = ctx.animate_bool_with_time(add_resp.id.with("h"), add_resp.hovered() && enabled, 0.1);
    let (afill, afg) = if enabled {
        let mut fill = accent;
        if add_hov > 0.0 {
            fill = theme::mix(fill, Color32::WHITE, 0.13 * add_hov);
        }
        if add_resp.is_pointer_button_down_on() {
            fill = theme::mix(fill, Color32::BLACK, 0.10);
        }
        (fill, Color32::WHITE)
    } else {
        (pal.card_alt, pal.text_muted)
    };
    p.rect_filled(add_btn, CornerRadius::same(12), afill);
    if !enabled {
        p.rect_stroke(
            add_btn,
            CornerRadius::same(12),
            Stroke::new(1.0, pal.border),
            StrokeKind::Inside,
        );
    }
    icon_text_centered(
        &p,
        add_btn.center().x,
        add_btn.center().y,
        Icon::Plus,
        "Add task",
        theme::font_semibold(13.5),
        afg,
        15.0,
        6.0,
        afill,
    );

    if submitted || (add_resp.clicked() && enabled) {
        app.add_task();
    }

    // ----- Task list ---------------------------------------------------------------
    let list_rect = Rect::from_min_max(
        pos2(col.left(), add_rect.bottom() + 14.0),
        pos2(col.right(), col.bottom()),
    );

    if app.data.tasks.is_empty() {
        let c = pos2(list_rect.center().x, list_rect.top() + (list_rect.height() * 0.34).max(120.0));
        p.circle_filled(c, 50.0, theme::mix(pal.bg, accent, if pal.dark { 0.14 } else { 0.08 }));
        icons::draw_tomato(&p, pos2(c.x, c.y + 2.0), 24.0);
        p.text(
            pos2(c.x, c.y + 84.0),
            Align2::CENTER_CENTER,
            "No tasks yet",
            theme::font_semibold(17.5),
            pal.text,
        );
        p.text(
            pos2(c.x, c.y + 110.0),
            Align2::CENTER_CENTER,
            "Add your first task above and start tracking your pomodoros.",
            theme::font_regular(13.0),
            pal.text_secondary,
        );
        return;
    }

    let mut actions: Vec<Action> = Vec::new();
    let mut clear_clicked = false;

    ui.scope_builder(
        UiBuilder::new().id_salt("tasks_scroll_host").max_rect(list_rect),
        |ui| {
            ui.set_clip_rect(list_rect.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("tasks_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 10.0);

                    let open: Vec<usize> = (0..app.data.tasks.len()).filter(|&i| !app.data.tasks[i].completed).collect();
                    let done: Vec<usize> = (0..app.data.tasks.len()).filter(|&i| app.data.tasks[i].completed).collect();

                    for &i in &open {
                        if let Some(a) = task_row(app, ui, i, &pal) {
                            actions.push(a);
                        }
                    }

                    if !done.is_empty() {
                        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                        let p = ui.painter();
                        p.text(
                            pos2(hr.left() + 4.0, hr.center().y),
                            Align2::LEFT_CENTER,
                            format!("Completed · {}", done.len()),
                            theme::font_semibold(12.0),
                            pal.text_muted,
                        );
                        let clr = "Clear completed";
                        let cf = theme::font_medium(12.0);
                        let cw = measure(p, clr, cf.clone());
                        let cr = Rect::from_min_size(pos2(hr.right() - cw - 14.0, hr.top() + 1.0), vec2(cw + 14.0, 24.0));
                        let resp = ui
                            .interact(cr, id("clear_completed"), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let h = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                        p.text(
                            pos2(cr.left() + 7.0, cr.center().y),
                            Align2::LEFT_CENTER,
                            clr,
                            cf,
                            theme::mix(pal.text_muted, pal.danger, h),
                        );
                        if resp.clicked() {
                            clear_clicked = true;
                        }
                        for &i in &done {
                            if let Some(a) = task_row(app, ui, i, &pal) {
                                actions.push(a);
                            }
                        }
                    }
                });
        },
    );

    if clear_clicked {
        app.clear_completed();
    }
    for action in actions {
        match action {
            Action::Toggle(task_id) => app.toggle_task(task_id),
            Action::Delete(task_id) => app.delete_task(task_id),
            Action::Focus(task_id) => app.focus_task(task_id),
        }
    }
}

fn task_row(app: &FocusTodoApp, ui: &mut Ui, index: usize, pal: &Palette) -> Option<Action> {
    let task = &app.data.tasks[index];
    let task_id = task.id;
    let completed = task.completed;
    let active = app.data.active_task == Some(task_id) && !completed;
    let ctx = ui.ctx().clone();

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    let p = ui.painter();
    let focus_accent = theme::mode_accent(Mode::Focus, pal.dark);

    let row_id = id(("task_row", task_id));
    let row_resp = ui
        .interact(rect, row_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hov = ctx.animate_bool_with_time(row_id.with("h"), row_resp.hovered(), 0.1);

    let fill = if completed {
        theme::mix(pal.card, pal.card_alt, 0.45)
    } else if active {
        theme::mix(pal.card, focus_accent, if pal.dark { 0.10 } else { 0.05 })
    } else {
        theme::mix(pal.card, pal.text, 0.02 * hov)
    };
    let border = if active {
        theme::mix(pal.border, focus_accent, 0.35)
    } else {
        theme::mix(pal.border, pal.border_strong, 0.35 * hov)
    };
    card_with(p, rect, pal, 18, fill, border);

    if active {
        let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 14.0), vec2(4.0, rect.height() - 28.0));
        p.rect_filled(bar, CornerRadius::same(2), focus_accent);
    }

    // Checkbox
    let chk_c = pos2(rect.left() + 30.0, rect.center().y);
    let chk_rect = Rect::from_center_size(chk_c, vec2(32.0, 32.0));
    let chk = ui
        .interact(chk_rect, id(("task_chk", task_id)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if completed { "Mark as not done" } else { "Mark as completed" });
    let ch = ctx.animate_bool_with_time(chk.id.with("h"), chk.hovered(), 0.1);
    let r = 10.5;
    if completed {
        p.circle_filled(chk_c, r, theme::mix(focus_accent, pal.text_muted, 0.35));
        icons::draw(
            p,
            Icon::Check,
            Rect::from_center_size(chk_c, vec2(13.0, 13.0)),
            Color32::WHITE,
            2.0,
            fill,
        );
    } else {
        p.circle_filled(chk_c, r, theme::mix(fill, focus_accent, 0.10 * ch));
        p.circle_stroke(
            chk_c,
            r - 0.8,
            Stroke::new(1.8, theme::mix(pal.border_strong, focus_accent, ch)),
        );
        if ch > 0.05 {
            icons::draw(
                p,
                Icon::Check,
                Rect::from_center_size(chk_c, vec2(12.0, 12.0)),
                theme::with_alpha(focus_accent, ch),
                1.9,
                fill,
            );
        }
    }

    // Texts
    let text_left = rect.left() + 54.0;
    let right_limit = if completed { rect.right() - 52.0 } else { rect.right() - 156.0 };
    let title_font = if completed {
        theme::font_regular(15.0)
    } else {
        theme::font_semibold(15.0)
    };
    let title_color = if completed { pal.text_muted } else { pal.text };
    let title = truncate(p, &task.title, title_font.clone(), right_limit - text_left);
    let tr = p.text(
        pos2(text_left, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        title,
        title_font,
        title_color,
    );
    if completed {
        p.hline(
            tr.x_range().expand(1.0),
            tr.center().y + 1.0,
            Stroke::new(1.2, theme::mix(fill, pal.text_muted, 0.8)),
        );
    }

    // Pomodoro pips
    let est = task.estimate.clamp(1, 12) as usize;
    let done = (task.done as usize).min(est);
    let pip_r = 3.2;
    let step = 10.0;
    let py = rect.center().y + 13.0;
    let mut px = text_left + pip_r;
    let (done_col, rest_col) = if completed {
        (
            theme::mix(fill, pal.text_muted, 0.75),
            theme::mix(fill, pal.text_muted, 0.32),
        )
    } else {
        (focus_accent, theme::mix(fill, focus_accent, 0.28))
    };
    for i in 0..est {
        let c = pos2(px, py);
        if i < done {
            p.circle_filled(c, pip_r, done_col);
        } else {
            p.circle_filled(c, pip_r, rest_col);
        }
        px += step;
    }
    let sub = if completed {
        format!("{} / {} pomodoros", task.done, task.estimate)
    } else {
        format!("{} of {} pomodoros", task.done, task.estimate)
    };
    let pips_right = text_left + (est as f32 - 1.0) * step + pip_r * 2.0;
    p.text(
        pos2(pips_right + 8.0, py),
        Align2::LEFT_CENTER,
        sub,
        theme::font_regular(11.5),
        pal.text_muted,
    );

    // Focus button
    let mut focus_clicked = false;
    if !completed {
        let fbtn = Rect::from_min_size(pos2(rect.right() - 150.0, rect.center().y - 17.0), vec2(92.0, 34.0));
        let fresp = ui
            .interact(fbtn, id(("task_focus", task_id)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if active { "This task is active — open the timer" } else { "Work on this task" });
        let fh = ctx.animate_bool_with_time(fresp.id.with("h"), fresp.hovered(), 0.1);
        let (ffill, ffg) = if active {
            (
                theme::mix(fill, focus_accent, if pal.dark { 0.20 } else { 0.13 }),
                focus_accent,
            )
        } else {
            (
                theme::mix(pal.card_alt, focus_accent, 0.13 * fh),
                theme::mix(pal.text_secondary, focus_accent, fh),
            )
        };
        p.rect_filled(fbtn, CornerRadius::same(17), ffill);
        if active {
            p.rect_stroke(
                fbtn,
                CornerRadius::same(17),
                Stroke::new(1.0, theme::with_alpha(focus_accent, 0.45)),
                StrokeKind::Inside,
            );
        }
        icon_text_centered(
            p,
            fbtn.center().x,
            fbtn.center().y,
            Icon::Play,
            if active { "Focusing" } else { "Focus" },
            theme::font_semibold(12.5),
            ffg,
            11.0,
            5.0,
            ffill,
        );
        focus_clicked = fresp.clicked();
    }

    // Delete button
    let del_c = pos2(rect.right() - 32.0, rect.center().y);
    let del_rect = Rect::from_center_size(del_c, vec2(32.0, 32.0));
    let dresp = ui
        .interact(del_rect, id(("task_del", task_id)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Delete task");
    let dh = ctx.animate_bool_with_time(dresp.id.with("d"), dresp.hovered(), 0.1);
    if dh > 0.01 {
        p.circle_filled(del_c, 16.0, theme::mix(fill, pal.danger, 0.14 * dh));
    }
    icons::draw(
        p,
        Icon::Trash,
        Rect::from_center_size(del_c, vec2(17.0, 17.0)),
        theme::mix(pal.text_muted, pal.danger, dh),
        1.7,
        fill,
    );

    if chk.clicked() {
        Some(Action::Toggle(task_id))
    } else if dresp.clicked() {
        Some(Action::Delete(task_id))
    } else if focus_clicked {
        Some(Action::Focus(task_id))
    } else if row_resp.clicked() && !completed {
        Some(Action::Focus(task_id))
    } else {
        None
    }
}

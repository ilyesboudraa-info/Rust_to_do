//! Modal dialogs for custom sounds: the "Add sound" importer, the tools
//! download prompt / progress, renaming and delete confirmation.
//!
//! Every dialog is painted in a centred `egui::Area` above a dimmed backdrop
//! that blocks the rest of the interface.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Key, Label, Layout, Margin,
    Order, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::{icon_text_centered, id, truncate};
use crate::app::FocusTodoApp;
use crate::icons::{self, Icon};
use crate::import::{ImportTab, ToolsConsent};
use crate::library::{self, SoundKind};
use crate::model::Mode;
use crate::theme::{self, Palette};
use crate::tools;

const ADD_W: f32 = 580.0;
const TOOLS_W: f32 = 540.0;
const RENAME_W: f32 = 460.0;
const DELETE_W: f32 = 470.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Primary,
    Secondary,
    Danger,
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn show(app: &mut FocusTodoApp, ui: &mut Ui, pal: &Palette) {
    if !app.modal_open() {
        return;
    }
    let ctx = ui.ctx().clone();
    let pal = *pal;
    let accent = theme::mode_accent(Mode::Focus, pal.dark);
    backdrop(&ctx, &pal);

    if app.imports.consent.is_some() {
        tools_modal(app, &ctx, &pal, accent);
    } else if app.imports.open {
        add_modal(app, &ctx, &pal, accent);
    } else if app.sound_delete.is_some() {
        delete_modal(app, &ctx, &pal, accent);
    } else if app.sound_rename.is_some() {
        rename_modal(app, &ctx, &pal, accent);
    }
}

/// Full-window dim layer in the foreground that swallows every click.
fn backdrop(ctx: &egui::Context, pal: &Palette) {
    let screen = ctx.content_rect();
    egui::Area::new(id("rtd_modal_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            let dim = if pal.dark { 120 } else { 76 };
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(dim));
        });
}

/// Centred modal panel. `add` receives a vertical `Ui` of the given width.
fn modal<R>(ctx: &egui::Context, pal: &Palette, key: &'static str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let screen = ctx.content_rect();
    let frame = Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, theme::mix(pal.border, pal.border_strong, 0.55)))
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::same(24))
        .shadow(egui::epaint::Shadow {
            offset: [0, 14],
            blur: 44,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 140 } else { 64 }),
        });
    egui::Area::new(id(("rtd_modal", key)))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .constrain_to(screen)
        .show(ctx, |ui| {
            frame
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(0.0, 9.0);
                    add(ui)
                })
                .inner
        })
        .inner
}

// ---------------------------------------------------------------------------
// Shared widgets
// ---------------------------------------------------------------------------

/// Header row: tinted icon disc, title, subtitle and a close button.
/// Returns `true` when the close button was clicked.
#[allow(clippy::too_many_arguments)]
fn modal_header(
    ui: &mut Ui,
    key: &'static str,
    w: f32,
    icon: Icon,
    title: &str,
    subtitle: &str,
    pal: &Palette,
    accent: Color32,
    can_close: bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 48.0), Sense::hover());

    let ic = pos2(rect.left() + 20.0, rect.top() + 24.0);
    let tint = theme::mix(pal.card, accent, if pal.dark { 0.22 } else { 0.12 });
    p.circle_filled(ic, 20.0, tint);
    icons::draw(&p, icon, Rect::from_center_size(ic, vec2(18.0, 18.0)), accent, 1.8, tint);

    let tx = rect.left() + 52.0;
    let max_w = (w - 52.0 - 42.0).max(60.0);
    let title_font = theme::font_semibold(17.5);
    let sub_font = theme::font_regular(12.5);
    p.text(
        pos2(tx, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        truncate(&p, title, title_font.clone(), max_w),
        title_font,
        pal.text,
    );
    p.text(
        pos2(tx, rect.top() + 34.0),
        Align2::LEFT_CENTER,
        truncate(&p, subtitle, sub_font.clone(), max_w),
        sub_font,
        pal.text_secondary,
    );

    let mut clicked = false;
    if can_close {
        let close = Rect::from_center_size(
            pos2(rect.right() - 16.0, rect.top() + 24.0),
            vec2(30.0, 30.0),
        );
        let base = id(("modal_close", key));
        let resp = ui
            .interact(close, base, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Close");
        let hov = ctx.animate_bool_with_time(base.with("h"), resp.hovered(), 0.1);
        if hov > 0.01 {
            p.rect_filled(close, CornerRadius::same(10), theme::mix(pal.card, pal.text, 0.08 * hov));
        }
        icons::draw(
            &p,
            Icon::Close,
            Rect::from_center_size(close.center(), vec2(13.0, 13.0)),
            theme::mix(pal.text_muted, pal.text, hov),
            1.8,
            pal.card,
        );
        clicked = resp.clicked();
    }
    clicked
}

fn paint_button_at(
    ui: &mut Ui,
    rect: Rect,
    key: &'static str,
    label: &str,
    icon: Option<Icon>,
    variant: Variant,
    enabled: bool,
    pal: &Palette,
    accent: Color32,
    font_size: f32,
) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let base = id(("modal_btn", key));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, base, sense);
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    let hov = ctx.animate_bool_with_time(
        base.with("h"),
        enabled && (resp.hovered() || resp.is_pointer_button_down_on()),
        0.1,
    );
    let radius = CornerRadius::same((rect.height() * 0.32).clamp(8.0, 14.0) as u8);

    let (fill, fg, stroke) = match variant {
        Variant::Primary => {
            if enabled {
                let mut f = theme::mix(accent, Color32::WHITE, 0.12 * hov);
                if resp.is_pointer_button_down_on() {
                    f = theme::mix(f, Color32::BLACK, 0.08);
                }
                (f, Color32::WHITE, None)
            } else {
                (
                    theme::mix(pal.card_alt, accent, 0.22),
                    theme::mix(pal.text_muted, pal.card, 0.25),
                    None,
                )
            }
        }
        Variant::Secondary => {
            if enabled {
                (
                    theme::mix(pal.card_alt, accent, 0.08 + 0.12 * hov),
                    theme::mix(pal.text_secondary, accent, 0.30 + 0.70 * hov),
                    Some(theme::mix(pal.border, accent, 0.28 + 0.35 * hov)),
                )
            } else {
                (pal.card_alt, pal.text_muted, Some(pal.border))
            }
        }
        Variant::Danger => {
            let mut f = theme::mix(pal.danger, Color32::WHITE, 0.12 * hov);
            if resp.is_pointer_button_down_on() {
                f = theme::mix(f, Color32::BLACK, 0.08);
            }
            (f, Color32::WHITE, None)
        }
    };

    p.rect_filled(rect, radius, fill);
    if let Some(border) = stroke {
        p.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    }
    let font = theme::font_semibold(font_size);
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

/// A row of buttons aligned to the right: the first entry ends up rightmost.
struct Btn<'a> {
    key: &'static str,
    label: &'a str,
    icon: Option<Icon>,
    variant: Variant,
    width: f32,
    enabled: bool,
}

fn buttons_row(ui: &mut Ui, pal: &Palette, accent: Color32, buttons: &[Btn<'_>]) -> Option<&'static str> {
    let mut clicked = None;
    let h = 40.0;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        for b in buttons {
            let (rect, _) = ui.allocate_exact_size(vec2(b.width, h), Sense::hover());
            if paint_button_at(
                ui, rect, b.key, b.label, b.icon, b.variant, b.enabled, pal, accent, 13.0,
            ) {
                clicked = Some(b.key);
            }
        }
    });
    clicked
}

fn text_field(
    ui: &mut Ui,
    key: &'static str,
    value: &mut String,
    hint: &str,
    w: f32,
    h: f32,
    pal: &Palette,
    accent: Color32,
    font_size: f32,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    field_at(ui, rect, key, value, hint, pal, accent, font_size)
}

#[allow(clippy::too_many_arguments)]
fn field_at(
    ui: &mut Ui,
    rect: Rect,
    key: &'static str,
    value: &mut String,
    hint: &str,
    pal: &Palette,
    accent: Color32,
    font_size: f32,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let base = id(("modal_field", key));
    let hit = ui
        .interact(rect, base.with("hit"), Sense::click())
        .on_hover_cursor(CursorIcon::Text);
    let hover = ctx.animate_bool_with_time(base.with("hover"), hit.hovered(), 0.1);
    p.rect_filled(rect, CornerRadius::same(12), pal.card_alt);

    let th = 24.0_f32.min(rect.height() - 8.0);
    let text_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - th / 2.0),
        vec2((rect.width() - 28.0).max(10.0), th),
    );
    let edit = egui::TextEdit::singleline(value)
        .id(base.with("edit"))
        .hint_text(RichText::new(hint).color(pal.text_muted).font(theme::font_regular(font_size)))
        .frame(Frame::NONE)
        .desired_width(text_rect.width())
        .font(theme::font_regular(font_size))
        .text_color(pal.text);
    // `ui.put` moves the parent cursor to the edit rect; remember the slot this
    // field was allocated in and restore it afterwards.
    let before = ui.next_widget_position().y;
    let resp = ui.put(text_rect, edit);
    let after = ui.next_widget_position().y;
    if before > after {
        ui.add_space(before - after);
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

fn field_label(ui: &mut Ui, text: &str, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 2.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        theme::font_medium(12.0),
        pal.text_secondary,
    );
}

/// Segmented option selector. Returns the newly clicked index, if any.
fn segmented(
    ui: &mut Ui,
    key: &'static str,
    w: f32,
    h: f32,
    options: &[(&str, Icon)],
    selected: usize,
    pal: &Palette,
    accent: Color32,
) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let radius = CornerRadius::same((h * 0.34).clamp(10.0, 18.0) as u8);
    p.rect_filled(rect, radius, pal.card_alt);
    p.rect_stroke(rect, radius, Stroke::new(1.0, pal.border), StrokeKind::Inside);

    let n = options.len().max(1) as f32;
    let seg_w = (w - 6.0) / n;
    let mut clicked = None;
    for (i, (label, icon)) in options.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + 3.0 + i as f32 * seg_w, rect.top() + 3.0),
            vec2(seg_w, h - 6.0),
        );
        let base = id(("seg", key, i));
        let resp = ui
            .interact(r, base, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let is_sel = i == selected;
        let hov = ctx.animate_bool_with_time(base.with("h"), resp.hovered() && !is_sel, 0.1);
        let bg = if is_sel {
            accent
        } else {
            theme::mix(pal.card_alt, pal.text, 0.07 * hov)
        };
        let r_rad = CornerRadius::same((h * 0.34 - 3.0).clamp(4.0, 255.0) as u8);
        if is_sel || hov > 0.01 {
            p.rect_filled(r, r_rad, bg);
        }
        let fg = if is_sel {
            Color32::WHITE
        } else {
            theme::mix(pal.text_secondary, pal.text, hov)
        };
        let font = if is_sel {
            theme::font_semibold(12.5)
        } else {
            theme::font_medium(12.5)
        };
        icon_text_centered(&p, r.center().x, r.center().y, *icon, label, font, fg, 15.0, 7.0, bg);
        if resp.clicked() && !is_sel {
            clicked = Some(i);
        }
    }
    clicked
}

/// Tinted, wrapped message box (errors, notices, legal reminders).
fn message_box(ui: &mut Ui, text: &str, tint: Color32, pal: &Palette) {
    let w = ui.available_width();
    let bg = theme::mix(pal.card, tint, if pal.dark { 0.16 } else { 0.09 });
    let fg = if pal.dark {
        tint
    } else {
        theme::mix(tint, pal.text, 0.30)
    };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, theme::mix(bg, tint, 0.35)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(w - 24.0);
            ui.add(
                Label::new(RichText::new(text).font(theme::font_medium(12.5)).color(fg)).wrap(),
            );
        });
}

fn progress_bar(ui: &mut Ui, frac: Option<f32>, w: f32, pal: &Palette, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, 12.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(6), theme::mix(pal.card_alt, pal.text, 0.10));
    let f = frac.unwrap_or(0.0).clamp(0.0, 1.0);
    let fill_w = match frac {
        Some(_) => w * f,
        None => w * 0.28,
    };
    if fill_w > 0.5 {
        let fill = Rect::from_min_size(rect.min, vec2(fill_w.max(10.0).min(w), rect.height()));
        p.rect_filled(fill, CornerRadius::same(6), accent);
    }
}

// ---------------------------------------------------------------------------
// Add-sound dialog
// ---------------------------------------------------------------------------

fn kind_icon(kind: SoundKind) -> Icon {
    match kind {
        SoundKind::Alarm => Icon::Note,
        SoundKind::Calm => Icon::Wave,
    }
}

fn add_modal(app: &mut FocusTodoApp, ctx: &egui::Context, pal: &Palette, accent: Color32) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        if app.imports.busy {
            app.imports.cancel_import();
        } else {
            app.close_add_sound();
        }
        return;
    }
    modal(ctx, pal, "add_sound", ADD_W, |ui| {
        let w = ui.available_width();
        let kind = app.imports.kind;
        let title = format!("Add a {}", kind.label());
        let subtitle = match kind {
            SoundKind::Alarm => "YouTube link or local file · 1 to 15 seconds",
            SoundKind::Calm => "YouTube link or local file · 10 seconds to 2 minutes",
        };
        if modal_header(ui, "add", w, kind_icon(kind), &title, subtitle, pal, accent, true) {
            if app.imports.busy {
                app.imports.cancel_import();
            } else {
                app.close_add_sound();
            }
            return;
        }

        if app.imports.busy {
            busy_panel(ui, app, w, pal, accent);
            return;
        }

        // ----- What kind of sound is being added -----------------------------
        let kind_idx = if app.imports.kind == SoundKind::Alarm { 0 } else { 1 };
        let kind_opts = [("Ringtone · 1–15 s", Icon::Note), ("Calm sound · 10–120 s", Icon::Wave)];
        if let Some(idx) = segmented(ui, "add_kind", w, 36.0, &kind_opts, kind_idx, pal, accent) {
            app.imports.set_kind(if idx == 0 { SoundKind::Alarm } else { SoundKind::Calm });
        }
        ui.add_space(2.0);

        // ----- Source tabs ---------------------------------------------------
        let tab_idx = match app.imports.tab {
            ImportTab::YouTube => 0,
            ImportTab::File => 1,
        };
        let tab_opts = [("YouTube link", Icon::Link), ("Audio or video file", Icon::Folder)];
        if let Some(idx) = segmented(ui, "add_tab", w, 36.0, &tab_opts, tab_idx, pal, accent) {
            app.imports.set_tab(if idx == 0 { ImportTab::YouTube } else { ImportTab::File });
        }

        match app.imports.tab {
            ImportTab::YouTube => youtube_fields(ui, app, w, pal, accent),
            ImportTab::File => file_fields(ui, app, w, pal, accent),
        }

        // ----- Excerpt range ---------------------------------------------------
        ui.add_space(1.0);
        range_fields(ui, app, w, pal, accent);

        // ----- Name ------------------------------------------------------------
        field_label(ui, "NAME", pal);
        let name_resp = text_field(
            ui,
            "add_name",
            &mut app.imports.name,
            "e.g. Morning rain",
            w,
            40.0,
            pal,
            accent,
            14.0,
        );
        let mut submitted = false;
        if name_resp.changed() {
            app.imports.error = None;
        }
        if name_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && app.imports.can_submit() {
            submitted = true;
        }

        // ----- Error / permission reminder --------------------------------------
        if let Some(err) = app.imports.error.clone() {
            message_box(ui, &err, pal.danger, pal);
        }
        {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
            let icon_rect = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(13.0, 13.0));
            ui.painter().text(
                pos2(rect.left() + 22.0, rect.center().y),
                Align2::LEFT_CENTER,
                truncate(
                    ui.painter(),
                    "Only import audio you own or have permission to use.",
                    theme::font_regular(11.5),
                    w - 24.0,
                ),
                theme::font_regular(11.5),
                pal.text_muted,
            );
            icons::draw(
                ui.painter(),
                Icon::Check,
                icon_rect,
                theme::mode_accent(Mode::ShortBreak, pal.dark),
                1.7,
                pal.card,
            );
        }

        // ----- Actions -----------------------------------------------------------
        let can_submit = app.imports.can_submit();
        let primary_label = if app.imports.info_loading { "Checking…" } else { "Add sound" };
        let clicked = buttons_row(
            ui,
            pal,
            accent,
            &[
                Btn {
                    key: "add_submit",
                    label: primary_label,
                    icon: Some(Icon::Plus),
                    variant: Variant::Primary,
                    width: 148.0,
                    enabled: can_submit,
                },
                Btn {
                    key: "add_cancel",
                    label: "Cancel",
                    icon: None,
                    variant: Variant::Secondary,
                    width: 96.0,
                    enabled: true,
                },
            ],
        );
        match clicked {
            Some("add_submit") => submitted = true,
            Some("add_cancel") => app.close_add_sound(),
            _ => {}
        }
        if submitted {
            app.submit_import();
        }
    });
}

fn busy_panel(ui: &mut Ui, app: &mut FocusTodoApp, w: f32, pal: &Palette, accent: Color32) {
    let stage = app.imports.stage.clone();
    let pct = app.imports.pct;
    let cancel_requested = app.imports.cancel_requested;
    let kind = app.imports.kind;
    ui.add_space(8.0);

    let (row, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    let p = ui.painter().clone();
    let label = if cancel_requested {
        "Cancelling…".to_owned()
    } else if stage.is_empty() {
        "Preparing…".to_owned()
    } else {
        stage
    };
    p.text(
        pos2(row.left(), row.center().y),
        Align2::LEFT_CENTER,
        truncate(&p, &label, theme::font_semibold(14.0), w - 70.0),
        theme::font_semibold(14.0),
        pal.text,
    );
    if let Some(pct) = pct {
        p.text(
            pos2(row.right(), row.center().y),
            Align2::RIGHT_CENTER,
            format!("{}%", (pct.clamp(0.0, 1.0) * 100.0).round() as i32),
            theme::font_semibold(13.0),
            accent,
        );
    }
    progress_bar(ui, pct, w, pal, accent);
    ui.add_space(2.0);
    let note = match kind {
        SoundKind::Alarm => {
            "Rust-To-Do is fetching the excerpt and converting it to a short ringtone. You can keep working while this runs."
        }
        SoundKind::Calm => {
            "Rust-To-Do is fetching the excerpt and turning it into a seamless loop. You can keep working while this runs."
        }
    };
    ui.add(
        Label::new(RichText::new(note).font(theme::font_regular(12.5)).color(pal.text_secondary)).wrap(),
    );
    ui.add_space(4.0);
    let clicked = buttons_row(
        ui,
        pal,
        accent,
        &[Btn {
            key: "import_cancel",
            label: "Cancel",
            icon: None,
            variant: Variant::Secondary,
            width: 100.0,
            enabled: !cancel_requested,
        }],
    );
    if clicked == Some("import_cancel") {
        app.imports.cancel_import();
    }
}

fn youtube_fields(ui: &mut Ui, app: &mut FocusTodoApp, w: f32, pal: &Palette, accent: Color32) {
    field_label(ui, "YOUTUBE LINK", pal);
    let btn_w = 92.0;
    let field_w = w - btn_w - 8.0;
    let (row, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    let yt_missing = app.tools.yt_dlp.is_none();
    let resp = field_at(
        ui,
        Rect::from_min_size(row.min, vec2(field_w, 40.0)),
        "add_url",
        &mut app.imports.url,
        "https://www.youtube.com/watch?v=…",
        pal,
        accent,
        13.5,
    );
    let loading = app.imports.info_loading;
    let check_rect = Rect::from_min_size(pos2(row.right() - btn_w, row.top()), vec2(btn_w, 40.0));
    let check_label = if loading { "Checking…" } else { "Check" };
    let check_clicked = paint_button_at(
        ui,
        check_rect,
        "add_check",
        check_label,
        Some(Icon::Link),
        Variant::Secondary,
        !loading && !app.imports.url.trim().is_empty(),
        pal,
        accent,
        12.5,
    );

    let mut fetch = check_clicked;
    if resp.changed() {
        app.imports.on_url_changed();
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !app.imports.url.trim().is_empty() {
        fetch = true;
    }

    // Source details / hints below the link field.
    if loading {
        hint_line(ui, w, "Reading video info…", pal.text_secondary, pal);
    } else if let Some(err) = app.imports.info_error.clone() {
        hint_line(ui, w, &err, pal.danger, pal);
    } else if let Some(info) = app.imports.current_info().cloned() {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 38.0), Sense::hover());
        let p = ui.painter().clone();
        let tf = theme::font_semibold(13.0);
        let df = theme::font_regular(12.0);
        p.text(
            pos2(rect.left() + 2.0, rect.top() + 10.0),
            Align2::LEFT_CENTER,
            truncate(&p, &info.title, tf.clone(), w - 4.0),
            tf,
            pal.text,
        );
        p.text(
            pos2(rect.left() + 2.0, rect.top() + 28.0),
            Align2::LEFT_CENTER,
            truncate(&p, &info.detail(), df.clone(), w - 4.0),
            df,
            pal.text_secondary,
        );
    } else if yt_missing {
        hint_line(
            ui,
            w,
            "yt-dlp is needed to check YouTube links — Add sound will offer to download it.",
            pal.text_secondary,
            pal,
        );
    } else {
        hint_line(
            ui,
            w,
            "Press Check (or Enter) to read the video title and duration. Optional — Add sound checks it too.",
            pal.text_secondary,
            pal,
        );
    }
    if fetch {
        app.fetch_import_info();
    }
}

/// One-line secondary text below a field (truncated, with full text on hover).
fn hint_line(ui: &mut Ui, w: f32, text: &str, color: Color32, pal: &Palette) {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    let p = ui.painter().clone();
    let font = theme::font_regular(12.0);
    let shown = truncate(&p, text, font.clone(), w - 4.0);
    p.text(
        pos2(rect.left() + 2.0, rect.center().y),
        Align2::LEFT_CENTER,
        &shown,
        font,
        color,
    );
    if shown != text {
        resp.on_hover_text(text);
    } else {
        let _ = pal;
    }
}

fn file_fields(ui: &mut Ui, app: &mut FocusTodoApp, w: f32, pal: &Palette, accent: Color32) {
    field_label(ui, "AUDIO OR VIDEO FILE", pal);
    let btn_w = 148.0;
    let (row, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    let info_w = w - btn_w - 8.0;
    let p = ui.painter().clone();
    let info_rect = Rect::from_min_size(row.min, vec2(info_w, 40.0));
    p.rect_filled(info_rect, CornerRadius::same(12), pal.card_alt);
    p.rect_stroke(info_rect, CornerRadius::same(12), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    let (file_name, file_tip) = match &app.imports.file {
        Some(path) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (name, path.display().to_string())
        }
        None => (String::new(), String::new()),
    };
    icons::draw(
        &p,
        Icon::Folder,
        Rect::from_center_size(pos2(info_rect.left() + 20.0, info_rect.center().y), vec2(15.0, 15.0)),
        if app.imports.file.is_some() { accent } else { pal.text_muted },
        1.7,
        pal.card_alt,
    );
    let name_font = theme::font_medium(13.0);
    let shown = if file_name.is_empty() {
        "No file chosen".to_owned()
    } else {
        truncate(&p, &file_name, name_font.clone(), info_w - 44.0)
    };
    p.text(
        pos2(info_rect.left() + 36.0, info_rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        name_font,
        if file_name.is_empty() { pal.text_muted } else { pal.text },
    );
    if !file_tip.is_empty() && info_w - 44.0 < crate::views::measure(&p, &file_name, theme::font_medium(13.0)) {
        let hover_id = id("add_file_tip");
        let resp = ui.interact(info_rect, hover_id, Sense::hover());
        resp.on_hover_text(file_tip);
    }

    let choose_label = if app.imports.file.is_some() { "Change file…" } else { "Choose file…" };
    let choose_rect = Rect::from_min_size(pos2(row.right() - btn_w, row.top()), vec2(btn_w, 40.0));
    let choose = paint_button_at(
        ui,
        choose_rect,
        "add_choose",
        choose_label,
        Some(Icon::Folder),
        Variant::Secondary,
        !app.imports.info_loading,
        pal,
        accent,
        12.5,
    );

    if app.imports.info_loading {
        hint_line(ui, w, "Reading file info…", pal.text_secondary, pal);
    } else if let Some(err) = app.imports.info_error.clone() {
        hint_line(ui, w, &err, pal.danger, pal);
    } else if let Some(info) = app.imports.current_info().cloned() {
        hint_line(ui, w, &format!("Duration {}", library::fmt_time(info.duration)), pal.text_secondary, pal);
    } else if app.tools.ffmpeg.is_none() || app.tools.ffprobe.is_none() {
        hint_line(
            ui,
            w,
            "FFmpeg is needed to read files — Add sound will offer to download it.",
            pal.text_secondary,
            pal,
        );
    } else {
        hint_line(ui, w, "MP3, WAV, FLAC, M4A, OGG, MP4, WebM, MKV and most other formats work.", pal.text_secondary, pal);
    }
    if choose {
        app.pick_import_file();
    }
}

fn range_fields(ui: &mut Ui, app: &mut FocusTodoApp, w: f32, pal: &Palette, accent: Color32) {
    let gap = 12.0;
    let col_w = (w - gap) / 2.0;
    let (row, _) = ui.allocate_exact_size(vec2(w, 86.0), Sense::hover());
    let p = ui.painter().clone();
    let lf = theme::font_medium(12.0);
    p.text(
        pos2(row.left() + 2.0, row.top() + 8.0),
        Align2::LEFT_CENTER,
        "START",
        lf.clone(),
        pal.text_secondary,
    );
    p.text(
        pos2(row.left() + col_w + gap + 2.0, row.top() + 8.0),
        Align2::LEFT_CENTER,
        "END",
        lf,
        pal.text_secondary,
    );
    let field_y = row.top() + 18.0;
    let start_rect = Rect::from_min_size(pos2(row.left(), field_y), vec2(col_w, 40.0));
    let end_rect = Rect::from_min_size(pos2(row.left() + col_w + gap, field_y), vec2(col_w, 40.0));
    let r1 = field_at(ui, start_rect, "add_start", &mut app.imports.start, "0:00", pal, accent, 14.0);
    let r2 = field_at(ui, end_rect, "add_end", &mut app.imports.end, "0:15", pal, accent, 14.0);
    if r1.changed() || r2.changed() {
        app.imports.error = None;
    }
    let (hint, is_err) = app.imports.range_hint();
    let hf = theme::font_regular(12.0);
    let color = if is_err { pal.danger } else { pal.text_secondary };
    let hint_rect = Rect::from_min_size(pos2(row.left() + 2.0, row.top() + 64.0), vec2(w - 4.0, 20.0));
    p.text(
        pos2(hint_rect.left(), hint_rect.center().y),
        Align2::LEFT_CENTER,
        truncate(&p, &hint, hf.clone(), w - 6.0),
        hf,
        color,
    );
}

// ---------------------------------------------------------------------------
// Tools consent / download dialog
// ---------------------------------------------------------------------------

fn tools_modal(app: &mut FocusTodoApp, ctx: &egui::Context, pal: &Palette, accent: Color32) {
    let Some(consent) = app.imports.consent.clone() else {
        return;
    };
    let busy = app.imports.tools_busy;
    if ctx.input(|i| i.key_pressed(Key::Escape)) && !busy {
        app.close_tools_modal();
        return;
    }
    modal(ctx, pal, "tools", TOOLS_W, |ui| {
        let w = ui.available_width();
        let busy = app.imports.tools_busy;
        let error = app.imports.tools_error.clone();
        let (title, subtitle) = if busy {
            ("Downloading tools", "One-time setup · keep Rust-To-Do open")
        } else if error.is_some() {
            ("Download failed", "Nothing was changed on your computer")
        } else {
            ("Tools needed", "Free helpers, downloaded once from their official sources")
        };
        if modal_header(ui, "tools", w, Icon::Download, title, subtitle, pal, accent, !busy) {
            app.close_tools_modal();
            return;
        }

        if busy {
            tools_busy_panel(ui, app, w, pal, accent);
            return;
        }

        let lead = if consent.then_import {
            "To finish adding this sound, Rust-To-Do needs these free tools:"
        } else {
            "Rust-To-Do uses these free tools to import sounds from YouTube links and local files:"
        };
        ui.add(
            Label::new(RichText::new(lead).font(theme::font_regular(12.5)).color(pal.text_secondary)).wrap(),
        );
        ui.add_space(2.0);
        tools_list(ui, &consent, w, pal, accent);
        if let Some(err) = error {
            message_box(ui, &err, pal.danger, pal);
        }
        let total: u64 = consent.units.iter().map(|u| u.bytes).sum();
        ui.add_space(2.0);
        let primary_label = if app.imports.tools_error.is_some() {
            "Try again".to_owned()
        } else if consent.then_import {
            format!("Download · {}", tools::fmt_mb(total))
        } else {
            format!("Download · {}", tools::fmt_mb(total))
        };
        let clicked = buttons_row(
            ui,
            pal,
            accent,
            &[
                Btn {
                    key: "tools_go",
                    label: &primary_label,
                    icon: Some(Icon::Download),
                    variant: Variant::Primary,
                    width: 176.0,
                    enabled: true,
                },
                Btn {
                    key: "tools_notnow",
                    label: if consent.then_import { "Cancel" } else { "Not now" },
                    icon: None,
                    variant: Variant::Secondary,
                    width: 98.0,
                    enabled: true,
                },
            ],
        );
        match clicked {
            Some("tools_go") => app.confirm_tools_install(),
            Some("tools_notnow") => app.close_tools_modal(),
            _ => {}
        }
    });
}

fn tools_list(ui: &mut Ui, consent: &ToolsConsent, w: f32, pal: &Palette, accent: Color32) {
    let row_h = 50.0;
    let n = consent.units.len();
    let (rect, _) = ui.allocate_exact_size(vec2(w, row_h * n as f32), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(14), pal.card_alt);
    p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    for (i, unit) in consent.units.iter().enumerate() {
        let top = rect.top() + i as f32 * row_h;
        if i > 0 {
            p.hline(
                (rect.left() + 14.0)..=(rect.right() - 14.0),
                top,
                Stroke::new(1.0, pal.border),
            );
        }
        let cy = top + row_h / 2.0;
        let host = unit.url.split('/').nth(2).unwrap_or("official source");
        p.text(
            pos2(rect.left() + 16.0, cy - 8.0),
            Align2::LEFT_CENTER,
            unit.title(),
            theme::font_semibold(13.5),
            pal.text,
        );
        p.text(
            pos2(rect.left() + 16.0, cy + 9.0),
            Align2::LEFT_CENTER,
            format!("{host} · verified after download"),
            theme::font_regular(11.5),
            pal.text_secondary,
        );
        p.text(
            pos2(rect.right() - 16.0, cy),
            Align2::RIGHT_CENTER,
            unit.size_text(),
            theme::font_semibold(13.0),
            accent,
        );
        let _ = i;
    }
}

fn tools_busy_panel(ui: &mut Ui, app: &mut FocusTodoApp, w: f32, pal: &Palette, accent: Color32) {
    let label = if app.imports.tools_cancel_requested {
        "Cancelling…".to_owned()
    } else if app.imports.tools_stage.is_empty() {
        "Starting…".to_owned()
    } else {
        app.imports.tools_stage.clone()
    };
    let done = app.imports.tools_done;
    let total = app.imports.tools_total.max(1);
    let frac = (done as f32 / total as f32).clamp(0.0, 1.0);

    ui.add_space(6.0);
    ui.add(
        Label::new(RichText::new(label).font(theme::font_semibold(14.0)).color(pal.text)).wrap(),
    );
    progress_bar(ui, Some(frac), w, pal, accent);
    let (row, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    ui.painter().text(
        pos2(row.left(), row.center().y),
        Align2::LEFT_CENTER,
        format!("{} / {}", tools::fmt_mb(done.min(total)), tools::fmt_mb(total)),
        theme::font_medium(12.5),
        pal.text_secondary,
    );
    ui.painter().text(
        pos2(row.right(), row.center().y),
        Align2::RIGHT_CENTER,
        format!("{}%", (frac * 100.0).round() as i32),
        theme::font_semibold(12.5),
        accent,
    );
    ui.add_space(2.0);
    ui.add(
        Label::new(
            RichText::new(
                "The tools are written to the Rust-To-Do app-data folder. Your permissions, browser and system settings are not touched.",
            )
            .font(theme::font_regular(12.5))
            .color(pal.text_secondary),
        )
        .wrap(),
    );
    ui.add_space(4.0);
    let clicked = buttons_row(
        ui,
        pal,
        accent,
        &[Btn {
            key: "tools_cancel",
            label: "Cancel",
            icon: None,
            variant: Variant::Secondary,
            width: 100.0,
            enabled: !app.imports.tools_cancel_requested,
        }],
    );
    if clicked == Some("tools_cancel") {
        app.cancel_tools_install();
    }
}

// ---------------------------------------------------------------------------
// Rename dialog
// ---------------------------------------------------------------------------

fn rename_modal(app: &mut FocusTodoApp, ctx: &egui::Context, pal: &Palette, accent: Color32) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.sound_rename = None;
        return;
    }
    modal(ctx, pal, "rename_sound", RENAME_W, |ui| {
        let w = ui.available_width();
        let icon = app
            .sound_rename
            .as_ref()
            .and_then(|r| app.library.get(&r.id))
            .map(|s| kind_icon(s.kind))
            .unwrap_or(Icon::Pencil);
        if modal_header(
            ui,
            "rename",
            w,
            icon,
            "Rename sound",
            "Choose a short name for your imported sound",
            pal,
            accent,
            true,
        ) {
            app.sound_rename = None;
            return;
        }
        field_label(ui, "NAME", pal);
        let focus = app.sound_rename.as_ref().is_some_and(|r| r.focus);
        let mut resp = None;
        if let Some(state) = app.sound_rename.as_mut() {
            let r = text_field(ui, "rename_name", &mut state.text, "Sound name", w, 40.0, pal, accent, 14.0);
            if r.changed() {
                state.error = None;
            }
            resp = Some(r);
        }
        if let Some(r) = &resp {
            if focus {
                r.request_focus();
                if let Some(state) = app.sound_rename.as_mut() {
                    state.focus = false;
                }
            }
        }
        if let Some(err) = app.sound_rename.as_ref().and_then(|s| s.error.clone()) {
            message_box(ui, &err, pal.danger, pal);
        }
        let enter = resp
            .as_ref()
            .is_some_and(|r| r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
        let clicked = buttons_row(
            ui,
            pal,
            accent,
            &[
                Btn {
                    key: "rename_save",
                    label: "Save",
                    icon: Some(Icon::Check),
                    variant: Variant::Primary,
                    width: 104.0,
                    enabled: true,
                },
                Btn {
                    key: "rename_cancel",
                    label: "Cancel",
                    icon: None,
                    variant: Variant::Secondary,
                    width: 96.0,
                    enabled: true,
                },
            ],
        );
        match clicked {
            Some("rename_save") => app.commit_rename_sound(),
            Some("rename_cancel") => app.sound_rename = None,
            _ => {
                if enter {
                    app.commit_rename_sound();
                }
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Delete confirmation dialog
// ---------------------------------------------------------------------------

fn delete_modal(app: &mut FocusTodoApp, ctx: &egui::Context, pal: &Palette, accent: Color32) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.sound_delete = None;
        return;
    }
    modal(ctx, pal, "delete_sound", DELETE_W, |ui| {
        let w = ui.available_width();
        if modal_header(
            ui,
            "delete",
            w,
            Icon::Trash,
            "Remove this sound?",
            "This cannot be undone",
            pal,
            accent,
            true,
        ) {
            app.sound_delete = None;
            return;
        }
        let id = app.sound_delete.clone().unwrap_or_default();
        let Some(sound) = app.library.get(&id).cloned() else {
            app.sound_delete = None;
            return;
        };
        let text = format!(
            "“{}” will be deleted from your library and its audio file removed from this computer.",
            sound.name
        );
        ui.add(
            Label::new(RichText::new(text).font(theme::font_regular(13.0)).color(pal.text_secondary)).wrap(),
        );
        let in_use = match sound.kind {
            SoundKind::Alarm => app.data.settings.alarm_sound == sound.id,
            SoundKind::Calm => app.data.settings.calm_sound == sound.id,
        };
        if in_use {
            let fallback = match sound.kind {
                SoundKind::Alarm => crate::sound::Alarm::default().name(),
                SoundKind::Calm => crate::sound::Calm::default().name(),
            };
            message_box(
                ui,
                &format!("It is currently selected — the default, “{fallback}”, will be used instead."),
                theme::mode_accent(Mode::LongBreak, pal.dark),
                pal,
            );
        }
        let clicked = buttons_row(
            ui,
            pal,
            accent,
            &[
                Btn {
                    key: "delete_confirm",
                    label: "Remove sound",
                    icon: Some(Icon::Trash),
                    variant: Variant::Danger,
                    width: 164.0,
                    enabled: true,
                },
                Btn {
                    key: "delete_cancel",
                    label: "Cancel",
                    icon: None,
                    variant: Variant::Secondary,
                    width: 96.0,
                    enabled: true,
                },
            ],
        );
        match clicked {
            Some("delete_confirm") => app.delete_custom_sound(&id),
            Some("delete_cancel") => app.sound_delete = None,
            _ => {}
        }
    });
}

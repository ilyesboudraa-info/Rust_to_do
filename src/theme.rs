//! Visual identity for Rust-To-Do: palettes, fonts and egui style setup.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Theme,
    TextStyle, ThemePreference, Visuals, style::WidgetVisuals,
};

use crate::model::Mode;

pub const SIDEBAR_W: f32 = 228.0;

pub const FOCUS_LIGHT: Color32 = Color32::from_rgb(0xF2, 0x59, 0x4D);
pub const FOCUS_DARK: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x5F);
pub const SHORT_LIGHT: Color32 = Color32::from_rgb(0x1A, 0xA8, 0x7E);
pub const SHORT_DARK: Color32 = Color32::from_rgb(0x2E, 0xCC, 0x99);
pub const LONG_LIGHT: Color32 = Color32::from_rgb(0x35, 0x7B, 0xF0);
pub const LONG_DARK: Color32 = Color32::from_rgb(0x5B, 0x9B, 0xFF);

/// Flat, clean palette with soft contrast inspired by Focus To Do.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub shadow: Color32,
    pub danger: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            dark: true,
            bg: Color32::from_rgb(0x0F, 0x11, 0x17),
            sidebar: Color32::from_rgb(0x15, 0x18, 0x21),
            card: Color32::from_rgb(0x18, 0x1B, 0x24),
            card_alt: Color32::from_rgb(0x21, 0x25, 0x31),
            border: Color32::from_rgb(0x27, 0x2C, 0x3A),
            border_strong: Color32::from_rgb(0x3B, 0x42, 0x56),
            text: Color32::from_rgb(0xEC, 0xF0, 0xF7),
            text_secondary: Color32::from_rgb(0xA7, 0xB0, 0xC3),
            text_muted: Color32::from_rgb(0x6D, 0x77, 0x8D),
            shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
        }
    } else {
        Palette {
            dark: false,
            bg: Color32::from_rgb(0xF5, 0xF6, 0xFA),
            sidebar: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_alt: Color32::from_rgb(0xF1, 0xF3, 0xF8),
            border: Color32::from_rgb(0xE7, 0xEA, 0xF1),
            border_strong: Color32::from_rgb(0xC7, 0xCE, 0xDC),
            text: Color32::from_rgb(0x1C, 0x22, 0x33),
            text_secondary: Color32::from_rgb(0x5C, 0x66, 0x7A),
            text_muted: Color32::from_rgb(0x96, 0x9F, 0xB3),
            shadow: Color32::from_rgba_unmultiplied(23, 43, 77, 18),
            danger: Color32::from_rgb(0xE5, 0x48, 0x4D),
        }
    }
}

pub fn mode_accent(mode: Mode, dark: bool) -> Color32 {
    match (mode, dark) {
        (Mode::Focus, false) => FOCUS_LIGHT,
        (Mode::Focus, true) => FOCUS_DARK,
        (Mode::ShortBreak, false) => SHORT_LIGHT,
        (Mode::ShortBreak, true) => SHORT_DARK,
        (Mode::LongBreak, false) => LONG_LIGHT,
        (Mode::LongBreak, true) => LONG_DARK,
    }
}

/// Visual style of the fullscreen timer display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FullscreenStyle {
    /// Original look: ring and accent colours in the current Light/Dark theme.
    Classic,
    /// Warm paper, sage accents, thin ring and light digits.
    Calm,
    /// Midnight blue, soft moonlit digits and a thin ring.
    Night,
    /// Monochrome: time, mode and a hairline progress line (no ring).
    Minimal,
    /// Black screen with two flip-clock cards (minutes / seconds) and round
    /// white icon buttons.
    Flip,
    /// Black screen showing only the time digits; the controls fade in when the
    /// pointer moves or rests near an edge.
    TimeOnly,
}

impl Default for FullscreenStyle {
    fn default() -> Self {
        Self::Classic
    }
}

impl FullscreenStyle {
    pub const ALL: [FullscreenStyle; 6] = [
        Self::Classic,
        Self::Calm,
        Self::Night,
        Self::Minimal,
        Self::Flip,
        Self::TimeOnly,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Calm => "calm",
            Self::Night => "night",
            Self::Minimal => "minimal",
            Self::Flip => "flip",
            Self::TimeOnly => "timeonly",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "classic" => Some(Self::Classic),
            "calm" => Some(Self::Calm),
            "night" => Some(Self::Night),
            "minimal" => Some(Self::Minimal),
            "flip" => Some(Self::Flip),
            "timeonly" => Some(Self::TimeOnly),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Calm => "Calm",
            Self::Night => "Night",
            Self::Minimal => "Minimal",
            Self::Flip => "Flip",
            Self::TimeOnly => "Time only",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Classic => "Ring & accent - the original look",
            Self::Calm => "Warm paper, sage accent, thin ring",
            Self::Night => "Midnight blue, soft digits, thin ring",
            Self::Minimal => "Monochrome: time and a hairline progress line",
            Self::Flip => "Flip-clock cards on black, round white buttons",
            Self::TimeOnly => "Only the time on black; mouse or keys reveal controls",
        }
    }

    /// Next style in the settings order (wraps around).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

pub fn amber(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xFF, 0xB4, 0x4D)
    } else {
        Color32::from_rgb(0xE8, 0x93, 0x0E)
    }
}

/// Linear blend between two colors (including alpha).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

// ---------------------------------------------------------------------------
// Typography
// ---------------------------------------------------------------------------

fn fam(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, fam("ft-regular"))
}
pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, fam("ft-medium"))
}
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, fam("ft-semibold"))
}
pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, fam("ft-bold"))
}
/// Light weight — used for the big digits of the calm fullscreen styles.
pub fn font_light(size: f32) -> FontId {
    FontId::new(size, fam("ft-light"))
}

/// Loads Segoe UI (Windows system font) for every weight used by the app,
/// falling back to egui's built-in fonts if the system fonts are missing.
pub fn apply_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let dir = std::path::Path::new("C:\\Windows\\Fonts");
    let sources: [(&str, &str); 5] = [
        ("ft-regular", "segoeui.ttf"),
        ("ft-medium", "segoeuisl.ttf"),
        ("ft-semibold", "seguisb.ttf"),
        ("ft-bold", "segoeuib.ttf"),
        ("ft-light", "segoeuil.ttf"),
    ];

    for (family, file) in sources {
        let mut names: Vec<String> = Vec::new();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            let key = format!("{family}-font");
            fonts
                .font_data
                .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
            names.push(key);
        }
        names.extend(fallback.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(Arc::from(family)), names);
    }

    ctx.set_fonts(fonts);
}

fn widget_visuals(fill: Color32, stroke: Color32, fg: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: CornerRadius::same(10),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    }
}

fn make_visuals(pal: &Palette) -> Visuals {
    let mut v = if pal.dark { Visuals::dark() } else { Visuals::light() };
    v.dark_mode = pal.dark;
    v.override_text_color = Some(pal.text);
    v.panel_fill = pal.bg;
    v.window_fill = pal.card;
    v.extreme_bg_color = pal.card_alt;
    v.text_edit_bg_color = Some(pal.card_alt);
    v.faint_bg_color = pal.card_alt;
    v.window_stroke = Stroke::new(1.0, pal.border);
    v.window_corner_radius = CornerRadius::same(14);

    let sel = mode_accent(Mode::Focus, pal.dark);
    v.selection.bg_fill = with_alpha(sel, 0.32);
    v.selection.stroke = Stroke::new(1.0, pal.text);
    v.hyperlink_color = sel;

    v.widgets.noninteractive = widget_visuals(pal.card, pal.border, pal.text_secondary);
    v.widgets.inactive = widget_visuals(pal.card_alt, pal.border, pal.text);
    v.widgets.hovered = widget_visuals(mix(pal.card_alt, pal.text, 0.07), pal.border, pal.text);
    v.widgets.active = widget_visuals(mix(pal.card_alt, pal.text, 0.13), pal.border, pal.text);
    v.widgets.open = widget_visuals(pal.card_alt, pal.border, pal.text);
    v
}

pub fn apply_style(ctx: &egui::Context) {
    let light = palette(false);
    let dark = palette(true);
    ctx.set_visuals_of(Theme::Light, make_visuals(&light));
    ctx.set_visuals_of(Theme::Dark, make_visuals(&dark));

    ctx.all_styles_mut(|style| {
        style.text_styles.insert(TextStyle::Body, font_regular(14.5));
        style.text_styles.insert(TextStyle::Button, font_semibold(14.0));
        style.text_styles.insert(TextStyle::Small, font_regular(12.0));
        style.text_styles.insert(TextStyle::Heading, font_bold(24.0));
        style.text_styles.insert(TextStyle::Monospace, font_regular(13.5));
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.animation_time = 0.12;
    });
}

pub fn set_theme(ctx: &egui::Context, dark: bool) {
    ctx.set_theme(if dark {
        ThemePreference::Dark
    } else {
        ThemePreference::Light
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_styles_have_stable_ids_and_cycle() {
        let ids: Vec<&str> = FullscreenStyle::ALL.iter().map(|s| s.id()).collect();
        assert_eq!(ids, ["classic", "calm", "night", "minimal", "flip", "timeonly"]);
        for s in FullscreenStyle::ALL {
            assert_eq!(FullscreenStyle::from_id(s.id()), Some(s));
            assert!(!s.label().is_empty());
            assert!(!s.desc().is_empty());
        }
        assert_eq!(FullscreenStyle::from_id("neon"), None);
        assert_eq!(FullscreenStyle::from_id(""), None);
        assert_eq!(FullscreenStyle::default(), FullscreenStyle::Classic);
        let mut s = FullscreenStyle::Classic;
        let mut order = Vec::new();
        for _ in 0..6 {
            order.push(s.id());
            s = s.next();
        }
        assert_eq!(order, ["classic", "calm", "night", "minimal", "flip", "timeonly"]);
        assert_eq!(s, FullscreenStyle::Classic);
    }
}

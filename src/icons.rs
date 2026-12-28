//! Small vector icons painted directly with egui's painter.

use std::f32::consts::PI;

use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Timer,
    Tasks,
    Group,
    Globe,
    Stats,
    Settings,
    Play,
    Pause,
    Reset,
    Skip,
    Plus,
    Minus,
    Trash,
    Check,
    Sun,
    Moon,
    ChevronRight,
    Target,
    Speaker,
    Stop,
    Note,
    Wave,
    Link,
    Folder,
    Pencil,
    Download,
    Close,
    Chat,
    Expand,
}

fn pt(rect: Rect, nx: f32, ny: f32) -> Pos2 {
    pos2(rect.left() + rect.width() * nx, rect.top() + rect.height() * ny)
}

fn line(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.line_segment([a, b], stroke);
}

fn polyline(painter: &Painter, pts: Vec<Pos2>, stroke: Stroke) {
    painter.line(pts, stroke);
}

fn arc_points(center: Pos2, r: f32, a0: f32, a1: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            pos2(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect()
}

fn rotate(v: (f32, f32), deg: f32) -> (f32, f32) {
    let r = deg.to_radians();
    (v.0 * r.cos() - v.1 * r.sin(), v.0 * r.sin() + v.1 * r.cos())
}

/// Paints an icon inside `rect`. `cut` is the background color used for the
/// moon's crescent cut-out.
pub fn draw(painter: &Painter, icon: Icon, rect: Rect, color: Color32, w: f32, cut: Color32) {
    let s = rect.width().min(rect.height());
    let st = Stroke::new(w, color);

    match icon {
        Icon::Timer => {
            // Stopwatch
            let c = pt(rect, 0.5, 0.58);
            painter.circle_stroke(c, s * 0.30, st);
            line(painter, pt(rect, 0.37, 0.13), pt(rect, 0.63, 0.13), st);
            line(painter, pt(rect, 0.5, 0.13), pt(rect, 0.5, 0.28), st);
            line(painter, c, pt(rect, 0.5, 0.42), st);
            line(painter, c, pt(rect, 0.62, 0.62), st);
        }
        Icon::Tasks => {
            for i in 0..3 {
                let y = 0.25 + 0.25 * i as f32;
                painter.circle_filled(pt(rect, 0.17, y), w * 0.72, color);
                line(painter, pt(rect, 0.36, y), pt(rect, 0.86, y), st);
            }
        }
        Icon::Group => {
            // Two people: front figure plus a smaller teammate behind.
            let head = pt(rect, 0.38, 0.33);
            painter.circle_stroke(head, s * 0.135, st);
            let shoulders = arc_points(pt(rect, 0.38, 0.83), s * 0.26, PI, 2.0 * PI, 16);
            painter.line(shoulders, st);
            let back_head = pt(rect, 0.71, 0.37);
            painter.circle_stroke(back_head, s * 0.105, st);
            let back = arc_points(pt(rect, 0.71, 0.83), s * 0.20, PI * 1.25, 2.0 * PI, 12);
            painter.line(back, st);
        }
        Icon::Globe => {
            let c = rect.center();
            let r = s * 0.34;
            painter.circle_stroke(c, r, st);
            let w = r * 0.46;
            painter.line(
                vec![
                    pos2(c.x - w, c.y - r * 0.82),
                    pos2(c.x - w * 1.25, c.y),
                    pos2(c.x - w, c.y + r * 0.82),
                ],
                st,
            );
            painter.line(
                vec![
                    pos2(c.x + w, c.y - r * 0.82),
                    pos2(c.x + w * 1.25, c.y),
                    pos2(c.x + w, c.y + r * 0.82),
                ],
                st,
            );
            line(painter, pos2(c.x - r, c.y), pos2(c.x + r, c.y), st);
            line(painter, pos2(c.x - r * 0.86, c.y - r * 0.45), pos2(c.x + r * 0.86, c.y - r * 0.45), st);
            line(painter, pos2(c.x - r * 0.86, c.y + r * 0.45), pos2(c.x + r * 0.86, c.y + r * 0.45), st);
        }
        Icon::Stats => {
            let bw = s * 0.17;
            let base = rect.bottom() - s * 0.12;
            let radius = CornerRadius::same((s * 0.055) as u8);
            for (i, h) in [0.34_f32, 0.58, 0.82].into_iter().enumerate() {
                let x = rect.left() + s * (0.16 + 0.27 * i as f32);
                let top = base - s * h;
                painter.rect_filled(Rect::from_min_max(pos2(x, top), pos2(x + bw, base)), radius, color);
            }
        }
        Icon::Settings => {
            let gap = 0.115;
            let rows: [(f32, f32); 3] = [(0.25, 0.36), (0.5, 0.64), (0.75, 0.44)];
            for (y, kx) in rows {
                let kc = pt(rect, kx, y);
                line(painter, pt(rect, 0.14, y), pt(rect, kx - gap, y), st);
                line(painter, pt(rect, kx + gap, y), pt(rect, 0.86, y), st);
                painter.circle_filled(kc, s * 0.115, color);
                painter.circle_filled(kc, s * 0.05, cut);
            }
        }
        Icon::Play => {
            let pts = vec![pt(rect, 0.30, 0.18), pt(rect, 0.84, 0.50), pt(rect, 0.30, 0.82)];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let radius = CornerRadius::same((s * 0.06).max(1.0) as u8);
            let top = rect.top() + s * 0.20;
            let bot = rect.top() + s * 0.80;
            let bw = s * 0.19;
            for nx in [0.27_f32, 0.54] {
                let x = rect.left() + s * nx;
                painter.rect_filled(Rect::from_min_max(pos2(x, top), pos2(x + bw, bot)), radius, color);
            }
        }
        Icon::Reset => {
            let c = pt(rect, 0.5, 0.52);
            let r = s * 0.30;
            let a0 = -55f32.to_radians();
            let a1 = 235f32.to_radians();
            let pts = arc_points(c, r, a0, a1, 28);
            let end = *pts.last().unwrap();
            painter.line(pts, st);
            // Arrow head at the end of the clockwise sweep.
            let tangent = (-a1.sin(), a1.cos());
            let back = (-tangent.0, -tangent.1);
            let len = s * 0.24;
            for deg in [38.0_f32, -38.0] {
                let wing = rotate(back, deg);
                line(painter, end, pos2(end.x + wing.0 * len, end.y + wing.1 * len), st);
            }
        }
        Icon::Skip => {
            let pts = vec![pt(rect, 0.20, 0.22), pt(rect, 0.62, 0.50), pt(rect, 0.20, 0.78)];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            let x = rect.left() + s * 0.68;
            painter.rect_filled(
                Rect::from_min_max(pos2(x, rect.top() + s * 0.22), pos2(x + s * 0.13, rect.top() + s * 0.78)),
                CornerRadius::same((s * 0.05) as u8),
                color,
            );
        }
        Icon::Plus => {
            line(painter, pt(rect, 0.5, 0.2), pt(rect, 0.5, 0.8), st);
            line(painter, pt(rect, 0.2, 0.5), pt(rect, 0.8, 0.5), st);
        }
        Icon::Minus => {
            line(painter, pt(rect, 0.2, 0.5), pt(rect, 0.8, 0.5), st);
        }
        Icon::Trash => {
            line(painter, pt(rect, 0.15, 0.26), pt(rect, 0.85, 0.26), st);
            polyline(
                painter,
                vec![pt(rect, 0.38, 0.26), pt(rect, 0.41, 0.14), pt(rect, 0.59, 0.14), pt(rect, 0.62, 0.26)],
                st,
            );
            polyline(
                painter,
                vec![pt(rect, 0.24, 0.26), pt(rect, 0.30, 0.86), pt(rect, 0.70, 0.86), pt(rect, 0.76, 0.26)],
                st,
            );
            line(painter, pt(rect, 0.42, 0.42), pt(rect, 0.45, 0.72), st);
            line(painter, pt(rect, 0.58, 0.42), pt(rect, 0.55, 0.72), st);
        }
        Icon::Check => {
            polyline(
                painter,
                vec![pt(rect, 0.17, 0.53), pt(rect, 0.41, 0.76), pt(rect, 0.84, 0.26)],
                Stroke::new(w * 1.15, color),
            );
        }
        Icon::Sun => {
            let c = rect.center();
            painter.circle_filled(c, s * 0.17, color);
            for i in 0..8 {
                let a = i as f32 * PI / 4.0;
                let (dx, dy) = (a.cos(), a.sin());
                line(
                    painter,
                    pos2(c.x + dx * s * 0.28, c.y + dy * s * 0.28),
                    pos2(c.x + dx * s * 0.40, c.y + dy * s * 0.40),
                    st,
                );
            }
        }
        Icon::Moon => {
            painter.circle_filled(pos2(rect.left() + s * 0.46, rect.top() + s * 0.54), s * 0.33, color);
            painter.circle_filled(pos2(rect.left() + s * 0.68, rect.top() + s * 0.36), s * 0.29, cut);
        }
        Icon::ChevronRight => {
            polyline(painter, vec![pt(rect, 0.36, 0.20), pt(rect, 0.68, 0.50), pt(rect, 0.36, 0.80)], st);
        }
        Icon::Target => {
            let c = rect.center();
            painter.circle_stroke(c, s * 0.34, st);
            painter.circle_stroke(c, s * 0.17, st);
            painter.circle_filled(c, s * 0.055, color);
        }
        Icon::Speaker => {
            // Small speaker box + cone, with two sound-wave arcs.
            painter.rect_filled(
                Rect::from_min_max(pt(rect, 0.10, 0.38), pt(rect, 0.30, 0.62)),
                CornerRadius::same((s * 0.05) as u8),
                color,
            );
            let cone = vec![
                pt(rect, 0.25, 0.40),
                pt(rect, 0.50, 0.17),
                pt(rect, 0.50, 0.83),
                pt(rect, 0.25, 0.60),
            ];
            painter.add(Shape::convex_polygon(cone, color, Stroke::NONE));
            let c = pt(rect, 0.50, 0.50);
            let wave = Stroke::new(w, color);
            painter.line(arc_points(c, s * 0.22, -PI / 4.0, PI / 4.0, 10), wave);
            painter.line(arc_points(c, s * 0.40, -PI / 4.0, PI / 4.0, 12), wave);
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(pt(rect, 0.24, 0.24), pt(rect, 0.76, 0.76)),
                CornerRadius::same((s * 0.10) as u8),
                color,
            );
        }
        Icon::Note => {
            // Quaver: filled note head, stem and flag.
            painter.circle_filled(pt(rect, 0.38, 0.73), s * 0.125, color);
            line(painter, pt(rect, 0.49, 0.73), pt(rect, 0.49, 0.19), st);
            polyline(
                painter,
                vec![
                    pt(rect, 0.49, 0.20),
                    pt(rect, 0.64, 0.27),
                    pt(rect, 0.75, 0.38),
                    pt(rect, 0.75, 0.54),
                ],
                Stroke::new(w * 0.95, color),
            );
        }
        Icon::Wave => {
            for (y0, phase) in [(0.35_f32, 0.0_f32), (0.65, PI)] {
                let pts: Vec<Pos2> = (0..=24)
                    .map(|i| {
                        let t = i as f32 / 24.0;
                        let x = 0.10 + 0.80 * t;
                        let y = y0 + 0.085 * (t * 3.0 * std::f32::consts::TAU + phase).sin();
                        pt(rect, x, y)
                    })
                    .collect();
                painter.line(pts, st);
            }
        }
        Icon::Link => {
            // Rounded video frame with a play triangle (YouTube link).
            let frame = Rect::from_min_max(pt(rect, 0.08, 0.20), pt(rect, 0.92, 0.80));
            painter.rect_stroke(
                frame,
                CornerRadius::same((s * 0.16) as u8),
                st,
                eframe::egui::StrokeKind::Inside,
            );
            let tri = vec![pt(rect, 0.42, 0.36), pt(rect, 0.42, 0.64), pt(rect, 0.66, 0.50)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Folder => {
            polyline(
                painter,
                vec![
                    pt(rect, 0.10, 0.78),
                    pt(rect, 0.10, 0.22),
                    pt(rect, 0.42, 0.22),
                    pt(rect, 0.50, 0.32),
                    pt(rect, 0.90, 0.32),
                    pt(rect, 0.90, 0.78),
                    pt(rect, 0.10, 0.78),
                ],
                st,
            );
        }
        Icon::Pencil => {
            polyline(
                painter,
                vec![
                    pt(rect, 0.20, 0.80),
                    pt(rect, 0.24, 0.64),
                    pt(rect, 0.66, 0.22),
                    pt(rect, 0.80, 0.36),
                    pt(rect, 0.38, 0.78),
                    pt(rect, 0.20, 0.80),
                ],
                st,
            );
            line(painter, pt(rect, 0.58, 0.30), pt(rect, 0.72, 0.44), st);
        }
        Icon::Download => {
            line(painter, pt(rect, 0.50, 0.14), pt(rect, 0.50, 0.64), st);
            polyline(painter, vec![pt(rect, 0.30, 0.46), pt(rect, 0.50, 0.68), pt(rect, 0.70, 0.46)], st);
            polyline(painter, vec![pt(rect, 0.16, 0.70), pt(rect, 0.16, 0.86), pt(rect, 0.84, 0.86), pt(rect, 0.84, 0.70)], st);
        }
        Icon::Close => {
            line(painter, pt(rect, 0.22, 0.22), pt(rect, 0.78, 0.78), st);
            line(painter, pt(rect, 0.78, 0.22), pt(rect, 0.22, 0.78), st);
        }
        Icon::Chat => {
            // Speech bubble with a small tail and three typing dots.
            let bubble = Rect::from_min_max(pt(rect, 0.08, 0.14), pt(rect, 0.92, 0.70));
            painter.rect_stroke(
                bubble,
                CornerRadius::same((s * 0.20) as u8),
                st,
                eframe::egui::StrokeKind::Inside,
            );
            polyline(
                painter,
                vec![pt(rect, 0.30, 0.70), pt(rect, 0.24, 0.90), pt(rect, 0.50, 0.70)],
                st,
            );
            for nx in [0.32_f32, 0.50, 0.68] {
                painter.circle_filled(pt(rect, nx, 0.42), s * 0.06, color);
            }
        }
        Icon::Expand => {
            // Four corner brackets pointing outwards (fullscreen).
            let arm = s * 0.24;
            for (nx, ny, sx, sy) in [
                (0.13_f32, 0.13_f32, 1.0_f32, 1.0_f32),
                (0.87, 0.13, -1.0, 1.0),
                (0.13, 0.87, 1.0, -1.0),
                (0.87, 0.87, -1.0, -1.0),
            ] {
                let c = pt(rect, nx, ny);
                line(painter, c, pos2(c.x + sx * arm, c.y), st);
                line(painter, c, pos2(c.x, c.y + sy * arm), st);
            }
        }
    }
}

/// Cute tomato mark used as the app logo and for pomodoro pips.
pub fn draw_tomato(painter: &Painter, center: Pos2, r: f32) {
    draw_tomato_alpha(painter, center, r, 1.0);
}

/// Tomato mark faded by `alpha` (0..=1), used while the fullscreen overlay
/// fades in and out.
pub fn draw_tomato_alpha(painter: &Painter, center: Pos2, r: f32, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let fade = |c: Color32| {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * alpha).round() as u8)
    };
    let body = fade(Color32::from_rgb(0xF2, 0x59, 0x4D));
    let leaf = fade(Color32::from_rgb(0x2F, 0xA8, 0x5F));
    let stem = fade(Color32::from_rgb(0x1F, 0x86, 0x4B));

    painter.circle_filled(center, r, body);
    painter.circle_filled(
        pos2(center.x - r * 0.36, center.y - r * 0.30),
        r * 0.20,
        fade(Color32::from_rgba_unmultiplied(255, 255, 255, 64)),
    );

    let origin = pos2(center.x, center.y - r * 0.70);
    for dir in [-1.0_f32, 1.0] {
        let pts = vec![
            origin,
            pos2(origin.x + dir * r * 0.82, origin.y - r * 0.20),
            pos2(origin.x + dir * r * 0.60, origin.y + r * 0.30),
        ];
        painter.add(Shape::convex_polygon(pts, leaf, Stroke::NONE));
    }
    painter.add(Shape::convex_polygon(
        vec![
            origin,
            pos2(origin.x - r * 0.16, origin.y - r * 0.42),
            pos2(origin.x + r * 0.16, origin.y - r * 0.42),
        ],
        stem,
        Stroke::NONE,
    ));
    painter.circle_filled(pos2(origin.x, origin.y - r * 0.06), r * 0.20, leaf);
}

/// Small round badge with an icon, used in toasts and message circles.
pub fn icon_badge(painter: &Painter, center: Pos2, radius: f32, bg: Color32, icon: Icon, fg: Color32) {
    painter.circle_filled(center, radius, bg);
    let r = Rect::from_center_size(center, vec2(radius * 1.05, radius * 1.05));
    draw(painter, icon, r, fg, 2.0, bg);
}

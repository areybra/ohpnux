//! Ikon garis 24-grid yang digambar dengan painter egui.

use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    // Ikon utama UI Windows
    Monitor,
    Terminal,
    Rotate,
    Hop,
    Power,
    Wrench,
    Flag,
    Trophy,
    Check,
    Alert,
    Stop,
    X,
    Info,
    Arrow,
    Copy,
    Trash,
    Shield,
    Zap,
    Plug,
    Lock,
    Layers,
    Globe,
    Folder,
    Shuffle,
    Plus,
    Spinner,
    // Ikon pendukung dan alias komponen bersama
    Dashboard,
    Connection,
    Logs,
    Repair,
    Report,
    Settings,
    Ranking,
    Refresh,
    Close,
    ChevronDown,
    ChevronRight,
    Warning,
    Error,
    File,
    Wifi,
    WifiOff,
    Search,
    Clock,
}

fn map_pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        rect.min.x + x / 24.0 * rect.width(),
        rect.min.y + y / 24.0 * rect.height(),
    )
}

fn map_len(rect: Rect, len: f32) -> f32 {
    len / 24.0 * rect.width().min(rect.height())
}

fn polyline(painter: &egui::Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let mut prev = map_pt(rect, pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] {
        let next = map_pt(rect, x, y);
        painter.line_segment([prev, next], stroke);
        prev = next;
    }
}

fn arc_points(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, segments: usize) -> Vec<(f32, f32)> {
    (0..=segments)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / segments as f32;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn stroke_rect(
    painter: &egui::Painter,
    rect: Rect,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    stroke: Stroke,
) {
    let r = Rect::from_min_max(map_pt(rect, x0, y0), map_pt(rect, x1, y1));
    painter.rect_stroke(
        r,
        CornerRadius::same((radius / 24.0 * rect.width()) as u8),
        stroke,
        StrokeKind::Middle,
    );
}

/// Gambar ikon garis di dalam `rect`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, stroke_w: f32) {
    let sw = (stroke_w * rect.width() / 24.0).max(1.2);
    let s = Stroke::new(sw, color);
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(map_pt(rect, x, y), map_len(rect, r), color);
    };
    let circle = |cx: f32, cy: f32, r: f32| {
        painter.circle_stroke(map_pt(rect, cx, cy), map_len(rect, r), s);
    };
    match icon {
        Icon::Logs => {
            for y in [6.0, 12.0, 18.0] {
                dot(5.0, y, 1.2);
                polyline(painter, rect, &[(9.0, y), (20.0, y)], s);
            }
        }
        Icon::Report | Icon::File => {
            stroke_rect(painter, rect, 5.0, 3.0, 19.0, 21.0, 2.5, s);
            polyline(painter, rect, &[(8.5, 9.0), (15.5, 9.0)], s);
            polyline(painter, rect, &[(8.5, 13.0), (15.5, 13.0)], s);
            polyline(painter, rect, &[(8.5, 17.0), (12.5, 17.0)], s);
        }
        Icon::Settings => {
            circle(12.0, 12.0, 3.2);
            circle(12.0, 12.0, 6.4);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0 + TAU / 16.0;
                let (c, sn) = (a.cos(), a.sin());
                polyline(
                    painter,
                    rect,
                    &[
                        (12.0 + 6.4 * c, 12.0 + 6.4 * sn),
                        (12.0 + 9.1 * c, 12.0 + 9.1 * sn),
                    ],
                    s,
                );
            }
        }
        Icon::Copy => {
            stroke_rect(painter, rect, 8.5, 8.5, 20.0, 20.0, 2.0, s);
            polyline(
                painter,
                rect,
                &[
                    (15.5, 5.5),
                    (15.5, 4.0),
                    (4.0, 4.0),
                    (4.0, 15.5),
                    (5.5, 15.5),
                ],
                s,
            );
        }
        Icon::Check => {
            polyline(painter, rect, &[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)], s);
        }
        Icon::ChevronDown => {
            polyline(painter, rect, &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], s);
        }
        Icon::ChevronRight => {
            polyline(painter, rect, &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], s);
        }
        Icon::Error => {
            circle(12.0, 12.0, 8.5);
            polyline(painter, rect, &[(12.0, 7.5), (12.0, 13.0)], s);
            dot(12.0, 16.2, 1.0);
        }
        Icon::Info => {
            circle(12.0, 12.0, 8.5);
            dot(12.0, 8.2, 1.0);
            polyline(painter, rect, &[(12.0, 11.2), (12.0, 16.5)], s);
        }
        Icon::Terminal => {
            stroke_rect(painter, rect, 3.0, 4.5, 21.0, 19.5, 2.5, s);
            polyline(painter, rect, &[(7.0, 9.0), (10.0, 12.0), (7.0, 15.0)], s);
            polyline(painter, rect, &[(12.5, 15.5), (17.0, 15.5)], s);
        }
        Icon::Wifi => {
            dot(12.0, 18.2, 1.3);
            for r in [5.0, 9.0, 13.0] {
                let arc = arc_points(12.0, 18.2, r, -TAU * 0.375, -TAU * 0.125, 14);
                polyline(painter, rect, &arc, s);
            }
        }
        Icon::WifiOff => {
            dot(12.0, 18.2, 1.3);
            let arc = arc_points(12.0, 18.2, 6.0, -TAU * 0.375, -TAU * 0.125, 10);
            polyline(painter, rect, &arc, s);
            let arc2 = arc_points(12.0, 18.2, 11.0, -TAU * 0.375, -TAU * 0.125, 14);
            polyline(painter, rect, &arc2, s);
            polyline(painter, rect, &[(4.0, 4.0), (20.0, 20.0)], s);
        }
        Icon::Shield => {
            polyline(
                painter,
                rect,
                &[
                    (12.0, 3.0),
                    (19.0, 6.0),
                    (19.0, 11.5),
                    (12.0, 21.0),
                    (5.0, 11.5),
                    (5.0, 6.0),
                    (12.0, 3.0),
                ],
                s,
            );
            polyline(painter, rect, &[(9.0, 11.6), (11.4, 14.0), (15.3, 9.6)], s);
        }
        Icon::Power => {
            let arc = arc_points(12.0, 12.6, 7.2, -TAU * 0.15, TAU * 0.65, 28);
            polyline(painter, rect, &arc, s);
            polyline(painter, rect, &[(12.0, 3.0), (12.0, 11.5)], s);
        }
        Icon::Search => {
            circle(10.5, 10.5, 6.0);
            polyline(painter, rect, &[(15.0, 15.0), (20.0, 20.0)], s);
        }
        Icon::Shuffle => {
            polyline(
                painter,
                rect,
                &[(4.0, 7.0), (8.0, 7.0), (16.0, 17.0), (20.0, 17.0)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(17.0, 14.5), (20.0, 17.0), (17.0, 19.5)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(4.0, 17.0), (8.0, 17.0), (16.0, 7.0), (20.0, 7.0)],
                s,
            );
            polyline(painter, rect, &[(17.0, 4.5), (20.0, 7.0), (17.0, 9.5)], s);
        }
        Icon::Lock => {
            stroke_rect(painter, rect, 5.0, 11.0, 19.0, 20.5, 2.5, s);
            let arc = arc_points(12.0, 8.0, 4.0, TAU * 0.5, TAU, 14);
            polyline(painter, rect, &arc, s);
            polyline(painter, rect, &[(8.0, 8.0), (8.0, 11.0)], s);
            polyline(painter, rect, &[(16.0, 8.0), (16.0, 11.0)], s);
            dot(12.0, 15.8, 1.2);
        }
        Icon::Clock => {
            circle(12.0, 12.0, 8.5);
            polyline(painter, rect, &[(12.0, 7.0), (12.0, 12.0), (15.5, 14.0)], s);
        }
        Icon::Monitor | Icon::Dashboard => {
            stroke_rect(painter, rect, 3.0, 4.5, 21.0, 16.5, 2.0, s);
            polyline(painter, rect, &[(8.0, 20.5), (16.0, 20.5)], s);
            polyline(painter, rect, &[(12.0, 16.5), (12.0, 20.5)], s);
        }
        Icon::Rotate | Icon::Refresh => {
            let arc = arc_points(12.0, 12.0, 7.2, -0.15 * TAU, 0.72 * TAU, 28);
            polyline(painter, rect, &arc, s);
            let end = arc[arc.len() - 1];
            let a = 0.72 * TAU;
            let d = 3.3;
            let h1 = (end.0 - d * (a - 0.9).cos(), end.1 - d * (a - 0.9).sin());
            let h2 = (end.0 - d * (a + 0.35).cos(), end.1 - d * (a + 0.35).sin());
            polyline(painter, rect, &[h1, end, h2], s);
        }
        Icon::Hop => {
            polyline(
                painter,
                rect,
                &[(4.0, 8.0), (9.0, 8.0), (15.0, 16.0), (20.0, 16.0)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(17.0, 13.0), (20.0, 16.0), (17.0, 19.0)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(4.0, 16.0), (9.0, 16.0), (15.0, 8.0), (20.0, 8.0)],
                s,
            );
            polyline(painter, rect, &[(17.0, 5.0), (20.0, 8.0), (17.0, 11.0)], s);
        }
        Icon::Wrench | Icon::Repair => {
            polyline(painter, rect, &[(4.5, 19.5), (14.0, 10.0)], s);
            circle(16.5, 7.5, 3.8);
            polyline(painter, rect, &[(14.6, 10.4), (18.4, 6.6)], s);
        }
        Icon::Flag => {
            polyline(painter, rect, &[(5.0, 21.0), (5.0, 3.5)], s);
            polyline(
                painter,
                rect,
                &[
                    (5.0, 4.5),
                    (19.0, 4.5),
                    (15.5, 9.0),
                    (19.0, 13.5),
                    (5.0, 13.5),
                ],
                s,
            );
        }
        Icon::Trophy | Icon::Ranking => {
            polyline(
                painter,
                rect,
                &[
                    (7.0, 3.5),
                    (17.0, 3.5),
                    (16.0, 10.0),
                    (12.0, 13.0),
                    (8.0, 10.0),
                    (7.0, 3.5),
                ],
                s,
            );
            polyline(
                painter,
                rect,
                &[(7.5, 5.5), (4.0, 5.5), (4.5, 8.5), (8.0, 9.5)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(16.5, 5.5), (20.0, 5.5), (19.5, 8.5), (16.0, 9.5)],
                s,
            );
            polyline(painter, rect, &[(12.0, 13.0), (12.0, 18.0)], s);
            polyline(painter, rect, &[(8.0, 20.5), (16.0, 20.5)], s);
            polyline(painter, rect, &[(9.0, 18.0), (15.0, 18.0)], s);
        }
        Icon::Alert | Icon::Warning => {
            polyline(
                painter,
                rect,
                &[(12.0, 4.0), (21.0, 19.5), (3.0, 19.5), (12.0, 4.0)],
                s,
            );
            polyline(painter, rect, &[(12.0, 10.0), (12.0, 14.2)], s);
            dot(12.0, 16.7, 1.0);
        }
        Icon::Stop => {
            let r = Rect::from_min_max(map_pt(rect, 5.0, 5.0), map_pt(rect, 19.0, 19.0));
            painter.rect_filled(
                r,
                CornerRadius::same((2.0 / 24.0 * rect.width()).max(1.0) as u8),
                color,
            );
        }
        Icon::X | Icon::Close => {
            polyline(painter, rect, &[(6.0, 6.0), (18.0, 18.0)], s);
            polyline(painter, rect, &[(18.0, 6.0), (6.0, 18.0)], s);
        }
        Icon::Arrow => {
            polyline(painter, rect, &[(4.0, 12.0), (20.0, 12.0)], s);
            polyline(painter, rect, &[(14.0, 6.0), (20.0, 12.0), (14.0, 18.0)], s);
        }
        Icon::Trash => {
            polyline(painter, rect, &[(4.5, 7.0), (19.5, 7.0)], s);
            polyline(
                painter,
                rect,
                &[(9.0, 7.0), (9.5, 4.0), (14.5, 4.0), (15.0, 7.0)],
                s,
            );
            polyline(
                painter,
                rect,
                &[(6.5, 7.0), (7.5, 20.5), (16.5, 20.5), (17.5, 7.0)],
                s,
            );
            polyline(painter, rect, &[(10.0, 10.5), (10.0, 17.0)], s);
            polyline(painter, rect, &[(14.0, 10.5), (14.0, 17.0)], s);
        }
        Icon::Zap => {
            polyline(
                painter,
                rect,
                &[
                    (13.5, 3.0),
                    (5.0, 13.5),
                    (11.5, 13.5),
                    (10.5, 21.0),
                    (19.0, 10.5),
                    (12.5, 10.5),
                    (13.5, 3.0),
                ],
                s,
            );
        }
        Icon::Plug => {
            polyline(painter, rect, &[(9.0, 3.0), (9.0, 8.0)], s);
            polyline(painter, rect, &[(15.0, 3.0), (15.0, 8.0)], s);
            polyline(
                painter,
                rect,
                &[
                    (6.0, 8.0),
                    (18.0, 8.0),
                    (18.0, 12.0),
                    (12.0, 15.0),
                    (6.0, 12.0),
                    (6.0, 8.0),
                ],
                s,
            );
            polyline(painter, rect, &[(12.0, 15.0), (12.0, 21.0)], s);
        }
        Icon::Layers => {
            polyline(
                painter,
                rect,
                &[
                    (12.0, 3.5),
                    (21.0, 8.0),
                    (12.0, 12.5),
                    (3.0, 8.0),
                    (12.0, 3.5),
                ],
                s,
            );
            polyline(painter, rect, &[(3.0, 12.0), (12.0, 16.5), (21.0, 12.0)], s);
            polyline(painter, rect, &[(3.0, 16.0), (12.0, 20.5), (21.0, 16.0)], s);
        }
        Icon::Globe | Icon::Connection => {
            circle(12.0, 12.0, 8.5);
            polyline(painter, rect, &[(3.5, 12.0), (20.5, 12.0)], s);
            let meridian = arc_points(12.0, 12.0, 8.5, -TAU / 4.0, TAU / 4.0, 16);
            let scaled: Vec<(f32, f32)> = meridian
                .iter()
                .map(|&(x, y)| (12.0 + (x - 12.0) * 0.45, y))
                .collect();
            polyline(painter, rect, &scaled, s);
        }
        Icon::Folder => {
            polyline(
                painter,
                rect,
                &[
                    (3.0, 6.0),
                    (9.0, 6.0),
                    (11.0, 8.5),
                    (21.0, 8.5),
                    (21.0, 19.0),
                    (3.0, 19.0),
                    (3.0, 6.0),
                ],
                s,
            );
        }
        Icon::Plus => {
            polyline(painter, rect, &[(12.0, 5.0), (12.0, 19.0)], s);
            polyline(painter, rect, &[(5.0, 12.0), (19.0, 12.0)], s);
        }
        Icon::Spinner => {
            let arc = arc_points(12.0, 12.0, 7.0, 0.0, TAU * 0.7, 20);
            polyline(painter, rect, &arc, s);
        }
    }
}

/// Ikon non-interaktif berukuran `size` px.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color, 2.0);
    response
}

/// Spinner berputar. Selalu meminta repaint sampai tidak digambar lagi.
pub fn spinner(ui: &mut Ui, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_spinner(ui, rect, color);
    response
}

pub fn paint_spinner(ui: &Ui, rect: Rect, color: Color32) {
    let time = ui.input(|i| i.time);
    let start = (time as f32 * 4.2) % TAU;
    let radius = rect.width() * 0.36;
    let center = rect.center();
    let segments = 22;
    let pts: Vec<Pos2> = (0..=segments)
        .map(|i| {
            let a = start + (TAU * 0.78) * i as f32 / segments as f32;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    let stroke = Stroke::new((rect.width() * 0.11).clamp(1.5, 2.4), color);
    for w in pts.windows(2) {
        ui.painter().line_segment([w[0], w[1]], stroke);
    }
    ui.ctx().request_repaint();
}

// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! High-level Grease Pencil v3 primitive generators (mirrors `grease_pencil_primitive.cc`
//! plus LLM-friendly geometric & vector-text stroke builders).

use std::f32::consts::TAU;

use glam::Vec3;

use crate::stroke::{Stroke, StrokePoint};
use crate::types::{CurveType, DrawingPlane};

/// Helper: convert a 2D coordinate `(u, v)` onto a 3D plane centered at `origin`.
pub fn plane_point(plane: DrawingPlane, origin: Vec3, u: f32, v: f32) -> Vec3 {
    match plane {
        DrawingPlane::FrontXZ | DrawingPlane::View => origin + Vec3::new(u, 0.0, v),
        DrawingPlane::TopXY => origin + Vec3::new(u, v, 0.0),
        DrawingPlane::SideYZ => origin + Vec3::new(0.0, u, v),
    }
}

/// Generate a straight line segment with intermediate subdivisions (useful for modifiers).
pub fn make_line(
    start: Vec3,
    end: Vec3,
    subdivisions: usize,
    radius: f32,
    material_index: usize,
) -> Stroke {
    let steps = subdivisions.max(1);
    let mut points = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let p = start.lerp(end, t);
        points.push(StrokePoint::new(p.x, p.y, p.z, radius));
    }
    Stroke::new(points, material_index)
}

/// Generate a circle or ellipse on the given `DrawingPlane`.
pub fn make_ellipse(
    center: Vec3,
    rx: f32,
    ry: f32,
    segments: usize,
    plane: DrawingPlane,
    radius: f32,
    material_index: usize,
) -> Stroke {
    let segs = segments.clamp(6, 256);
    let mut points = Vec::with_capacity(segs);
    for i in 0..segs {
        let theta = (i as f32 / segs as f32) * TAU;
        let p = plane_point(plane, center, rx * theta.cos(), ry * theta.sin());
        points.push(StrokePoint::new(p.x, p.y, p.z, radius));
    }
    let mut stroke = Stroke::new(points, material_index);
    stroke.cyclic = true;
    stroke
}

/// Generate an open arc from `start_angle_rad` to `end_angle_rad`.
pub fn make_arc(
    center: Vec3,
    rx: f32,
    ry: f32,
    start_angle_rad: f32,
    end_angle_rad: f32,
    segments: usize,
    plane: DrawingPlane,
    radius: f32,
    material_index: usize,
) -> Stroke {
    let segs = segments.clamp(2, 256);
    let mut points = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let theta = start_angle_rad + (end_angle_rad - start_angle_rad) * t;
        let p = plane_point(plane, center, rx * theta.cos(), ry * theta.sin());
        points.push(StrokePoint::new(p.x, p.y, p.z, radius));
    }
    Stroke::new(points, material_index)
}

/// Generate a rectangle centered at `center` on `plane`.
pub fn make_rectangle(
    center: Vec3,
    width: f32,
    height: f32,
    plane: DrawingPlane,
    radius: f32,
    material_index: usize,
) -> Stroke {
    let hw = width * 0.5;
    let hh = height * 0.5;
    let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let points = corners
        .into_iter()
        .map(|(u, v)| {
            let p = plane_point(plane, center, u, v);
            StrokePoint::new(p.x, p.y, p.z, radius)
        })
        .collect();
    let mut stroke = Stroke::new(points, material_index);
    stroke.cyclic = true;
    stroke
}

/// Generate a regular N-sided polygon.
pub fn make_regular_polygon(
    center: Vec3,
    outer_radius: f32,
    sides: usize,
    rotation_rad: f32,
    plane: DrawingPlane,
    stroke_radius: f32,
    material_index: usize,
) -> Stroke {
    let sides = sides.clamp(3, 64);
    let mut points = Vec::with_capacity(sides);
    for i in 0..sides {
        let theta = rotation_rad + (i as f32 / sides as f32) * TAU;
        let p = plane_point(
            plane,
            center,
            outer_radius * theta.cos(),
            outer_radius * theta.sin(),
        );
        points.push(StrokePoint::new(p.x, p.y, p.z, stroke_radius));
    }
    let mut stroke = Stroke::new(points, material_index);
    stroke.cyclic = true;
    stroke
}

/// Generate a star polygon with alternating outer and inner radii.
pub fn make_star(
    center: Vec3,
    outer_radius: f32,
    inner_radius: f32,
    points_count: usize,
    rotation_rad: f32,
    plane: DrawingPlane,
    stroke_radius: f32,
    material_index: usize,
) -> Stroke {
    let tips = points_count.clamp(3, 32);
    let total = tips * 2;
    let mut pts = Vec::with_capacity(total);
    for i in 0..total {
        let r = if i % 2 == 0 { outer_radius } else { inner_radius };
        let theta = rotation_rad + (i as f32 / total as f32) * TAU;
        let p = plane_point(plane, center, r * theta.cos(), r * theta.sin());
        pts.push(StrokePoint::new(p.x, p.y, p.z, stroke_radius));
    }
    let mut stroke = Stroke::new(pts, material_index);
    stroke.cyclic = true;
    stroke
}

/// Generate a cubic Bezier stroke from 4 control points.
pub fn make_bezier(
    p0: Vec3,
    c1: Vec3,
    c2: Vec3,
    p3: Vec3,
    resolution: u32,
    radius: f32,
    material_index: usize,
) -> Stroke {
    let mut stroke = Stroke::new(
        vec![
            StrokePoint::new(p0.x, p0.y, p0.z, radius),
            StrokePoint::new(c1.x, c1.y, c1.z, radius),
            StrokePoint::new(c2.x, c2.y, c2.z, radius),
            StrokePoint::new(p3.x, p3.y, p3.z, radius),
        ],
        material_index,
    );
    stroke.curve_type = CurveType::Bezier;
    stroke.resolution = resolution.clamp(4, 64);
    stroke
}

/// Generate an Archimedean spiral.
pub fn make_spiral(
    center: Vec3,
    start_radius: f32,
    end_radius: f32,
    turns: f32,
    segments: usize,
    plane: DrawingPlane,
    stroke_radius: f32,
    material_index: usize,
) -> Stroke {
    let segs = segments.clamp(8, 512);
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let r = start_radius + (end_radius - start_radius) * t;
        let theta = t * turns * TAU;
        let p = plane_point(plane, center, r * theta.cos(), r * theta.sin());
        pts.push(StrokePoint::new(p.x, p.y, p.z, stroke_radius));
    }
    Stroke::new(pts, material_index)
}

/// Generate an arrow (shaft + arrowhead) as 2 strokes.
pub fn make_arrow(
    start: Vec3,
    end: Vec3,
    head_size: f32,
    plane: DrawingPlane,
    stroke_radius: f32,
    material_index: usize,
) -> Vec<Stroke> {
    let shaft = make_line(start, end, 4, stroke_radius, material_index);
    let dir = (end - start).normalize_or_zero();
    let normal = match plane {
        DrawingPlane::FrontXZ | DrawingPlane::View => Vec3::Y,
        DrawingPlane::TopXY => Vec3::Z,
        DrawingPlane::SideYZ => Vec3::X,
    };
    let perp = dir.cross(normal).normalize_or_zero();
    let left = end - dir * head_size + perp * (head_size * 0.55);
    let right = end - dir * head_size - perp * (head_size * 0.55);
    let head = Stroke::new(
        vec![
            StrokePoint::new(left.x, left.y, left.z, stroke_radius),
            StrokePoint::new(end.x, end.y, end.z, stroke_radius),
            StrokePoint::new(right.x, right.y, right.z, stroke_radius),
        ],
        material_index,
    );
    vec![shaft, head]
}

/// Generate clean single-line vector stroke text on `plane`.
pub fn make_vector_text(
    text: &str,
    origin: Vec3,
    height: f32,
    plane: DrawingPlane,
    stroke_radius: f32,
    material_index: usize,
) -> Vec<Stroke> {
    let mut strokes = Vec::new();
    let char_w = height * 0.62;
    let advance = height * 0.78;
    let mut cursor_x = 0.0f32;
    let mut cursor_y = 0.0f32;

    for ch in text.chars() {
        if ch == '\n' {
            cursor_x = 0.0;
            cursor_y -= height * 1.35;
            continue;
        }
        if ch == ' ' {
            cursor_x += advance;
            continue;
        }
        for poly in glyph_polylines(ch.to_ascii_uppercase()) {
            let pts: Vec<StrokePoint> = poly
                .iter()
                .map(|&(gx, gy)| {
                    let p = plane_point(
                        plane,
                        origin,
                        cursor_x + gx * char_w,
                        cursor_y + gy * height,
                    );
                    StrokePoint::new(p.x, p.y, p.z, stroke_radius)
                })
                .collect();
            if pts.len() >= 2 {
                strokes.push(Stroke::new(pts, material_index));
            }
        }
        cursor_x += advance;
    }
    strokes
}

/// Compact Hershey-inspired stroke glyphs in normalized `[0..1] x [0..1]` space.
fn glyph_polylines(c: char) -> Vec<Vec<(f32, f32)>> {
    match c {
        'A' => vec![vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], vec![(0.2, 0.35), (0.8, 0.35)]],
        'B' => vec![
            vec![(0.0, 0.0), (0.0, 1.0), (0.7, 1.0), (0.9, 0.85), (0.9, 0.65), (0.7, 0.5), (0.0, 0.5)],
            vec![(0.7, 0.5), (0.95, 0.35), (0.95, 0.15), (0.7, 0.0), (0.0, 0.0)],
        ],
        'C' => vec![vec![(1.0, 0.85), (0.7, 1.0), (0.25, 1.0), (0.0, 0.75), (0.0, 0.25), (0.25, 0.0), (0.7, 0.0), (1.0, 0.15)]],
        'D' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.65, 1.0), (1.0, 0.7), (1.0, 0.3), (0.65, 0.0), (0.0, 0.0)]],
        'E' => vec![vec![(1.0, 1.0), (0.0, 1.0), (0.0, 0.0), (1.0, 0.0)], vec![(0.0, 0.5), (0.75, 0.5)]],
        'F' => vec![vec![(1.0, 1.0), (0.0, 1.0), (0.0, 0.0)], vec![(0.0, 0.5), (0.75, 0.5)]],
        'G' => vec![vec![(1.0, 0.85), (0.7, 1.0), (0.25, 1.0), (0.0, 0.75), (0.0, 0.25), (0.25, 0.0), (0.85, 0.0), (1.0, 0.25), (1.0, 0.45), (0.55, 0.45)]],
        'H' => vec![vec![(0.0, 0.0), (0.0, 1.0)], vec![(1.0, 0.0), (1.0, 1.0)], vec![(0.0, 0.5), (1.0, 0.5)]],
        'I' => vec![vec![(0.2, 1.0), (0.8, 1.0)], vec![(0.5, 1.0), (0.5, 0.0)], vec![(0.2, 0.0), (0.8, 0.0)]],
        'J' => vec![vec![(0.2, 1.0), (1.0, 1.0)], vec![(0.75, 1.0), (0.75, 0.2), (0.5, 0.0), (0.15, 0.0), (0.0, 0.2)]],
        'K' => vec![vec![(0.0, 0.0), (0.0, 1.0)], vec![(1.0, 1.0), (0.0, 0.45), (1.0, 0.0)]],
        'L' => vec![vec![(0.0, 1.0), (0.0, 0.0), (1.0, 0.0)]],
        'M' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.5, 0.4), (1.0, 1.0), (1.0, 0.0)]],
        'N' => vec![vec![(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)]],
        'O' | '0' => vec![vec![(0.25, 0.0), (0.75, 0.0), (1.0, 0.25), (1.0, 0.75), (0.75, 1.0), (0.25, 1.0), (0.0, 0.75), (0.0, 0.25), (0.25, 0.0)]],
        'P' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.75, 1.0), (1.0, 0.8), (1.0, 0.65), (0.75, 0.45), (0.0, 0.45)]],
        'Q' => vec![vec![(0.25, 0.0), (0.75, 0.0), (1.0, 0.25), (1.0, 0.75), (0.75, 1.0), (0.25, 1.0), (0.0, 0.75), (0.0, 0.25), (0.25, 0.0)], vec![(0.6, 0.3), (1.05, -0.05)]],
        'R' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.75, 1.0), (1.0, 0.8), (1.0, 0.65), (0.75, 0.45), (0.0, 0.45)], vec![(0.55, 0.45), (1.0, 0.0)]],
        'S' => vec![vec![(1.0, 0.85), (0.75, 1.0), (0.25, 1.0), (0.0, 0.8), (0.0, 0.65), (0.25, 0.52), (0.75, 0.48), (1.0, 0.32), (1.0, 0.15), (0.75, 0.0), (0.25, 0.0), (0.0, 0.15)]],
        'T' => vec![vec![(0.0, 1.0), (1.0, 1.0)], vec![(0.5, 1.0), (0.5, 0.0)]],
        'U' => vec![vec![(0.0, 1.0), (0.0, 0.25), (0.25, 0.0), (0.75, 0.0), (1.0, 0.25), (1.0, 1.0)]],
        'V' => vec![vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)]],
        'W' => vec![vec![(0.0, 1.0), (0.2, 0.0), (0.5, 0.55), (0.8, 0.0), (1.0, 1.0)]],
        'X' => vec![vec![(0.0, 1.0), (1.0, 0.0)], vec![(1.0, 1.0), (0.0, 0.0)]],
        'Y' => vec![vec![(0.0, 1.0), (0.5, 0.5), (1.0, 1.0)], vec![(0.5, 0.5), (0.5, 0.0)]],
        'Z' => vec![vec![(0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (1.0, 0.0)]],
        '1' => vec![vec![(0.25, 0.8), (0.5, 1.0), (0.5, 0.0)], vec![(0.2, 0.0), (0.8, 0.0)]],
        '2' => vec![vec![(0.0, 0.8), (0.25, 1.0), (0.75, 1.0), (1.0, 0.8), (1.0, 0.55), (0.0, 0.0), (1.0, 0.0)]],
        '3' => vec![vec![(0.0, 0.85), (0.25, 1.0), (0.75, 1.0), (1.0, 0.8), (1.0, 0.65), (0.6, 0.5), (1.0, 0.35), (1.0, 0.15), (0.75, 0.0), (0.25, 0.0), (0.0, 0.15)]],
        '4' => vec![vec![(0.75, 0.0), (0.75, 1.0), (0.0, 0.35), (1.0, 0.35)]],
        '5' => vec![vec![(1.0, 1.0), (0.0, 1.0), (0.0, 0.55), (0.75, 0.55), (1.0, 0.35), (1.0, 0.15), (0.75, 0.0), (0.2, 0.0), (0.0, 0.15)]],
        '6' => vec![vec![(0.85, 1.0), (0.3, 1.0), (0.0, 0.7), (0.0, 0.2), (0.25, 0.0), (0.75, 0.0), (1.0, 0.2), (1.0, 0.4), (0.75, 0.55), (0.0, 0.55)]],
        '7' => vec![vec![(0.0, 1.0), (1.0, 1.0), (0.35, 0.0)]],
        '8' => vec![vec![(0.25, 0.5), (0.05, 0.7), (0.05, 0.85), (0.25, 1.0), (0.75, 1.0), (0.95, 0.85), (0.95, 0.7), (0.75, 0.5), (0.25, 0.5), (0.0, 0.35), (0.0, 0.15), (0.25, 0.0), (0.75, 0.0), (1.0, 0.15), (1.0, 0.35), (0.75, 0.5)]],
        '9' => vec![vec![(1.0, 0.5), (0.25, 0.5), (0.0, 0.65), (0.0, 0.85), (0.25, 1.0), (0.75, 1.0), (1.0, 0.8), (1.0, 0.2), (0.7, 0.0), (0.2, 0.0)]],
        '-' => vec![vec![(0.15, 0.5), (0.85, 0.5)]],
        '+' => vec![vec![(0.15, 0.5), (0.85, 0.5)], vec![(0.5, 0.15), (0.5, 0.85)]],
        '!' => vec![vec![(0.5, 1.0), (0.5, 0.28)], vec![(0.5, 0.1), (0.5, 0.0)]],
        '.' => vec![vec![(0.45, 0.0), (0.55, 0.05)]],
        ':' => vec![vec![(0.45, 0.7), (0.55, 0.75)], vec![(0.45, 0.2), (0.55, 0.25)]],
        '/' => vec![vec![(0.1, 0.0), (0.9, 1.0)]],
        _ => vec![vec![(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8), (0.2, 0.2)]],
    }
}

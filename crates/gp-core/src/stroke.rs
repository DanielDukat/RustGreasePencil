// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Grease Pencil v3 Drawings and Strokes (mirroring `CurvesGeometry` + `bke::greasepencil::Drawing`).

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::types::{CurveType, StrokeCapType};

/// A single control point along a Grease Pencil stroke.
///
/// Matches GPv3 point-domain attributes: `position`, `radius` (world units),
/// `opacity`, `vertex_color`, `rotation`, and `delta_time`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    /// 3D position in layer-local space.
    pub position: [f32; 3],
    /// Radius in Blender/world units (GPv3 stores radius directly on points).
    pub radius: f32,
    /// Point opacity / strength in `[0.0, 1.0]`.
    pub opacity: f32,
    /// Per-point vertex color mixed over the material stroke color using `vertex_color[3]`.
    pub vertex_color: [f32; 4],
    /// UV / dot rotation angle in radians.
    pub rotation: f32,
    /// Relative creation timestamp in seconds (used by the Build modifier).
    pub delta_time: f32,
}

impl Default for StrokePoint {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            radius: 0.025,
            opacity: 1.0,
            vertex_color: [0.0, 0.0, 0.0, 0.0],
            rotation: 0.0,
            delta_time: 0.0,
        }
    }
}

impl StrokePoint {
    pub fn new(x: f32, y: f32, z: f32, radius: f32) -> Self {
        Self {
            position: [x, y, z],
            radius: radius.max(0.0005),
            ..Default::default()
        }
    }

    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    pub fn with_color(mut self, rgba: [f32; 4]) -> Self {
        self.vertex_color = rgba;
        self
    }

    pub fn pos_vec3(&self) -> Vec3 {
        Vec3::from_array(self.position)
    }

    pub fn set_pos_vec3(&mut self, p: Vec3) {
        self.position = p.to_array();
    }
}

/// A single Grease Pencil stroke (one curve in GPv3's `CurvesGeometry`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<StrokePoint>,
    /// Index into `GreasePencil::materials`.
    pub material_index: usize,
    /// Whether the last point connects back to the first point.
    pub cyclic: bool,
    pub start_cap: StrokeCapType,
    pub end_cap: StrokeCapType,
    /// Stroke edge hardness in `[0.0, 1.0]` (`1.0` = crisp edge, lower = soft airbrush).
    pub hardness: f32,
    /// Stroke aspect ratio `[x, y]` (default `[1.0, 1.0]`).
    pub aspect_ratio: [f32; 2],
    /// Fill opacity multiplier `[0.0, 1.0]`.
    pub fill_opacity: f32,
    /// Per-stroke fill tint mixed over the material fill color using `fill_color[3]`.
    pub fill_color: [f32; 4],
    /// Curve interpolation type.
    pub curve_type: CurveType,
    /// Subdivisions per segment when `curve_type != Poly`.
    pub resolution: u32,
    /// GPv3 `fill_id`: 0 means standard per-stroke fill, non-zero groups curves into a shared fill.
    pub fill_id: i32,
    /// Selection flag for interactive editing.
    #[serde(default)]
    pub selected: bool,
}

impl Default for Stroke {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            material_index: 0,
            cyclic: false,
            start_cap: StrokeCapType::Round,
            end_cap: StrokeCapType::Round,
            hardness: 1.0,
            aspect_ratio: [1.0, 1.0],
            fill_opacity: 1.0,
            fill_color: [0.0, 0.0, 0.0, 0.0],
            curve_type: CurveType::Poly,
            resolution: 8,
            fill_id: 0,
            selected: false,
        }
    }
}

impl Stroke {
    pub fn new(points: Vec<StrokePoint>, material_index: usize) -> Self {
        Self {
            points,
            material_index,
            ..Default::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Evaluate the stroke into a dense polyline (handles `Poly`, `CatmullRom`, and `Bezier`).
    pub fn evaluated_points(&self) -> Vec<StrokePoint> {
        if self.points.len() <= 2 || self.curve_type == CurveType::Poly {
            return self.points.clone();
        }
        let steps = self.resolution.clamp(2, 32) as usize;
        match self.curve_type {
            CurveType::Poly => self.points.clone(),
            CurveType::CatmullRom => self.sample_catmull_rom(steps),
            CurveType::Bezier => self.sample_cubic_bezier(steps),
        }
    }

    fn sample_catmull_rom(&self, steps: usize) -> Vec<StrokePoint> {
        let n = self.points.len();
        let seg_count = if self.cyclic { n } else { n - 1 };
        let mut out = Vec::with_capacity(seg_count * steps + 1);

        let get_pt = |idx: isize| -> &StrokePoint {
            if self.cyclic {
                &self.points[idx.rem_euclid(n as isize) as usize]
            } else {
                &self.points[idx.clamp(0, (n - 1) as isize) as usize]
            }
        };

        for seg in 0..seg_count {
            let i = seg as isize;
            let p0 = get_pt(i - 1);
            let p1 = get_pt(i);
            let p2 = get_pt(i + 1);
            let p3 = get_pt(i + 2);

            let v0 = p0.pos_vec3();
            let v1 = p1.pos_vec3();
            let v2 = p2.pos_vec3();
            let v3 = p3.pos_vec3();

            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let t2 = t * t;
                let t3 = t2 * t;
                let pos = 0.5
                    * ((2.0 * v1)
                        + (-v0 + v2) * t
                        + (2.0 * v0 - 5.0 * v1 + 4.0 * v2 - v3) * t2
                        + (-v0 + 3.0 * v1 - 3.0 * v2 + v3) * t3);
                out.push(lerp_point(p1, p2, t, pos));
            }
        }
        if !self.cyclic {
            if let Some(last) = self.points.last() {
                out.push(last.clone());
            }
        }
        out
    }

    fn sample_cubic_bezier(&self, steps: usize) -> Vec<StrokePoint> {
        // Treat points as cubic bezier segments: [p0, c1, c2, p3, c4, c5, p6, ...].
        // If point count doesn't align to 3k+1, fall back gracefully to Catmull-Rom.
        if self.points.len() < 4 || (self.points.len() - 1) % 3 != 0 {
            return self.sample_catmull_rom(steps);
        }
        let mut out = Vec::new();
        let mut idx = 0;
        while idx + 3 < self.points.len() {
            let p0 = &self.points[idx];
            let p1 = &self.points[idx + 1];
            let p2 = &self.points[idx + 2];
            let p3 = &self.points[idx + 3];
            let v0 = p0.pos_vec3();
            let v1 = p1.pos_vec3();
            let v2 = p2.pos_vec3();
            let v3 = p3.pos_vec3();

            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let u = 1.0 - t;
                let pos = v0 * (u * u * u)
                    + v1 * (3.0 * u * u * t)
                    + v2 * (3.0 * u * t * t)
                    + v3 * (t * t * t);
                out.push(lerp_point(p0, p3, t, pos));
            }
            idx += 3;
        }
        if let Some(last) = self.points.last() {
            out.push(last.clone());
        }
        out
    }

    /// Newell's method to compute the best-fit 3D plane normal for this stroke
    /// (mirrors `DrawingRuntime::curve_plane_normals_cache` in `BKE_grease_pencil.hh`).
    pub fn plane_normal(&self) -> Vec3 {
        let pts = &self.points;
        if pts.len() < 3 {
            return Vec3::Y;
        }
        let mut normal = Vec3::ZERO;
        let n = pts.len();
        for i in 0..n {
            let curr = pts[i].pos_vec3();
            let next = pts[(i + 1) % n].pos_vec3();
            normal.x += (curr.y - next.y) * (curr.z + next.z);
            normal.y += (curr.z - next.z) * (curr.x + next.x);
            normal.z += (curr.x - next.x) * (curr.y + next.y);
        }
        if normal.length_squared() < 1e-10 {
            Vec3::Y
        } else {
            normal.normalize()
        }
    }

    /// Triangulate the stroke's interior fill using Newell's plane projection + Earcut
    /// (mirrors `BKE_grease_pencil_fills.hh` / `DrawingRuntime::triangle_cache`).
    pub fn triangulate_fill(&self) -> Vec<[usize; 3]> {
        let pts = self.evaluated_points();
        triangulate_points(&pts)
    }

    /// Compute total arc length of the stroke.
    pub fn arc_length(&self) -> f32 {
        let pts = &self.points;
        if pts.len() < 2 {
            return 0.0;
        }
        let mut len = 0.0;
        for w in pts.windows(2) {
            len += w[0].pos_vec3().distance(w[1].pos_vec3());
        }
        if self.cyclic && pts.len() > 2 {
            len += pts.last().unwrap().pos_vec3().distance(pts[0].pos_vec3());
        }
        len
    }

    /// Axis-aligned bounding box `(min, max)` in local space.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        if self.points.is_empty() {
            return None;
        }
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for p in &self.points {
            let v = p.pos_vec3();
            let r = Vec3::splat(p.radius.max(0.0));
            min = min.min(v - r);
            max = max.max(v + r);
        }
        Some((min, max))
    }

    /// Apply a 4x4 transform matrix to all points in this stroke.
    pub fn transform(&mut self, mat: Mat4) {
        let scale_factor = (mat.x_axis.truncate().length()
            + mat.y_axis.truncate().length()
            + mat.z_axis.truncate().length())
            / 3.0;
        for p in &mut self.points {
            let v = mat.transform_point3(p.pos_vec3());
            p.set_pos_vec3(v);
            p.radius = (p.radius * scale_factor).max(0.0005);
        }
    }

    /// Minimum distance from a 3D point to any segment of this stroke.
    pub fn distance_to_point(&self, query: Vec3) -> f32 {
        if self.points.is_empty() {
            return f32::INFINITY;
        }
        if self.points.len() == 1 {
            return query.distance(self.points[0].pos_vec3());
        }
        let mut best = f32::INFINITY;
        for w in self.points.windows(2) {
            let a = w[0].pos_vec3();
            let b = w[1].pos_vec3();
            let ab = b - a;
            let len_sq = ab.length_squared();
            let d = if len_sq < 1e-10 {
                query.distance(a)
            } else {
                let t = ((query - a).dot(ab) / len_sq).clamp(0.0, 1.0);
                query.distance(a + ab * t)
            };
            best = best.min(d);
        }
        if self.cyclic && self.points.len() > 2 {
            let a = self.points.last().unwrap().pos_vec3();
            let b = self.points[0].pos_vec3();
            let ab = b - a;
            let len_sq = ab.length_squared();
            if len_sq >= 1e-10 {
                let t = ((query - a).dot(ab) / len_sq).clamp(0.0, 1.0);
                best = best.min(query.distance(a + ab * t));
            }
        }
        best
    }
}

fn lerp_point(a: &StrokePoint, b: &StrokePoint, t: f32, pos: Vec3) -> StrokePoint {
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    StrokePoint {
        position: pos.to_array(),
        radius: lerp(a.radius, b.radius),
        opacity: lerp(a.opacity, b.opacity),
        vertex_color: [
            lerp(a.vertex_color[0], b.vertex_color[0]),
            lerp(a.vertex_color[1], b.vertex_color[1]),
            lerp(a.vertex_color[2], b.vertex_color[2]),
            lerp(a.vertex_color[3], b.vertex_color[3]),
        ],
        rotation: lerp(a.rotation, b.rotation),
        delta_time: lerp(a.delta_time, b.delta_time),
    }
}

/// Triangulate an evaluated list of 3D stroke points by projecting onto its Newell plane.
pub fn triangulate_points(pts: &[StrokePoint]) -> Vec<[usize; 3]> {
    if pts.len() < 3 {
        return Vec::new();
    }

    // Compute Newell normal
    let mut normal = Vec3::ZERO;
    let n = pts.len();
    for i in 0..n {
        let curr = pts[i].pos_vec3();
        let next = pts[(i + 1) % n].pos_vec3();
        normal.x += (curr.y - next.y) * (curr.z + next.z);
        normal.y += (curr.z - next.z) * (curr.x + next.x);
        normal.z += (curr.x - next.x) * (curr.y + next.y);
    }
    let normal = if normal.length_squared() < 1e-10 {
        Vec3::Y
    } else {
        normal.normalize()
    };

    // Orthonormal 2D basis on the stroke plane
    let ref_axis = if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u_axis = normal.cross(ref_axis).normalize();
    let v_axis = normal.cross(u_axis).normalize();
    let origin = pts[0].pos_vec3();

    let mut coords = Vec::with_capacity(n * 2);
    for p in pts {
        let rel = p.pos_vec3() - origin;
        let p2 = Vec2::new(rel.dot(u_axis), rel.dot(v_axis));
        coords.push(p2.x as f64);
        coords.push(p2.y as f64);
    }

    let indices = match earcutr::earcut(&coords, &[], 2) {
        Ok(idx) => idx,
        Err(_) => return Vec::new(),
    };

    indices
        .chunks_exact(3)
        .map(|tri| [tri[0], tri[1], tri[2]])
        .collect()
}

/// Mirror of `bke::greasepencil::Drawing` (`GreasePencilDrawing` in `DNA_grease_pencil_types.h`).
///
/// A drawing holds a list of strokes (`CurvesGeometry`) and can be shared/instanced by
/// multiple keyframes across the timeline.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub strokes: Vec<Stroke>,
}

impl Drawing {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_stroke(&mut self, stroke: Stroke) -> usize {
        let idx = self.strokes.len();
        self.strokes.push(stroke);
        idx
    }

    pub fn remove_stroke(&mut self, index: usize) -> Option<Stroke> {
        if index < self.strokes.len() {
            Some(self.strokes.remove(index))
        } else {
            None
        }
    }

    pub fn total_points(&self) -> usize {
        self.strokes.iter().map(|s| s.points.len()).sum()
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut result: Option<(Vec3, Vec3)> = None;
        for s in &self.strokes {
            if let Some((smin, smax)) = s.bounds() {
                result = Some(match result {
                    None => (smin, smax),
                    Some((min, max)) => (min.min(smin), max.max(smax)),
                });
            }
        }
        result
    }

    /// Erase points within `radius` of `center` (splitting strokes if erased in the middle).
    /// Returns the number of points removed.
    pub fn erase_sphere(&mut self, center: Vec3, radius: f32) -> usize {
        let r_sq = radius * radius;
        let mut removed = 0usize;
        let mut new_strokes = Vec::with_capacity(self.strokes.len());

        for mut stroke in self.strokes.drain(..) {
            let pts = std::mem::take(&mut stroke.points);
            let mut current_run: Vec<StrokePoint> = Vec::new();
            let mut had_cut = false;
            for pt in pts {
                if pt.pos_vec3().distance_squared(center) <= r_sq {
                    removed += 1;
                    had_cut = true;
                    if !current_run.is_empty() {
                        let mut piece = stroke.clone();
                        piece.points = std::mem::take(&mut current_run);
                        piece.cyclic = false;
                        new_strokes.push(piece);
                    }
                } else {
                    current_run.push(pt);
                }
            }
            if !current_run.is_empty() {
                stroke.points = current_run;
                if had_cut {
                    stroke.cyclic = false;
                }
                new_strokes.push(stroke);
            }
        }
        self.strokes = new_strokes;
        removed
    }
}

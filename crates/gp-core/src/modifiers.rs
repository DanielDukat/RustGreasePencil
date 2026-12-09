// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Non-destructive Blender Grease Pencil v3 Modifier Stack.
//!
//! Mirrors the core modifiers in `source/blender/modifiers/intern/MOD_grease_pencil_*.cc`.

use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::stroke::{Drawing, Stroke, StrokePoint};
use crate::types::CurveType;

/// Influence filter shared across Grease Pencil modifiers (mirrors `GreasePencilModifierInfluenceData`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModifierInfluence {
    /// If set, only apply to the layer with this name.
    pub layer_name: Option<String>,
    pub invert_layer: bool,
    /// If set, only apply to strokes using this material index.
    pub material_index: Option<usize>,
    pub invert_material: bool,
}

impl ModifierInfluence {
    pub fn matches_layer(&self, layer_name: &str) -> bool {
        match &self.layer_name {
            None => true,
            Some(target) => {
                let m = target == layer_name;
                if self.invert_layer { !m } else { m }
            }
        }
    }

    pub fn matches_material(&self, mat_idx: usize) -> bool {
        match self.material_index {
            None => true,
            Some(target) => {
                let m = target == mat_idx;
                if self.invert_material { !m } else { m }
            }
        }
    }
}

/// Build modifier mode (`MOD_grease_pencil_build.cc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildMode {
    #[default]
    Sequential,
    Concurrent,
}

/// Build modifier transition direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildTransition {
    #[default]
    Grow,
    Shrink,
    Vanish,
}

/// A non-destructive Grease Pencil modifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GpModifierKind {
    /// `MOD_grease_pencil_noise.cc`
    Noise {
        position: f32,
        thickness: f32,
        strength: f32,
        noise_scale: f32,
        seed: i32,
        randomize_per_frame: bool,
        step: i32,
    },
    /// `MOD_grease_pencil_smooth.cc`
    Smooth {
        factor: f32,
        iterations: u32,
        smooth_position: bool,
        smooth_thickness: bool,
        smooth_opacity: bool,
    },
    /// `MOD_grease_pencil_subdiv.cc`
    Subdivide {
        level: u32,
        simple: bool,
    },
    /// `MOD_grease_pencil_thickness.cc`
    Thickness {
        factor: f32,
        normalize: bool,
        normalized_radius: f32,
    },
    /// `MOD_grease_pencil_opacity.cc`
    Opacity {
        factor: f32,
        replace: bool,
    },
    /// `MOD_grease_pencil_tint.cc`
    Tint {
        color: [f32; 3],
        factor: f32,
        affect_stroke: bool,
        affect_fill: bool,
    },
    /// `MOD_grease_pencil_color.cc` (HSV adjustment)
    Color {
        hue: f32,        // [-0.5 .. 0.5]
        saturation: f32, // [0.0 .. 2.0]
        value: f32,      // [0.0 .. 2.0]
    },
    /// `MOD_grease_pencil_offset.cc`
    Offset {
        location: [f32; 3],
        rotation: [f32; 3],
        scale: [f32; 3],
        random_offset: [f32; 3],
        seed: i32,
    },
    /// `MOD_grease_pencil_mirror.cc`
    Mirror {
        x: bool,
        y: bool,
        z: bool,
        pivot: [f32; 3],
    },
    /// `MOD_grease_pencil_array.cc`
    Array {
        count: u32,
        constant_offset: [f32; 3],
        relative_offset: [f32; 3],
        rotation: [f32; 3],
        scale: [f32; 3],
    },
    /// `MOD_grease_pencil_build.cc`
    Build {
        mode: BuildMode,
        transition: BuildTransition,
        start_delay: f32,
        length: f32,
        use_percentage: bool,
        percentage: f32,
    },
    /// `MOD_grease_pencil_simplify.cc` (Ramer-Douglas-Peucker)
    Simplify {
        epsilon: f32,
    },
    /// `MOD_grease_pencil_dash.cc`
    Dash {
        dash_length: usize,
        gap_length: usize,
        offset: usize,
    },
    /// `MOD_grease_pencil_outline.cc`
    Outline {
        thickness_offset: f32,
        material_index: Option<usize>,
    },
    /// `MOD_grease_pencil_time.cc`
    TimeOffset {
        offset: i32,
        scale: f32,
        loop_frames: bool,
        frame_start: i32,
        frame_end: i32,
        reverse: bool,
    },
}

/// A named modifier entry in the Grease Pencil modifier stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpModifier {
    pub name: String,
    pub enabled: bool,
    pub influence: ModifierInfluence,
    pub kind: GpModifierKind,
}

impl GpModifier {
    pub fn new(name: impl Into<String>, kind: GpModifierKind) -> Self {
        Self {
            name: name.into(),
            enabled: true,
            influence: ModifierInfluence::default(),
            kind,
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            GpModifierKind::Noise { .. } => "Noise",
            GpModifierKind::Smooth { .. } => "Smooth",
            GpModifierKind::Subdivide { .. } => "Subdivide",
            GpModifierKind::Thickness { .. } => "Thickness",
            GpModifierKind::Opacity { .. } => "Opacity",
            GpModifierKind::Tint { .. } => "Tint",
            GpModifierKind::Color { .. } => "Hue/Saturation",
            GpModifierKind::Offset { .. } => "Offset",
            GpModifierKind::Mirror { .. } => "Mirror",
            GpModifierKind::Array { .. } => "Array",
            GpModifierKind::Build { .. } => "Build",
            GpModifierKind::Simplify { .. } => "Simplify",
            GpModifierKind::Dash { .. } => "Dot Dash",
            GpModifierKind::Outline { .. } => "Outline",
            GpModifierKind::TimeOffset { .. } => "Time Offset",
        }
    }
}

/// Evaluate TimeOffset modifiers to remap a scene frame before drawing lookup.
pub fn evaluate_time_modifiers(
    modifiers: &[GpModifier],
    layer_name: &str,
    mut frame: i32,
) -> i32 {
    for m in modifiers {
        if !m.enabled || !m.influence.matches_layer(layer_name) {
            continue;
        }
        if let GpModifierKind::TimeOffset {
            offset,
            scale,
            loop_frames,
            frame_start,
            frame_end,
            reverse,
        } = m.kind
        {
            let span = (frame_end - frame_start + 1).max(1);
            let mut f = ((frame - frame_start) as f32 * scale).round() as i32 + offset;
            if reverse {
                f = (span - 1) - f;
            }
            if loop_frames {
                f = f.rem_euclid(span);
            } else {
                f = f.clamp(0, span - 1);
            }
            frame = frame_start + f;
        }
    }
    frame
}

/// Apply all non-time GPv3 modifiers to a cloned `Drawing` for a given layer & frame.
pub fn apply_modifiers(
    drawing: &Drawing,
    modifiers: &[GpModifier],
    layer_name: &str,
    current_frame: i32,
    keyframe_start: i32,
) -> Drawing {
    let mut out = drawing.clone();
    for m in modifiers {
        if !m.enabled || !m.influence.matches_layer(layer_name) {
            continue;
        }
        apply_single_modifier(&mut out, m, current_frame, keyframe_start);
    }
    out
}

fn apply_single_modifier(
    drawing: &mut Drawing,
    modifier: &GpModifier,
    current_frame: i32,
    keyframe_start: i32,
) {
    let inf = &modifier.influence;
    match modifier.kind {
        GpModifierKind::Noise {
            position,
            thickness,
            strength,
            noise_scale,
            seed,
            randomize_per_frame,
            step,
        } => {
            let step = step.max(1);
            let frame_seed = if randomize_per_frame {
                seed.wrapping_add((current_frame / step).wrapping_mul(19349663))
            } else {
                seed
            };
            let scale = noise_scale.max(0.01);
            for (s_idx, stroke) in drawing.strokes.iter_mut().enumerate() {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                let n = stroke.points.len().max(1) as f32;
                let plane_n = stroke.plane_normal();
                for (p_idx, pt) in stroke.points.iter_mut().enumerate() {
                    let t = (p_idx as f32 / n) * scale * 10.0 + (s_idx as f32) * 3.7;
                    let nx = value_noise_1d(t, frame_seed);
                    let ny = value_noise_1d(t + 17.3, frame_seed.wrapping_add(101));
                    let nz = value_noise_1d(t + 41.9, frame_seed.wrapping_add(211));
                    if position != 0.0 {
                        // Project offset mostly in the stroke plane, matching Blender GPv3 Noise
                        let raw = Vec3::new(nx, ny, nz);
                        let in_plane = raw - plane_n * raw.dot(plane_n) * 0.5;
                        let p = pt.pos_vec3() + in_plane * position * 0.15;
                        pt.set_pos_vec3(p);
                    }
                    if thickness != 0.0 {
                        let nt = value_noise_1d(t + 73.1, frame_seed.wrapping_add(307));
                        pt.radius = (pt.radius * (1.0 + nt * thickness)).max(0.0005);
                    }
                    if strength != 0.0 {
                        let ns = value_noise_1d(t + 99.7, frame_seed.wrapping_add(409));
                        pt.opacity = (pt.opacity * (1.0 + ns * strength)).clamp(0.0, 1.0);
                    }
                }
            }
        }
        GpModifierKind::Smooth {
            factor,
            iterations,
            smooth_position,
            smooth_thickness,
            smooth_opacity,
        } => {
            let f = factor.clamp(0.0, 1.0);
            let iters = iterations.min(32);
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) || stroke.points.len() < 3 {
                    continue;
                }
                let n = stroke.points.len();
                for _ in 0..iters {
                    let prev_pts = stroke.points.clone();
                    for i in 0..n {
                        if !stroke.cyclic && (i == 0 || i == n - 1) {
                            continue;
                        }
                        let a = &prev_pts[(i + n - 1) % n];
                        let b = &prev_pts[i];
                        let c = &prev_pts[(i + 1) % n];
                        if smooth_position {
                            let avg = (a.pos_vec3() + c.pos_vec3()) * 0.5;
                            let p = b.pos_vec3().lerp(avg, f);
                            stroke.points[i].set_pos_vec3(p);
                        }
                        if smooth_thickness {
                            let avg = (a.radius + c.radius) * 0.5;
                            stroke.points[i].radius = b.radius + (avg - b.radius) * f;
                        }
                        if smooth_opacity {
                            let avg = (a.opacity + c.opacity) * 0.5;
                            stroke.points[i].opacity =
                                (b.opacity + (avg - b.opacity) * f).clamp(0.0, 1.0);
                        }
                    }
                }
            }
        }
        GpModifierKind::Subdivide { level, simple } => {
            let levels = level.min(4);
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) || stroke.points.len() < 2 {
                    continue;
                }
                for _ in 0..levels {
                    stroke.points = subdivide_points(&stroke.points, stroke.cyclic, simple);
                }
            }
        }
        GpModifierKind::Thickness {
            factor,
            normalize,
            normalized_radius,
        } => {
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                for pt in &mut stroke.points {
                    if normalize {
                        pt.radius = normalized_radius.max(0.0005);
                    } else {
                        pt.radius = (pt.radius * factor).max(0.0005);
                    }
                }
            }
        }
        GpModifierKind::Opacity { factor, replace } => {
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                for pt in &mut stroke.points {
                    if replace {
                        pt.opacity = factor.clamp(0.0, 1.0);
                    } else {
                        pt.opacity = (pt.opacity * factor).clamp(0.0, 1.0);
                    }
                }
            }
        }
        GpModifierKind::Tint {
            color,
            factor,
            affect_stroke,
            affect_fill,
        } => {
            let f = factor.clamp(0.0, 1.0);
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                if affect_stroke {
                    for pt in &mut stroke.points {
                        pt.vertex_color = blend_tint(pt.vertex_color, color, f);
                    }
                }
                if affect_fill {
                    stroke.fill_color = blend_tint(stroke.fill_color, color, f);
                }
            }
        }
        GpModifierKind::Color {
            hue,
            saturation,
            value,
        } => {
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                for pt in &mut stroke.points {
                    if pt.vertex_color[3] > 0.0 {
                        let [r, g, b] = adjust_hsv(
                            [pt.vertex_color[0], pt.vertex_color[1], pt.vertex_color[2]],
                            hue,
                            saturation,
                            value,
                        );
                        pt.vertex_color = [r, g, b, pt.vertex_color[3]];
                    }
                }
                if stroke.fill_color[3] > 0.0 {
                    let [r, g, b] = adjust_hsv(
                        [stroke.fill_color[0], stroke.fill_color[1], stroke.fill_color[2]],
                        hue,
                        saturation,
                        value,
                    );
                    stroke.fill_color = [r, g, b, stroke.fill_color[3]];
                }
            }
        }
        GpModifierKind::Offset {
            location,
            rotation,
            scale,
            random_offset,
            seed,
        } => {
            let base_rot = Quat::from_euler(EulerRot::XYZ, rotation[0], rotation[1], rotation[2]);
            let base_scale = Vec3::from_array(scale);
            let base_loc = Vec3::from_array(location);
            for (i, stroke) in drawing.strokes.iter_mut().enumerate() {
                if !inf.matches_material(stroke.material_index) {
                    continue;
                }
                let rx = value_noise_1d(i as f32 * 3.1, seed) * random_offset[0];
                let ry = value_noise_1d(i as f32 * 5.7, seed.wrapping_add(37)) * random_offset[1];
                let rz = value_noise_1d(i as f32 * 7.3, seed.wrapping_add(71)) * random_offset[2];
                let mat = Mat4::from_scale_rotation_translation(
                    base_scale,
                    base_rot,
                    base_loc + Vec3::new(rx, ry, rz),
                );
                stroke.transform(mat);
            }
        }
        GpModifierKind::Mirror { x, y, z, pivot } => {
            let pivot = Vec3::from_array(pivot);
            let axes = [x, y, z];
            for (axis_idx, enabled) in axes.into_iter().enumerate() {
                if !enabled {
                    continue;
                }
                let mut mirrored = Vec::new();
                for stroke in &drawing.strokes {
                    if !inf.matches_material(stroke.material_index) {
                        continue;
                    }
                    let mut copy = stroke.clone();
                    for pt in &mut copy.points {
                        let mut p = pt.pos_vec3() - pivot;
                        match axis_idx {
                            0 => p.x = -p.x,
                            1 => p.y = -p.y,
                            _ => p.z = -p.z,
                        }
                        pt.set_pos_vec3(p + pivot);
                    }
                    mirrored.push(copy);
                }
                drawing.strokes.extend(mirrored);
            }
        }
        GpModifierKind::Array {
            count,
            constant_offset,
            relative_offset,
            rotation,
            scale,
        } => {
            let count = count.clamp(1, 64);
            if count <= 1 {
                return;
            }
            let bounds_size = drawing
                .bounds()
                .map(|(min, max)| max - min)
                .unwrap_or(Vec3::ONE);
            let step_loc = Vec3::from_array(constant_offset)
                + Vec3::from_array(relative_offset) * bounds_size;
            let step_rot = Quat::from_euler(EulerRot::XYZ, rotation[0], rotation[1], rotation[2]);
            let step_scale = Vec3::from_array(scale);

            let originals: Vec<Stroke> = drawing
                .strokes
                .iter()
                .filter(|s| inf.matches_material(s.material_index))
                .cloned()
                .collect();

            let mut accum = Mat4::IDENTITY;
            for _ in 1..count {
                let delta = Mat4::from_scale_rotation_translation(step_scale, step_rot, step_loc);
                accum = delta * accum;
                for s in &originals {
                    let mut copy = s.clone();
                    copy.transform(accum);
                    drawing.strokes.push(copy);
                }
            }
        }
        GpModifierKind::Build {
            mode,
            transition,
            start_delay,
            length,
            use_percentage,
            percentage,
        } => {
            let progress = if use_percentage {
                percentage.clamp(0.0, 1.0)
            } else {
                let elapsed = (current_frame - keyframe_start) as f32 - start_delay;
                (elapsed / length.max(1.0)).clamp(0.0, 1.0)
            };

            let matching_indices: Vec<usize> = drawing
                .strokes
                .iter()
                .enumerate()
                .filter(|(_, s)| inf.matches_material(s.material_index))
                .map(|(i, _)| i)
                .collect();

            match mode {
                BuildMode::Concurrent => {
                    for &idx in &matching_indices {
                        let s = &mut drawing.strokes[idx];
                        let total = s.points.len();
                        let keep = ((total as f32) * progress).round() as usize;
                        trim_stroke_for_build(s, keep, transition);
                    }
                }
                BuildMode::Sequential => {
                    let total_pts: usize = matching_indices
                        .iter()
                        .map(|&i| drawing.strokes[i].points.len())
                        .sum();
                    let mut budget = ((total_pts as f32) * progress).round() as usize;
                    for &idx in &matching_indices {
                        let s = &mut drawing.strokes[idx];
                        let n = s.points.len();
                        let keep = budget.min(n);
                        budget = budget.saturating_sub(n);
                        trim_stroke_for_build(s, keep, transition);
                    }
                }
            }
            drawing.strokes.retain(|s| !s.points.is_empty());
        }
        GpModifierKind::Simplify { epsilon } => {
            let eps = epsilon.max(0.0001);
            for stroke in &mut drawing.strokes {
                if !inf.matches_material(stroke.material_index) || stroke.points.len() <= 2 {
                    continue;
                }
                stroke.points = rdp_simplify(&stroke.points, eps);
            }
        }
        GpModifierKind::Dash {
            dash_length,
            gap_length,
            offset,
        } => {
            let dash = dash_length.max(1);
            let gap = gap_length.max(1);
            let period = dash + gap;
            let mut result = Vec::with_capacity(drawing.strokes.len());
            for stroke in drawing.strokes.drain(..) {
                if !inf.matches_material(stroke.material_index) || stroke.points.len() <= 2 {
                    result.push(stroke);
                    continue;
                }
                let eval = stroke.evaluated_points();
                let mut current = Vec::new();
                for (i, pt) in eval.into_iter().enumerate() {
                    let phase = (i + offset) % period;
                    if phase < dash {
                        current.push(pt);
                    } else if current.len() >= 2 {
                        let mut seg = stroke.clone();
                        seg.points = std::mem::take(&mut current);
                        seg.cyclic = false;
                        seg.curve_type = CurveType::Poly;
                        result.push(seg);
                    } else {
                        current.clear();
                    }
                }
                if current.len() >= 2 {
                    let mut seg = stroke;
                    seg.points = current;
                    seg.cyclic = false;
                    seg.curve_type = CurveType::Poly;
                    result.push(seg);
                }
            }
            drawing.strokes = result;
        }
        GpModifierKind::Outline {
            thickness_offset,
            material_index,
        } => {
            let mut outlines = Vec::new();
            for stroke in &drawing.strokes {
                if !inf.matches_material(stroke.material_index) || stroke.points.len() < 2 {
                    continue;
                }
                let mut outline = stroke.clone();
                if let Some(m) = material_index {
                    outline.material_index = m;
                }
                let normal = stroke.plane_normal();
                for pt in &mut outline.points {
                    pt.radius = (pt.radius + thickness_offset).max(0.001);
                    // Nudge slightly behind original along plane normal
                    pt.set_pos_vec3(pt.pos_vec3() - normal * 0.002);
                }
                outlines.push(outline);
            }
            // Insert outlines behind original strokes (in 2D painter's order)
            outlines.extend(std::mem::take(&mut drawing.strokes));
            drawing.strokes = outlines;
        }
        GpModifierKind::TimeOffset { .. } => {
            // Handled before drawing lookup in `evaluate_time_modifiers`.
        }
    }
}

fn trim_stroke_for_build(stroke: &mut Stroke, keep: usize, transition: BuildTransition) {
    let n = stroke.points.len();
    match transition {
        BuildTransition::Grow => {
            stroke.points.truncate(keep);
            if keep < n {
                stroke.cyclic = false;
            }
        }
        BuildTransition::Shrink => {
            let keep_rev = n.saturating_sub(keep);
            stroke.points.truncate(keep_rev);
            if keep_rev < n {
                stroke.cyclic = false;
            }
        }
        BuildTransition::Vanish => {
            let drop = keep.min(n);
            stroke.points.drain(0..drop);
            if drop > 0 {
                stroke.cyclic = false;
            }
        }
    }
}

fn subdivide_points(pts: &[StrokePoint], cyclic: bool, simple: bool) -> Vec<StrokePoint> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 2);
    let seg_count = if cyclic { n } else { n - 1 };

    for i in 0..seg_count {
        let a = &pts[i];
        let b = &pts[(i + 1) % n];

        let new_a = if simple || (!cyclic && i == 0) {
            a.clone()
        } else {
            let prev = &pts[(i + n - 1) % n];
            let mut p = a.clone();
            // Catmull-Clark 1D corner weight: (1/8)*prev + (3/4)*a + (1/8)*b
            let pos = prev.pos_vec3() * 0.125 + a.pos_vec3() * 0.75 + b.pos_vec3() * 0.125;
            p.set_pos_vec3(pos);
            p.radius = prev.radius * 0.125 + a.radius * 0.75 + b.radius * 0.125;
            p
        };

        let mid = StrokePoint {
            position: ((a.pos_vec3() + b.pos_vec3()) * 0.5).to_array(),
            radius: (a.radius + b.radius) * 0.5,
            opacity: (a.opacity + b.opacity) * 0.5,
            vertex_color: [
                (a.vertex_color[0] + b.vertex_color[0]) * 0.5,
                (a.vertex_color[1] + b.vertex_color[1]) * 0.5,
                (a.vertex_color[2] + b.vertex_color[2]) * 0.5,
                (a.vertex_color[3] + b.vertex_color[3]) * 0.5,
            ],
            rotation: (a.rotation + b.rotation) * 0.5,
            delta_time: (a.delta_time + b.delta_time) * 0.5,
        };

        out.push(new_a);
        out.push(mid);
    }

    if !cyclic {
        out.push(pts[n - 1].clone());
    }
    out
}

fn rdp_simplify(pts: &[StrokePoint], epsilon: f32) -> Vec<StrokePoint> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let a = pts.first().unwrap().pos_vec3();
    let b = pts.last().unwrap().pos_vec3();
    let ab = b - a;
    let ab_len_sq = ab.length_squared();

    let mut max_dist = 0.0f32;
    let mut split_idx = 0usize;
    for (i, pt) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let p = pt.pos_vec3();
        let d = if ab_len_sq < 1e-10 {
            p.distance(a)
        } else {
            let t = ((p - a).dot(ab) / ab_len_sq).clamp(0.0, 1.0);
            p.distance(a + ab * t)
        };
        if d > max_dist {
            max_dist = d;
            split_idx = i;
        }
    }

    if max_dist > epsilon {
        let mut left = rdp_simplify(&pts[..=split_idx], epsilon);
        let right = rdp_simplify(&pts[split_idx..], epsilon);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![pts.first().unwrap().clone(), pts.last().unwrap().clone()]
    }
}

fn value_noise_1d(x: f32, seed: i32) -> f32 {
    let i0 = x.floor() as i32;
    let f = x - x.floor();
    let u = f * f * (3.0 - 2.0 * f);
    let h0 = hash_to_signed_f32(i0, seed);
    let h1 = hash_to_signed_f32(i0.wrapping_add(1), seed);
    h0 + (h1 - h0) * u
}

fn hash_to_signed_f32(n: i32, seed: i32) -> f32 {
    let mut x = (n as u32)
        .wrapping_mul(0x27d4eb2d)
        .wrapping_add(seed as u32);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85ebca6b);
    x ^= x >> 13;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn blend_tint(existing: [f32; 4], tint_rgb: [f32; 3], factor: f32) -> [f32; 4] {
    let a = (existing[3] + factor * (1.0 - existing[3])).clamp(0.0, 1.0);
    [
        existing[0] * (1.0 - factor) + tint_rgb[0] * factor,
        existing[1] * (1.0 - factor) + tint_rgb[1] * factor,
        existing[2] * (1.0 - factor) + tint_rgb[2] * factor,
        a,
    ]
}

fn adjust_hsv(rgb: [f32; 3], dh: f32, s_mul: f32, v_mul: f32) -> [f32; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let delta = max - min;

    let mut h = if delta < 1e-6 {
        0.0
    } else if (max - rgb[0]).abs() < 1e-6 {
        ((rgb[1] - rgb[2]) / delta).rem_euclid(6.0) / 6.0
    } else if (max - rgb[1]).abs() < 1e-6 {
        (((rgb[2] - rgb[0]) / delta) + 2.0) / 6.0
    } else {
        (((rgb[0] - rgb[1]) / delta) + 4.0) / 6.0
    };
    let s = if max < 1e-6 { 0.0 } else { delta / max };
    let v = max;

    h = (h + dh).rem_euclid(1.0);
    let s = (s * s_mul).clamp(0.0, 1.0);
    let v = (v * v_mul).clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - ((h * 6.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h * 6.0).floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

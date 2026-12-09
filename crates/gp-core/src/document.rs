// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Top-level Grease Pencil v3 Data-block, Timeline, Scene, Evaluation, and Undo/Redo.
//!
//! Mirrors `struct GreasePencil` in `DNA_grease_pencil_types.h`.

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::layer::{
    GreasePencilFrame, Layer, LayerGroup, LayerTransformKey, TreeNode,
};
use crate::material::GpMaterial;
use crate::modifiers::{apply_modifiers, evaluate_time_modifiers, GpModifier};
use crate::stroke::{Drawing, Stroke};
use crate::types::{
    DrawingPlane, KeyframeType, LayerBlendMode, OnionSkinningMode, OnionSkinningSettings,
    StrokeDepthOrder,
};

#[derive(Debug, Error)]
pub enum GpError {
    #[error("Layer not found: {0}")]
    LayerNotFound(String),
    #[error("Layer is locked: {0}")]
    LayerLocked(String),
    #[error("Material index out of range: {0}")]
    MaterialOutOfRange(usize),
    #[error("Frame {frame} does not exist on layer {layer}")]
    FrameNotFound { layer: String, frame: i32 },
    #[error("Stroke index out of range: {0}")]
    StrokeOutOfRange(usize),
    #[error("Modifier index out of range: {0}")]
    ModifierOutOfRange(usize),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type GpResult<T> = Result<T, GpError>;

/// Timeline playback & frame range settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub current_frame: i32,
    pub frame_start: i32,
    pub frame_end: i32,
    pub fps: f32,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            current_frame: 1,
            frame_start: 1,
            frame_end: 60,
            fps: 24.0,
        }
    }
}

/// Mirror of `struct GreasePencil` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GreasePencil {
    pub name: String,
    /// Drawing pool referenced by keyframes across all layers.
    pub drawings: Vec<Drawing>,
    /// Root layer group holding layers and nested groups.
    pub root_group: LayerGroup,
    /// Name of the currently active layer for drawing/editing.
    pub active_layer: String,
    /// Material slots.
    pub materials: Vec<GpMaterial>,
    pub active_material: usize,
    /// Non-destructive modifier stack evaluated in order.
    pub modifiers: Vec<GpModifier>,
    /// Global onion-skinning configuration.
    pub onion_skinning: OnionSkinningSettings,
    /// 2D vs 3D stroke depth ordering (`GREASE_PENCIL_STROKE_ORDER_3D`).
    pub stroke_depth_order: StrokeDepthOrder,
    /// Drawing plane for 2D/3D sketching.
    pub drawing_plane: DrawingPlane,
    /// Auto-insert keyframe when drawing on a frame without one (Blender Auto Keying).
    pub auto_keyframe: bool,
    /// Canvas / world background color `[r, g, b, a]`.
    pub background_color: [f32; 4],
}

impl Default for GreasePencil {
    fn default() -> Self {
        Self::new_default("Stroke")
    }
}

impl GreasePencil {
    /// Create a fresh Blender 2D Animation style Grease Pencil data-block with
    /// "Lines" and "Fills" layers and a default material palette.
    pub fn new_default(name: impl Into<String>) -> Self {
        let mut gp = Self {
            name: name.into(),
            drawings: Vec::new(),
            root_group: LayerGroup::new("Root"),
            active_layer: "Lines".to_string(),
            materials: GpMaterial::default_palette(),
            active_material: 0,
            modifiers: Vec::new(),
            onion_skinning: OnionSkinningSettings::default(),
            stroke_depth_order: StrokeDepthOrder::Order2D,
            drawing_plane: DrawingPlane::FrontXZ,
            auto_keyframe: true,
            background_color: [0.94, 0.94, 0.92, 1.0],
        };
        gp.add_layer("Fills", None);
        gp.insert_frame("Fills", 1, KeyframeType::Keyframe).ok();
        gp.add_layer("Lines", None);
        gp.insert_frame("Lines", 1, KeyframeType::Keyframe).ok();
        gp.active_layer = "Lines".to_string();
        gp
    }

    /// Generate a unique layer name if `desired` already exists.
    pub fn unique_layer_name(&self, desired: &str) -> String {
        if self.root_group.find_layer(desired).is_none() {
            return desired.to_string();
        }
        let mut idx = 1usize;
        loop {
            let candidate = format!("{desired}.{idx:03}");
            if self.root_group.find_layer(&candidate).is_none() {
                return candidate;
            }
            idx += 1;
        }
    }

    /// Add a new layer into `parent_group_name` (or root if `None`).
    /// Returns the actual (uniquified) layer name.
    pub fn add_layer(&mut self, name: &str, parent_group_name: Option<&str>) -> String {
        let unique = self.unique_layer_name(name);
        let layer = Layer::new(unique.clone());
        if let Some(group_name) = parent_group_name {
            if let Some(group) = self.root_group.find_group_mut(group_name) {
                group.children.push(TreeNode::Layer(layer));
                return unique;
            }
        }
        self.root_group.children.push(TreeNode::Layer(layer));
        unique
    }

    /// Add a new layer group into `parent_group_name` (or root if `None`).
    pub fn add_layer_group(&mut self, name: &str, parent_group_name: Option<&str>) -> String {
        let group = LayerGroup::new(name);
        let out_name = group.name.clone();
        if let Some(parent_name) = parent_group_name {
            if let Some(parent) = self.root_group.find_group_mut(parent_name) {
                parent.children.push(TreeNode::Group(group));
                return out_name;
            }
        }
        self.root_group.children.push(TreeNode::Group(group));
        out_name
    }

    /// Remove a layer by name and reclaim unreferenced drawings.
    pub fn remove_layer(&mut self, name: &str) -> GpResult<()> {
        if !self.root_group.remove_layer(name) {
            return Err(GpError::LayerNotFound(name.to_string()));
        }
        if self.active_layer == name {
            let names = self.layer_names();
            self.active_layer = names.last().cloned().unwrap_or_default();
        }
        self.garbage_collect_drawings();
        Ok(())
    }

    /// Rename an existing layer (uniquifying if the target name is already taken).
    pub fn rename_layer(&mut self, old_name: &str, new_name: &str) -> GpResult<String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed == old_name {
            return Ok(old_name.to_string());
        }
        if self.root_group.find_layer(old_name).is_none() {
            return Err(GpError::LayerNotFound(old_name.to_string()));
        }
        let unique = self.unique_layer_name(trimmed);
        if let Some(layer) = self.root_group.find_layer_mut(old_name) {
            layer.name = unique.clone();
        }
        if self.active_layer == old_name {
            self.active_layer = unique.clone();
        }
        Ok(unique)
    }

    /// Duplicate a layer and deep-copy all of its referenced drawings.
    pub fn duplicate_layer(&mut self, name: &str) -> GpResult<String> {
        let src = self.layer(name)?.clone();
        let new_name = self.unique_layer_name(&format!("{name} Copy"));
        let mut cloned = src.clone();
        cloned.name = new_name.clone();
        cloned.locked = false;
        for frame in cloned.frames.values_mut() {
            if let Ok(old_idx) = usize::try_from(frame.drawing_index) {
                if let Some(d) = self.drawings.get(old_idx).cloned() {
                    let new_idx = self.drawings.len();
                    self.drawings.push(d);
                    frame.drawing_index = new_idx as i32;
                }
            }
        }
        self.root_group.children.push(TreeNode::Layer(cloned));
        self.active_layer = new_name.clone();
        Ok(new_name)
    }

    /// Move all currently selected strokes on `from_layer` at `frame` onto `to_layer`.
    pub fn move_selected_strokes(
        &mut self,
        from_layer: &str,
        to_layer: &str,
        frame: i32,
    ) -> GpResult<usize> {
        if from_layer == to_layer {
            return Ok(0);
        }
        if self.layer(from_layer)?.locked {
            return Err(GpError::LayerLocked(from_layer.to_string()));
        }
        if self.layer(to_layer)?.locked {
            return Err(GpError::LayerLocked(to_layer.to_string()));
        }
        let from_mat = self.layer(from_layer)?.local_transform_at(frame);
        let to_inv = self.layer(to_layer)?.local_transform_at(frame).inverse();
        let delta_mat = to_inv * from_mat;

        let mut moved = Vec::new();
        {
            let src_drawing = self.drawing_for_edit(from_layer, frame, false)?;
            let mut kept = Vec::with_capacity(src_drawing.strokes.len());
            for mut s in src_drawing.strokes.drain(..) {
                if s.selected {
                    s.transform(delta_mat);
                    moved.push(s);
                } else {
                    kept.push(s);
                }
            }
            src_drawing.strokes = kept;
        }
        let count = moved.len();
        if count > 0 {
            let dst_drawing = self.drawing_for_edit(to_layer, frame, true)?;
            dst_drawing.strokes.extend(moved);
            self.active_layer = to_layer.to_string();
        }
        Ok(count)
    }

    pub fn layer(&self, name: &str) -> GpResult<&Layer> {
        self.root_group
            .find_layer(name)
            .ok_or_else(|| GpError::LayerNotFound(name.to_string()))
    }

    pub fn layer_mut(&mut self, name: &str) -> GpResult<&mut Layer> {
        self.root_group
            .find_layer_mut(name)
            .ok_or_else(|| GpError::LayerNotFound(name.to_string()))
    }

    pub fn layer_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.root_group.layer_names(&mut names);
        names
    }

    /// Insert a new blank keyframe on `layer_name` at `frame_number`.
    /// Returns the new drawing index.
    pub fn insert_frame(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        keyframe_type: KeyframeType,
    ) -> GpResult<usize> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let drawing_index = self.drawings.len();
        self.drawings.push(Drawing::new());
        let mut frame = GreasePencilFrame::new(drawing_index);
        frame.keyframe_type = keyframe_type;
        self.layer_mut(layer_name)?
            .frames
            .insert(frame_number, frame);
        Ok(drawing_index)
    }

    /// Duplicate the active frame at `src_frame` to `dst_frame` on `layer_name`.
    /// If `instance` is true, both keyframes share the same `drawing_index` (GPv3 instancing).
    pub fn duplicate_frame(
        &mut self,
        layer_name: &str,
        src_frame: i32,
        dst_frame: i32,
        instance: bool,
    ) -> GpResult<usize> {
        let src_drawing_idx = self
            .layer(layer_name)?
            .drawing_index_at(src_frame)
            .ok_or_else(|| GpError::FrameNotFound {
                layer: layer_name.to_string(),
                frame: src_frame,
            })?;
        let dst_idx = if instance {
            src_drawing_idx
        } else {
            let cloned = self.drawings[src_drawing_idx].clone();
            let idx = self.drawings.len();
            self.drawings.push(cloned);
            idx
        };
        self.layer_mut(layer_name)?
            .frames
            .insert(dst_frame, GreasePencilFrame::new(dst_idx));
        Ok(dst_idx)
    }

    /// Insert an explicit end frame (`GreasePencilFrame::end()`) at `frame_number`.
    pub fn insert_end_frame(&mut self, layer_name: &str, frame_number: i32) -> GpResult<()> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        self.layer_mut(layer_name)?
            .frames
            .insert(frame_number, GreasePencilFrame::end());
        Ok(())
    }

    /// Insert or update a layer transform keyframe at `frame_number`.
    pub fn insert_layer_transform_key(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        key: LayerTransformKey,
    ) -> GpResult<()> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let layer = self.layer_mut(layer_name)?;
        layer.translation = key.translation;
        layer.rotation = key.rotation;
        layer.scale = key.scale;
        layer.unkeyed_transform = None;
        layer.transform_keys.insert(frame_number, key);
        Ok(())
    }

    /// Insert a layer transform keyframe, automatically seeding a baseline keyframe at
    /// `baseline_frame` (e.g. `frame_start`) if this is the layer's very first transform key
    /// and `frame_number != baseline_frame`. That way AutoKey interpolates immediately!
    pub fn insert_layer_transform_key_with_baseline(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        baseline_frame: i32,
        baseline_key: LayerTransformKey,
        new_key: LayerTransformKey,
    ) -> GpResult<()> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let layer = self.layer_mut(layer_name)?;
        if layer.transform_keys.is_empty() && frame_number != baseline_frame {
            layer.transform_keys.insert(baseline_frame, baseline_key);
        }
        layer.translation = new_key.translation;
        layer.rotation = new_key.rotation;
        layer.scale = new_key.scale;
        layer.unkeyed_transform = None;
        layer.transform_keys.insert(frame_number, new_key);
        Ok(())
    }

    /// Interpolate (tween) strokes across all frames between two surrounding drawing keyframes
    /// on `layer_name` around `current_frame` (like Blender's `Grease Pencil -> Interpolate Sequence`).
    /// Returns the number of interpolated breakdown keyframes created.
    pub fn interpolate_drawing_sequence(
        &mut self,
        layer_name: &str,
        current_frame: i32,
        smooth: bool,
    ) -> GpResult<usize> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let keys: Vec<(i32, usize)> = self
            .layer(layer_name)?
            .frames
            .iter()
            .filter_map(|(&f, fr)| usize::try_from(fr.drawing_index).ok().map(|di| (f, di)))
            .collect();
        if keys.len() < 2 {
            return Ok(0);
        }

        // Choose pair (f0, d0) -> (f1, d1) bracketing current_frame (or ending at current_frame)
        let pair = keys
            .windows(2)
            .find(|w| current_frame >= w[0].0 && current_frame <= w[1].0)
            .or_else(|| keys.windows(2).last());
        let Some(&[(f0, d0), (f1, d1)]) = pair else {
            return Ok(0);
        };
        if f1 - f0 <= 1 {
            return Ok(0);
        }

        let src_a = self.drawings[d0].clone();
        let src_b = self.drawings[d1].clone();
        let pair_count = src_a.strokes.len().min(src_b.strokes.len());
        if pair_count == 0 {
            return Ok(0);
        }

        let mut created = 0usize;
        for f in (f0 + 1)..f1 {
            let raw_t = (f - f0) as f32 / (f1 - f0) as f32;
            let t = if smooth {
                raw_t * raw_t * (3.0 - 2.0 * raw_t)
            } else {
                raw_t
            };
            let mut strokes = Vec::with_capacity(pair_count);
            for si in 0..pair_count {
                strokes.push(interpolate_stroke(&src_a.strokes[si], &src_b.strokes[si], t));
            }
            let d_idx = self.drawings.len();
            self.drawings.push(Drawing { strokes });
            let mut fr = GreasePencilFrame::new(d_idx);
            fr.keyframe_type = KeyframeType::Breakdown;
            self.layer_mut(layer_name)?.frames.insert(f, fr);
            created += 1;
        }
        Ok(created)
    }

    /// Delete a layer transform keyframe at `frame_number`. Returns `true` if one existed.
    pub fn remove_layer_transform_key(
        &mut self,
        layer_name: &str,
        frame_number: i32,
    ) -> GpResult<bool> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let layer = self.layer_mut(layer_name)?;
        Ok(layer.transform_keys.remove(&frame_number).is_some())
    }

    /// Move `layer_name`'s rotation/scale pivot to `new_pivot` (in local coordinates)
    /// while compensating `translation` so the visual drawing does NOT jump on `frame_number`.
    pub fn set_layer_pivot(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        new_pivot: [f32; 3],
    ) -> GpResult<()> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let layer = self.layer_mut(layer_name)?;
        let old_mat = layer.local_transform_at(frame_number);
        let p_vec = Vec3::from_array(new_pivot);
        let old_world_of_p = old_mat.transform_point3(p_vec);
        layer.pivot = new_pivot;
        let new_mat = layer.local_transform_at(frame_number);
        let new_world_of_p = new_mat.transform_point3(p_vec);
        let delta = old_world_of_p - new_world_of_p;
        if delta.length_squared() > 1e-10 {
            layer.translation[0] += delta.x;
            layer.translation[1] += delta.y;
            layer.translation[2] += delta.z;
            for k in layer.transform_keys.values_mut() {
                k.translation[0] += delta.x;
                k.translation[1] += delta.y;
                k.translation[2] += delta.z;
            }
            if let Some((_, ref mut ut, _, _)) = layer.unkeyed_transform {
                ut[0] += delta.x;
                ut[1] += delta.y;
                ut[2] += delta.z;
            }
        }
        Ok(())
    }

    /// Center `layer_name`'s rotation/scale pivot onto the bounding-box center of its drawing at `frame_number`.
    pub fn center_layer_pivot(&mut self, layer_name: &str, frame_number: i32) -> GpResult<[f32; 3]> {
        let center = {
            let layer = self.layer(layer_name)?;
            let Some(d_idx) = layer.drawing_index_at(frame_number) else {
                return Ok(layer.pivot);
            };
            let Some((mn, mx)) = self.drawings.get(d_idx).and_then(|d| d.bounds()) else {
                return Ok(layer.pivot);
            };
            ((mn + mx) * 0.5).to_array()
        };
        self.set_layer_pivot(layer_name, frame_number, center)?;
        Ok(center)
    }

    /// Delete a keyframe at `frame_number` from `layer_name`.
    pub fn remove_frame(&mut self, layer_name: &str, frame_number: i32) -> GpResult<()> {
        if self.layer(layer_name)?.locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }
        let removed = self.layer_mut(layer_name)?.frames.remove(&frame_number);
        if removed.is_none() {
            return Err(GpError::FrameNotFound {
                layer: layer_name.to_string(),
                frame: frame_number,
            });
        }
        self.garbage_collect_drawings();
        Ok(())
    }

    /// Get a mutable reference to the drawing active on `layer_name` at `frame_number`.
    /// If `create_if_missing` is true (or `auto_keyframe` is enabled and no keyframe exists
    /// at that exact frame), creates a new keyframe automatically.
    pub fn drawing_for_edit(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        create_if_missing: bool,
    ) -> GpResult<&mut Drawing> {
        let (locked, exact_idx, active_idx) = {
            let l = self.layer(layer_name)?;
            let exact = l
                .frames
                .get(&frame_number)
                .and_then(|f| usize::try_from(f.drawing_index).ok());
            let active = l.drawing_index_at(frame_number);
            (l.locked, exact, active)
        };
        if locked {
            return Err(GpError::LayerLocked(layer_name.to_string()));
        }

        let drawing_idx = if let Some(idx) = exact_idx {
            idx
        } else if create_if_missing && (active_idx.is_none() || self.auto_keyframe) {
            if let Some(prev_idx) = active_idx {
                // Auto-keyframe: clone the held drawing into a fresh keyframe so previous frames stay intact!
                let cloned = self.drawings[prev_idx].clone();
                let new_idx = self.drawings.len();
                self.drawings.push(cloned);
                self.layer_mut(layer_name)?
                    .frames
                    .insert(frame_number, GreasePencilFrame::new(new_idx));
                new_idx
            } else {
                self.insert_frame(layer_name, frame_number, KeyframeType::Keyframe)?
            }
        } else if let Some(idx) = active_idx {
            idx
        } else {
            return Err(GpError::FrameNotFound {
                layer: layer_name.to_string(),
                frame: frame_number,
            });
        };

        Ok(&mut self.drawings[drawing_idx])
    }

    /// Add a stroke to `layer_name` at `frame_number`, validating material index.
    pub fn add_stroke(
        &mut self,
        layer_name: &str,
        frame_number: i32,
        mut stroke: Stroke,
    ) -> GpResult<usize> {
        if self.materials.is_empty() {
            self.materials.push(GpMaterial::default());
        }
        if stroke.material_index >= self.materials.len() {
            stroke.material_index = 0;
        }
        let drawing = self.drawing_for_edit(layer_name, frame_number, true)?;
        Ok(drawing.add_stroke(stroke))
    }

    /// Add a material and return its index.
    pub fn add_material(&mut self, mat: GpMaterial) -> usize {
        let idx = self.materials.len();
        self.materials.push(mat);
        idx
    }

    /// Duplicate an existing material slot and return the new index.
    pub fn duplicate_material(&mut self, idx: usize) -> Option<usize> {
        let mut mat = self.materials.get(idx)?.clone();
        mat.name = format!("{} Copy", mat.name);
        let new_idx = self.add_material(mat);
        self.active_material = new_idx;
        Some(new_idx)
    }

    /// Remove a material slot (keeps at least 1 material) and remap all stroke `material_index` references.
    pub fn remove_material(&mut self, idx: usize) -> bool {
        if self.materials.len() <= 1 || idx >= self.materials.len() {
            return false;
        }
        self.materials.remove(idx);
        for drawing in &mut self.drawings {
            for stroke in &mut drawing.strokes {
                if stroke.material_index == idx {
                    stroke.material_index = idx.saturating_sub(1).min(self.materials.len() - 1);
                } else if stroke.material_index > idx {
                    stroke.material_index -= 1;
                }
            }
        }
        if self.active_material >= self.materials.len() {
            self.active_material = self.materials.len() - 1;
        } else if self.active_material > idx {
            self.active_material -= 1;
        }
        true
    }

    /// Reclaim drawings with zero keyframe references and remap indices cleanly.
    pub fn garbage_collect_drawings(&mut self) {
        let mut used = vec![false; self.drawings.len()];
        let mut layers = Vec::new();
        self.root_group.collect_layers(true, true, &mut layers);
        for (layer, _, _) in layers {
            for f in layer.frames.values() {
                if let Ok(idx) = usize::try_from(f.drawing_index) {
                    if idx < used.len() {
                        used[idx] = true;
                    }
                }
            }
        }
        if used.iter().all(|&u| u) {
            return;
        }
        let mut remap = vec![-1i32; self.drawings.len()];
        let mut new_drawings = Vec::new();
        for (old_idx, drawing) in self.drawings.drain(..).enumerate() {
            if used[old_idx] {
                remap[old_idx] = new_drawings.len() as i32;
                new_drawings.push(drawing);
            }
        }
        self.drawings = new_drawings;
        remap_group_drawings(&mut self.root_group, &remap);
    }

    /// Evaluate the Grease Pencil scene at `current_frame`, applying non-destructive
    /// modifiers and gathering onion-skinning ghost layers.
    pub fn evaluate(&self, current_frame: i32) -> EvaluatedScene {
        let mut collected = Vec::new();
        self.root_group.collect_layers(true, true, &mut collected);

        let mut layers_out = Vec::new();

        for (layer, visible, onion_enabled) in collected {
            if !visible || layer.opacity <= 0.0 {
                continue;
            }
            let eval_frame = evaluate_time_modifiers(&self.modifiers, &layer.name, current_frame);
            let transform = layer.local_transform_at(eval_frame);

            // 1. Onion skinning ghosts (drawn behind the active frame)
            if self.onion_skinning.enabled && onion_enabled {
                let relative = self.onion_skinning.mode != OnionSkinningMode::Absolute;
                let ghosts = layer.onion_skin_frames(
                    eval_frame,
                    self.onion_skinning.num_frames_before,
                    self.onion_skinning.num_frames_after,
                    relative,
                );
                let max_before = self.onion_skinning.num_frames_before.max(1) as f32;
                let max_after = self.onion_skinning.num_frames_after.max(1) as f32;

                for (ghost_frame, d_idx, delta) in ghosts {
                    if let Some(raw_drawing) = self.drawings.get(d_idx) {
                        let drawing = apply_modifiers(
                            raw_drawing,
                            &self.modifiers,
                            &layer.name,
                            ghost_frame,
                            ghost_frame,
                        );
                        let dist = delta.abs() as f32;
                        let max_d = if delta < 0 { max_before } else { max_after };
                        let fade = if self.onion_skinning.use_fade {
                            1.0 - (dist - 1.0) / (max_d + 0.5)
                        } else {
                            1.0
                        };
                        let tint = if self.onion_skinning.use_custom_colors {
                            Some(if delta < 0 {
                                self.onion_skinning.color_before
                            } else {
                                self.onion_skinning.color_after
                            })
                        } else {
                            None
                        };
                        layers_out.push(EvaluatedLayer {
                            layer_name: layer.name.clone(),
                            opacity: (layer.opacity * self.onion_skinning.opacity * fade)
                                .clamp(0.05, 1.0),
                            blend_mode: layer.blend_mode,
                            transform: layer.local_transform_at(ghost_frame),
                            drawing,
                            onion_tint: tint,
                            is_onion_ghost: true,
                        });
                    }
                }
            }

            // 2. Main active frame drawing
            if let Some((start_frame, frame)) = layer.frame_at(eval_frame) {
                if let Ok(d_idx) = usize::try_from(frame.drawing_index) {
                    if let Some(raw_drawing) = self.drawings.get(d_idx) {
                        let drawing = apply_modifiers(
                            raw_drawing,
                            &self.modifiers,
                            &layer.name,
                            eval_frame,
                            start_frame,
                        );
                        layers_out.push(EvaluatedLayer {
                            layer_name: layer.name.clone(),
                            opacity: layer.opacity.clamp(0.0, 1.0),
                            blend_mode: layer.blend_mode,
                            transform,
                            drawing,
                            onion_tint: None,
                            is_onion_ghost: false,
                        });
                    }
                }
            }
        }

        EvaluatedScene {
            frame: current_frame,
            layers: layers_out,
        }
    }

    /// Compute overall 3D bounds of the evaluated scene at `frame`.
    pub fn bounds_at(&self, frame: i32) -> Option<(Vec3, Vec3)> {
        let eval = self.evaluate(frame);
        let mut out: Option<(Vec3, Vec3)> = None;
        for layer in &eval.layers {
            if layer.is_onion_ghost {
                continue;
            }
            for s in &layer.drawing.strokes {
                for pt in &s.points {
                    let p = layer.transform.transform_point3(pt.pos_vec3());
                    let r = Vec3::splat(pt.radius.max(0.0));
                    out = Some(match out {
                        None => (p - r, p + r),
                        Some((mn, mx)) => (mn.min(p - r), mx.max(p + r)),
                    });
                }
            }
        }
        out
    }
}

fn remap_group_drawings(group: &mut LayerGroup, remap: &[i32]) {
    for child in &mut group.children {
        match child {
            TreeNode::Layer(l) => {
                for f in l.frames.values_mut() {
                    if let Ok(old) = usize::try_from(f.drawing_index) {
                        if let Some(&new_idx) = remap.get(old) {
                            f.drawing_index = new_idx;
                        }
                    }
                }
            }
            TreeNode::Group(g) => remap_group_drawings(g, remap),
        }
    }
}

/// Output of evaluating a `GreasePencil` data-block at a specific frame.
#[derive(Debug, Clone)]
pub struct EvaluatedScene {
    pub frame: i32,
    pub layers: Vec<EvaluatedLayer>,
}

/// One evaluated layer pass (either an active frame or an onion-skinning ghost).
#[derive(Debug, Clone)]
pub struct EvaluatedLayer {
    pub layer_name: String,
    pub opacity: f32,
    pub blend_mode: LayerBlendMode,
    pub transform: Mat4,
    pub drawing: Drawing,
    pub onion_tint: Option<[f32; 3]>,
    pub is_onion_ghost: bool,
}

/// Complete serializable project document combining `GreasePencil` + `Timeline`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpProject {
    pub format_version: u32,
    pub grease_pencil: GreasePencil,
    pub timeline: Timeline,
}

impl Default for GpProject {
    fn default() -> Self {
        Self {
            format_version: 1,
            grease_pencil: GreasePencil::default(),
            timeline: Timeline::default(),
        }
    }
}

/// Snapshot-based Undo/Redo stack for interactive and MCP mutations.
#[derive(Debug, Clone)]
pub struct UndoHistory {
    undo_stack: Vec<(String, GpProject)>,
    redo_stack: Vec<(String, GpProject)>,
    max_entries: usize,
}

impl Default for UndoHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl UndoHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(4),
        }
    }

    pub fn push(&mut self, label: impl Into<String>, snapshot: GpProject) {
        self.redo_stack.clear();
        self.undo_stack.push((label.into(), snapshot));
        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
    }

    pub fn undo(&mut self, current: &mut GpProject) -> Option<String> {
        let (label, prev) = self.undo_stack.pop()?;
        let redo_snap = std::mem::replace(current, prev);
        self.redo_stack.push((label.clone(), redo_snap));
        Some(label)
    }

    pub fn redo(&mut self, current: &mut GpProject) -> Option<String> {
        let (label, next) = self.redo_stack.pop()?;
        let undo_snap = std::mem::replace(current, next);
        self.undo_stack.push((label.clone(), undo_snap));
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

fn sample_stroke_point_at(pts: &[crate::stroke::StrokePoint], u: f32) -> crate::stroke::StrokePoint {
    if pts.len() == 1 {
        return pts[0].clone();
    }
    let scaled = u.clamp(0.0, 1.0) * (pts.len() - 1) as f32;
    let i0 = (scaled.floor() as usize).min(pts.len() - 1);
    let i1 = (i0 + 1).min(pts.len() - 1);
    let f = scaled - i0 as f32;
    let a = &pts[i0];
    let b = &pts[i1];
    let lerp = |x: f32, y: f32| x + (y - x) * f;
    crate::stroke::StrokePoint {
        position: [
            lerp(a.position[0], b.position[0]),
            lerp(a.position[1], b.position[1]),
            lerp(a.position[2], b.position[2]),
        ],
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

fn interpolate_stroke(a: &Stroke, b: &Stroke, t: f32) -> Stroke {
    let mut out = a.clone();
    out.selected = false;
    if a.points.is_empty() || b.points.is_empty() {
        return out;
    }
    let count = a.points.len().max(b.points.len());
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let u = if count > 1 {
            i as f32 / (count - 1) as f32
        } else {
            0.0
        };
        let pa = sample_stroke_point_at(&a.points, u);
        let pb = sample_stroke_point_at(&b.points, u);
        pts.push(crate::stroke::StrokePoint {
            position: [
                lerp(pa.position[0], pb.position[0]),
                lerp(pa.position[1], pb.position[1]),
                lerp(pa.position[2], pb.position[2]),
            ],
            radius: lerp(pa.radius, pb.radius),
            opacity: lerp(pa.opacity, pb.opacity),
            vertex_color: [
                lerp(pa.vertex_color[0], pb.vertex_color[0]),
                lerp(pa.vertex_color[1], pb.vertex_color[1]),
                lerp(pa.vertex_color[2], pb.vertex_color[2]),
                lerp(pa.vertex_color[3], pb.vertex_color[3]),
            ],
            rotation: lerp(pa.rotation, pb.rotation),
            delta_time: lerp(pa.delta_time, pb.delta_time),
        });
    }
    out.points = pts;
    out.fill_opacity = lerp(a.fill_opacity, b.fill_opacity);
    out.hardness = lerp(a.hardness, b.hardness);
    out
}

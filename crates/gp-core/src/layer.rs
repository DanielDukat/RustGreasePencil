// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Grease Pencil v3 Layer Tree, Layers, Layer Groups, Masks, and Keyframe Timeline Map.
//!
//! Faithfully mirrors `GreasePencilLayerTreeNode`, `GreasePencilLayer`,
//! `GreasePencilLayerTreeGroup`, and `GreasePencilFrame` in `DNA_grease_pencil_types.h`
//! and `BKE_grease_pencil.hh`.

use std::collections::BTreeMap;

use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::types::{GroupColorTag, KeyframeType, LayerBlendMode};

/// Mirror of `GreasePencilFrame` in `DNA_grease_pencil_types.h`.
///
/// A `drawing_index` of `-1` represents `GreasePencilFrame::end()`, which marks the
/// exclusive end of the preceding keyframe (no drawing displayed from this frame onward).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GreasePencilFrame {
    /// Index into `GreasePencil::drawings`, or `-1` for an explicit end frame.
    pub drawing_index: i32,
    pub selected: bool,
    pub implicit_hold: bool,
    pub keyframe_type: KeyframeType,
}

impl GreasePencilFrame {
    pub fn new(drawing_index: usize) -> Self {
        Self {
            drawing_index: drawing_index as i32,
            selected: false,
            implicit_hold: true,
            keyframe_type: KeyframeType::Keyframe,
        }
    }

    pub fn end() -> Self {
        Self {
            drawing_index: -1,
            selected: false,
            implicit_hold: false,
            keyframe_type: KeyframeType::Keyframe,
        }
    }

    pub fn is_end(&self) -> bool {
        self.drawing_index < 0
    }
}

/// Mirror of `GreasePencilLayerMask` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerMask {
    pub layer_name: String,
    pub hide: bool,
    pub invert: bool,
}

/// Mirror of `GreasePencilLayer` in `DNA_grease_pencil_types.h` and `bke::greasepencil::Layer`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub selected: bool,
    pub use_onion_skinning: bool,
    pub use_masks: bool,
    pub use_lights: bool,
    pub opacity: f32,
    pub blend_mode: LayerBlendMode,
    pub channel_color: [f32; 3],
    /// Maps scene frame number -> `GreasePencilFrame` (sorted ascending by key).
    #[serde(deserialize_with = "deserialize_frames_map")]
    pub frames: BTreeMap<i32, GreasePencilFrame>,
    pub masks: Vec<LayerMask>,
    /// Local 3D transform (Euler XYZ radians).
    pub translation: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for Layer {
    fn default() -> Self {
        Self::new("Layer")
    }
}

impl Layer {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visible: true,
            locked: false,
            selected: false,
            use_onion_skinning: true,
            use_masks: false,
            use_lights: false,
            opacity: 1.0,
            blend_mode: LayerBlendMode::Regular,
            channel_color: [0.35, 0.55, 0.85],
            frames: BTreeMap::new(),
            masks: Vec::new(),
            translation: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }

    /// Compute the local-to-object 4x4 transformation matrix for this layer.
    pub fn local_transform(&self) -> Mat4 {
        let t = Vec3::from_array(self.translation);
        let r = Quat::from_euler(
            EulerRot::XYZ,
            self.rotation[0],
            self.rotation[1],
            self.rotation[2],
        );
        let s = Vec3::from_array(self.scale);
        Mat4::from_scale_rotation_translation(s, r, t)
    }

    /// Return the active `(start_frame, GreasePencilFrame)` at scene frame `frame_number`,
    /// following Blender GPv3's `Layer::start_frame_at` / `drawing_index_at` rules.
    pub fn frame_at(&self, frame_number: i32) -> Option<(i32, GreasePencilFrame)> {
        let (&start_frame, &frame) = self.frames.range(..=frame_number).next_back()?;
        if frame.is_end() {
            None
        } else {
            Some((start_frame, frame))
        }
    }

    /// Return the drawing index active at `frame_number`, if any.
    pub fn drawing_index_at(&self, frame_number: i32) -> Option<usize> {
        self.frame_at(frame_number)
            .and_then(|(_, f)| usize::try_from(f.drawing_index).ok())
    }

    /// All non-end keyframe start numbers sorted ascending.
    pub fn keyframe_numbers(&self) -> Vec<i32> {
        self.frames
            .iter()
            .filter(|(_, f)| !f.is_end())
            .map(|(&k, _)| k)
            .collect()
    }

    /// Find ghost frames (onion skinning) before and after `current_frame`.
    /// Returns `(frame_number, drawing_index, delta_offset)` where `delta_offset < 0` is before
    /// and `delta_offset > 0` is after.
    pub fn onion_skin_frames(
        &self,
        current_frame: i32,
        num_before: i32,
        num_after: i32,
        relative: bool,
    ) -> Vec<(i32, usize, i32)> {
        let mut result = Vec::new();
        let active_start = self.frame_at(current_frame).map(|(sf, _)| sf);

        if relative {
            // Relative mode: step by keyframes before and after the active keyframe.
            let keys: Vec<(i32, usize)> = self
                .frames
                .iter()
                .filter_map(|(&k, f)| {
                    if f.is_end() {
                        None
                    } else {
                        Some((k, f.drawing_index as usize))
                    }
                })
                .collect();

            let before_keys: Vec<(i32, usize)> = keys
                .iter()
                .copied()
                .filter(|(k, _)| match active_start {
                    Some(sf) => *k < sf,
                    None => *k < current_frame,
                })
                .collect();

            for (i, &(kf, d_idx)) in before_keys
                .iter()
                .rev()
                .take(num_before.max(0) as usize)
                .enumerate()
            {
                result.push((kf, d_idx, -((i as i32) + 1)));
            }

            let after_keys: Vec<(i32, usize)> = keys
                .iter()
                .copied()
                .filter(|(k, _)| match active_start {
                    Some(sf) => *k > sf,
                    None => *k > current_frame,
                })
                .collect();

            for (i, &(kf, d_idx)) in after_keys
                .iter()
                .take(num_after.max(0) as usize)
                .enumerate()
            {
                result.push((kf, d_idx, (i as i32) + 1));
            }
        } else {
            // Absolute mode: check exact frame offsets [current - num_before .. current + num_after].
            let mut seen_starts = Vec::new();
            if let Some(sf) = active_start {
                seen_starts.push(sf);
            }
            for step in 1..=num_before.max(0) {
                let f = current_frame - step;
                if let Some((sf, frame)) = self.frame_at(f) {
                    if !seen_starts.contains(&sf) {
                        seen_starts.push(sf);
                        result.push((sf, frame.drawing_index as usize, -step));
                    }
                }
            }
            for step in 1..=num_after.max(0) {
                let f = current_frame + step;
                if let Some((sf, frame)) = self.frame_at(f) {
                    if !seen_starts.contains(&sf) {
                        seen_starts.push(sf);
                        result.push((sf, frame.drawing_index as usize, step));
                    }
                }
            }
        }

        result
    }
}

/// Mirror of `GreasePencilLayerTreeGroup` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerGroup {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub expanded: bool,
    pub use_onion_skinning: bool,
    pub color_tag: GroupColorTag,
    pub children: Vec<TreeNode>,
}

impl Default for LayerGroup {
    fn default() -> Self {
        Self::new("Root")
    }
}

impl LayerGroup {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visible: true,
            locked: false,
            expanded: true,
            use_onion_skinning: true,
            color_tag: GroupColorTag::None,
            children: Vec::new(),
        }
    }

    /// Collect references to all layers in bottom-to-top render order, along with
    /// inherited group visibility and onion-skinning flags.
    pub fn collect_layers<'a>(&'a self, parent_visible: bool, parent_onion: bool, out: &mut Vec<(&'a Layer, bool, bool)>) {
        let vis = parent_visible && self.visible;
        let onion = parent_onion && self.use_onion_skinning;
        for child in &self.children {
            match child {
                TreeNode::Layer(l) => out.push((l, vis && l.visible, onion && l.use_onion_skinning)),
                TreeNode::Group(g) => g.collect_layers(vis, onion, out),
            }
        }
    }

    /// Find a layer by name recursively.
    pub fn find_layer(&self, name: &str) -> Option<&Layer> {
        for child in &self.children {
            match child {
                TreeNode::Layer(l) if l.name == name => return Some(l),
                TreeNode::Group(g) => {
                    if let Some(found) = g.find_layer(name) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Find a mutable layer by name recursively.
    pub fn find_layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        for child in &mut self.children {
            match child {
                TreeNode::Layer(l) if l.name == name => return Some(l),
                TreeNode::Group(g) => {
                    if let Some(found) = g.find_layer_mut(name) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Find a mutable group by name recursively.
    pub fn find_group_mut(&mut self, name: &str) -> Option<&mut LayerGroup> {
        if self.name == name {
            return Some(self);
        }
        for child in &mut self.children {
            if let TreeNode::Group(g) = child {
                if let Some(found) = g.find_group_mut(name) {
                    return Some(found);
                }
            }
        }
        None
    }

    /// Remove a layer by name recursively. Returns `true` if removed.
    pub fn remove_layer(&mut self, name: &str) -> bool {
        if let Some(pos) = self
            .children
            .iter()
            .position(|c| matches!(c, TreeNode::Layer(l) if l.name == name))
        {
            self.children.remove(pos);
            return true;
        }
        for child in &mut self.children {
            if let TreeNode::Group(g) = child {
                if g.remove_layer(name) {
                    return true;
                }
            }
        }
        false
    }

    /// Move a layer up (+1) or down (-1) within its parent group.
    pub fn move_layer(&mut self, name: &str, delta: isize) -> bool {
        if let Some(pos) = self
            .children
            .iter()
            .position(|c| matches!(c, TreeNode::Layer(l) if l.name == name))
        {
            let target = (pos as isize + delta).clamp(0, (self.children.len() - 1) as isize) as usize;
            if target != pos {
                let node = self.children.remove(pos);
                self.children.insert(target, node);
            }
            return true;
        }
        for child in &mut self.children {
            if let TreeNode::Group(g) = child {
                if g.move_layer(name, delta) {
                    return true;
                }
            }
        }
        false
    }

    /// Collect all layer names in order.
    pub fn layer_names(&self, out: &mut Vec<String>) {
        for child in &self.children {
            match child {
                TreeNode::Layer(l) => out.push(l.name.clone()),
                TreeNode::Group(g) => g.layer_names(out),
            }
        }
    }
}

/// Mirror of `GreasePencilLayerTreeNode` (`GP_LAYER_TREE_LEAF` / `GP_LAYER_TREE_GROUP`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TreeNode {
    Layer(Layer),
    Group(LayerGroup),
}

impl TreeNode {
    pub fn name(&self) -> &str {
        match self {
            TreeNode::Layer(l) => &l.name,
            TreeNode::Group(g) => &g.name,
        }
    }
}

/// Deserialize `BTreeMap<i32, GreasePencilFrame>` safely even inside `#[serde(tag = "kind")]`
/// internally tagged enums where JSON map keys arrive as strings.
fn deserialize_frames_map<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<i32, GreasePencilFrame>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: BTreeMap<String, GreasePencilFrame> = BTreeMap::deserialize(deserializer)?;
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        let frame_num: i32 = k
            .parse()
            .map_err(|e| serde::de::Error::custom(format!("invalid frame key '{k}': {e}")))?;
        out.insert(frame_num, v);
    }
    Ok(out)
}

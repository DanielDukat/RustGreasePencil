// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Grease Pencil Material style (`MaterialGPencilStyle` in `DNA_material_types.h`).

use serde::{Deserialize, Serialize};

/// Mirror of `eMaterialGPencilStyle_Mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeRenderMode {
    #[default]
    Line,
    Dot,
    Square,
}

/// Mirror of `eMaterialGPencilStyle_FillStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillStyle {
    #[default]
    Solid,
    Gradient,
}

/// Mirror of `eMaterialGPencilStyle_GradientType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientType {
    #[default]
    Linear,
    Radial,
}

/// Mirror of `eMaterialGPencilStyle_FollowMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeAlignmentMode {
    #[default]
    Path,
    Object,
    Fixed,
}

/// A Grease Pencil material combining stroke and fill rendering styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpMaterial {
    pub name: String,
    pub show_stroke: bool,
    pub show_fill: bool,
    pub stroke_rgba: [f32; 4],
    pub fill_rgba: [f32; 4],
    /// Secondary fill color for gradients.
    pub mix_rgba: [f32; 4],
    pub mix_factor: f32,
    pub mode: StrokeRenderMode,
    pub fill_style: FillStyle,
    pub gradient_type: GradientType,
    pub alignment_mode: StrokeAlignmentMode,
    pub alignment_rotation: f32,
    pub hide: bool,
    pub locked: bool,
    pub hide_onion_skin: bool,
    pub is_stroke_holdout: bool,
    pub is_fill_holdout: bool,
    pub pass_index: i32,
}

impl Default for GpMaterial {
    fn default() -> Self {
        Self::solid_stroke("Solid Stroke", [0.05, 0.05, 0.07, 1.0])
    }
}

impl GpMaterial {
    pub fn solid_stroke(name: impl Into<String>, stroke_rgba: [f32; 4]) -> Self {
        Self {
            name: name.into(),
            show_stroke: true,
            show_fill: false,
            stroke_rgba,
            fill_rgba: [0.5, 0.5, 0.5, 1.0],
            mix_rgba: [1.0, 1.0, 1.0, 1.0],
            mix_factor: 0.0,
            mode: StrokeRenderMode::Line,
            fill_style: FillStyle::Solid,
            gradient_type: GradientType::Linear,
            alignment_mode: StrokeAlignmentMode::Path,
            alignment_rotation: 0.0,
            hide: false,
            locked: false,
            hide_onion_skin: false,
            is_stroke_holdout: false,
            is_fill_holdout: false,
            pass_index: 0,
        }
    }

    pub fn solid_fill(name: impl Into<String>, fill_rgba: [f32; 4]) -> Self {
        Self {
            show_stroke: false,
            show_fill: true,
            fill_rgba,
            ..Self::solid_stroke(name, [0.05, 0.05, 0.07, 1.0])
        }
    }

    pub fn stroke_and_fill(
        name: impl Into<String>,
        stroke_rgba: [f32; 4],
        fill_rgba: [f32; 4],
    ) -> Self {
        Self {
            show_stroke: true,
            show_fill: true,
            fill_rgba,
            ..Self::solid_stroke(name, stroke_rgba)
        }
    }

    /// Default Blender 2D Animation workspace material set.
    pub fn default_palette() -> Vec<Self> {
        vec![
            Self::solid_stroke("Solid Stroke", [0.06, 0.06, 0.08, 1.0]),
            Self::solid_stroke("Red Ink", [0.85, 0.16, 0.16, 1.0]),
            Self::solid_stroke("Blue Sketch", [0.16, 0.45, 0.90, 1.0]),
            Self::solid_fill("Solid Fill", [0.78, 0.78, 0.80, 1.0]),
            Self::stroke_and_fill(
                "Accent Fill",
                [0.08, 0.08, 0.10, 1.0],
                [0.95, 0.68, 0.22, 1.0],
            ),
            Self::stroke_and_fill(
                "Teal Fill",
                [0.05, 0.25, 0.30, 1.0],
                [0.18, 0.72, 0.72, 1.0],
            ),
        ]
    }
}

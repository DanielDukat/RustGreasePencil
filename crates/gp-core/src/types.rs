// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Core Blender Grease Pencil v3 enumerations, flags, and settings.
//!
//! Faithfully mirrors `source/blender/makesdna/DNA_grease_pencil_types.h`.

use serde::{Deserialize, Serialize};

/// Mirror of `GreasePencilStrokeCapType` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeCapType {
    #[default]
    Round,
    Flat,
}

/// Curve interpolation type (from Blender `CurvesGeometry` / `CurveType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveType {
    #[default]
    Poly,
    CatmullRom,
    Bezier,
}

/// Mirror of `GreasePencilLayerBlendMode` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerBlendMode {
    #[default]
    Regular,
    HardLight,
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// Mirror of `eBezTriple_KeyframeType` used by `GreasePencilFrame.type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyframeType {
    #[default]
    Keyframe,
    Breakdown,
    MovingHold,
    Extreme,
    Jitter,
}

impl KeyframeType {
    /// Blender-accurate UI color for dope sheet keyframe diamonds.
    pub fn ui_color_rgb(self) -> [u8; 3] {
        match self {
            KeyframeType::Keyframe => [232, 232, 232],
            KeyframeType::Breakdown => [71, 191, 255],
            KeyframeType::MovingHold => [160, 152, 145],
            KeyframeType::Extreme => [232, 82, 114],
            KeyframeType::Jitter => [148, 229, 117],
        }
    }
}

/// Mirror of `GroupColorTag` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupColorTag {
    #[default]
    None,
    Color01,
    Color02,
    Color03,
    Color04,
    Color05,
    Color06,
    Color07,
    Color08,
}

/// Mirror of `GreasePencilOnionSkinningMode` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnionSkinningMode {
    Absolute,
    #[default]
    Relative,
    Selected,
}

/// Mirror of `GreasePencilOnionSkinningSettings` in `DNA_grease_pencil_types.h`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnionSkinningSettings {
    pub enabled: bool,
    pub opacity: f32,
    pub mode: OnionSkinningMode,
    pub use_custom_colors: bool,
    pub use_fade: bool,
    pub show_loop: bool,
    pub num_frames_before: i32,
    pub num_frames_after: i32,
    /// Default Blender GPv3 before-ghost green: `{0.145098, 0.419608, 0.137255}`
    pub color_before: [f32; 3],
    /// Default Blender GPv3 after-ghost blue: `{0.125490, 0.082353, 0.529412}`
    pub color_after: [f32; 3],
}

impl Default for OnionSkinningSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            opacity: 0.5,
            mode: OnionSkinningMode::Relative,
            use_custom_colors: true,
            use_fade: true,
            show_loop: false,
            num_frames_before: 1,
            num_frames_after: 1,
            color_before: [0.145098, 0.419608, 0.137255],
            color_after: [0.125490, 0.082353, 0.529412],
        }
    }
}

/// Drawing plane orientation when sketching in 3D space (matches Blender GPv3 ToolSettings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawingPlane {
    /// Front plane (X-Z, Y=0) — Blender's default 2D Animation workspace plane.
    #[default]
    FrontXZ,
    /// Top plane (X-Y, Z=0).
    TopXY,
    /// Side plane (Y-Z, X=0).
    SideYZ,
    /// View-aligned plane passing through the 3D cursor / origin.
    View,
}

/// Stroke depth ordering mode (`GREASE_PENCIL_STROKE_ORDER_3D`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeDepthOrder {
    /// 2D layer + stroke creation order (painter's algorithm).
    #[default]
    Order2D,
    /// True 3D depth buffer sorting.
    Order3D,
}

/// Convert linear RGBA `[f32; 4]` to clamped sRGB `[u8; 4]`.
pub fn rgba_f32_to_u8(c: [f32; 4]) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

/// Mix base color with a vertex/fill tint color using the tint's alpha (exact GPv3 formula).
pub fn mix_gp_color(base: [f32; 4], tint: [f32; 4]) -> [f32; 4] {
    let f = tint[3].clamp(0.0, 1.0);
    [
        base[0] * (1.0 - f) + tint[0] * f,
        base[1] * (1.0 - f) + tint[1] * f,
        base[2] * (1.0 - f) + tint[2] * f,
        base[3],
    ]
}

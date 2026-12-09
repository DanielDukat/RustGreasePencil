// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! `gp-core`: Pure-Rust Grease Pencil v3 core data model, modifier engine,
//! procedural primitives, and file I/O extracted from Blender's GPv3 architecture.

pub mod document;
pub mod io;
pub mod layer;
pub mod material;
pub mod modifiers;
pub mod primitives;
pub mod stroke;
pub mod types;

pub use document::{EvaluatedLayer, EvaluatedScene, GpError, GpProject, GpResult, GreasePencil, Timeline, UndoHistory};
pub use layer::{
    GreasePencilFrame, Layer, LayerGroup, LayerMask, LayerTransformKey, TransformInterpolation,
    TreeNode,
};
pub use material::{FillStyle, GpMaterial, GradientType, StrokeAlignmentMode, StrokeRenderMode};
pub use modifiers::{BuildMode, BuildTransition, GpModifier, GpModifierKind, ModifierInfluence};
pub use stroke::{Drawing, Stroke, StrokePoint};
pub use types::{
    CurveType, DrawingPlane, GroupColorTag, KeyframeType, LayerBlendMode, OnionSkinningMode,
    OnionSkinningSettings, StrokeCapType, StrokeDepthOrder,
};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn test_gpv3_frame_hold_and_end_semantics() {
        let mut gp = GreasePencil::new_default("Test");
        let d1 = gp.insert_frame("Lines", 1, KeyframeType::Keyframe).unwrap();
        let d5 = gp.insert_frame("Lines", 5, KeyframeType::Breakdown).unwrap();
        gp.insert_end_frame("Lines", 10).unwrap();

        let layer = gp.layer("Lines").unwrap();
        assert_eq!(layer.drawing_index_at(0), None);
        assert_eq!(layer.drawing_index_at(1), Some(d1));
        assert_eq!(layer.drawing_index_at(4), Some(d1));
        assert_eq!(layer.drawing_index_at(5), Some(d5));
        assert_eq!(layer.drawing_index_at(9), Some(d5));
        assert_eq!(layer.drawing_index_at(10), None);
        assert_eq!(layer.drawing_index_at(15), None);
    }

    #[test]
    fn test_onion_skinning_relative_and_absolute() {
        let mut gp = GreasePencil::new_default("Onion");
        gp.insert_frame("Lines", 1, KeyframeType::Keyframe).unwrap();
        gp.insert_frame("Lines", 5, KeyframeType::Keyframe).unwrap();
        gp.insert_frame("Lines", 10, KeyframeType::Keyframe).unwrap();
        let layer = gp.layer("Lines").unwrap();

        let rel = layer.onion_skin_frames(5, 1, 1, true);
        assert_eq!(rel.len(), 2);
        assert_eq!(rel[0].0, 1);
        assert_eq!(rel[0].2, -1);
        assert_eq!(rel[1].0, 10);
        assert_eq!(rel[1].2, 1);
    }

    #[test]
    fn test_modifiers_stack_mirror_array_smooth_build() {
        let mut gp = GreasePencil::new_default("Mods");
        let s = primitives::make_ellipse(Vec3::new(1.5, 0.0, 0.0), 0.5, 0.5, 16, DrawingPlane::FrontXZ, 0.03, 0);
        gp.add_stroke("Lines", 1, s).unwrap();

        gp.modifiers.push(GpModifier::new(
            "MirrorX",
            GpModifierKind::Mirror {
                x: true,
                y: false,
                z: false,
                pivot: [0.0, 0.0, 0.0],
            },
        ));
        gp.modifiers.push(GpModifier::new(
            "Smooth",
            GpModifierKind::Smooth {
                factor: 0.5,
                iterations: 2,
                smooth_position: true,
                smooth_thickness: false,
                smooth_opacity: false,
            },
        ));

        let eval = gp.evaluate(1);
        let lines = eval
            .layers
            .iter()
            .find(|l| l.layer_name == "Lines" && !l.is_onion_ghost)
            .unwrap();
        assert_eq!(lines.drawing.strokes.len(), 2);
        assert!(lines.drawing.strokes[1].triangulate_fill().len() >= 10);
    }

    #[test]
    fn test_svg_and_blender_py_export() {
        let mut project = GpProject::default();
        let star = primitives::make_star(Vec3::ZERO, 1.0, 0.45, 5, 0.0, DrawingPlane::FrontXZ, 0.03, 4);
        project.grease_pencil.add_stroke("Lines", 1, star).unwrap();

        let svg = io::export_svg(&project, 1, 800, 600);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<path"));

        let py = io::export_blender_python(&project);
        assert!(py.contains("bpy.data.grease_pencils.new"));
        assert!(py.contains("drawing.add_strokes"));
    }

    #[test]
    fn test_undo_redo_and_gc() {
        let mut project = GpProject::default();
        let mut history = UndoHistory::default();
        history.push("Add stroke", project.clone());
        let line = primitives::make_line(Vec3::ZERO, Vec3::X, 4, 0.02, 0);
        project.grease_pencil.add_stroke("Lines", 1, line).unwrap();
        assert_eq!(project.grease_pencil.evaluate(1).layers.last().unwrap().drawing.strokes.len(), 1);

        assert!(history.undo(&mut project).is_some());
        assert_eq!(project.grease_pencil.evaluate(1).layers.last().unwrap().drawing.strokes.len(), 0);
        assert!(history.redo(&mut project).is_some());
        assert_eq!(project.grease_pencil.evaluate(1).layers.last().unwrap().drawing.strokes.len(), 1);
    }

    #[test]
    fn test_project_json_roundtrip() {
        let mut project = GpProject::default();
        let s = primitives::make_star(Vec3::ZERO, 1.0, 0.4, 5, 0.0, DrawingPlane::FrontXZ, 0.03, 4);
        project.grease_pencil.add_stroke("Lines", 1, s).unwrap();
        let json = serde_json::to_string_pretty(&project).unwrap();
        let decoded: GpProject = serde_json::from_str(&json).unwrap();
        assert_eq!(project, decoded);
    }

    #[test]
    fn test_layer_and_material_editing() {
        let mut gp = GreasePencil::new_default("EditTest");
        let mut s = primitives::make_line(Vec3::ZERO, Vec3::X, 4, 0.03, 2);
        s.selected = true;
        gp.add_stroke("Lines", 1, s).unwrap();

        // Rename & duplicate layer
        let renamed = gp.rename_layer("Lines", "HeroInk").unwrap();
        assert_eq!(renamed, "HeroInk");
        assert_eq!(gp.active_layer, "HeroInk");
        let dup = gp.duplicate_layer("HeroInk").unwrap();
        assert_eq!(gp.active_layer, dup);

        // Move selected strokes between layers
        gp.active_layer = "HeroInk".to_string();
        let moved = gp.move_selected_strokes("HeroInk", "Fills", 1).unwrap();
        assert_eq!(moved, 1);
        assert_eq!(gp.active_layer, "Fills");

        // Duplicate & remove material with stroke index remapping
        let before_mats = gp.materials.len();
        let dup_mat = gp.duplicate_material(1).unwrap();
        assert_eq!(gp.materials.len(), before_mats + 1);
        assert_eq!(gp.active_material, dup_mat);
        assert!(gp.remove_material(1));
        let d_idx = gp.layer("Fills").unwrap().drawing_index_at(1).unwrap();
        assert_eq!(gp.drawings[d_idx].strokes[0].material_index, 1);

        // Layer transform keyframes: Linear, Smooth, Step + JSON round-trip
        gp.insert_layer_transform_key(
            "Fills",
            1,
            LayerTransformKey {
                translation: [0.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                interpolation: TransformInterpolation::Linear,
            },
        )
        .unwrap();
        gp.insert_layer_transform_key(
            "Fills",
            11,
            LayerTransformKey {
                translation: [10.0, 0.0, 5.0],
                rotation: [0.0, std::f32::consts::PI, 0.0],
                scale: [2.0, 2.0, 2.0],
                interpolation: TransformInterpolation::Smooth,
            },
        )
        .unwrap();
        let (t_mid, r_mid, s_mid) = gp.layer("Fills").unwrap().transform_at(6);
        assert!((t_mid[0] - 5.0).abs() < 1e-4);
        assert!((t_mid[2] - 2.5).abs() < 1e-4);
        assert!((r_mid[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!((s_mid[0] - 1.5).abs() < 1e-4);

        // Verify transform keys survive JSON round-trip cleanly
        let json = serde_json::to_string(&gp).unwrap();
        let decoded: GreasePencil = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.layer("Fills").unwrap().transform_keys.len(), 2);

        // Verify stroke sequence interpolation between keyframes
        gp.duplicate_frame("Fills", 1, 11, false).unwrap();
        if let Ok(d) = gp.drawing_for_edit("Fills", 11, false) {
            d.strokes[0].transform(glam::Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)));
        }
        let created = gp.interpolate_drawing_sequence("Fills", 6, false).unwrap();
        assert_eq!(created, 9);
        let mid_idx = gp.layer("Fills").unwrap().drawing_index_at(6).unwrap();
        assert!((gp.drawings[mid_idx].strokes[0].points[0].position[0] - 5.0).abs() < 1e-4);

        // Verify movable pivot preserves visual position when relocated on a rotated layer
        let before_pt = gp.layer("Fills").unwrap().local_transform_at(6).transform_point3(Vec3::new(5.0, 0.0, 0.0));
        gp.set_layer_pivot("Fills", 6, [5.0, 0.0, 0.0]).unwrap();
        let after_pt = gp.layer("Fills").unwrap().local_transform_at(6).transform_point3(Vec3::new(5.0, 0.0, 0.0));
        assert!(before_pt.distance(after_pt) < 1e-3);
    }
}

// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! `gp-render`: Hardware-accelerated `wgpu` Grease Pencil v3 renderer and deterministic
//! CPU anti-aliased PNG rasterizer for headless MCP visual feedback.

pub mod camera;
pub mod export;
pub mod geometry;
pub mod software;
pub mod wgpu_renderer;

pub use camera::ViewportCamera;
pub use export::{
    export_gif, export_png_sequence, export_sprite_sheet, export_video, AnimationExportOptions,
    SpriteSheetAtlas, SpriteSheetFrameRect,
};
pub use geometry::{build_grid_vertices, build_render_scene, DrawBatch, FillVertex, GridVertex, RenderSceneData, StrokeSegmentInstance};
pub use software::{encode_png, render_scene_png, render_scene_rgba};
pub use wgpu_renderer::GpWgpuRenderer;

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use gp_core::{primitives, DrawingPlane, GpProject};

    #[test]
    fn test_software_render_produces_valid_png() {
        let mut project = GpProject::default();
        let circle = primitives::make_ellipse(Vec3::ZERO, 1.5, 1.5, 32, DrawingPlane::FrontXZ, 0.05, 4);
        project.grease_pencil.add_stroke("Lines", 1, circle).unwrap();

        let cam = ViewportCamera::front();
        let png_bytes = render_scene_png(&project, &cam, 1, 320, 240, true).unwrap();
        // Verify PNG magic signature
        assert_eq!(&png_bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(png_bytes.len() > 200);
    }

    #[test]
    fn test_camera_unproject_front_plane() {
        let cam = ViewportCamera::front();
        let pt = cam
            .unproject_to_plane(400.0, 300.0, 800.0, 600.0, DrawingPlane::FrontXZ, Vec3::ZERO)
            .unwrap();
        assert!(pt.length() < 0.01);
    }

    #[test]
    fn test_gif_and_sprite_sheet_export() {
        let mut project = GpProject::default();
        project.timeline.frame_start = 1;
        project.timeline.frame_end = 3;
        project.timeline.fps = 12.0;
        let circle = primitives::make_ellipse(Vec3::ZERO, 1.0, 1.0, 20, DrawingPlane::FrontXZ, 0.05, 4);
        project.grease_pencil.add_stroke("Lines", 1, circle).unwrap();

        let cam = ViewportCamera::front();
        let opts = AnimationExportOptions::from_project(&project, 128, 96, false);
        let tmp = std::env::temp_dir().join("rust_gp_export_test");
        let _ = std::fs::create_dir_all(&tmp);

        let gif_path = tmp.join("test.gif");
        let gif_frames = export_gif(&project, &cam, &gif_path, &opts).unwrap();
        assert_eq!(gif_frames, 3);
        let gif_bytes = std::fs::read(&gif_path).unwrap();
        assert_eq!(&gif_bytes[0..6], b"GIF89a");

        let sheet_path = tmp.join("sheet.png");
        let (sheet_frames, atlas_path) =
            export_sprite_sheet(&project, &cam, &sheet_path, &opts, Some(2)).unwrap();
        assert_eq!(sheet_frames, 3);
        let sheet_bytes = std::fs::read(&sheet_path).unwrap();
        assert_eq!(&sheet_bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let atlas_txt = std::fs::read_to_string(&atlas_path).unwrap();
        assert!(atlas_txt.contains("\"columns\": 2"));
        assert!(atlas_txt.contains("\"rows\": 2"));
    }
}

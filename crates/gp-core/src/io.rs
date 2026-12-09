// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! File I/O: native `.gpencil.json`, SVG export, and Blender 4.3+ GPv3 Python script export.

use std::fmt::Write as _;
use std::path::Path;

use crate::document::{GpProject, GpResult};
use crate::material::GpMaterial;
use crate::types::{mix_gp_color, rgba_f32_to_u8, StrokeCapType};

/// Save a project as pretty-printed JSON (`.gpencil.json`).
pub fn save_project_json(project: &GpProject, path: &Path) -> GpResult<()> {
    let json = serde_json::to_string_pretty(project)?;
    std::fs::write(path, json)?;
    Ok(())
}

/// Load a project from `.gpencil.json`.
pub fn load_project_json(path: &Path) -> GpResult<GpProject> {
    let data = std::fs::read_to_string(path)?;
    let project: GpProject = serde_json::from_str(&data)?;
    Ok(project)
}

/// Export the evaluated scene at `frame` to a clean SVG document (Front X-Z orthographic projection).
pub fn export_svg(project: &GpProject, frame: i32, width: u32, height: u32) -> String {
    let gp = &project.grease_pencil;
    let eval = gp.evaluate(frame);

    // Compute viewBox from bounds or use sensible default [-4..4] x [-3..3]
    let (min_x, max_x, min_z, max_z) = if let Some((mn, mx)) = gp.bounds_at(frame) {
        let pad = ((mx.x - mn.x).max(mx.z - mn.z) * 0.12).max(0.25);
        (mn.x - pad, mx.x + pad, mn.z - pad, mx.z + pad)
    } else {
        (-4.0, 4.0, -3.0, 3.0)
    };
    let world_w = (max_x - min_x).max(0.1);
    let world_h = (max_z - min_z).max(0.1);
    let scale = (width as f32 / world_w).min(height as f32 / world_h);
    let cx = (min_x + max_x) * 0.5;
    let cz = (min_z + max_z) * 0.5;

    let to_svg = |x: f32, z: f32| -> (f32, f32) {
        let sx = (x - cx) * scale + width as f32 * 0.5;
        let sy = (cz - z) * scale + height as f32 * 0.5;
        (sx, sy)
    };

    let bg = rgba_f32_to_u8(gp.background_color);
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"##
    );
    let _ = writeln!(
        svg,
        r##"  <rect width="100%" height="100%" fill="rgb({},{},{})" fill-opacity="{:.3}" />"##,
        bg[0],
        bg[1],
        bg[2],
        gp.background_color[3]
    );

    for layer in &eval.layers {
        if layer.is_onion_ghost {
            continue;
        }
        let _ = writeln!(
            svg,
            r##"  <g id="{}" opacity="{:.3}">"##,
            escape_xml(&layer.layer_name),
            layer.opacity
        );

        for stroke in &layer.drawing.strokes {
            let pts = stroke.evaluated_points();
            if pts.is_empty() {
                continue;
            }
            let mat = gp
                .materials
                .get(stroke.material_index)
                .cloned()
                .unwrap_or_else(GpMaterial::default);
            if mat.hide {
                continue;
            }

            let mut d = String::new();
            for (i, pt) in pts.iter().enumerate() {
                let wp = layer.transform.transform_point3(pt.pos_vec3());
                let (sx, sy) = to_svg(wp.x, wp.z);
                if i == 0 {
                    let _ = write!(d, "M {sx:.2} {sy:.2}");
                } else {
                    let _ = write!(d, " L {sx:.2} {sy:.2}");
                }
            }
            if stroke.cyclic {
                d.push_str(" Z");
            }

            if mat.show_fill && pts.len() >= 3 {
                let fc = mix_gp_color(mat.fill_rgba, stroke.fill_color);
                let u = rgba_f32_to_u8(fc);
                let fill_alpha = (fc[3] * stroke.fill_opacity).clamp(0.0, 1.0);
                let _ = writeln!(
                    svg,
                    r##"    <path d="{d}" fill="rgb({},{},{})" fill-opacity="{fill_alpha:.3}" stroke="none" />"##,
                    u[0], u[1], u[2]
                );
            }

            if mat.show_stroke {
                let avg_r: f32 =
                    pts.iter().map(|p| p.radius).sum::<f32>() / pts.len().max(1) as f32;
                let avg_op: f32 =
                    pts.iter().map(|p| p.opacity).sum::<f32>() / pts.len().max(1) as f32;
                let sc = mix_gp_color(mat.stroke_rgba, pts[0].vertex_color);
                let u = rgba_f32_to_u8(sc);
                let stroke_alpha = (sc[3] * avg_op).clamp(0.0, 1.0);
                let stroke_w = (avg_r * 2.0 * scale).max(0.5);
                let cap = match stroke.start_cap {
                    StrokeCapType::Round => "round",
                    StrokeCapType::Flat => "butt",
                };
                let _ = writeln!(
                    svg,
                    r##"    <path d="{d}" fill="none" stroke="rgb({},{},{})" stroke-opacity="{stroke_alpha:.3}" stroke-width="{stroke_w:.2}" stroke-linecap="{cap}" stroke-linejoin="round" />"##,
                    u[0], u[1], u[2]
                );
            }
        }
        svg.push_str("  </g>\n");
    }

    svg.push_str("</svg>\n");
    svg
}

/// Generate a standalone Blender 4.3+ (Grease Pencil v3) Python script that reconstructs
/// this project directly inside Blender!
pub fn export_blender_python(project: &GpProject) -> String {
    let gp = &project.grease_pencil;
    let mut py = String::new();
    let _ = writeln!(py, "# Generated by RustGreasePencil (Blender 4.3+ GPv3 API)");
    let _ = writeln!(py, "import bpy");
    let _ = writeln!(py, "scene = bpy.context.scene");
    let _ = writeln!(py, "scene.frame_start = {}", project.timeline.frame_start);
    let _ = writeln!(py, "scene.frame_end = {}", project.timeline.frame_end);
    let _ = writeln!(py, "scene.frame_current = {}", project.timeline.current_frame);
    let _ = writeln!(py, "scene.render.fps = {}", project.timeline.fps.round() as i32);
    let _ = writeln!(
        py,
        "gp_data = bpy.data.grease_pencils.new({:?})",
        gp.name
    );
    let _ = writeln!(
        py,
        "gp_obj = bpy.data.objects.new({:?}, gp_data)",
        gp.name
    );
    let _ = writeln!(py, "bpy.context.collection.objects.link(gp_obj)");
    let _ = writeln!(py);

    // Materials
    for (idx, mat) in gp.materials.iter().enumerate() {
        let _ = writeln!(py, "mat_{idx} = bpy.data.materials.new({:?})", mat.name);
        let _ = writeln!(py, "bpy.data.materials.create_gpencil_data(mat_{idx})");
        let _ = writeln!(py, "mat_{idx}.grease_pencil.show_stroke = {}", py_bool(mat.show_stroke));
        let _ = writeln!(py, "mat_{idx}.grease_pencil.show_fill = {}", py_bool(mat.show_fill));
        let _ = writeln!(
            py,
            "mat_{idx}.grease_pencil.color = ({:.4}, {:.4}, {:.4}, {:.4})",
            mat.stroke_rgba[0], mat.stroke_rgba[1], mat.stroke_rgba[2], mat.stroke_rgba[3]
        );
        let _ = writeln!(
            py,
            "mat_{idx}.grease_pencil.fill_color = ({:.4}, {:.4}, {:.4}, {:.4})",
            mat.fill_rgba[0], mat.fill_rgba[1], mat.fill_rgba[2], mat.fill_rgba[3]
        );
        let _ = writeln!(py, "gp_data.materials.append(mat_{idx})");
    }
    let _ = writeln!(py);

    let mut layers = Vec::new();
    gp.root_group.collect_layers(true, true, &mut layers);
    for (l_idx, (layer, _, _)) in layers.iter().enumerate() {
        let _ = writeln!(py, "layer_{l_idx} = gp_data.layers.new({:?})", layer.name);
        let _ = writeln!(py, "layer_{l_idx}.opacity = {:.4}", layer.opacity);
        let _ = writeln!(py, "layer_{l_idx}.hide = {}", py_bool(!layer.visible));
        for (&frame_num, frame) in &layer.frames {
            if frame.is_end() {
                continue;
            }
            let Some(drawing) = gp.drawings.get(frame.drawing_index as usize) else {
                continue;
            };
            let _ = writeln!(py, "frame = layer_{l_idx}.frames.new({frame_num})");
            let _ = writeln!(py, "drawing = frame.drawing");
            if !drawing.strokes.is_empty() {
                let sizes: Vec<String> = drawing
                    .strokes
                    .iter()
                    .map(|s| s.evaluated_points().len().to_string())
                    .collect();
                let _ = writeln!(py, "drawing.add_strokes([{}])", sizes.join(", "));
                for (s_idx, stroke) in drawing.strokes.iter().enumerate() {
                    let pts = stroke.evaluated_points();
                    let _ = writeln!(py, "s = drawing.strokes[{s_idx}]");
                    let _ = writeln!(py, "s.material_index = {}", stroke.material_index);
                    let _ = writeln!(py, "s.cyclic = {}", py_bool(stroke.cyclic));
                    for (p_idx, pt) in pts.iter().enumerate() {
                        let _ = writeln!(
                            py,
                            "s.points[{p_idx}].position = ({:.5}, {:.5}, {:.5}); s.points[{p_idx}].radius = {:.5}; s.points[{p_idx}].opacity = {:.4}",
                            pt.position[0],
                            pt.position[1],
                            pt.position[2],
                            pt.radius,
                            pt.opacity
                        );
                    }
                }
            }
        }
        let _ = writeln!(py);
    }

    py
}

fn py_bool(v: bool) -> &'static str {
    if v { "True" } else { "False" }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

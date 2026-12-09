// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Conversion of evaluated GPv3 scenes into GPU vertices & stroke segment instances.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use gp_core::types::mix_gp_color;
use gp_core::{
    EvaluatedScene, GpMaterial, GreasePencil, LayerBlendMode, StrokeCapType, StrokePoint,
    StrokeRenderMode,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GridVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FillVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

/// One GPU-instanced Grease Pencil stroke segment (rendered as a screen-space extruded quad
/// with SDF tapered capsule & exact GPv3 hardness mask).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct StrokeSegmentInstance {
    /// Segment start position (xyz) + world-space radius (w).
    pub pos0_rad0: [f32; 4],
    /// Segment end position (xyz) + world-space radius (w).
    pub pos1_rad1: [f32; 4],
    /// Effective RGBA at start point.
    pub color0: [f32; 4],
    /// Effective RGBA at end point.
    pub color1: [f32; 4],
    /// `[hardness, cap_flags, mode_flags, is_selected]`
    /// - `cap_flags`: bit 0 = start flat, bit 1 = end flat
    /// - `mode_flags`: 0 = Line, 1 = Dot, 2 = Square
    pub params: [f32; 4],
}

/// A single ordered draw batch (fill triangles followed by stroke segments) so layers
/// and overlapping strokes composite in exact Blender GPv3 2D painter's order.
#[derive(Debug, Clone, Copy)]
pub struct DrawBatch {
    pub fill_start: u32,
    pub fill_count: u32,
    pub stroke_start: u32,
    pub stroke_count: u32,
    pub blend_mode: LayerBlendMode,
}

/// Complete renderable draw list extracted from an `EvaluatedScene`.
#[derive(Debug, Default, Clone)]
pub struct RenderSceneData {
    pub grid_lines: Vec<GridVertex>,
    pub fill_vertices: Vec<FillVertex>,
    pub stroke_segments: Vec<StrokeSegmentInstance>,
    pub batches: Vec<DrawBatch>,
}

/// Build Blender-style 3D floor grid (X-Y plane at Z=0) plus X/Y/Z axis lines.
pub fn build_grid_vertices(extent: i32, step: f32) -> Vec<GridVertex> {
    let mut verts = Vec::new();
    let minor = [0.45, 0.45, 0.48, 0.28];
    let major = [0.35, 0.35, 0.38, 0.45];
    let max_coord = extent as f32 * step;

    for i in -extent..=extent {
        let c = i as f32 * step;
        if i == 0 {
            continue;
        }
        let col = if i % 5 == 0 { major } else { minor };
        // Line parallel to X
        verts.push(GridVertex { position: [-max_coord, c, 0.0], color: col });
        verts.push(GridVertex { position: [max_coord, c, 0.0], color: col });
        // Line parallel to Y
        verts.push(GridVertex { position: [c, -max_coord, 0.0], color: col });
        verts.push(GridVertex { position: [c, max_coord, 0.0], color: col });
    }

    // X axis (red), Y axis (green), Z axis (blue)
    let x_col = [0.85, 0.25, 0.28, 0.85];
    let y_col = [0.28, 0.75, 0.28, 0.85];
    let z_col = [0.28, 0.48, 0.90, 0.70];
    verts.push(GridVertex { position: [-max_coord, 0.0, 0.0], color: x_col });
    verts.push(GridVertex { position: [max_coord, 0.0, 0.0], color: x_col });
    verts.push(GridVertex { position: [0.0, -max_coord, 0.0], color: y_col });
    verts.push(GridVertex { position: [0.0, max_coord, 0.0], color: y_col });
    verts.push(GridVertex { position: [0.0, 0.0, -max_coord * 0.5], color: z_col });
    verts.push(GridVertex { position: [0.0, 0.0, max_coord * 0.5], color: z_col });

    verts
}

/// Extract fills and stroke segments from an evaluated GPv3 scene.
pub fn build_render_scene(
    gp: &GreasePencil,
    eval: &EvaluatedScene,
    show_grid: bool,
) -> RenderSceneData {
    let mut data = RenderSceneData::default();
    if show_grid {
        data.grid_lines = build_grid_vertices(10, 0.5);
    }

    for layer in &eval.layers {
        let layer_op = layer.opacity.clamp(0.0, 1.0);
        if layer_op <= 0.0 {
            continue;
        }

        for stroke in &layer.drawing.strokes {
            let mat = gp
                .materials
                .get(stroke.material_index)
                .cloned()
                .unwrap_or_else(GpMaterial::default);
            if mat.hide || (layer.is_onion_ghost && mat.hide_onion_skin) {
                continue;
            }

            let eval_pts = stroke.evaluated_points();
            if eval_pts.is_empty() {
                continue;
            }

            let world_pts: Vec<(Vec3, &StrokePoint)> = eval_pts
                .iter()
                .map(|p| (layer.transform.transform_point3(p.pos_vec3()), p))
                .collect();

            let batch_fill_start = data.fill_vertices.len() as u32;
            let batch_stroke_start = data.stroke_segments.len() as u32;

            // 1. Fill triangulation
            if mat.show_fill && world_pts.len() >= 3 {
                let tris = gp_core::stroke::triangulate_points(&eval_pts);
                let mut fc = mix_gp_color(mat.fill_rgba, stroke.fill_color);
                if let Some(tint) = layer.onion_tint {
                    fc[0] = tint[0];
                    fc[1] = tint[1];
                    fc[2] = tint[2];
                } else if stroke.selected && !layer.is_onion_ghost {
                    // Subtle Blender-orange selection tint so fill-only strokes highlight clearly
                    fc[0] = fc[0] * 0.72 + 1.0 * 0.28;
                    fc[1] = fc[1] * 0.72 + 0.55 * 0.28;
                    fc[2] = fc[2] * 0.72 + 0.12 * 0.28;
                }
                fc[3] = (fc[3] * stroke.fill_opacity * layer_op).clamp(0.0, 1.0);
                if fc[3] > 0.001 {
                    for [i0, i1, i2] in tris {
                        data.fill_vertices.push(FillVertex {
                            position: world_pts[i0].0.to_array(),
                            color: fc,
                        });
                        data.fill_vertices.push(FillVertex {
                            position: world_pts[i1].0.to_array(),
                            color: fc,
                        });
                        data.fill_vertices.push(FillVertex {
                            position: world_pts[i2].0.to_array(),
                            color: fc,
                        });
                    }
                }
            }

            // 2. Stroke segments
            if mat.show_stroke {
                let mode_f = match mat.mode {
                    StrokeRenderMode::Line => 0.0,
                    StrokeRenderMode::Dot => 1.0,
                    StrokeRenderMode::Square => 2.0,
                };
                let selected_f = if stroke.selected && !layer.is_onion_ghost {
                    1.0
                } else {
                    0.0
                };

                let point_rgba = |pt: &StrokePoint| -> [f32; 4] {
                    let mut c = mix_gp_color(mat.stroke_rgba, pt.vertex_color);
                    if let Some(tint) = layer.onion_tint {
                        c[0] = tint[0];
                        c[1] = tint[1];
                        c[2] = tint[2];
                    }
                    c[3] = (c[3] * pt.opacity * layer_op).clamp(0.0, 1.0);
                    c
                };

                if world_pts.len() == 1 || mat.mode != StrokeRenderMode::Line {
                    for (wp, pt) in &world_pts {
                        let col = point_rgba(pt);
                        if col[3] <= 0.001 {
                            continue;
                        }
                        let dot_mode = if mat.mode == StrokeRenderMode::Square {
                            2.0
                        } else {
                            1.0
                        };
                        data.stroke_segments.push(StrokeSegmentInstance {
                            pos0_rad0: [wp.x, wp.y, wp.z, pt.radius],
                            pos1_rad1: [wp.x, wp.y, wp.z, pt.radius],
                            color0: col,
                            color1: col,
                            params: [stroke.hardness.clamp(0.0, 1.0), 0.0, dot_mode, selected_f],
                        });
                    }
                } else {
                    let seg_count = if stroke.cyclic && world_pts.len() > 2 {
                        world_pts.len()
                    } else {
                        world_pts.len() - 1
                    };
                    for i in 0..seg_count {
                        let (p0, sp0) = world_pts[i];
                        let (p1, sp1) = world_pts[(i + 1) % world_pts.len()];
                        let c0 = point_rgba(sp0);
                        let c1 = point_rgba(sp1);
                        if c0[3] <= 0.001 && c1[3] <= 0.001 {
                            continue;
                        }
                        let mut cap_bits = 0u32;
                        if !stroke.cyclic && i == 0 && stroke.start_cap == StrokeCapType::Flat {
                            cap_bits |= 1;
                        }
                        if !stroke.cyclic
                            && i + 1 == seg_count
                            && stroke.end_cap == StrokeCapType::Flat
                        {
                            cap_bits |= 2;
                        }
                        data.stroke_segments.push(StrokeSegmentInstance {
                            pos0_rad0: [p0.x, p0.y, p0.z, sp0.radius],
                            pos1_rad1: [p1.x, p1.y, p1.z, sp1.radius],
                            color0: c0,
                            color1: c1,
                            params: [
                                stroke.hardness.clamp(0.0, 1.0),
                                cap_bits as f32,
                                mode_f,
                                selected_f,
                            ],
                        });
                    }
                }
            }

            let fill_count = data.fill_vertices.len() as u32 - batch_fill_start;
            let stroke_count = data.stroke_segments.len() as u32 - batch_stroke_start;
            if fill_count > 0 || stroke_count > 0 {
                data.batches.push(DrawBatch {
                    fill_start: batch_fill_start,
                    fill_count,
                    stroke_start: batch_stroke_start,
                    stroke_count,
                    blend_mode: layer.blend_mode,
                });
            }
        }
    }

    data
}

// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Deterministic anti-aliased CPU rasterizer & PNG encoder for headless MCP visual
//! feedback (`render_viewport` / `render_frame`) and image export.
//!
//! Uses the exact same camera projection, evaluated fills, tapered capsule SDF,
//! and GPv3 hardness mask as `shader.wgsl`.

use glam::{Vec2, Vec3};
use gp_core::{GpProject, StrokeCapType};

use crate::camera::ViewportCamera;
use crate::geometry::{build_render_scene, FillVertex, GridVertex, StrokeSegmentInstance};

/// Render the Grease Pencil scene at `frame` into an RGBA8 buffer (`width * height * 4` bytes).
pub fn render_scene_rgba(
    project: &GpProject,
    camera: &ViewportCamera,
    frame: i32,
    width: u32,
    height: u32,
    show_grid: bool,
) -> Vec<u8> {
    let w = width.clamp(16, 4096) as usize;
    let h = height.clamp(16, 4096) as usize;
    let wf = w as f32;
    let hf = h as f32;

    let gp = &project.grease_pencil;
    let bg = gp.background_color;
    let mut fb = vec![[bg[0], bg[1], bg[2], bg[3]]; w * h];

    let eval = gp.evaluate(frame);
    let scene = build_render_scene(gp, &eval, show_grid);

    // 1. Grid lines
    for pair in scene.grid_lines.chunks_exact(2) {
        draw_grid_line(&mut fb, w, h, camera, &pair[0], &pair[1]);
    }

    // 2. Render each stroke batch (fill then stroke outline) in exact GPv3 painter's order
    for batch in &scene.batches {
        if batch.fill_count > 0 {
            let start = batch.fill_start as usize;
            let end = start + batch.fill_count as usize;
            for tri in scene.fill_vertices[start..end].chunks_exact(3) {
                draw_fill_triangle(&mut fb, w, h, camera, &tri[0], &tri[1], &tri[2]);
            }
        }
        if batch.stroke_count > 0 {
            let start = batch.stroke_start as usize;
            let end = start + batch.stroke_count as usize;
            for seg in &scene.stroke_segments[start..end] {
                draw_stroke_segment(&mut fb, w, h, wf, hf, camera, seg);
            }
        }
    }

    // Convert float RGBA framebuffer to u8 RGBA
    let mut out = Vec::with_capacity(w * h * 4);
    for px in fb {
        out.push((px[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((px[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((px[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((px[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    out
}

/// Encode an RGBA8 buffer to PNG bytes in memory.
pub fn encode_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, png::EncodingError> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(buf)
}

/// Convenience: render scene directly to PNG bytes.
pub fn render_scene_png(
    project: &GpProject,
    camera: &ViewportCamera,
    frame: i32,
    width: u32,
    height: u32,
    show_grid: bool,
) -> Result<Vec<u8>, png::EncodingError> {
    let rgba = render_scene_rgba(project, camera, frame, width, height, show_grid);
    encode_png(&rgba, width, height)
}

#[inline]
fn blend_over(dst: &mut [f32; 4], src: [f32; 4]) {
    let a = src[3].clamp(0.0, 1.0);
    if a <= 0.0005 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = src[0] * a + dst[0] * inv;
    dst[1] = src[1] * a + dst[1] * inv;
    dst[2] = src[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn draw_grid_line(
    fb: &mut [[f32; 4]],
    w: usize,
    h: usize,
    camera: &ViewportCamera,
    v0: &GridVertex,
    v1: &GridVertex,
) {
    let Some((p0, _, _)) = camera.project_point(Vec3::from_array(v0.position), w as f32, h as f32)
    else {
        return;
    };
    let Some((p1, _, _)) = camera.project_point(Vec3::from_array(v1.position), w as f32, h as f32)
    else {
        return;
    };
    let seg = p1 - p0;
    let len = seg.length();
    if len < 0.5 || len > (w.max(h) as f32) * 8.0 {
        return;
    }
    let steps = len.ceil() as i32;
    for i in 0..=steps {
        let t = i as f32 / steps.max(1) as f32;
        let p = p0 + seg * t;
        let ix = p.x.round() as isize;
        let iy = p.y.round() as isize;
        if ix >= 0 && ix < w as isize && iy >= 0 && iy < h as isize {
            blend_over(&mut fb[iy as usize * w + ix as usize], v0.color);
        }
    }
}

fn draw_fill_triangle(
    fb: &mut [[f32; 4]],
    w: usize,
    h: usize,
    camera: &ViewportCamera,
    v0: &FillVertex,
    v1: &FillVertex,
    v2: &FillVertex,
) {
    let wf = w as f32;
    let hf = h as f32;
    let Some((a, _, _)) = camera.project_point(Vec3::from_array(v0.position), wf, hf) else {
        return;
    };
    let Some((b, _, _)) = camera.project_point(Vec3::from_array(v1.position), wf, hf) else {
        return;
    };
    let Some((c, _, _)) = camera.project_point(Vec3::from_array(v2.position), wf, hf) else {
        return;
    };

    let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
    let max_x = a.x.max(b.x).max(c.x).ceil().min(wf - 1.0) as usize;
    let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
    let max_y = a.y.max(b.y).max(c.y).ceil().min(hf - 1.0) as usize;
    if min_x > max_x || min_y > max_y {
        return;
    }

    let area = edge_fn(a, b, c);
    if area.abs() < 1e-4 {
        return;
    }
    let sign = area.signum();

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        for x in min_x..=max_x {
            let p = Vec2::new(x as f32 + 0.5, py);
            let w0 = edge_fn(b, c, p) * sign;
            let w1 = edge_fn(c, a, p) * sign;
            let w2 = edge_fn(a, b, p) * sign;
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                blend_over(&mut fb[y * w + x], v0.color);
            }
        }
    }
}

#[inline]
fn edge_fn(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}

fn draw_stroke_segment(
    fb: &mut [[f32; 4]],
    w: usize,
    _h: usize,
    wf: f32,
    hf: f32,
    camera: &ViewportCamera,
    seg: &StrokeSegmentInstance,
) {
    let w0 = Vec3::new(seg.pos0_rad0[0], seg.pos0_rad0[1], seg.pos0_rad0[2]);
    let w1 = Vec3::new(seg.pos1_rad1[0], seg.pos1_rad1[1], seg.pos1_rad1[2]);
    let Some((p0, _, _)) = camera.project_point(w0, wf, hf) else {
        return;
    };
    let Some((p1, _, _)) = camera.project_point(w1, wf, hf) else {
        return;
    };

    let r0 = camera.world_radius_to_pixels(w0, seg.pos0_rad0[3], wf, hf);
    let r1 = camera.world_radius_to_pixels(w1, seg.pos1_rad1[3], wf, hf);
    let pad = r0.max(r1) + 2.0;

    let min_x = (p0.x.min(p1.x) - pad).floor().max(0.0) as usize;
    let max_x = (p0.x.max(p1.x) + pad).ceil().min(wf - 1.0) as usize;
    let min_y = (p0.y.min(p1.y) - pad).floor().max(0.0) as usize;
    let max_y = (p0.y.max(p1.y) + pad).ceil().min(hf - 1.0) as usize;
    if min_x > max_x || min_y > max_y {
        return;
    }

    let hardness = seg.params[0];
    let cap_bits = (seg.params[1] + 0.5) as u32;
    let mode = (seg.params[2] + 0.5) as u32;
    let start_flat = (cap_bits & 1) != 0;
    let end_flat = (cap_bits & 2) != 0;

    let dvec = p1 - p0;
    let len_sq = dvec.length_squared();

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        for x in min_x..=max_x {
            let p = Vec2::new(x as f32 + 0.5, py);
            let (mask, color) = if mode == 1 {
                let d = (p - p0).length();
                (gp_hardness_mask(d / r0, hardness, r0), seg.color0)
            } else if mode == 2 {
                let d = (p - p0).abs();
                let sq = d.x.max(d.y);
                (gp_hardness_mask(sq / r0, hardness, r0), seg.color0)
            } else {
                let t = if len_sq > 1e-4 {
                    (p - p0).dot(dvec) / len_sq
                } else {
                    0.0
                };
                if (start_flat && t < 0.0) || (end_flat && t > 1.0) {
                    continue;
                }
                let tc = t.clamp(0.0, 1.0);
                let closest = p0 + dvec * tc;
                let r = r0 + (r1 - r0) * tc;
                let d = (p - closest).length();
                let col = [
                    seg.color0[0] + (seg.color1[0] - seg.color0[0]) * tc,
                    seg.color0[1] + (seg.color1[1] - seg.color0[1]) * tc,
                    seg.color0[2] + (seg.color1[2] - seg.color0[2]) * tc,
                    seg.color0[3] + (seg.color1[3] - seg.color0[3]) * tc,
                ];
                (gp_hardness_mask(d / r, hardness, r), col)
            };

            if mask > 0.002 {
                blend_over(
                    &mut fb[y * w + x],
                    [color[0], color[1], color[2], color[3] * mask],
                );
            }
        }
    }
}

#[inline]
fn gp_hardness_mask(dist_norm: f32, hardfac: f32, radius_px: f32) -> f32 {
    let inv = (1.0 - dist_norm).clamp(0.0, 1.0);
    if hardfac > 0.995 {
        let edge = 1.25 / radius_px.max(0.75);
        smoothstep(0.0, edge, inv)
    } else {
        let hardness = 1.0 - hardfac;
        let shaped = inv.powf(hardness * 10.0);
        smoothstep(0.0, 1.0, shaped)
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[allow(dead_code)]
fn _cap_ref(_: StrokeCapType) {}

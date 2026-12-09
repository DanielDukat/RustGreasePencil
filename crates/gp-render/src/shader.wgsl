// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

// WGSL Grease Pencil v3 Shader
// Ported from Blender's `source/blender/draw/intern/shaders/draw_grease_pencil_lib.glsl`

struct CameraUniform {
    view_proj: mat4x4<f32>,
    viewport_and_proj: vec4<f32>, // (width, height, proj_y_scale, 0.0)
};

@group(0) @binding(0)
var<uniform> cam: CameraUniform;

// ---- Grid / Fill Pipelines ----

struct BasicVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct BasicVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_basic(in: BasicVertexIn) -> BasicVertexOut {
    var out: BasicVertexOut;
    out.clip_pos = cam.view_proj * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_basic(in: BasicVertexOut) -> @location(0) vec4<f32> {
    return in.color;
}

// ---- Grease Pencil Stroke Pipeline (Instanced Screen-Space Extruded Capsule / Dot / Square) ----

struct StrokeInstanceIn {
    @location(0) pos0_rad0: vec4<f32>,
    @location(1) pos1_rad1: vec4<f32>,
    @location(2) color0: vec4<f32>,
    @location(3) color1: vec4<f32>,
    @location(4) params: vec4<f32>, // (hardness, cap_bits, mode, selected)
};

struct StrokeVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) frag_ss: vec2<f32>,
    @location(1) ss0_r0: vec3<f32>,
    @location(2) ss1_r1: vec3<f32>,
    @location(3) color0: vec4<f32>,
    @location(4) color1: vec4<f32>,
    @location(5) params: vec4<f32>,
};

fn project_ss(clip: vec4<f32>, vp: vec2<f32>) -> vec2<f32> {
    let ndc = clip.xy / clip.w;
    return vec2<f32>((ndc.x * 0.5 + 0.5) * vp.x, (0.5 - ndc.y * 0.5) * vp.y);
}

@vertex
fn vs_stroke(
    @builtin(vertex_index) vid: u32,
    inst: StrokeInstanceIn,
) -> StrokeVertexOut {
    var out: StrokeVertexOut;
    let vp = cam.viewport_and_proj.xy;
    let proj_y = cam.viewport_and_proj.z;

    let clip0 = cam.view_proj * vec4<f32>(inst.pos0_rad0.xyz, 1.0);
    let clip1 = cam.view_proj * vec4<f32>(inst.pos1_rad1.xyz, 1.0);

    // Discard segments behind camera
    if (clip0.w <= 0.001 || clip1.w <= 0.001) {
        out.clip_pos = vec4<f32>(0.0, 0.0, -2.0, 1.0);
        return out;
    }

    let ss0 = project_ss(clip0, vp);
    let ss1 = project_ss(clip1, vp);

    let r0 = max(inst.pos0_rad0.w * proj_y * (vp.y * 0.5) / abs(clip0.w), 0.75);
    let r1 = max(inst.pos1_rad1.w * proj_y * (vp.y * 0.5) / abs(clip1.w), 0.75);

    let delta = ss1 - ss0;
    let seg_len = length(delta);
    var dir = vec2<f32>(1.0, 0.0);
    if (seg_len > 1e-4) {
        dir = delta / seg_len;
    }
    let perp = vec2<f32>(-dir.y, dir.x);

    // Quad corner coordinates: 2 triangles (6 vertices)
    var corner = vec2<f32>(0.0, 0.0);
    switch (vid) {
        case 0u: { corner = vec2<f32>(-1.0, -1.0); }
        case 1u: { corner = vec2<f32>( 1.0, -1.0); }
        case 2u: { corner = vec2<f32>( 1.0,  1.0); }
        case 3u: { corner = vec2<f32>(-1.0, -1.0); }
        case 4u: { corner = vec2<f32>( 1.0,  1.0); }
        default: { corner = vec2<f32>(-1.0,  1.0); }
    }

    let pad = max(r0, r1) + 2.0;
    let base_ss = select(ss1, ss0, corner.x < 0.0);
    let ss_pos = base_ss + dir * (corner.x * pad) + perp * (corner.y * pad);

    let ndc_x = (ss_pos.x / vp.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (ss_pos.y / vp.y) * 2.0;
    let z_ndc = select(clip1.z / clip1.w, clip0.z / clip0.w, corner.x < 0.0);

    out.clip_pos = vec4<f32>(ndc_x, ndc_y, z_ndc, 1.0);
    out.frag_ss = ss_pos;
    out.ss0_r0 = vec3<f32>(ss0, r0);
    out.ss1_r1 = vec3<f32>(ss1, r1);
    out.color0 = inst.color0;
    out.color1 = inst.color1;
    out.params = inst.params;
    return out;
}

// Exact port of `gpencil_stroke_hardess_mask` from `draw_grease_pencil_lib.glsl`.
fn gpencil_stroke_hardness_mask(dist_norm: f32, hardfac: f32, aa_px: f32, radius_px: f32) -> f32 {
    let inv = clamp(1.0 - dist_norm, 0.0, 1.0);
    if (hardfac > 0.995) {
        let edge = aa_px / max(radius_px, 0.75);
        return smoothstep(0.0, edge, inv);
    }
    let hardness = 1.0 - hardfac;
    let shaped = pow(inv, mix(0.0, 10.0, hardness));
    return smoothstep(0.0, 1.0, shaped);
}

@fragment
fn fs_stroke(in: StrokeVertexOut) -> @location(0) vec4<f32> {
    let p = in.frag_ss;
    let p0 = in.ss0_r0.xy;
    let r0 = in.ss0_r0.z;
    let p1 = in.ss1_r1.xy;
    let r1 = in.ss1_r1.z;
    let hardness = in.params.x;
    let cap_bits = u32(in.params.y + 0.5);
    let mode = u32(in.params.z + 0.5);
    let selected = in.params.w;

    var mask: f32 = 0.0;
    var color: vec4<f32> = in.color0;

    if (mode == 1u) {
        // Dot mode
        let d = length(p - p0);
        mask = gpencil_stroke_hardness_mask(d / r0, hardness, 1.25, r0);
    } else if (mode == 2u) {
        // Square mode
        let d = abs(p - p0);
        let sq = max(d.x, d.y);
        mask = gpencil_stroke_hardness_mask(sq / r0, hardness, 1.25, r0);
    } else {
        // Line tapered capsule
        let seg = p1 - p0;
        let len_sq = dot(seg, seg);
        var t: f32 = 0.0;
        if (len_sq > 1e-4) {
            t = dot(p - p0, seg) / len_sq;
        }
        let start_flat = (cap_bits & 1u) != 0u;
        let end_flat = (cap_bits & 2u) != 0u;
        if ((start_flat && t < 0.0) || (end_flat && t > 1.0)) {
            discard;
        }
        let tc = clamp(t, 0.0, 1.0);
        let closest = p0 + seg * tc;
        let r = mix(r0, r1, tc);
        let d = length(p - closest);
        mask = gpencil_stroke_hardness_mask(d / r, hardness, 1.25, r);
        color = mix(in.color0, in.color1, tc);
    }

    if (mask <= 0.002) {
        discard;
    }

    // Highlight selected strokes with Blender orange outline tint
    if (selected > 0.5) {
        color = vec4<f32>(mix(color.rgb, vec3<f32>(1.0, 0.55, 0.12), 0.55), color.a);
    }

    return vec4<f32>(color.rgb, color.a * mask);
}

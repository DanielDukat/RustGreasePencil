// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Temporally-Stabilized Hand-Drawn GTA Grease Pencil Tracer:
//! - 3D Temporal Bilateral Filtering across [f-2..f+2] kills flicker/jitter while keeping
//!   fast motion sharp with zero ghosting!
//! - Classic 2D animation "On Twos" (1 keyframe held 2 frames @ 29.55 fps) removes 30Hz buzz!
//! - Laplacian + Catmull-Rom curve smoothing + calligraphic nib angle pressure + tapered
//!   India-ink brush tips (hardness 0.84) make every line look genuinely hand-drawn!
//! - Full Los Santos / Vice City sunset cel palette + animated GTA HUD!

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::{Path, PathBuf};
use std::time::Instant;

use glam::Vec3;
use gp_core::{
    primitives, CurveType, Drawing, DrawingPlane, GpMaterial, GpProject, GreasePencil,
    KeyframeType, Stroke, StrokePoint,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

const M_GTA_FILL: usize = 6;
const M_GTA_INK: usize = 7;
const M_GTA_DETAIL_INK: usize = 8;
const M_GTA_HIGHLIGHT: usize = 9;

// Slightly cleaner tracing resolution for bold, expressive hand-drawn cel shapes
const TRACE_W: usize = 208;
const TRACE_H: usize = 156;
const WORLD_W: f32 = 6.8;
const WORLD_H: f32 = 5.1;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let input_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"D:\DesktopDump\RustMotionTEST\frames".to_string());

    let mut frame_files: Vec<PathBuf> = std::fs::read_dir(&input_dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("png"))
                .unwrap_or(false)
        })
        .collect();
    frame_files.sort();

    let total = frame_files.len();
    if total == 0 {
        return Err(format!("No PNG frames found in {input_dir}").into());
    }
    println!("Loading & downsampling {total} frames for 3D temporal stabilization...");

    // Step 1: Load & spatially smooth all source frames in parallel (~4s)
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let chunk_size = (total + threads - 1) / threads;
    let raw_frames: Vec<Vec<[f32; 3]>> = std::thread::scope(|s| {
        let handles: Vec<_> = frame_files
            .chunks(chunk_size)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|p| load_downsampled_rgb(p).unwrap_or_else(|_| vec![[0.0; 3]; TRACE_W * TRACE_H]))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("load worker panicked"))
            .collect()
    });
    println!(
        "Loaded {total} frames in {:.2}s. Running 3D temporal bilateral filter & tracing ON TWOS...",
        t0.elapsed().as_secs_f32()
    );

    // Step 2: Trace ON TWOS (keyframes at 0, 2, 4, ... held for 2 frames each -> rock-solid hand-drawn cadence!)
    let key_indices: Vec<usize> = (0..total).step_by(2).collect();
    let k_chunk = (key_indices.len() + threads - 1) / threads;
    let raw_ref = &raw_frames;
    let traced_keys: Vec<(usize, Drawing, Drawing, Drawing)> = std::thread::scope(|s| {
        let handles: Vec<_> = key_indices
            .chunks(k_chunk)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|&idx| {
                            let (rgb, lum) = temporal_bilateral_frame(raw_ref, idx);
                            let (fills, highs, inks) = trace_handdrawn_gta(&rgb, &lum, idx);
                            (idx, fills, highs, inks)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("trace worker panicked"))
            .collect()
    });

    let avg_fills = traced_keys.iter().map(|t| t.1.strokes.len()).sum::<usize>() as f32
        / traced_keys.len().max(1) as f32;
    let avg_inks = traced_keys.iter().map(|t| t.3.strokes.len()).sum::<usize>() as f32
        / traced_keys.len().max(1) as f32;
    println!(
        "Temporally filtered & traced {} keyframes (on twos for {total} frames) in {:.2}s (avg {:.1} cel fills + {:.1} brush strokes)",
        traced_keys.len(),
        t0.elapsed().as_secs_f32(),
        avg_fills,
        avg_inks
    );

    // Step 3: Build GPv3 Project
    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = total as i32;
    project.timeline.current_frame = 1;
    project.timeline.fps = 29.549; // Exact clip.wav sync

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("RustMotionGTA_HandDrawn");
    gp.background_color = [0.99, 0.92, 0.77, 1.0]; // Warm sunlit Los Santos paper
    gp.onion_skinning.enabled = false;

    let add_mat = |gp: &mut GreasePencil, name: &str, s: bool, f: bool, sr: [f32; 4], fr: [f32; 4]| {
        let mut m = GpMaterial::solid_stroke(name, sr);
        m.show_stroke = s;
        m.show_fill = f;
        m.fill_rgba = fr;
        gp.add_material(m)
    };

    // Clean fill-only cel layer (no harsh uniform outline around internal color boundaries!)
    assert_eq!(add_mat(gp, "GtaCelFill", false, true, [0.0; 4], [0.9, 0.7, 0.5, 1.0]), M_GTA_FILL);
    // Primary hand-inked charcoal brush pen
    assert_eq!(add_mat(gp, "GtaBrushInk", true, false, [0.05, 0.04, 0.07, 0.96], [0.0; 4]), M_GTA_INK);
    // Warm sepia-ink secondary contour pen (soft hand-drawn shadow contours!)
    assert_eq!(add_mat(gp, "GtaDetailInk", true, false, [0.14, 0.08, 0.12, 0.80], [0.0; 4]), M_GTA_DETAIL_INK);
    // Warm sunlit specular highlights
    assert_eq!(add_mat(gp, "GtaHighlight", false, true, [0.0; 4], [1.0, 0.96, 0.82, 0.90]), M_GTA_HIGHLIGHT);

    // GTA HUD materials
    let m_panel_black = add_mat(gp, "GtaPanelBlack", true, false, [0.03, 0.03, 0.05, 1.0], [0.0; 4]);
    let m_star_gold = add_mat(gp, "GtaStarGold", true, true, [0.05, 0.04, 0.06, 1.0], [1.0, 0.82, 0.16, 1.0]);
    let m_star_off = add_mat(gp, "GtaStarOff", true, true, [0.05, 0.04, 0.06, 0.85], [0.16, 0.16, 0.20, 0.55]);
    let m_cash_green = add_mat(gp, "GtaCashGreen", true, false, [0.24, 0.82, 0.34, 1.0], [0.0; 4]);
    let m_cash_shadow = add_mat(gp, "GtaCashShadow", true, false, [0.03, 0.03, 0.05, 0.95], [0.0; 4]);
    let m_radar_bg = add_mat(gp, "GtaRadarBg", true, true, [0.04, 0.04, 0.06, 1.0], [0.10, 0.14, 0.18, 0.86]);
    let m_radar_road = add_mat(gp, "GtaRadarRoad", true, false, [0.34, 0.42, 0.48, 0.72], [0.0; 4]);
    let m_health_green = add_mat(gp, "GtaHealthGreen", true, false, [0.22, 0.86, 0.38, 1.0], [0.0; 4]);
    let m_armor_blue = add_mat(gp, "GtaArmorBlue", true, false, [0.26, 0.66, 0.98, 1.0], [0.0; 4]);
    let m_blip_white = add_mat(gp, "GtaBlipWhite", true, true, [0.04, 0.04, 0.06, 1.0], [0.98, 0.98, 1.0, 1.0]);
    let m_blip_red = add_mat(gp, "GtaBlipRed", true, true, [0.04, 0.04, 0.06, 1.0], [0.96, 0.22, 0.24, 1.0]);

    gp.root_group.children.clear();
    gp.drawings.clear();

    for (name, y) in [
        ("GtaFills", 0.06f32),
        ("Highlights", 0.02f32),
        ("HandInk", -0.02f32),
        ("GtaHud", -0.06f32),
    ] {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "HandInk".to_string();

    for (idx, fills, highs, inks) in traced_keys {
        let frame_num = (idx + 1) as i32; // Implicitly held for 2 frames (on twos!)
        let d_f = gp.insert_frame("GtaFills", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_f] = fills;
        let d_h = gp.insert_frame("Highlights", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_h] = highs;
        let d_i = gp.insert_frame("HandInk", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_i] = inks;
    }

    // Animated GTA HUD every 6 frames
    for f in (1..=(total as i32)).step_by(6) {
        let t = (f - 1) as f32 / (total - 1).max(1) as f32;
        let mut hud = Vec::new();
        hud.push(primitives::make_rectangle(
            Vec3::ZERO, 6.72, 5.04, DrawingPlane::FrontXZ, 0.055, m_panel_black,
        ));
        let wanted = if t < 0.22 { 1 } else if t < 0.45 { 2 } else if t < 0.68 { 3 } else if t < 0.85 { 4 } else { 5 };
        let flash_on = ((f / 10) % 2) == 0;
        for s in 0..5 {
            let sx = 1.62 + s as f32 * 0.34;
            let sz = 2.15;
            let active = s < wanted;
            let mat = if active && (wanted < 4 || flash_on || s < wanted - 1) { m_star_gold } else { m_star_off };
            hud.push(primitives::make_star(
                Vec3::new(sx, 0.0, sz), 0.145, 0.062, 5, FRAC_PI_2, DrawingPlane::FrontXZ, 0.018, mat,
            ));
        }
        let cash = 4250 + ((t * 500.0) as i32) * 10;
        let amount = format!("{cash:06}");
        hud.extend(primitives::make_vector_text(&amount, Vec3::new(1.78, 0.0, 1.66), 0.22, DrawingPlane::FrontXZ, 0.032, m_cash_shadow));
        hud.extend(primitives::make_vector_text(&amount, Vec3::new(1.76, 0.0, 1.68), 0.22, DrawingPlane::FrontXZ, 0.018, m_cash_green));
        for (ox, oz, rad, mat) in [(0.02, -0.02, 0.030, m_cash_shadow), (0.0, 0.0, 0.018, m_cash_green)] {
            hud.extend(primitives::make_vector_text("S", Vec3::new(1.54 + ox, 0.0, 1.68 + oz), 0.22, DrawingPlane::FrontXZ, rad, mat));
            hud.push(primitives::make_line(Vec3::new(1.61 + ox, 0.0, 1.64 + oz), Vec3::new(1.61 + ox, 0.0, 1.94 + oz), 2, rad, mat));
        }
        let (rx, rz, rr) = (-2.55f32, -1.78f32, 0.50f32);
        hud.push(primitives::make_ellipse(Vec3::new(rx, 0.0, rz), rr, rr, 28, DrawingPlane::FrontXZ, 0.036, m_radar_bg));
        let (rs, rc) = (t * 1.4).sin_cos();
        let rpt = |lx: f32, lz: f32| Vec3::new(rx + lx * rc - lz * rs, 0.0, rz + lx * rs + lz * rc);
        hud.push(primitives::make_line(rpt(-0.36, -0.10), rpt(0.36, -0.10), 2, 0.020, m_radar_road));
        hud.push(primitives::make_line(rpt(-0.32, 0.18), rpt(0.32, 0.18), 2, 0.016, m_radar_road));
        hud.push(primitives::make_line(rpt(-0.12, -0.36), rpt(-0.12, 0.36), 2, 0.020, m_radar_road));
        hud.push(primitives::make_line(rpt(0.18, -0.32), rpt(0.18, 0.32), 2, 0.016, m_radar_road));
        hud.push(primitives::make_arc(Vec3::new(rx, 0.0, rz), rr + 0.055, rr + 0.055, PI * 0.58, PI * 1.42, 16, DrawingPlane::FrontXZ, 0.034, m_health_green));
        hud.push(primitives::make_arc(Vec3::new(rx, 0.0, rz), rr + 0.055, rr + 0.055, -PI * 0.42, PI * 0.35, 14, DrawingPlane::FrontXZ, 0.034, m_armor_blue));
        let mut arrow = Stroke::new(
            vec![
                StrokePoint::new(rx, 0.0, rz + 0.11, 0.016),
                StrokePoint::new(rx - 0.08, 0.0, rz - 0.08, 0.016),
                StrokePoint::new(rx, 0.0, rz - 0.03, 0.016),
                StrokePoint::new(rx + 0.08, 0.0, rz - 0.08, 0.016),
            ],
            m_blip_white,
        );
        arrow.cyclic = true;
        hud.push(arrow);
        let ba = t * TAU * 0.6 + 0.8;
        hud.push(primitives::make_ellipse(Vec3::new(rx + ba.cos() * 0.28, 0.0, rz + ba.sin() * 0.28), 0.055, 0.055, 10, DrawingPlane::FrontXZ, 0.014, m_blip_red));
        let idx = gp.insert_frame("GtaHud", f, KeyframeType::Keyframe)?;
        gp.drawings[idx] = Drawing { strokes: hud };
    }

    let out_dir = Path::new("examples");
    let json_path = out_dir.join("rustmotion_gta_handdrawn.gpencil.json");
    std::fs::write(&json_path, serde_json::to_string(&project)?)?;
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f32()
    );

    // Export full 1,046-frame MP4 @ 29.549 fps (800x600)
    let mut cam = ViewportCamera::front();
    cam.distance = 6.7;
    let mp4_path = out_dir.join("rustmotion_gta_handdrawn_video.mp4");
    let opts = AnimationExportOptions::from_project(&project, 800, 600, false);
    println!("Rendering {total}-frame smooth hand-drawn GTA MP4...");
    let t_vid = Instant::now();
    export_video(&project, &cam, &mp4_path, &opts)?;
    println!(
        "Exported hand-drawn GTA video ({:.2} MB) in {:.2}s!",
        std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0),
        t_vid.elapsed().as_secs_f32()
    );

    // Save 2x2 visual preview sheet (frames 50, 300, 600, 900)
    let picks = [50i32, 300, 600, 900];
    let pw = 400u32;
    let ph = 300u32;
    let mut sheet = vec![20u8; (pw * 2 * ph * 2 * 4) as usize];
    for (i, &f) in picks.iter().enumerate() {
        let col = (i as u32) % 2;
        let row = (i as u32) / 2;
        let rgba = render_scene_rgba(&project, &cam, f, pw, ph, false);
        for y in 0..ph {
            let s_off = (y * pw * 4) as usize;
            let d_off = (((row * ph + y) * (pw * 2) + col * pw) * 4) as usize;
            sheet[d_off..d_off + (pw * 4) as usize]
                .copy_from_slice(&rgba[s_off..s_off + (pw * 4) as usize]);
        }
    }
    let preview_path = out_dir.join("rustmotion_gta_handdrawn_preview.png");
    std::fs::write(&preview_path, encode_png(&sheet, pw * 2, ph * 2)?)?;
    println!("Saved 2x2 preview to {}", preview_path.display());
    Ok(())
}

// ============================================================================
// 3D TEMPORAL BILATERAL STABILIZER (Eliminates frame-to-frame jitter!)
// ============================================================================

fn load_downsampled_rgb(path: &Path) -> Result<Vec<[f32; 3]>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let sw = info.width as usize;
    let sh = info.height as usize;
    let bytes = &buf[..info.buffer_size()];
    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        _ => return Err("unsupported color type".into()),
    };

    let mut rgb = vec![[0.0f32; 3]; TRACE_W * TRACE_H];
    for ty in 0..TRACE_H {
        let y0 = ty * sh / TRACE_H;
        let y1 = ((ty + 1) * sh / TRACE_H).max(y0 + 1).min(sh);
        for tx in 0..TRACE_W {
            let x0 = tx * sw / TRACE_W;
            let x1 = ((tx + 1) * sw / TRACE_W).max(x0 + 1).min(sw);
            let mut acc = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let off = (sy * sw + sx) * bpp;
                    let (r, g, b) = match bpp {
                        3 | 4 => (
                            bytes[off] as f32 / 255.0,
                            bytes[off + 1] as f32 / 255.0,
                            bytes[off + 2] as f32 / 255.0,
                        ),
                        _ => {
                            let v = bytes[off] as f32 / 255.0;
                            (v, v, v)
                        }
                    };
                    acc[0] += r;
                    acc[1] += g;
                    acc[2] += b;
                    cnt += 1.0;
                }
            }
            rgb[ty * TRACE_W + tx] = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt];
        }
    }
    Ok(rgb)
}

/// Motion-adaptive 3D temporal bilateral filter across [idx-2 .. idx+2] followed by
/// strong spatial bilateral smoothing -> rock-solid cel boundaries with zero motion ghosting!
fn temporal_bilateral_frame(frames: &[Vec<[f32; 3]>], idx: usize) -> (Vec<[f32; 3]>, Vec<f32>) {
    let n = frames.len();
    let center = &frames[idx];
    let mut temp = vec![[0.0f32; 3]; TRACE_W * TRACE_H];

    // Range sigma = 0.13: static/slightly-noisy pixels average across 5 frames (eliminating flicker!),
    // while moving edges with large color difference get near-zero temporal weight (zero ghosting!).
    let sigma_t = 0.13f32;
    let inv_2st2 = 1.0 / (2.0 * sigma_t * sigma_t);
    let offsets: [(isize, f32); 5] = [(-2, 0.45), (-1, 0.80), (0, 1.0), (1, 0.80), (2, 0.45)];

    for p in 0..(TRACE_W * TRACE_H) {
        let c0 = center[p];
        let mut acc = [0.0f32; 3];
        let mut wsum = 0.0f32;
        for &(dt, tw) in &offsets {
            let fi = (idx as isize + dt).clamp(0, (n - 1) as isize) as usize;
            let cf = frames[fi][p];
            let dr = cf[0] - c0[0];
            let dg = cf[1] - c0[1];
            let db = cf[2] - c0[2];
            let d2 = dr * dr + dg * dg + db * db;
            let w = tw * (-d2 * inv_2st2).exp();
            acc[0] += cf[0] * w;
            acc[1] += cf[1] * w;
            acc[2] += cf[2] * w;
            wsum += w;
        }
        temp[p] = [acc[0] / wsum, acc[1] / wsum, acc[2] / wsum];
    }

    // 2 passes of edge-preserving spatial bilateral smoothing (crisp facial & architectural detail!)
    let mut smooth = temp;
    for _ in 0..2 {
        smooth = bilateral_3x3(&smooth, TRACE_W, TRACE_H, 0.13);
    }

    let lum: Vec<f32> = smooth
        .iter()
        .map(|c| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2])
        .collect();
    (smooth, lum)
}

fn bilateral_3x3(src: &[[f32; 3]], w: usize, h: usize, sigma_r: f32) -> Vec<[f32; 3]> {
    let mut dst = vec![[0.0f32; 3]; w * h];
    let inv_2sr2 = 1.0 / (2.0 * sigma_r * sigma_r);
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            let center = src[y * w + x];
            let mut sum = [0.0f32; 3];
            let mut wsum = 0.0f32;
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let c = src[ny * w + nx];
                    let dr = c[0] - center[0];
                    let dg = c[1] - center[1];
                    let db = c[2] - center[2];
                    let dist2 = dr * dr + dg * dg + db * db;
                    let spatial = if nx == x && ny == y { 1.0 } else { 0.70 };
                    let weight = spatial * (-dist2 * inv_2sr2).exp();
                    sum[0] += c[0] * weight;
                    sum[1] += c[1] * weight;
                    sum[2] += c[2] * weight;
                    wsum += weight;
                }
            }
            dst[y * w + x] = [sum[0] / wsum, sum[1] / wsum, sum[2] / wsum];
        }
    }
    dst
}

#[inline]
fn grid_to_world(gx: f32, gz: f32) -> [f32; 3] {
    let wx = (gx / (TRACE_W as f32 - 1.0) - 0.5) * WORLD_W;
    let wz = (0.5 - gz / (TRACE_H as f32 - 1.0)) * WORLD_H;
    [wx, 0.0, wz]
}

// ============================================================================
// HAND-DRAWN GTA CEL + CALLIGRAPHIC BRUSH TRACER
// ============================================================================

fn trace_handdrawn_gta(rgb: &[[f32; 3]], lum: &[f32], frame_idx: usize) -> (Drawing, Drawing, Drawing) {
    let mut fills = Drawing::new();
    let mut highs = Drawing::new();
    let mut inks = Drawing::new();

    // 4 clean GTA cel bands — sharp enough to preserve eyes, lips, and kitchen geometry,
    // while temporal filtering + on-twos keeps them rock-solid!
    let bands: &[(f32, f32, f32, [f32; 3], bool)] = &[
        (0.76, 1.35, 30.0, [0.99, 0.92, 0.77], false),
        (0.48, 1.40, 26.0, [0.94, 0.73, 0.44], true),
        (0.24, 1.25, 22.0, [0.76, 0.42, 0.31], true),
        (0.11, 1.00, 18.0, [0.36, 0.19, 0.26], false),
    ];

    for &(thresh, sat_boost, min_area, parent_col, draw_contour_ink) in bands {
        let mask: Vec<bool> = lum.iter().map(|&v| v < thresh).collect();
        let loops = marching_squares_loops(&mask, TRACE_W, TRACE_H);

        let mut outers: Vec<(f32, Vec<(f32, f32)>)> = Vec::new();
        let mut holes: Vec<(f32, Vec<(f32, f32)>)> = Vec::new();

        for raw_loop in loops {
            let signed_a = polygon_area(&raw_loop);
            let abs_a = signed_a.abs();
            if abs_a < min_area {
                continue;
            }
            if signed_a > 0.0 {
                outers.push((abs_a, raw_loop));
            } else {
                holes.push((abs_a, raw_loop));
            }
        }
        outers.sort_by(|a, b| b.0.total_cmp(&a.0));
        holes.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (area, raw_loop) in outers {
            let simp = rdp_closed_safe(&raw_loop, 1.35);
            if simp.len() < 3 {
                continue;
            }
            // Gentle 1-pass Laplacian keeps eyes, lips, and kitchen windows crisp without pixel stairstepping!
            let smooth_loop = laplacian_smooth_closed(&simp, 1, 0.28);
            let raw_col = sample_toon_color(rgb, lum, &smooth_loop, thresh, sat_boost);
            let col = map_to_gta_palette(raw_col);

            let pts: Vec<StrokePoint> = smooth_loop
                .iter()
                .map(|&(px, py)| {
                    let wp = grid_to_world(px, py);
                    StrokePoint::new(wp[0], wp[1], wp[2], 0.01)
                })
                .collect();
            let mut fill_s = Stroke::new(pts, M_GTA_FILL);
            fill_s.cyclic = true;
            fill_s.fill_color = [col[0], col[1], col[2], 1.0];
            fill_s.fill_opacity = 1.0;
            fills.add_stroke(fill_s);

            // Hand-drawn calligraphic ink contour along interior shadow silhouettes
            if draw_contour_ink && area > 80.0 {
                for seg in split_off_image_borders(&smooth_loop) {
                    if seg.len() >= 3 {
                        let ink_smooth = laplacian_smooth_open(&seg, 1, 0.35);
                        inks.add_stroke(make_hand_ink_stroke(
                            &ink_smooth,
                            M_GTA_DETAIL_INK,
                            0.012,
                            0.022,
                            frame_idx,
                        ));
                    }
                }
            }
        }

        for (_, raw_hole) in holes {
            let simp = rdp_closed_safe(&raw_hole, 1.30);
            if simp.len() < 3 {
                continue;
            }
            let smooth_hole = laplacian_smooth_closed(&simp, 1, 0.28);
            let raw_col = sample_hole_color(rgb, lum, &smooth_hole, thresh, parent_col);
            let col = map_to_gta_palette(raw_col);

            let pts: Vec<StrokePoint> = smooth_hole
                .iter()
                .map(|&(px, py)| {
                    let wp = grid_to_world(px, py);
                    StrokePoint::new(wp[0], wp[1], wp[2], 0.01)
                })
                .collect();
            let mut stroke = Stroke::new(pts, M_GTA_FILL);
            stroke.cyclic = true;
            stroke.fill_color = [col[0], col[1], col[2], 1.0];
            stroke.fill_opacity = 1.0;
            fills.add_stroke(stroke);
        }
    }

    // Specular highlights (smooth rounded cel gleams)
    let hi_mask: Vec<bool> = lum.iter().map(|&v| v > 0.90).collect();
    for raw_loop in marching_squares_loops(&hi_mask, TRACE_W, TRACE_H) {
        let signed_a = polygon_area(&raw_loop);
        if signed_a <= 18.0 || signed_a > (TRACE_W * TRACE_H) as f32 * 0.25 {
            continue;
        }
        let simp = rdp_closed_safe(&raw_loop, 1.8);
        if simp.len() < 3 {
            continue;
        }
        let smooth = laplacian_smooth_closed(&simp, 2, 0.40);
        let pts: Vec<StrokePoint> = smooth
            .iter()
            .map(|&(px, py)| {
                let wp = grid_to_world(px, py);
                StrokePoint::new(wp[0], wp[1], wp[2], 0.01)
            })
            .collect();
        let mut s = Stroke::new(pts, M_GTA_HIGHLIGHT);
        s.cyclic = true;
        s.curve_type = CurveType::CatmullRom;
        s.resolution = 3;
        s.fill_color = [1.0, 0.96, 0.82, 1.0];
        s.fill_opacity = 0.88;
        highs.add_stroke(s);
    }

    // Bold Hand-Inked Calligraphic Brush Lines (long clean Canny chains, smoothed & tapered!)
    let ink_chains = extract_canny_ink_chains(lum, TRACE_W, TRACE_H, 0.125, 0.058);
    for chain in ink_chains {
        if chain.len() < 6 {
            continue;
        }
        let raw_2d: Vec<(f32, f32)> = chain.iter().map(|&(x, y, _)| (x, y)).collect();
        let simp = rdp_2d(&raw_2d, 1.25);
        if simp.len() < 2 {
            continue;
        }
        let smooth = laplacian_smooth_open(&simp, 1, 0.35);
        inks.add_stroke(make_hand_ink_stroke(
            &smooth,
            M_GTA_INK,
            0.015,
            0.036,
            frame_idx,
        ));
    }

    (fills, highs, inks)
}

/// Build an organic, hand-drawn India-ink brush stroke from a 2D polyline:
/// - Modulates line weight by calligraphic nib angle (diagonal strokes bold, horizontal return strokes fine!)
/// - Smoothly tapers both start and end tips like a real brush pen lifting off paper
/// - Adds subtle gentle low-frequency hand pressure swell (no noisy high-frequency jitter!)
/// - Uses soft ink edge hardness (`0.84`) + Catmull-Rom curve interpolation
fn make_hand_ink_stroke(
    pts: &[(f32, f32)],
    material_index: usize,
    min_r: f32,
    max_r: f32,
    _frame_idx: usize,
) -> Stroke {
    let n = pts.len();
    // Calligraphic brush nib axis (~45 deg diagonal, classic comic inker grip!)
    let nib_x = 0.7071f32;
    let nib_y = 0.7071f32;

    let mut sp = Vec::with_capacity(n);
    for i in 0..n {
        let (px, py) = pts[i];
        let wp = grid_to_world(px, py);

        // Local stroke tangent
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(n - 1)];
        let tx = next.0 - prev.0;
        let ty = next.1 - prev.1;
        let tlen = tx.hypot(ty).max(1e-4);
        let nx = tx / tlen;
        let ny = ty / tlen;

        // Calligraphic nib width: thick perpendicular to nib, thin along nib!
        let cross_nib = (nx * nib_y - ny * nib_x).abs();
        let nib_factor = 0.55 + 0.65 * cross_nib;

        // Smooth tip taper at both ends like a hand-lifted brush stroke
        let u = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
        let taper = (u * PI).sin().powf(0.45).max(0.28);

        // Gentle organic brush-pressure swell along the stroke
        let swell = 0.90 + 0.16 * (u * PI * 2.5 + px * 0.08).sin();

        let radius = (min_r + (max_r - min_r) * (nib_factor * swell).clamp(0.0, 1.25)) * taper;
        let opacity = (0.86 + 0.14 * taper).clamp(0.70, 1.0);
        sp.push(StrokePoint::new(wp[0], wp[1], wp[2], radius).with_opacity(opacity));
    }

    let mut s = Stroke::new(sp, material_index);
    s.curve_type = if n >= 3 { CurveType::CatmullRom } else { CurveType::Poly };
    s.resolution = 4;
    s.hardness = 0.84; // Slightly soft organic ink-on-paper edge instead of sterile digital razor edge!
    s
}

/// Split a closed contour so segments lying right on the outer image frame border are skipped
/// (we already draw a crisp comic border, so internal contours look cleanly hand-inked!).
fn split_off_image_borders(loop_pts: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    let is_border = |p: (f32, f32)| -> bool {
        p.0 <= 1.5 || p.1 <= 1.5 || p.0 >= (TRACE_W as f32 - 2.5) || p.1 >= (TRACE_H as f32 - 2.5)
    };
    let mut runs = Vec::new();
    let mut cur = Vec::new();
    for &p in loop_pts {
        if is_border(p) {
            if cur.len() >= 3 {
                runs.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        } else {
            cur.push(p);
        }
    }
    if cur.len() >= 3 {
        runs.push(cur);
    }
    runs
}

/// Laplacian curve smoothing for closed contours (pins border points so frame edges stay square!).
fn laplacian_smooth_closed(pts: &[(f32, f32)], iters: usize, factor: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 4 {
        return pts.to_vec();
    }
    let is_border = |p: (f32, f32)| -> bool {
        p.0 <= 1.2 || p.1 <= 1.2 || p.0 >= (TRACE_W as f32 - 2.2) || p.1 >= (TRACE_H as f32 - 2.2)
    };
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        let prev = cur.clone();
        for i in 0..n {
            if is_border(prev[i]) {
                continue;
            }
            let a = prev[(i + n - 1) % n];
            let b = prev[i];
            let c = prev[(i + 1) % n];
            let mx = (a.0 + c.0) * 0.5;
            let my = (a.1 + c.1) * 0.5;
            cur[i] = (b.0 + (mx - b.0) * factor, b.1 + (my - b.1) * factor);
        }
    }
    cur
}

/// Laplacian curve smoothing for open ink strokes (pins start & end tips).
fn laplacian_smooth_open(pts: &[(f32, f32)], iters: usize, factor: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        let prev = cur.clone();
        for i in 1..(n - 1) {
            let a = prev[i - 1];
            let b = prev[i];
            let c = prev[i + 1];
            let mx = (a.0 + c.0) * 0.5;
            let my = (a.1 + c.1) * 0.5;
            cur[i] = (b.0 + (mx - b.0) * factor, b.1 + (my - b.1) * factor);
        }
    }
    cur
}

fn map_to_gta_palette(rgb: [f32; 3]) -> [f32; 3] {
    let lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]).clamp(0.0, 1.0);
    let avg = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let chroma = [rgb[0] - avg, rgb[1] - avg, rgb[2] - avg];

    let ramp = if lum < 0.14 {
        lerp3([0.05, 0.04, 0.08], [0.16, 0.12, 0.22], lum / 0.14)
    } else if lum < 0.34 {
        lerp3([0.16, 0.12, 0.22], [0.58, 0.26, 0.30], (lum - 0.14) / 0.20)
    } else if lum < 0.58 {
        lerp3([0.58, 0.26, 0.30], [0.89, 0.52, 0.32], (lum - 0.34) / 0.24)
    } else if lum < 0.80 {
        lerp3([0.89, 0.52, 0.32], [0.97, 0.78, 0.46], (lum - 0.58) / 0.22)
    } else {
        lerp3([0.97, 0.78, 0.46], [1.0, 0.94, 0.76], ((lum - 0.80) / 0.20).min(1.0))
    };

    [
        (ramp[0] + chroma[0] * 1.45).clamp(0.04, 1.0),
        (ramp[1] + chroma[1] * 1.35).clamp(0.03, 0.98),
        (ramp[2] + chroma[2] * 1.65).clamp(0.05, 1.0),
    ]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn sample_toon_color(rgb: &[[f32; 3]], lum: &[f32], contour: &[(f32, f32)], thresh: f32, sat_boost: f32) -> [f32; 3] {
    if thresh <= 0.12 {
        return [0.06, 0.06, 0.10];
    }
    let mut acc = [0.0f32; 3];
    let mut cnt = 0.0f32;
    let step = (contour.len() / 20).max(1);
    for &(px, py) in contour.iter().step_by(step) {
        let cx = px.round().clamp(1.0, (TRACE_W - 2) as f32) as usize;
        let cy = py.round().clamp(1.0, (TRACE_H - 2) as f32) as usize;
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                let idx = ((cy as isize + dy) as usize) * TRACE_W + ((cx as isize + dx) as usize);
                if lum[idx] < thresh && lum[idx] >= thresh - 0.30 {
                    acc[0] += rgb[idx][0];
                    acc[1] += rgb[idx][1];
                    acc[2] += rgb[idx][2];
                    cnt += 1.0;
                }
            }
        }
    }
    let base = if cnt > 0.0 {
        [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt]
    } else {
        let v = (thresh * 0.72).clamp(0.08, 0.88);
        [v, v, v]
    };
    let l = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2];
    let target_l = if thresh > 0.65 { 0.74 } else if thresh > 0.40 { 0.48 } else { 0.24 };
    let scale = if l > 0.02 { (target_l / l).clamp(0.65, 1.45) } else { 1.0 };
    let r = (base[0] * scale).clamp(0.0, 1.0);
    let g = (base[1] * scale).clamp(0.0, 1.0);
    let b = (base[2] * scale).clamp(0.0, 1.0);
    let avg = (r + g + b) / 3.0;
    [
        (avg + (r - avg) * sat_boost).clamp(0.04, 0.96),
        (avg + (g - avg) * sat_boost).clamp(0.04, 0.96),
        (avg + (b - avg) * sat_boost).clamp(0.05, 0.98),
    ]
}

fn sample_hole_color(rgb: &[[f32; 3]], lum: &[f32], contour: &[(f32, f32)], thresh: f32, fallback: [f32; 3]) -> [f32; 3] {
    if thresh > 0.70 {
        return [0.95, 0.94, 0.90];
    }
    let mut acc = [0.0f32; 3];
    let mut cnt = 0.0f32;
    let step = (contour.len() / 16).max(1);
    for &(px, py) in contour.iter().step_by(step) {
        let cx = px.round().clamp(1.0, (TRACE_W - 2) as f32) as usize;
        let cy = py.round().clamp(1.0, (TRACE_H - 2) as f32) as usize;
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                let idx = ((cy as isize + dy) as usize) * TRACE_W + ((cx as isize + dx) as usize);
                if lum[idx] >= thresh {
                    acc[0] += rgb[idx][0];
                    acc[1] += rgb[idx][1];
                    acc[2] += rgb[idx][2];
                    cnt += 1.0;
                }
            }
        }
    }
    if cnt > 0.0 {
        [
            (acc[0] / cnt) * 0.65 + fallback[0] * 0.35,
            (acc[1] / cnt) * 0.65 + fallback[1] * 0.35,
            (acc[2] / cnt) * 0.65 + fallback[2] * 0.35,
        ]
    } else {
        fallback
    }
}

fn marching_squares_loops(mask: &[bool], w: usize, h: usize) -> Vec<Vec<(f32, f32)>> {
    let pw = w + 2;
    let ph = h + 2;
    let at = |x: usize, y: usize| -> bool {
        if x == 0 || y == 0 || x > w || y > h { false } else { mask[(y - 1) * w + (x - 1)] }
    };
    let mut next_map: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut add_seg = |a: (i32, i32), b: (i32, i32)| { next_map.entry(a).or_default().push(b); };

    for y in 0..(ph - 1) {
        for x in 0..(pw - 1) {
            let code = ((at(x, y) as u8) << 3)
                | ((at(x + 1, y) as u8) << 2)
                | ((at(x + 1, y + 1) as u8) << 1)
                | (at(x, y + 1) as u8);
            if code == 0 || code == 15 {
                continue;
            }
            let (x2, y2) = ((x as i32) * 2, (y as i32) * 2);
            let (top, right, bottom, left) = ((x2 + 1, y2), (x2 + 2, y2 + 1), (x2 + 1, y2 + 2), (x2, y2 + 1));
            match code {
                1 => add_seg(left, bottom),
                2 => add_seg(bottom, right),
                3 => add_seg(left, right),
                4 => add_seg(right, top),
                5 => { add_seg(left, top); add_seg(right, bottom); }
                6 => add_seg(bottom, top),
                7 => add_seg(left, top),
                8 => add_seg(top, left),
                9 => add_seg(top, bottom),
                10 => { add_seg(top, right); add_seg(bottom, left); }
                11 => add_seg(top, right),
                12 => add_seg(right, left),
                13 => add_seg(right, bottom),
                14 => add_seg(bottom, left),
                _ => {}
            }
        }
    }

    let mut loops = Vec::new();
    let keys: Vec<(i32, i32)> = next_map.keys().copied().collect();
    for start in keys {
        loop {
            let Some(mut curr) = next_map.get_mut(&start).and_then(|v| v.pop()) else { break };
            let mut chain = vec![start];
            while curr != start {
                chain.push(curr);
                let Some(nxt) = next_map.get_mut(&curr).and_then(|v| v.pop()) else { break };
                curr = nxt;
            }
            if chain.len() >= 4 {
                loops.push(
                    chain
                        .into_iter()
                        .map(|(px, py)| (
                            (px as f32 * 0.5 - 1.0).clamp(0.0, (w - 1) as f32),
                            (py as f32 * 0.5 - 1.0).clamp(0.0, (h - 1) as f32),
                        ))
                        .collect(),
                );
            }
        }
    }
    loops
}

fn polygon_area(pts: &[(f32, f32)]) -> f32 {
    if pts.len() < 3 { return 0.0; }
    let mut a = 0.0f32;
    let n = pts.len();
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

fn rdp_closed_safe(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() <= 5 { return pts.to_vec(); }
    let p0 = pts[0];
    let mut far_idx = pts.len() / 2;
    let mut max_d2 = -1.0f32;
    for (i, &(x, y)) in pts.iter().enumerate() {
        let d2 = (x - p0.0) * (x - p0.0) + (y - p0.1) * (y - p0.1);
        if d2 > max_d2 { max_d2 = d2; far_idx = i; }
    }
    if far_idx == 0 || far_idx == pts.len() - 1 { far_idx = pts.len() / 2; }
    let mut left = rdp_2d(&pts[..=far_idx], eps);
    let mut right_slice = pts[far_idx..].to_vec();
    right_slice.push(pts[0]);
    let mut right = rdp_2d(&right_slice, eps);
    left.pop();
    right.pop();
    left.extend(right);
    left
}

fn rdp_2d(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() <= 2 { return pts.to_vec(); }
    let (ax, ay) = pts[0];
    let (bx, by) = *pts.last().unwrap();
    let (dx, dy) = (bx - ax, by - ay);
    let len_sq = dx * dx + dy * dy;
    let mut max_d = 0.0f32;
    let mut split = 0usize;
    for (i, &(px, py)) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d = if len_sq < 1e-6 {
            (px - ax).hypot(py - ay)
        } else {
            let t = (((px - ax) * dx + (py - ay) * dy) / len_sq).clamp(0.0, 1.0);
            (px - (ax + dx * t)).hypot(py - (ay + dy * t))
        };
        if d > max_d { max_d = d; split = i; }
    }
    if max_d > eps {
        let mut l = rdp_2d(&pts[..=split], eps);
        let r = rdp_2d(&pts[split..], eps);
        l.pop();
        l.extend(r);
        l
    } else {
        vec![pts[0], *pts.last().unwrap()]
    }
}

fn extract_canny_ink_chains(lum: &[f32], w: usize, h: usize, high_t: f32, low_t: f32) -> Vec<Vec<(f32, f32, f32)>> {
    let mut mag = vec![0.0f32; w * h];
    let mut dir = vec![0u8; w * h];
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let p = |dx: isize, dy: isize| lum[((y as isize + dy) as usize) * w + (x as isize + dx) as usize];
            let gx = -p(-1, -1) + p(1, -1) - 2.0 * p(-1, 0) + 2.0 * p(1, 0) - p(-1, 1) + p(1, 1);
            let gy = -p(-1, -1) - 2.0 * p(0, -1) - p(1, -1) + p(-1, 1) + 2.0 * p(0, 1) + p(1, 1);
            mag[y * w + x] = (gx * gx + gy * gy).sqrt() * 0.25;
            let ang = gy.atan2(gx).to_degrees().rem_euclid(180.0);
            dir[y * w + x] = if !(22.5..157.5).contains(&ang) { 0 } else if ang < 67.5 { 1 } else if ang < 112.5 { 2 } else { 3 };
        }
    }
    let mut nms = vec![0.0f32; w * h];
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let m = mag[y * w + x];
            if m < low_t { continue; }
            let (m1, m2) = match dir[y * w + x] {
                0 => (mag[y * w + x - 1], mag[y * w + x + 1]),
                1 => (mag[(y - 1) * w + x - 1], mag[(y + 1) * w + x + 1]),
                2 => (mag[(y - 1) * w + x], mag[(y + 1) * w + x]),
                _ => (mag[(y - 1) * w + x + 1], mag[(y + 1) * w + x - 1]),
            };
            if m >= m1 && m >= m2 { nms[y * w + x] = m; }
        }
    }
    let mut edge = vec![false; w * h];
    let mut stack = Vec::new();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let i = y * w + x;
            if nms[i] >= high_t { edge[i] = true; stack.push((x, y)); }
        }
    }
    while let Some((cx, cy)) = stack.pop() {
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                if dx == 0 && dy == 0 { continue; }
                let (nx, ny) = ((cx as isize + dx) as usize, (cy as isize + dy) as usize);
                if nx > 0 && ny > 0 && nx < w - 1 && ny < h - 1 {
                    let ni = ny * w + nx;
                    if !edge[ni] && nms[ni] >= low_t { edge[ni] = true; stack.push((nx, ny)); }
                }
            }
        }
    }
    let mut visited = vec![false; w * h];
    let mut chains = Vec::new();
    let dirs: [(isize, isize); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    for sy in 1..(h - 1) {
        for sx in 1..(w - 1) {
            let si = sy * w + sx;
            if !edge[si] || visited[si] { continue; }
            visited[si] = true;
            let mut chain = vec![(sx as f32, sy as f32, nms[si])];
            let (mut cx, mut cy) = (sx, sy);
            loop {
                let mut best: Option<(usize, usize, f32)> = None;
                for &(dx, dy) in &dirs {
                    let (nx, ny) = ((cx as isize + dx) as usize, (cy as isize + dy) as usize);
                    let ni = ny * w + nx;
                    if edge[ni] && !visited[ni] && best.map(|(_, _, s)| nms[ni] > s).unwrap_or(true) {
                        best = Some((nx, ny, nms[ni]));
                    }
                }
                let Some((nx, ny, s)) = best else { break };
                visited[ny * w + nx] = true;
                chain.push((nx as f32, ny as f32, s));
                cx = nx; cy = ny;
            }
            if chain.len() >= 7 { chains.push(chain); }
        }
    }
    chains
}

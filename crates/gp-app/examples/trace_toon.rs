// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Pure-Rust Video-to-Grease-Pencil Toon Tracer (Cel-Shaded Marching Squares Fills +
//! Canny Non-Max-Suppressed Calligraphic Ink Outlines + Specular Highlights).
//!
//! Usage:
//!   cargo run --offline --release -p gp-app --example trace_toon -- \
//!     "D:\DesktopDump\RustMotionTEST\frames"

use std::path::{Path, PathBuf};
use std::time::Instant;

use gp_core::{
    CurveType, Drawing, GpMaterial, GpProject, GreasePencil, KeyframeType, Stroke, StrokePoint,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

// Material slots (0..5 are default palette)
const M_TOON_FILL: usize = 6; // Fill-only, uses per-stroke `fill_color` (100% mix!)
const M_TOON_INK: usize = 7;  // Bold charcoal-black calligraphic ink outlines
const M_TOON_HIGHLIGHT: usize = 8; // Crisp warm-white toon highlight accents

// Tracing grid (4:3 matching source 640x480 / 1280x960)
const TRACE_W: usize = 224;
const TRACE_H: usize = 168;
// World coordinate mapping (matches FrontXZ camera distance=7.4, aspect 4:3 -> visible ~[-3.4..3.4] x [-2.55..2.55])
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

    if frame_files.is_empty() {
        return Err(format!("No PNG frames found in {input_dir}").into());
    }
    let total = frame_files.len();
    println!(
        "Tracing {total} PNG frames from {input_dir} into cel-shaded Grease Pencil Toon..."
    );

    // Trace all frames in parallel across CPU cores!
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);

    let chunk_size = (total + threads - 1) / threads;
    let traced_chunks: Vec<Vec<(Drawing, Drawing, Drawing)>> = std::thread::scope(|s| {
        let handles: Vec<_> = frame_files
            .chunks(chunk_size)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|path| trace_single_frame(path))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("trace worker panicked"))
            .collect()
    });

    let traced: Vec<(Drawing, Drawing, Drawing)> =
        traced_chunks.into_iter().flatten().collect();

    let total_fill_strokes: usize = traced.iter().map(|(f, _, _)| f.strokes.len()).sum();
    let total_ink_strokes: usize = traced.iter().map(|(_, i, _)| i.strokes.len()).sum();
    println!(
        "Traced {total} frames in {:.2}s (avg {:.1} fill regions + {:.1} ink strokes per frame)",
        t0.elapsed().as_secs_f32(),
        total_fill_strokes as f32 / total as f32,
        total_ink_strokes as f32 / total as f32,
    );

    // Assemble GPv3 Project
    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = total as i32;
    project.timeline.current_frame = 1;
    project.timeline.fps = 24.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("ToonTraced");
    gp.background_color = [0.95, 0.94, 0.90, 1.0]; // Warm comic paper base
    gp.onion_skinning.enabled = false;

    // Add custom Toon materials
    let mut fill_mat = GpMaterial::solid_fill("ToonCelFill", [0.85, 0.84, 0.80, 1.0]);
    fill_mat.show_stroke = false;
    fill_mat.show_fill = true;
    assert_eq!(gp.add_material(fill_mat), M_TOON_FILL);

    let ink_mat = GpMaterial::solid_stroke("ToonInk", [0.06, 0.06, 0.09, 1.0]);
    assert_eq!(gp.add_material(ink_mat), M_TOON_INK);

    let mut hi_mat = GpMaterial::solid_fill("ToonHighlight", [0.99, 0.99, 0.97, 0.92]);
    hi_mat.show_stroke = false;
    hi_mat.show_fill = true;
    assert_eq!(gp.add_material(hi_mat), M_TOON_HIGHLIGHT);

    gp.root_group.children.clear();
    gp.drawings.clear();

    for (name, y) in [("ToonFills", 0.06f32), ("Highlights", 0.02f32), ("ToonInk", -0.02f32)] {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "ToonInk".to_string();

    for (idx, (fills, highs, inks)) in traced.into_iter().enumerate() {
        let frame_num = (idx + 1) as i32;
        let d_f = gp.insert_frame("ToonFills", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_f] = fills;
        let d_h = gp.insert_frame("Highlights", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_h] = highs;
        let d_i = gp.insert_frame("ToonInk", frame_num, KeyframeType::Keyframe)?;
        gp.drawings[d_i] = inks;
    }

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    // 1. Save compact editable GPv3 project (compact JSON is 4-5x smaller & faster to load in GUI!)
    let json_path = out_dir.join("rustmotion_toon.gpencil.json");
    let t_save = Instant::now();
    let compact_json = serde_json::to_string(&project)?;
    std::fs::write(&json_path, compact_json)?;
    let json_mb = std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        json_mb,
        t_save.elapsed().as_secs_f32()
    );

    // 2. Render full 1,046-frame Toon MP4 (800x600 4:3 @ 24 fps)
    let mut cam = ViewportCamera::front();
    cam.distance = 6.7;
    let mp4_path = out_dir.join("rustmotion_toon.mp4");
    let opts = AnimationExportOptions::from_project(&project, 800, 600, false);
    println!("Rendering {total}-frame Toon MP4 (800x600 @ 24 fps)...");
    let t_vid = Instant::now();
    let count = export_video(&project, &cam, &mp4_path, &opts)?;
    let mp4_mb = std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Exported {count}-frame Toon MP4 ({:.2} MB) in {:.2}s!",
        mp4_mb,
        t_vid.elapsed().as_secs_f32()
    );

    // 3. Render a 4-frame Toon preview sheet (frames 50, 300, 600, 900) for instant visual QA
    let preview_frames = [50i32, 300, 600, 900];
    let pw = 400u32;
    let ph = 300u32;
    let sw = pw * 2;
    let sh = ph * 2;
    let mut sheet = vec![24u8; (sw * sh * 4) as usize];
    for (i, &f) in preview_frames.iter().enumerate() {
        let f = f.min(total as i32);
        let col = (i as u32) % 2;
        let row = (i as u32) / 2;
        let rgba = render_scene_rgba(&project, &cam, f, pw, ph, false);
        for y in 0..ph {
            let s_off = (y * pw * 4) as usize;
            let d_off = (((row * ph + y) * sw + col * pw) * 4) as usize;
            sheet[d_off..d_off + (pw * 4) as usize]
                .copy_from_slice(&rgba[s_off..s_off + (pw * 4) as usize]);
        }
    }
    let sheet_path = out_dir.join("rustmotion_toon_preview.png");
    std::fs::write(&sheet_path, encode_png(&sheet, sw, sh)?)?;
    println!("Saved 2x2 toon preview sheet to {}", sheet_path.display());
    println!("Total elapsed: {:.2}s", t0.elapsed().as_secs_f32());
    Ok(())
}

// ============================================================================
// CORE IMAGE-TO-GREASE-PENCIL TOON TRACING ENGINE
// ============================================================================

fn load_and_downsample(path: &Path) -> Result<(Vec<[f32; 3]>, Vec<f32>), String> {
    let file = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("png header {}: {e}", path.display()))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("png decode {}: {e}", path.display()))?;
    let sw = info.width as usize;
    let sh = info.height as usize;
    let bytes = &buf[..info.buffer_size()];
    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        other => return Err(format!("Unsupported PNG color type: {other:?}")),
    };

    // Area-average downsample to TRACE_W x TRACE_H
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

    // Edge-preserving bilateral filter (2 passes) to give smooth cel-shaded regions
    // while keeping facial features & crisp silhouettes sharp!
    let mut smooth = rgb;
    for _ in 0..2 {
        smooth = bilateral_3x3(&smooth, TRACE_W, TRACE_H, 0.14);
    }

    let lum: Vec<f32> = smooth
        .iter()
        .map(|c| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2])
        .collect();

    Ok((smooth, lum))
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
                    let spatial = if nx == x && ny == y { 1.0 } else { 0.65 };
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

fn trace_single_frame(path: &Path) -> (Drawing, Drawing, Drawing) {
    let (rgb, lum) = match load_and_downsample(path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("WARN: {e}");
            return (Drawing::new(), Drawing::new(), Drawing::new());
        }
    };

    let mut fills = Drawing::new();
    let mut highs = Drawing::new();
    let mut inks = Drawing::new();

    // ---- 1. Cel-Shaded Multi-Tone Fill Regions with Exact Signed-Winding Hole Punching! ----
    // Marching Squares produces CCW (signed_area > 0) outer boundaries and CW (signed_area < 0)
    // interior holes. Drawing outer contours first and then punching holes with the parent band's
    // lighter cel tone preserves bright eyes, windows, white shirts, and highlights cleanly!
    let bands: &[(f32, f32, f32, [f32; 3])] = &[
        // (thresh: inside if lum < thresh, sat_boost, min_area, parent_lighter_fallback)
        (0.76, 1.35, 24.0, [0.95, 0.94, 0.90]), // Mid-light cel band (holes punch back to warm paper!)
        (0.48, 1.40, 20.0, [0.76, 0.76, 0.74]), // Mid-shadow cel band (holes punch to mid-light!)
        (0.24, 1.25, 16.0, [0.46, 0.50, 0.56]), // Deep shadow cel band (holes punch to mid-shadow!)
        (0.11, 1.00, 12.0, [0.22, 0.26, 0.32]), // Core ink shadow (holes punch to deep shadow!)
    ];

    for &(thresh, sat_boost, min_area, parent_col) in bands {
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
        // Sort largest outer first, then holes largest-to-smallest so nested punch-outs layer cleanly
        outers.sort_by(|a, b| b.0.total_cmp(&a.0));
        holes.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (_, raw_loop) in outers {
            let simp = rdp_closed_safe(&raw_loop, 1.55);
            if simp.len() < 3 {
                continue;
            }
            let col = sample_toon_color(&rgb, &lum, &simp, thresh, sat_boost);
            let pts: Vec<StrokePoint> = simp
                .iter()
                .map(|&(px, py)| {
                    let wp = grid_to_world(px, py);
                    StrokePoint::new(wp[0], wp[1], wp[2], 0.012)
                })
                .collect();
            let mut stroke = Stroke::new(pts, M_TOON_FILL);
            stroke.cyclic = true;
            stroke.fill_color = [col[0], col[1], col[2], 1.0];
            stroke.fill_opacity = 1.0;
            fills.add_stroke(stroke);
        }

        for (_, raw_hole) in holes {
            let simp = rdp_closed_safe(&raw_hole, 1.45);
            if simp.len() < 3 {
                continue;
            }
            let col = sample_hole_color(&rgb, &lum, &simp, thresh, parent_col);
            let pts: Vec<StrokePoint> = simp
                .iter()
                .map(|&(px, py)| {
                    let wp = grid_to_world(px, py);
                    StrokePoint::new(wp[0], wp[1], wp[2], 0.012)
                })
                .collect();
            let mut stroke = Stroke::new(pts, M_TOON_FILL);
            stroke.cyclic = true;
            stroke.fill_color = [col[0], col[1], col[2], 1.0];
            stroke.fill_opacity = 1.0;
            fills.add_stroke(stroke);
        }
    }

    // ---- 2. Crisp Specular Highlights (lum > 0.90) ----
    let hi_mask: Vec<bool> = lum.iter().map(|&v| v > 0.90).collect();
    for raw_loop in marching_squares_loops(&hi_mask, TRACE_W, TRACE_H) {
        let signed_a = polygon_area(&raw_loop);
        if signed_a <= 10.0 || signed_a > (TRACE_W * TRACE_H) as f32 * 0.25 {
            continue;
        }
        let simp = rdp_closed_safe(&raw_loop, 1.35);
        if simp.len() < 3 {
            continue;
        }
        let pts: Vec<StrokePoint> = simp
            .iter()
            .map(|&(px, py)| {
                let wp = grid_to_world(px, py);
                StrokePoint::new(wp[0], wp[1], wp[2], 0.01)
            })
            .collect();
        let mut s = Stroke::new(pts, M_TOON_HIGHLIGHT);
        s.cyclic = true;
        s.fill_color = [1.0, 0.99, 0.96, 1.0];
        s.fill_opacity = 0.88;
        highs.add_stroke(s);
    }

    // ---- 3. Bold Calligraphic Ink Outlines (Sobel + NMS + Hysteresis + Brush Taper) ----
    let ink_chains = extract_canny_ink_chains(&lum, TRACE_W, TRACE_H, 0.115, 0.052);
    for chain in ink_chains {
        if chain.len() < 4 {
            continue;
        }
        let simplified = rdp_open_with_strength(&chain, 1.15);
        if simplified.len() < 2 {
            continue;
        }
        let n = simplified.len();
        let pts: Vec<StrokePoint> = simplified
            .iter()
            .enumerate()
            .map(|(i, &(px, py, strength))| {
                let wp = grid_to_world(px, py);
                let u = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
                let taper = (u * std::f32::consts::PI).sin().powf(0.40).max(0.40);
                let weight = (0.014 + strength.clamp(0.0, 0.8) * 0.030) * taper;
                StrokePoint::new(wp[0], wp[1], wp[2], weight)
            })
            .collect();
        let mut s = Stroke::new(pts, M_TOON_INK);
        s.curve_type = if s.points.len() >= 3 {
            CurveType::CatmullRom
        } else {
            CurveType::Poly
        };
        s.resolution = 3;
        s.hardness = 0.97;
        inks.add_stroke(s);
    }

    (fills, highs, inks)
}

/// Sample and cel-stylize the average color for a traced contour region.
fn sample_toon_color(
    rgb: &[[f32; 3]],
    lum: &[f32],
    contour: &[(f32, f32)],
    thresh: f32,
    sat_boost: f32,
) -> [f32; 3] {
    if thresh <= 0.12 {
        // Pure deep graphic-novel ink shadow (rich midnight charcoal)
        return [0.07, 0.08, 0.11];
    }
    let mut acc = [0.0f32; 3];
    let mut cnt = 0.0f32;
    let step = (contour.len() / 24).max(1);
    for &(px, py) in contour.iter().step_by(step) {
        let cx = px.round().clamp(1.0, (TRACE_W - 2) as f32) as usize;
        let cy = py.round().clamp(1.0, (TRACE_H - 2) as f32) as usize;
        // Look at 3x3 neighborhood pixels that belong to this band
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                let nx = (cx as isize + dx) as usize;
                let ny = (cy as isize + dy) as usize;
                let idx = ny * TRACE_W + nx;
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
        [v, v, v * 1.04]
    };

    // Posterize brightness into crisp graphic-novel cel tone & boost saturation subtly
    let l = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2];
    let target_l = if thresh > 0.65 {
        0.74
    } else if thresh > 0.40 {
        0.48
    } else {
        0.24
    };
    let scale = if l > 0.02 { (target_l / l).clamp(0.65, 1.45) } else { 1.0 };
    let r = (base[0] * scale).clamp(0.0, 1.0);
    let g = (base[1] * scale).clamp(0.0, 1.0);
    let b = (base[2] * scale).clamp(0.0, 1.0);
    let avg = (r + g + b) / 3.0;
    let sr = (avg + (r - avg) * sat_boost).clamp(0.04, 0.96);
    let sg = (avg + (g - avg) * sat_boost).clamp(0.04, 0.96);
    let sb = (avg + (b - avg) * sat_boost).clamp(0.05, 0.98);
    // Subtle cool shadow tint on darker cel bands, warm paper tint on light bands!
    if thresh < 0.50 {
        [(sr * 0.92).clamp(0.04, 0.95), (sg * 0.96).clamp(0.04, 0.95), (sb * 1.08).clamp(0.06, 0.98)]
    } else {
        [(sr * 1.03).clamp(0.05, 0.96), (sg * 1.01).clamp(0.05, 0.95), (sb * 0.97).clamp(0.05, 0.95)]
    }
}

/// Sample brighter cel tone for an interior hole contour (`lum >= thresh`).
fn sample_hole_color(
    rgb: &[[f32; 3]],
    lum: &[f32],
    contour: &[(f32, f32)],
    thresh: f32,
    fallback: [f32; 3],
) -> [f32; 3] {
    if thresh > 0.70 {
        return fallback; // Brightest paper-white highlight punch-out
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
        let r = acc[0] / cnt;
        let g = acc[1] / cnt;
        let b = acc[2] / cnt;
        // Blend slightly with band fallback for coherent cel palette
        [
            r * 0.65 + fallback[0] * 0.35,
            g * 0.65 + fallback[1] * 0.35,
            b * 0.65 + fallback[2] * 0.35,
        ]
    } else {
        fallback
    }
}

/// Directed Marching Squares closed-loop contour extractor on a padded binary mask.
///
/// Every segment is oriented consistently (inside on the left) so:
/// - Outer contours have `polygon_area > 0` (CCW in screen coords)
/// - Interior holes have `polygon_area < 0` (CW in screen coords)
fn marching_squares_loops(mask: &[bool], w: usize, h: usize) -> Vec<Vec<(f32, f32)>> {
    let pw = w + 2;
    let ph = h + 2;
    let at = |x: usize, y: usize| -> bool {
        if x == 0 || y == 0 || x > w || y > h {
            false
        } else {
            mask[(y - 1) * w + (x - 1)]
        }
    };

    // Directed segments: inside pixel is always on the LEFT when walking a -> b (in y-down coords).
    let mut next_map: std::collections::HashMap<(i32, i32), Vec<(i32, i32)>> =
        std::collections::HashMap::new();
    let mut add_seg = |a: (i32, i32), b: (i32, i32)| {
        next_map.entry(a).or_default().push(b);
    };

    for y in 0..(ph - 1) {
        for x in 0..(pw - 1) {
            let tl = at(x, y) as u8;
            let tr = at(x + 1, y) as u8;
            let br = at(x + 1, y + 1) as u8;
            let bl = at(x, y + 1) as u8;
            let code = (tl << 3) | (tr << 2) | (br << 1) | bl;
            if code == 0 || code == 15 {
                continue;
            }
            let x2 = (x as i32) * 2;
            let y2 = (y as i32) * 2;
            let top = (x2 + 1, y2);
            let right = (x2 + 2, y2 + 1);
            let bottom = (x2 + 1, y2 + 2);
            let left = (x2, y2 + 1);

            // Consistent winding (inside on left of directed edge in screen space):
            // Outer loops wind CCW (positive shoelace area); holes wind CW (negative shoelace area).
            match code {
                1 => add_seg(left, bottom),
                2 => add_seg(bottom, right),
                3 => add_seg(left, right),
                4 => add_seg(right, top),
                5 => {
                    add_seg(left, top);
                    add_seg(right, bottom);
                }
                6 => add_seg(bottom, top),
                7 => add_seg(left, top),
                8 => add_seg(top, left),
                9 => add_seg(top, bottom),
                10 => {
                    add_seg(top, right);
                    add_seg(bottom, left);
                }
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
            let next_opt = next_map.get_mut(&start).and_then(|v| v.pop());
            let Some(mut curr) = next_opt else { break };
            let mut chain = vec![start];
            while curr != start {
                chain.push(curr);
                let Some(nxt) = next_map.get_mut(&curr).and_then(|v| v.pop()) else {
                    break;
                };
                curr = nxt;
            }
            if chain.len() >= 4 {
                let pts: Vec<(f32, f32)> = chain
                    .into_iter()
                    .map(|(px, py)| {
                        (
                            (px as f32 * 0.5 - 1.0).clamp(0.0, (w - 1) as f32),
                            (py as f32 * 0.5 - 1.0).clamp(0.0, (h - 1) as f32),
                        )
                    })
                    .collect();
                loops.push(pts);
            }
        }
    }
    loops
}

fn polygon_area(pts: &[(f32, f32)]) -> f32 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0f32;
    let n = pts.len();
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

/// Closed-loop RDP that splits at the two farthest vertices so corners and borders never clip diagonally.
fn rdp_closed_safe(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() <= 5 {
        return pts.to_vec();
    }
    let p0 = pts[0];
    let mut far_idx = pts.len() / 2;
    let mut max_d2 = -1.0f32;
    for (i, &(x, y)) in pts.iter().enumerate() {
        let d2 = (x - p0.0) * (x - p0.0) + (y - p0.1) * (y - p0.1);
        if d2 > max_d2 {
            max_d2 = d2;
            far_idx = i;
        }
    }
    if far_idx == 0 || far_idx == pts.len() - 1 {
        far_idx = pts.len() / 2;
    }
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
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let (ax, ay) = pts[0];
    let (bx, by) = *pts.last().unwrap();
    let dx = bx - ax;
    let dy = by - ay;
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
        if d > max_d {
            max_d = d;
            split = i;
        }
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

/// Canny-style Sobel + Non-Maximum Suppression + Hysteresis + 8-neighbor ink chain tracer.
fn extract_canny_ink_chains(
    lum: &[f32],
    w: usize,
    h: usize,
    high_thresh: f32,
    low_thresh: f32,
) -> Vec<Vec<(f32, f32, f32)>> {
    let mut mag = vec![0.0f32; w * h];
    let mut dir = vec![0u8; w * h];

    // 1. Sobel gradient
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let p = |dx: isize, dy: isize| lum[((y as isize + dy) as usize) * w + (x as isize + dx) as usize];
            let gx = -p(-1, -1) + p(1, -1) - 2.0 * p(-1, 0) + 2.0 * p(1, 0) - p(-1, 1) + p(1, 1);
            let gy = -p(-1, -1) - 2.0 * p(0, -1) - p(1, -1) + p(-1, 1) + 2.0 * p(0, 1) + p(1, 1);
            let m = (gx * gx + gy * gy).sqrt() * 0.25;
            mag[y * w + x] = m;
            let ang = gy.atan2(gx).to_degrees().rem_euclid(180.0);
            dir[y * w + x] = if !(22.5..157.5).contains(&ang) {
                0 // horizontal
            } else if ang < 67.5 {
                1 // diag /
            } else if ang < 112.5 {
                2 // vertical
            } else {
                3 // diag \
            };
        }
    }

    // 2. Non-Maximum Suppression
    let mut nms = vec![0.0f32; w * h];
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let m = mag[y * w + x];
            if m < low_thresh {
                continue;
            }
            let (m1, m2) = match dir[y * w + x] {
                0 => (mag[y * w + x - 1], mag[y * w + x + 1]),
                1 => (mag[(y - 1) * w + x - 1], mag[(y + 1) * w + x + 1]),
                2 => (mag[(y - 1) * w + x], mag[(y + 1) * w + x]),
                _ => (mag[(y - 1) * w + x + 1], mag[(y + 1) * w + x - 1]),
            };
            if m >= m1 && m >= m2 {
                nms[y * w + x] = m;
            }
        }
    }

    // 3. Hysteresis thresholding (keep weak edges connected to strong edges)
    let mut edge = vec![false; w * h];
    let mut stack = Vec::new();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let i = y * w + x;
            if nms[i] >= high_thresh {
                edge[i] = true;
                stack.push((x, y));
            }
        }
    }
    while let Some((cx, cy)) = stack.pop() {
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = (cx as isize + dx) as usize;
                let ny = (cy as isize + dy) as usize;
                if nx > 0 && ny > 0 && nx < w - 1 && ny < h - 1 {
                    let ni = ny * w + nx;
                    if !edge[ni] && nms[ni] >= low_thresh {
                        edge[ni] = true;
                        stack.push((nx, ny));
                    }
                }
            }
        }
    }

    // 4. Trace connected 8-neighbor edge pixels into flowing polylines
    let mut visited = vec![false; w * h];
    let mut chains = Vec::new();
    let dirs: [(isize, isize); 8] = [
        (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1),
    ];

    for sy in 1..(h - 1) {
        for sx in 1..(w - 1) {
            let si = sy * w + sx;
            if !edge[si] || visited[si] {
                continue;
            }
            visited[si] = true;
            let mut chain = vec![(sx as f32, sy as f32, nms[si])];
            let (mut cx, mut cy) = (sx, sy);
            loop {
                let mut best: Option<(usize, usize, f32)> = None;
                for &(dx, dy) in &dirs {
                    let nx = (cx as isize + dx) as usize;
                    let ny = (cy as isize + dy) as usize;
                    let ni = ny * w + nx;
                    if edge[ni] && !visited[ni] {
                        let score = nms[ni];
                        if best.map(|(_, _, s)| score > s).unwrap_or(true) {
                            best = Some((nx, ny, score));
                        }
                    }
                }
                let Some((nx, ny, strength)) = best else { break };
                visited[ny * w + nx] = true;
                chain.push((nx as f32, ny as f32, strength));
                cx = nx;
                cy = ny;
            }
            if chain.len() >= 4 {
                chains.push(chain);
            }
        }
    }

    chains
}

fn rdp_open_with_strength(pts: &[(f32, f32, f32)], eps: f32) -> Vec<(f32, f32, f32)> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let (ax, ay, _) = pts[0];
    let (bx, by, _) = *pts.last().unwrap();
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;

    let mut max_d = 0.0f32;
    let mut split = 0usize;
    for (i, &(px, py, _)) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d = if len_sq < 1e-6 {
            (px - ax).hypot(py - ay)
        } else {
            let t = (((px - ax) * dx + (py - ay) * dy) / len_sq).clamp(0.0, 1.0);
            (px - (ax + dx * t)).hypot(py - (ay + dy * t))
        };
        if d > max_d {
            max_d = d;
            split = i;
        }
    }
    if max_d > eps {
        let mut l = rdp_open_with_strength(&pts[..=split], eps);
        let r = rdp_open_with_strength(&pts[split..], eps);
        l.pop();
        l.extend(r);
        l
    } else {
        vec![pts[0], *pts.last().unwrap()]
    }
}

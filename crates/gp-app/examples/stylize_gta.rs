// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Transforms `examples/rustmotion_toon.gpencil.json` into iconic GTA cover-art /
//! loading-screen illustration style:
//! - Sun-drenched Los Santos / Vice City golden-hour cel palette (warm amber highlights,
//!   bronzed midtones, rich coral/indigo shadows, jet-black graphic ink)
//! - Bold GTA comic-book ink contours + thickened calligraphic strokes
//! - Animated Grease Pencil `GtaHud` layer (comic panel frame, escalating 5-star Wanted
//!   Level, green cash counter, bottom-left circular radar minimap with health/armor arcs!)

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::Path;
use std::time::Instant;

use glam::Vec3;
use gp_core::{
    io, primitives, Drawing, DrawingPlane, GpMaterial, KeyframeType, Stroke, StrokePoint,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let in_path = Path::new("examples/rustmotion_toon.gpencil.json");
    println!("Loading {}...", in_path.display());
    let mut project = io::load_project_json(in_path)?;

    // Exact source framerate matching clip.wav (1046 frames / 35.399s = 29.549 fps)
    project.timeline.fps = 29.549;
    let total_frames = project.timeline.frame_end;

    let gp = &mut project.grease_pencil;
    gp.name = "RustMotionGTA".to_string();
    // Warm sunlit Los Santos cream-gold paper backdrop
    gp.background_color = [0.99, 0.92, 0.76, 1.0];

    // 1. Upgrade ToonFills & ToonInk materials for heavy bold GTA comic-art ink lines!
    if let Some(m) = gp.materials.get_mut(6) {
        m.name = "GtaCelFill".to_string();
        m.show_fill = true;
        // Bold thin ink contour wrapping every cel shape (signature GTA vector art look!)
        m.show_stroke = true;
        m.stroke_rgba = [0.05, 0.04, 0.07, 0.92];
    }
    if let Some(m) = gp.materials.get_mut(7) {
        m.name = "GtaHeavyInk".to_string();
        m.stroke_rgba = [0.04, 0.03, 0.06, 1.0];
    }
    if let Some(m) = gp.materials.get_mut(8) {
        m.name = "GtaSunHighlight".to_string();
        m.fill_rgba = [1.0, 0.96, 0.80, 0.94];
    }

    // Add GTA HUD & comic border materials
    let add_mat = |gp: &mut gp_core::GreasePencil, name: &str, s: bool, f: bool, sr: [f32; 4], fr: [f32; 4]| {
        let mut m = GpMaterial::solid_stroke(name, sr);
        m.show_stroke = s;
        m.show_fill = f;
        m.fill_rgba = fr;
        gp.add_material(m)
    };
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

    // 2. Restyle every single drawing in the pool into GTA sunset illustration palette & heavy ink!
    for drawing in &mut gp.drawings {
        for stroke in &mut drawing.strokes {
            match stroke.material_index {
                6 => {
                    // Map cel fill color into rich GTA sunset gradient palette!
                    let c = stroke.fill_color;
                    let gta = map_to_gta_palette([c[0], c[1], c[2]]);
                    stroke.fill_color = [gta[0], gta[1], gta[2], 1.0];
                    // Crisp comic contour weight on fill edges (slightly thinner on bright punch-outs)
                    let lum = 0.299 * gta[0] + 0.587 * gta[1] + 0.114 * gta[2];
                    let r = if lum > 0.78 { 0.008 } else { 0.015 };
                    for pt in &mut stroke.points {
                        pt.radius = r;
                    }
                }
                7 => {
                    // Thicken calligraphic ink outlines for bold Rockstar graphic-novel weight!
                    for pt in &mut stroke.points {
                        pt.radius = (pt.radius * 1.48).clamp(0.012, 0.055);
                    }
                }
                8 => {
                    // Warm sunlit specular highlight
                    stroke.fill_color = [1.0, 0.96, 0.82, 1.0];
                    stroke.fill_opacity = 0.90;
                }
                _ => {}
            }
        }
    }

    // 3. Add animated GTA HUD + Comic Panel Border Layer!
    gp.add_layer("GtaHud", None);
    if let Ok(l) = gp.layer_mut("GtaHud") {
        l.translation = [0.0, -0.06, 0.0];
    }

    // Keyframe HUD every 4 frames (~7.4 fps HUD animation -> super crisp & compact!)
    for f in (1..=total_frames).step_by(4) {
        let t = (f - 1) as f32 / (total_frames - 1).max(1) as f32;
        let mut hud = Vec::new();

        // A. Iconic thick black GTA cover-art outer comic panel border!
        let bw = 3.36;
        let bh = 2.52;
        hud.push(primitives::make_rectangle(
            Vec3::ZERO,
            bw * 2.0,
            bh * 2.0,
            DrawingPlane::FrontXZ,
            0.055,
            m_panel_black,
        ));

        // B. Top-right 5-Star Wanted Level (escalates from 1 star -> 5 flashing stars!)
        let wanted = if t < 0.22 {
            1
        } else if t < 0.45 {
            2
        } else if t < 0.68 {
            3
        } else if t < 0.85 {
            4
        } else {
            5
        };
        let flash_on = ((f / 8) % 2) == 0;
        for s in 0..5 {
            let sx = 1.62 + s as f32 * 0.34;
            let sz = 2.15;
            let active = s < wanted;
            let mat = if active && (wanted < 4 || flash_on || s < wanted - 1) {
                m_star_gold
            } else {
                m_star_off
            };
            hud.push(primitives::make_star(
                Vec3::new(sx, 0.0, sz),
                0.145,
                0.062,
                5,
                FRAC_PI_2,
                DrawingPlane::FrontXZ,
                0.018,
                mat,
            ));
        }

        // C. Top-right classic green GTA Cash Counter with black drop-shadow!
        let cash = 4250 + ((t * 500.0) as i32) * 10;
        let cash_str = format!("S{cash:06}"); // Crisp vector lettering (using $ style below)
        let _ = cash_str;
        let amount = format!("{cash:06}");
        // Drop shadow
        hud.extend(primitives::make_vector_text(
            &amount,
            Vec3::new(1.78, 0.0, 1.66),
            0.22,
            DrawingPlane::FrontXZ,
            0.032,
            m_cash_shadow,
        ));
        // Green cash digits
        hud.extend(primitives::make_vector_text(
            &amount,
            Vec3::new(1.76, 0.0, 1.68),
            0.22,
            DrawingPlane::FrontXZ,
            0.018,
            m_cash_green,
        ));
        // Classic "$" symbol left of digits
        let dx = 1.54;
        let dz = 1.68;
        for (ox, oz, rad, mat) in [
            (0.02, -0.02, 0.030, m_cash_shadow),
            (0.0, 0.0, 0.018, m_cash_green),
        ] {
            hud.extend(primitives::make_vector_text(
                "S",
                Vec3::new(dx + ox, 0.0, dz + oz),
                0.22,
                DrawingPlane::FrontXZ,
                rad,
                mat,
            ));
            hud.push(primitives::make_line(
                Vec3::new(dx + ox + 0.07, 0.0, dz + oz - 0.04),
                Vec3::new(dx + ox + 0.07, 0.0, dz + oz + 0.26),
                2,
                rad,
                mat,
            ));
        }

        // D. Bottom-left circular GTA Radar Minimap + Health & Armor arcs!
        let rx = -2.55;
        let rz = -1.78;
        let rr = 0.50;
        hud.push(primitives::make_ellipse(
            Vec3::new(rx, 0.0, rz),
            rr,
            rr,
            28,
            DrawingPlane::FrontXZ,
            0.036,
            m_radar_bg,
        ));
        // Subtle rotated street grid inside radar
        let rot = t * 1.4;
        let (rs, rc) = rot.sin_cos();
        let rpt = |lx: f32, lz: f32| Vec3::new(rx + lx * rc - lz * rs, 0.0, rz + lx * rs + lz * rc);
        hud.push(primitives::make_line(rpt(-0.36, -0.10), rpt(0.36, -0.10), 2, 0.020, m_radar_road));
        hud.push(primitives::make_line(rpt(-0.32, 0.18), rpt(0.32, 0.18), 2, 0.016, m_radar_road));
        hud.push(primitives::make_line(rpt(-0.12, -0.36), rpt(-0.12, 0.36), 2, 0.020, m_radar_road));
        hud.push(primitives::make_line(rpt(0.18, -0.32), rpt(0.18, 0.32), 2, 0.016, m_radar_road));
        // Green health arc (left semicircle) & blue armor arc (right semicircle) around radar rim!
        hud.push(primitives::make_arc(
            Vec3::new(rx, 0.0, rz),
            rr + 0.055,
            rr + 0.055,
            PI * 0.58,
            PI * 1.42,
            16,
            DrawingPlane::FrontXZ,
            0.034,
            m_health_green,
        ));
        hud.push(primitives::make_arc(
            Vec3::new(rx, 0.0, rz),
            rr + 0.055,
            rr + 0.055,
            -PI * 0.42,
            PI * 0.35,
            14,
            DrawingPlane::FrontXZ,
            0.034,
            m_armor_blue,
        ));
        // Center player arrow blip + moving mission target red dot!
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

        let blip_ang = t * TAU * 0.6 + 0.8;
        hud.push(primitives::make_ellipse(
            Vec3::new(rx + blip_ang.cos() * 0.28, 0.0, rz + blip_ang.sin() * 0.28),
            0.055,
            0.055,
            10,
            DrawingPlane::FrontXZ,
            0.014,
            m_blip_red,
        ));

        let idx = gp.insert_frame("GtaHud", f, KeyframeType::Keyframe)?;
        gp.drawings[idx] = Drawing { strokes: hud };
    }

    let out_dir = Path::new("examples");

    // Save compact GTA Grease Pencil project
    let json_path = out_dir.join("rustmotion_gta.gpencil.json");
    std::fs::write(&json_path, serde_json::to_string(&project)?)?;
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f32()
    );

    // Render full 1,046-frame GTA MP4 at exact 29.549 fps (800x600)
    let mut cam = ViewportCamera::front();
    cam.distance = 6.7;
    let mp4_path = out_dir.join("rustmotion_gta_video.mp4");
    let opts = AnimationExportOptions::from_project(&project, 800, 600, false);
    println!("Rendering {total_frames}-frame GTA MP4 (800x600 @ 29.549 fps)...");
    let t_vid = Instant::now();
    export_video(&project, &cam, &mp4_path, &opts)?;
    println!(
        "Exported GTA video ({:.2} MB) in {:.2}s!",
        std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0),
        t_vid.elapsed().as_secs_f32()
    );

    // Save 2x2 GTA preview sheet (frames 50, 300, 600, 900)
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
    let preview_path = out_dir.join("rustmotion_gta_preview.png");
    std::fs::write(&preview_path, encode_png(&sheet, pw * 2, ph * 2)?)?;
    println!("Saved 2x2 GTA preview to {}", preview_path.display());
    Ok(())
}

/// Map a traced toon RGB color into the signature GTA Los Santos / Vice City sunset art palette!
fn map_to_gta_palette(rgb: [f32; 3]) -> [f32; 3] {
    let lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]).clamp(0.0, 1.0);
    // Preserve chroma accents (like red diner booth or blue jeans) while grading luminance
    // through Rockstar's iconic golden-hour comic ramp!
    let avg = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let chroma = [rgb[0] - avg, rgb[1] - avg, rgb[2] - avg];

    // 5-stop GTA sunset illustration ramp:
    // 0.00 -> Deep jet-indigo ink (#0C0B14)
    // 0.22 -> Rich plum/teal shadow (#2E233A)
    // 0.48 -> Sun-baked terracotta / burnt sienna (#B65A42)
    // 0.74 -> Warm golden peach / Vice amber (#F2A860)
    // 0.95 -> Sunlit cream gold (#FFF0C4)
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

    // Re-inject amplified source chroma so blue jeans, teal lamps, and red booths pop!
    [
        (ramp[0] + chroma[0] * 1.45).clamp(0.04, 1.0),
        (ramp[1] + chroma[1] * 1.35).clamp(0.03, 0.98),
        (ramp[2] + chroma[2] * 1.65).clamp(0.05, 1.0),
    ]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

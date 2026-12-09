// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Realistic 2D Painterly Grease Pencil Animation:
//! Tyrannosaurus rex vs. Triceratops horridus in a Cretaceous Volcanic Canyon.
//!
//! Crafted in the tradition of James Gurney's paleoart and Genndy Tartakovsky's *Primal*:
//! - Smooth 16-band painted volcanic twilight sky + layered smoky ash plumes & distant ridges
//! - Unified, seamless anatomical silhouettes (continuous tail-to-neck musculature, zero joint seams)
//! - Twist-free anatomical limb rigging (sculpted thigh/calf musculature, avian metatarsals, keratin hooves)
//! - Multi-tone painterly shading (core underside shadow, jaw/skull fenestra planes, organic camo mottling,
//!   fiery volcanic rim light, weathered keratin horn ridges & vascular frill grooves)
//! - Mathematically spaced horn-vs-jaw combat choreography with zero awkward overlap, dynamic camera shake,
//!   dust shockwaves, saliva spray from actual jaw position, and glowing volcanic embers.

use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Instant;

use glam::Vec2;
use gp_core::{
    CurveType, Drawing, GpMaterial, GpProject, GreasePencil, KeyframeType, Stroke, StrokePoint,
    StrokeRenderMode,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

// Material palette (custom start at 6)
const M_SKY_START: usize = 6; // 16 smooth sky gradient bands: 6..22
const SKY_BANDS: usize = 16;

const M_VOLCANO_DARK: usize = M_SKY_START + SKY_BANDS; // 22
const M_VOLCANO_RIM: usize = 23;
const M_LAVA_BRIGHT: usize = 24;
const M_LAVA_GLOW: usize = 25;
const M_ASH_CLOUD: usize = 26;
const M_CRAG_FAR: usize = 27;
const M_CRAG_MID: usize = 28;
const M_GROUND_ROCK: usize = 29;
const M_GROUND_MID: usize = 30;
const M_GROUND_DARK: usize = 31;
const M_FERN_DARK: usize = 32;
const M_FERN_MID: usize = 33;
const M_SHADOW: usize = 34;

// T-Rex naturalistic painterly hide (5 tones + anatomy)
const M_REX_FAR: usize = 35;       // Deep occluded far limbs
const M_REX_BASE: usize = 36;      // Weathered olive-umber hide
const M_REX_CORE_SHAD: usize = 37; // Core anatomical shadow along lower flank, thigh & jaw
const M_REX_HIGHLIGHT: usize = 38; // Soft painterly top-plane highlight sheen
const M_REX_BELLY: usize = 39;     // Dusty warm ochre throat & belly
const M_REX_STRIPE: usize = 40;    // Organic mottled dorsal camouflage
const M_REX_RIM: usize = 41;       // Fiery volcanic ember rim light
const M_MOUTH_FLESH: usize = 42;   // Deep crimson maw & tongue
const M_MOUTH_DARK: usize = 43;    // Dark inner throat shadow
const M_IVORY: usize = 44;         // Serrated teeth, talons, ivory horns
const M_EYE_AMBER: usize = 45;     // Glowing amber predator eye
const M_PUPIL: usize = 46;         // Slit pupil & deep shadow accent
const M_CREASE_INK: usize = 47;    // Tapered muscle & skin-fold ink lines

// Triceratops weathered armored hide (5 tones + frill/horns)
const M_TRI_FAR: usize = 48;       // Occluded far limbs
const M_TRI_BASE: usize = 49;      // Weathered sandstone-russet armored hide
const M_TRI_CORE_SHAD: usize = 50; // Core belly/flank/leg shadow
const M_TRI_HIGHLIGHT: usize = 51; // Warm dusty ochre top-muscle sheen
const M_TRI_FRILL: usize = 52;     // Rich burnt-terracotta crest frill
const M_TRI_FRILL_MARK: usize = 53;// Dark organic frill blotch/display markings
const M_TRI_RIM: usize = 54;       // Fiery rim highlight along frill & spine
const M_HORN_TIP: usize = 55;      // Dark weathered keratin horn tips & hooves
const M_HORN_SHADE: usize = 56;    // Subtle shadow along lower edge of horns

// Cinematic VFX
const M_DUST: usize = 57;
const M_SPARK: usize = 58;
const M_SALIVA: usize = 59;
const M_EMBER_DOT: usize = 60;

const TOTAL_FRAMES: i32 = 432; // 36s @ 12 fps

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    println!("Building realistic 2D Grease Pencil dinosaur fight (432 frames @ 12 fps)...");

    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = TOTAL_FRAMES;
    project.timeline.current_frame = 1;
    project.timeline.fps = 12.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("DinoFightRealistic");
    gp.background_color = [0.06, 0.05, 0.11, 1.0];
    gp.onion_skinning.enabled = false;

    setup_materials(gp);

    gp.root_group.children.clear();
    gp.drawings.clear();

    let layers = [
        ("SkyBackdrop", 3.0f32),
        ("VolcanoFar", 2.2),
        ("CanyonMid", 1.2),
        ("Ground", 0.35),
        ("Shadows", 0.18),
        ("Triceratops", 0.04),
        ("TRex", -0.02),
        ("VfxImpact", -0.10),
        ("ForegroundFerns", -0.26),
    ];
    for (name, y) in layers {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "TRex".to_string();

    put_drawing(gp, "SkyBackdrop", 1, build_volcanic_sky());
    put_drawing(gp, "CanyonMid", 1, build_canyon_midground());
    put_drawing(gp, "Ground", 1, build_canyon_ground());
    put_drawing(gp, "ForegroundFerns", 1, build_foreground_ferns());

    for f in (1..=TOTAL_FRAMES).step_by(3) {
        put_drawing(gp, "VolcanoFar", f, build_volcano_animated(f));
    }

    for f in 1..=TOTAL_FRAMES {
        let state = evaluate_choreography(f);
        let shake = Vec2::new(state.shake_x, state.shake_z);

        let shadows = vec![
            ellipse(state.rex.hip.x + shake.x - 0.08, -1.25 + shake.y, 1.50, 0.16, 22, M_SHADOW, 0.01),
            ellipse(state.tri.hip.x + shake.x + 0.10, -1.25 + shake.y, 1.52, 0.17, 22, M_SHADOW, 0.01),
        ];
        put_drawing(gp, "Shadows", f, shadows);

        let mut tri_pose = state.tri;
        tri_pose.hip += shake;
        put_drawing(gp, "Triceratops", f, draw_triceratops(tri_pose));

        let mut rex_pose = state.rex;
        rex_pose.hip += shake;
        put_drawing(gp, "TRex", f, draw_trex(rex_pose));

        put_drawing(gp, "VfxImpact", f, build_vfx(f, &state, shake));
    }

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    let json_path = out_dir.join("dino_fight_realistic.gpencil.json");
    std::fs::write(&json_path, serde_json::to_string(&project)?)?;
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f32()
    );

    let mut cam = ViewportCamera::front();
    cam.distance = 9.0;
    let mp4_path = out_dir.join("dino_fight_realistic.mp4");
    let opts = AnimationExportOptions::from_project(&project, 1024, 576, false);
    println!("Rendering {TOTAL_FRAMES}-frame HD 16:9 MP4 (1024x576 @ 12 fps)...");
    let t_vid = Instant::now();
    export_video(&project, &cam, &mp4_path, &opts)?;
    println!(
        "Exported {} ({:.2} MB) in {:.2}s!",
        mp4_path.display(),
        std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0),
        t_vid.elapsed().as_secs_f32()
    );

    // 8-panel storyboard + 3 hero high-res stills
    let picks = [46i32, 92, 114, 152, 202, 268, 294, 390];
    let tw = 400u32;
    let th = 225u32;
    let mut sheet = vec![14u8; (tw * 4 * th * 2 * 4) as usize];
    for (i, &f) in picks.iter().enumerate() {
        let col = (i as u32) % 4;
        let row = (i as u32) / 4;
        let rgba = render_scene_rgba(&project, &cam, f, tw, th, false);
        for y in 0..th {
            let s_off = (y * tw * 4) as usize;
            let d_off = (((row * th + y) * (tw * 4) + col * tw) * 4) as usize;
            sheet[d_off..d_off + (tw * 4) as usize]
                .copy_from_slice(&rgba[s_off..s_off + (tw * 4) as usize]);
        }
    }
    std::fs::write(out_dir.join("dino_fight_storyboard.png"), encode_png(&sheet, tw * 4, th * 2)?)?;

    for &hf in &[46i32, 114, 292] {
        let rgba = render_scene_rgba(&project, &cam, hf, 960, 540, false);
        std::fs::write(
            out_dir.join(format!("dino_hero_f{hf:03}.png")),
            encode_png(&rgba, 960, 540)?,
        )?;
    }
    println!("Done in {:.2}s total.", t0.elapsed().as_secs_f32());
    Ok(())
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        1.0,
    ]
}

fn setup_materials(gp: &mut GreasePencil) {
    let add = |gp: &mut GreasePencil, name: &str, s: bool, f: bool, sr: [f32; 4], fr: [f32; 4]| {
        let mut m = GpMaterial::solid_stroke(name, sr);
        m.show_stroke = s;
        m.show_fill = f;
        m.fill_rgba = fr;
        gp.add_material(m)
    };

    // 16-band silky volcanic twilight sky gradient (indigo -> plum -> crimson -> molten amber)
    let sky_stops: [(f32, [f32; 3]); 5] = [
        (0.00, [0.06, 0.05, 0.12]),
        (0.30, [0.15, 0.09, 0.18]),
        (0.58, [0.36, 0.14, 0.19]),
        (0.82, [0.68, 0.27, 0.16]),
        (1.00, [0.94, 0.52, 0.20]),
    ];
    for i in 0..SKY_BANDS {
        let u = i as f32 / (SKY_BANDS - 1) as f32;
        let mut col = [0.06, 0.05, 0.12, 1.0];
        for w in sky_stops.windows(2) {
            if u >= w[0].0 && u <= w[1].0 {
                let lt = (u - w[0].0) / (w[1].0 - w[0].0);
                col = lerp_rgb(w[0].1, w[1].1, lt);
                break;
            }
        }
        assert_eq!(add(gp, &format!("SkyBand{i}"), false, true, [0.0; 4], col), M_SKY_START + i);
    }

    assert_eq!(add(gp, "VolcanoDark", true, true, [0.08, 0.05, 0.08, 0.85], [0.14, 0.09, 0.14, 1.0]), M_VOLCANO_DARK);
    assert_eq!(add(gp, "VolcanoRim", true, false, [0.92, 0.44, 0.16, 0.65], [0.0; 4]), M_VOLCANO_RIM);
    assert_eq!(add(gp, "LavaBright", true, false, [1.0, 0.66, 0.16, 0.96], [0.0; 4]), M_LAVA_BRIGHT);
    assert_eq!(add(gp, "LavaGlow", false, true, [0.0; 4], [1.0, 0.42, 0.11, 0.14]), M_LAVA_GLOW);
    assert_eq!(add(gp, "AshCloud", false, true, [0.0; 4], [0.16, 0.11, 0.16, 0.34]), M_ASH_CLOUD);
    assert_eq!(add(gp, "CragFar", false, true, [0.0; 4], [0.21, 0.13, 0.18, 1.0]), M_CRAG_FAR);
    assert_eq!(add(gp, "CragMid", true, true, [0.08, 0.05, 0.07, 0.90], [0.18, 0.13, 0.14, 1.0]), M_CRAG_MID);
    assert_eq!(add(gp, "GroundRock", true, true, [0.12, 0.08, 0.07, 1.0], [0.33, 0.24, 0.19, 1.0]), M_GROUND_ROCK);
    assert_eq!(add(gp, "GroundMid", false, true, [0.0; 4], [0.24, 0.17, 0.14, 0.72]), M_GROUND_MID);
    assert_eq!(add(gp, "GroundDark", false, true, [0.0; 4], [0.15, 0.11, 0.10, 1.0]), M_GROUND_DARK);
    assert_eq!(add(gp, "FernDark", true, true, [0.04, 0.07, 0.04, 1.0], [0.07, 0.13, 0.08, 1.0]), M_FERN_DARK);
    assert_eq!(add(gp, "FernMid", true, true, [0.06, 0.11, 0.06, 1.0], [0.13, 0.22, 0.11, 1.0]), M_FERN_MID);
    assert_eq!(add(gp, "Shadow", false, true, [0.0; 4], [0.04, 0.03, 0.05, 0.56]), M_SHADOW);

    // T-Rex 5-tone naturalistic hide
    assert_eq!(add(gp, "RexFar", true, true, [0.05, 0.05, 0.04, 1.0], [0.16, 0.17, 0.12, 1.0]), M_REX_FAR);
    assert_eq!(add(gp, "RexBase", true, true, [0.07, 0.06, 0.05, 1.0], [0.29, 0.30, 0.20, 1.0]), M_REX_BASE);
    assert_eq!(add(gp, "RexCoreShad", false, true, [0.0; 4], [0.12, 0.13, 0.09, 0.58]), M_REX_CORE_SHAD);
    assert_eq!(add(gp, "RexHighlight", false, true, [0.0; 4], [0.46, 0.44, 0.28, 0.42]), M_REX_HIGHLIGHT);
    assert_eq!(add(gp, "RexBelly", false, true, [0.0; 4], [0.54, 0.46, 0.32, 0.86]), M_REX_BELLY);
    assert_eq!(add(gp, "RexStripe", false, true, [0.0; 4], [0.13, 0.14, 0.09, 0.52]), M_REX_STRIPE);
    assert_eq!(add(gp, "RexRim", true, false, [1.0, 0.66, 0.28, 0.88], [0.0; 4]), M_REX_RIM);
    assert_eq!(add(gp, "MouthFlesh", true, true, [0.16, 0.04, 0.05, 1.0], [0.58, 0.14, 0.16, 1.0]), M_MOUTH_FLESH);
    assert_eq!(add(gp, "MouthDark", false, true, [0.0; 4], [0.28, 0.06, 0.08, 1.0]), M_MOUTH_DARK);
    assert_eq!(add(gp, "Ivory", true, true, [0.18, 0.15, 0.12, 1.0], [0.95, 0.90, 0.78, 1.0]), M_IVORY);
    assert_eq!(add(gp, "EyeAmber", true, true, [0.06, 0.04, 0.03, 1.0], [0.99, 0.72, 0.14, 1.0]), M_EYE_AMBER);
    assert_eq!(add(gp, "Pupil", true, true, [0.04, 0.03, 0.03, 1.0], [0.04, 0.03, 0.03, 1.0]), M_PUPIL);
    assert_eq!(add(gp, "CreaseInk", true, false, [0.07, 0.06, 0.05, 0.74], [0.0; 4]), M_CREASE_INK);

    // Triceratops 5-tone weathered armored hide
    assert_eq!(add(gp, "TriFar", true, true, [0.08, 0.05, 0.04, 1.0], [0.24, 0.15, 0.12, 1.0]), M_TRI_FAR);
    assert_eq!(add(gp, "TriBase", true, true, [0.09, 0.06, 0.05, 1.0], [0.47, 0.29, 0.20, 1.0]), M_TRI_BASE);
    assert_eq!(add(gp, "TriCoreShad", false, true, [0.0; 4], [0.21, 0.12, 0.09, 0.56]), M_TRI_CORE_SHAD);
    assert_eq!(add(gp, "TriHighlight", false, true, [0.0; 4], [0.66, 0.42, 0.26, 0.40]), M_TRI_HIGHLIGHT);
    assert_eq!(add(gp, "TriFrill", true, true, [0.09, 0.05, 0.04, 1.0], [0.58, 0.26, 0.17, 1.0]), M_TRI_FRILL);
    assert_eq!(add(gp, "TriFrillMark", false, true, [0.0; 4], [0.26, 0.12, 0.10, 0.58]), M_TRI_FRILL_MARK);
    assert_eq!(add(gp, "TriRim", true, false, [1.0, 0.70, 0.34, 0.88], [0.0; 4]), M_TRI_RIM);
    assert_eq!(add(gp, "HornTip", true, true, [0.10, 0.08, 0.07, 1.0], [0.28, 0.22, 0.17, 1.0]), M_HORN_TIP);
    assert_eq!(add(gp, "HornShade", false, true, [0.0; 4], [0.58, 0.50, 0.40, 0.55]), M_HORN_SHADE);

    // Cinematic VFX
    assert_eq!(add(gp, "Dust", false, true, [0.0; 4], [0.68, 0.55, 0.43, 0.40]), M_DUST);
    assert_eq!(add(gp, "Spark", true, false, [1.0, 0.93, 0.54, 0.96], [0.0; 4]), M_SPARK);
    assert_eq!(add(gp, "Saliva", true, false, [0.96, 0.93, 0.87, 0.78], [0.0; 4]), M_SALIVA);
    let mut ember = GpMaterial::solid_stroke("EmberDot", [1.0, 0.64, 0.18, 0.90]);
    ember.mode = StrokeRenderMode::Dot;
    assert_eq!(gp.add_material(ember), M_EMBER_DOT);
}

// ---- Geometry helpers ----

fn poly(pts: &[Vec2], mat: usize, radius: f32, cyclic: bool) -> Stroke {
    let mut s = Stroke::new(
        pts.iter().map(|p| StrokePoint::new(p.x, 0.0, p.y, radius)).collect(),
        mat,
    );
    s.cyclic = cyclic;
    s.hardness = 0.86;
    s
}

fn smooth_poly(pts: &[Vec2], mat: usize, radius: f32, cyclic: bool, res: u32) -> Stroke {
    let mut s = poly(pts, mat, radius, cyclic);
    s.curve_type = CurveType::CatmullRom;
    s.resolution = res;
    s
}

fn tapered_line(pts: &[Vec2], mat: usize, max_r: f32) -> Stroke {
    let n = pts.len().max(1);
    let mut s = Stroke::new(
        pts.iter()
            .enumerate()
            .map(|(i, p)| {
                let u = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
                let taper = (u * PI).sin().powf(0.40).max(0.42);
                StrokePoint::new(p.x, 0.0, p.y, (max_r * taper).max(0.011))
            })
            .collect(),
        mat,
    );
    s.curve_type = if n >= 3 { CurveType::CatmullRom } else { CurveType::Poly };
    s.resolution = 4;
    s.hardness = 0.84;
    s
}

fn ellipse(cx: f32, cz: f32, rx: f32, rz: f32, segs: usize, mat: usize, r: f32) -> Stroke {
    let pts: Vec<Vec2> = (0..segs)
        .map(|i| {
            let a = TAU * i as f32 / segs as f32;
            Vec2::new(cx + rx * a.cos(), cz + rz * a.sin())
        })
        .collect();
    poly(&pts, mat, r, true)
}

fn put_drawing(gp: &mut GreasePencil, layer: &str, frame: i32, strokes: Vec<Stroke>) {
    let idx = gp.insert_frame(layer, frame, KeyframeType::Keyframe).expect("insert_frame");
    gp.drawings[idx] = Drawing { strokes };
}

#[inline]
fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[inline]
fn rot(p: Vec2, ang: f32) -> Vec2 {
    let (s, c) = ang.sin_cos();
    Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// Build an organic sculpted silhouette around a horizontal body spine (tail -> torso -> neck),
/// returning `(polygon, upper_edge, lower_edge)`. Always preserves consistent side orientation!
fn sculpted_body(spine: &[(Vec2, f32, f32)], mat: usize, stroke_r: f32) -> (Stroke, Vec<Vec2>, Vec<Vec2>) {
    let n = spine.len();
    let mut upper = Vec::with_capacity(n);
    let mut lower = Vec::with_capacity(n);
    let mut prev_perp = Vec2::Y;
    for i in 0..n {
        let p = spine[i].0;
        let prev = spine[i.saturating_sub(1)].0;
        let next = spine[(i + 1).min(n - 1)].0;
        let dir = (next - prev).normalize_or_zero();
        let mut perp = Vec2::new(-dir.y, dir.x);
        if i == 0 {
            if perp.y < 0.0 {
                perp = -perp;
            }
        } else if perp.dot(prev_perp) < 0.0 {
            perp = -perp;
        }
        prev_perp = perp;
        upper.push(p + perp * spine[i].1);
        lower.push(p - perp * spine[i].2);
    }
    let mut outline = upper.clone();
    let mut low_rev = lower.clone();
    low_rev.reverse();
    outline.extend(low_rev);
    (smooth_poly(&outline, mat, stroke_r, true, 4), upper, lower)
}

/// Twist-free anatomical limb builder for vertical/bent legs!
/// Tracks perpendicular continuity via dot product so bent knees NEVER create a bowtie X-twist!
/// Returns `(polygon, right_edge, left_edge)`.
fn sculpted_limb(nodes: &[(Vec2, f32, f32)], mat: usize, stroke_r: f32) -> (Stroke, Vec<Vec2>, Vec<Vec2>) {
    let n = nodes.len();
    let mut right = Vec::with_capacity(n);
    let mut left = Vec::with_capacity(n);
    let mut prev_perp = Vec2::X;
    for i in 0..n {
        let p = nodes[i].0;
        let dir = if i == 0 {
            (nodes[1].0 - nodes[0].0).normalize_or_zero()
        } else if i == n - 1 {
            (nodes[n - 1].0 - nodes[n - 2].0).normalize_or_zero()
        } else {
            let d0 = (nodes[i].0 - nodes[i - 1].0).normalize_or_zero();
            let d1 = (nodes[i + 1].0 - nodes[i].0).normalize_or_zero();
            (d0 + d1).normalize_or_zero()
        };
        let mut perp = Vec2::new(-dir.y, dir.x); // For downward dir (0,-1), perp = (+1, 0) = +X!
        if perp.dot(prev_perp) < 0.0 {
            perp = -perp;
        }
        prev_perp = perp;
        right.push(p + perp * nodes[i].1);
        left.push(p - perp * nodes[i].2);
    }
    let mut outline = right.clone();
    let mut left_rev = left.clone();
    left_rev.reverse();
    outline.extend(left_rev);
    (smooth_poly(&outline, mat, stroke_r, true, 4), right, left)
}

// ============================================================================
// ENVIRONMENT: PAINTED VOLCANIC CRETACEOUS CANYON
// ============================================================================

fn build_volcanic_sky() -> Vec<Stroke> {
    let mut out = Vec::with_capacity(SKY_BANDS + 8);
    // Smooth 16-strip twilight gradient from z = +4.6 down to z = -1.2
    let z_top = 4.6f32;
    let z_bot = -1.1f32;
    for i in 0..SKY_BANDS {
        let u0 = i as f32 / SKY_BANDS as f32;
        let u1 = (i + 1) as f32 / SKY_BANDS as f32;
        let y0 = z_top + (z_bot - z_top) * u0;
        let y1 = z_top + (z_bot - z_top) * u1 - 0.05; // tiny overlap eliminates any hairline seam
        out.push(poly(
            &[v(-11.0, y1), v(11.0, y1), v(11.0, y0), v(-11.0, y0)],
            M_SKY_START + i,
            0.01,
            true,
        ));
    }
    // Soft twilight cloud wisps across upper sky
    for &(cx, cz, rx, rz) in &[
        (-4.8, 2.75, 2.4, 0.28),
        (3.8, 2.95, 2.6, 0.30),
        (-1.6, 2.15, 2.0, 0.22),
        (5.6, 1.90, 2.2, 0.24),
    ] {
        out.push(ellipse(cx, cz, rx, rz, 16, M_ASH_CLOUD, 0.01));
    }
    // Distant volcanic mountain silhouette
    out.push(smooth_poly(
        &[
            v(-10.5, -1.6),
            v(-7.2, 1.48),
            v(-4.2, 0.55),
            v(-1.5, 1.15),
            v(2.0, 0.45),
            v(5.4, 1.56),
            v(8.2, 0.82),
            v(10.5, -1.6),
        ],
        M_CRAG_FAR,
        0.01,
        true,
        5,
    ));
    out
}

fn build_volcano_animated(frame: i32) -> Vec<Stroke> {
    let t = frame as f32 * 0.04;
    let mut out = Vec::new();
    // Layered soft atmospheric caldera glow (3 concentric translucent rings -> smooth radial falloff!)
    let pulse = 1.0 + (t * 2.1).sin() * 0.08;
    for &(sc, rx, rz) in &[(1.75f32, 2.2f32, 1.35f32), (1.25, 1.55, 0.95), (0.80, 1.0, 0.62)] {
        out.push(ellipse(0.25, 1.45, rx * pulse * sc * 0.62, rz * pulse * sc * 0.62, 22, M_LAVA_GLOW, 0.01));
    }

    // Drifting volcanic smoke plume
    for i in 0..7 {
        let u = (t * 0.28 + i as f32 * 0.142) % 1.0;
        let ax = 0.28 + u * 3.8 + (u * 5.2).sin() * 0.20;
        let az = 1.65 + u * 1.75;
        let ar = 0.28 + u * 0.72;
        out.push(ellipse(ax, az, ar * 1.45, ar * 0.72, 14, M_ASH_CLOUD, 0.01));
    }

    // Jagged volcanic caldera cone
    out.push(poly(
        &[v(-2.8, -1.3), v(-0.75, 0.78), v(-0.08, 1.66), v(0.60, 1.64), v(1.38, 0.72), v(3.2, -1.3)],
        M_VOLCANO_DARK,
        0.022,
        true,
    ));
    // Fiery rim along caldera ridges + glowing lava rivers
    out.push(tapered_line(&[v(-0.75, 0.78), v(-0.08, 1.66), v(0.60, 1.64), v(1.38, 0.72)], M_VOLCANO_RIM, 0.024));
    out.push(tapered_line(&[v(0.18, 1.64), v(-0.04, 1.15), v(-0.34, 0.60), v(-0.78, 0.08)], M_LAVA_BRIGHT, 0.044));
    out.push(tapered_line(&[v(0.42, 1.63), v(0.76, 1.08), v(1.12, 0.50), v(1.54, 0.04)], M_LAVA_BRIGHT, 0.036));
    out
}

fn build_canyon_midground() -> Vec<Stroke> {
    let mut out = vec![
        smooth_poly(&[v(-9.5, -1.6), v(-7.4, 1.08), v(-5.4, 0.68), v(-4.0, -0.45), v(-3.1, -1.6)], M_CRAG_MID, 0.024, true, 4),
        smooth_poly(&[v(3.2, -1.6), v(4.2, -0.35), v(5.6, 0.85), v(7.5, 1.18), v(9.5, -1.6)], M_CRAG_MID, 0.024, true, 4),
        // Subtle ember rim light on inner canyon walls facing the volcano
        tapered_line(&[v(-5.4, 0.68), v(-4.0, -0.45)], M_VOLCANO_RIM, 0.020),
        tapered_line(&[v(5.6, 0.85), v(4.2, -0.35)], M_VOLCANO_RIM, 0.020),
    ];
    // Prehistoric Araucaria conifers silhouetted on canyon ridges
    for &(tx, tz, sc) in &[(-5.8, 0.50, 0.92f32), (-4.7, -0.05, 0.66), (5.5, 0.48, 0.94), (4.5, -0.12, 0.68)] {
        out.push(tapered_line(&[v(tx, tz), v(tx + 0.04, tz + 1.12 * sc)], M_FERN_DARK, 0.044 * sc));
        for k in 0..3 {
            let y = tz + (0.48 + k as f32 * 0.25) * sc;
            let w = (0.45 - k as f32 * 0.08) * sc;
            out.push(ellipse(tx, y, w, 0.095 * sc, 10, M_FERN_DARK, 0.015));
        }
    }
    out
}

fn build_canyon_ground() -> Vec<Stroke> {
    vec![
        poly(&[v(-9.0, -4.2), v(9.0, -4.2), v(9.0, -0.82), v(2.6, -0.74), v(-2.4, -0.78), v(-9.0, -0.86)], M_GROUND_ROCK, 0.024, true),
        poly(&[v(-9.0, -4.2), v(9.0, -4.2), v(9.0, -1.16), v(3.0, -1.10), v(-2.8, -1.14), v(-9.0, -1.20)], M_GROUND_MID, 0.01, true),
        poly(&[v(-9.0, -4.2), v(9.0, -4.2), v(9.0, -1.66), v(1.5, -1.56), v(-2.2, -1.62), v(-9.0, -1.70)], M_GROUND_DARK, 0.01, true),
        // Sculpted basalt boulders flanking the arena
        smooth_poly(&[v(-4.95, -1.32), v(-4.72, -0.94), v(-4.28, -0.90), v(-3.98, -1.12), v(-3.88, -1.34)], M_CRAG_MID, 0.020, true, 4),
        tapered_line(&[v(-4.70, -0.95), v(-4.28, -0.91), v(-4.02, -1.08)], M_VOLCANO_RIM, 0.016),
        smooth_poly(&[v(4.02, -1.32), v(4.20, -0.94), v(4.68, -0.88), v(5.04, -1.08), v(5.16, -1.34)], M_CRAG_MID, 0.020, true, 4),
        tapered_line(&[v(4.22, -0.95), v(4.68, -0.90), v(4.98, -1.06)], M_VOLCANO_RIM, 0.016),
        // Ground terrain fissures & dirt tracks
        tapered_line(&[v(-2.8, -1.36), v(-1.2, -1.40), v(0.2, -1.34)], M_CREASE_INK, 0.016),
        tapered_line(&[v(0.9, -1.46), v(2.2, -1.42), v(3.3, -1.47)], M_CREASE_INK, 0.016),
    ]
}

fn build_foreground_ferns() -> Vec<Stroke> {
    let mut out = Vec::new();
    let fern_cluster = |out: &mut Vec<Stroke>, bx: f32, bz: f32, dir: f32| {
        for &(ang, len, mat) in &[(0.42f32, 1.50f32, M_FERN_DARK), (0.82, 1.24, M_FERN_MID), (1.18, 0.98, M_FERN_DARK)] {
            let tip = v(bx + dir * len * ang.cos(), bz + len * ang.sin());
            let mid = v(bx + dir * len * 0.55 * ang.cos(), bz + len * 0.62 * ang.sin());
            out.push(tapered_line(&[v(bx, bz), mid, tip], mat, 0.030));
            for k in 1..6 {
                let u = k as f32 / 6.0;
                let p = v(bx, bz).lerp(tip, u);
                let leaf_l = (1.0 - u * 0.55) * 0.28;
                out.push(poly(&[p, p + v(dir * leaf_l * 0.6, leaf_l * 0.7), p + v(dir * leaf_l * 0.9, leaf_l * 0.2)], mat, 0.012, true));
                out.push(poly(&[p, p + v(-dir * leaf_l * 0.2, -leaf_l * 0.55), p + v(dir * leaf_l * 0.4, -leaf_l * 0.35)], mat, 0.012, true));
            }
        }
    };
    fern_cluster(&mut out, -5.55, -2.62, 1.0);
    fern_cluster(&mut out, 5.55, -2.62, -1.0);
    out
}

// ============================================================================
// UNIFIED SEAMLESS T-REX ANATOMICAL RIG (Facing Right, Horizontal Posture!)
// ============================================================================

#[derive(Clone, Copy)]
struct TRexPose {
    hip: Vec2,
    body_pitch: f32,
    neck_pitch: f32,
    head_pitch: f32,
    jaw_open: f32,
    tail_wave: f32,
    tail_whip: f32,
    stride: f32,
}

fn trex_mouth_world(p: TRexPose) -> Vec2 {
    let bp = p.body_pitch;
    let chest = p.hip + rot(v(0.84, 0.14), bp);
    let neck_low = chest + rot(v(0.28, 0.22), bp + p.neck_pitch * 0.45);
    let neck_high = neck_low + rot(v(0.26, 0.28), bp + p.neck_pitch * 0.85);
    let head_base = neck_high + rot(v(0.20, 0.12), bp + p.neck_pitch);
    let ha = bp + p.neck_pitch * 0.50 + p.head_pitch;
    head_base + rot(v(0.75, -0.04), ha)
}

fn draw_trex(p: TRexPose) -> Vec<Stroke> {
    let mut out = Vec::new();
    let hip = p.hip;
    let bp = p.body_pitch;

    // Continuous 11-node spine: tail tip -> pelvis -> ribcage -> S-neck -> skull base
    let mut tail_chain = Vec::new();
    let mut cur = hip;
    let mut ang = bp + PI - 0.08;
    for i in 1..=6 {
        let seg_len = 0.42 - i as f32 * 0.032;
        let bend = p.tail_whip * (0.24 + i as f32 * 0.09)
            + (p.tail_wave - i as f32 * 0.55).sin() * (0.07 + i as f32 * 0.035);
        ang += bend * 0.42;
        cur += Vec2::new(ang.cos(), ang.sin()) * seg_len;
        let top_w = (0.36 - i as f32 * 0.055).max(0.028);
        let bot_w = (0.28 - i as f32 * 0.044).max(0.020);
        tail_chain.push((cur, top_w, bot_w));
    }
    tail_chain.reverse();

    let chest = hip + rot(v(0.84, 0.14), bp);
    let neck_low = chest + rot(v(0.28, 0.22), bp + p.neck_pitch * 0.45);
    let neck_high = neck_low + rot(v(0.26, 0.28), bp + p.neck_pitch * 0.85);
    let head_base = neck_high + rot(v(0.20, 0.12), bp + p.neck_pitch);

    let mut full_spine = tail_chain;
    full_spine.push((hip, 0.42, 0.36));
    full_spine.push((hip + rot(v(0.42, 0.10), bp), 0.48, 0.45));
    full_spine.push((chest, 0.44, 0.42));
    full_spine.push((neck_low, 0.29, 0.27));
    full_spine.push((neck_high, 0.23, 0.21));
    full_spine.push((head_base, 0.21, 0.19));

    // 1. Far hind leg & tiny far forearm (occluded deep shadow)
    draw_trex_leg(&mut out, hip + v(0.10, -0.06), p.stride + PI, M_REX_FAR, false);
    let far_arm = chest + rot(v(0.20, -0.26), bp);
    out.push(tapered_line(&[far_arm, far_arm + v(0.12, -0.14), far_arm + v(0.24, -0.08)], M_REX_FAR, 0.052));

    // 2. UNIFIED SEAMLESS BODY SILHOUETTE (Tail + Pelvis + Torso + Neck)
    let (body_poly, upper_edge, lower_edge) = sculpted_body(&full_spine, M_REX_BASE, 0.022);
    out.push(body_poly);

    // 3. Multi-tone Painterly Shading: Top-plane highlight + Belly + Core Shadow + Organic Camo + Volcanic Rim
    // Warm ochre throat & belly
    let belly_band = [
        lower_edge[5],
        lower_edge[6],
        lower_edge[7],
        lower_edge[8],
        lower_edge[9],
        full_spine[9].0 + v(0.0, -0.05),
        full_spine[7].0 + v(0.0, -0.12),
        full_spine[6].0 + v(0.0, -0.14),
    ];
    out.push(smooth_poly(&belly_band, M_REX_BELLY, 0.01, true, 4));

    // Painterly dorsal highlight plane catching volcanic sky glow
    let mut top_plane: Vec<Vec2> = upper_edge[2..=10].to_vec();
    for i in (2..=10).rev() {
        top_plane.push(upper_edge[i].lerp(full_spine[i].0, 0.42));
    }
    out.push(smooth_poly(&top_plane, M_REX_HIGHLIGHT, 0.01, true, 4));

    // Organic mottled tiger-stripes (curved vertical bands instead of circles!)
    for &idx in &[2usize, 3, 4, 6, 7, 8] {
        let top = upper_edge[idx];
        let mid = full_spine[idx].0;
        let prev_top = upper_edge[idx - 1];
        let next_top = upper_edge[(idx + 1).min(10)];
        let w_dir = (next_top - prev_top).normalize_or_zero();
        let patch_w = (top.distance(mid) * 0.34).clamp(0.05, 0.14);
        let stripe_poly = [
            top - w_dir * patch_w,
            top + w_dir * patch_w,
            top.lerp(mid, 0.65) + w_dir * (patch_w * 0.55),
            top.lerp(mid, 0.85),
            top.lerp(mid, 0.62) - w_dir * (patch_w * 0.65),
        ];
        out.push(smooth_poly(&stripe_poly, M_REX_STRIPE, 0.01, true, 3));
    }

    // Core underside shadow wrapping smoothly under tail & lower belly
    let mut core_shad: Vec<Vec2> = lower_edge[1..=8].to_vec();
    for i in (1..=8).rev() {
        core_shad.push(full_spine[i].0.lerp(lower_edge[i], 0.54));
    }
    out.push(smooth_poly(&core_shad, M_REX_CORE_SHAD, 0.01, true, 4));

    // Fiery volcanic ember rim light hugging the exact upper silhouette
    out.push(tapered_line(&upper_edge[2..=10], M_REX_RIM, 0.024));

    // 4. Hinged Sculpted T-Rex Skull, Inner Throat, Crimson Maw & Serrated Fangs
    let ha = bp + p.neck_pitch * 0.50 + p.head_pitch;
    let jaw_ang = ha - 0.08 - p.jaw_open * 0.66;
    let htx = |lx: f32, lz: f32| head_base + rot(v(lx, lz), ha);
    let jtx = |lx: f32, lz: f32| head_base + rot(v(lx, lz), jaw_ang);

    // Cast shadow from skull onto upper neck
    out.push(smooth_poly(
        &[htx(-0.14, 0.02), htx(0.18, -0.04), jtx(0.06, -0.24), htx(-0.22, -0.20)],
        M_REX_CORE_SHAD,
        0.01,
        true,
        3,
    ));

    if p.jaw_open > 0.08 {
        out.push(poly(&[htx(0.06, -0.02), htx(0.76, -0.04), jtx(0.70, 0.02), jtx(0.06, -0.04)], M_MOUTH_DARK, 0.014, true));
        out.push(poly(&[htx(0.16, -0.02), htx(0.76, -0.04), jtx(0.70, 0.02), jtx(0.18, -0.03)], M_MOUTH_FLESH, 0.012, true));
        // Fleshy muscular tongue
        out.push(smooth_poly(&[jtx(0.16, 0.0), jtx(0.46, 0.10), jtx(0.64, 0.03), jtx(0.36, -0.02)], M_MOUTH_FLESH, 0.014, true, 4));
    }

    let lower_jaw = [jtx(-0.06, -0.02), jtx(0.78, -0.02), jtx(0.80, -0.10), jtx(0.46, -0.19), jtx(0.02, -0.21)];
    out.push(smooth_poly(&lower_jaw, M_REX_BASE, 0.020, true, 4));
    out.push(smooth_poly(&[jtx(0.02, -0.19), jtx(0.76, -0.10), jtx(0.46, -0.11), jtx(0.06, -0.10)], M_REX_CORE_SHAD, 0.01, true, 3));
    if p.jaw_open > 0.10 {
        for k in 0..5 {
            let tx = 0.24 + k as f32 * 0.11;
            out.push(poly(&[jtx(tx - 0.028, -0.02), jtx(tx, 0.082), jtx(tx + 0.028, -0.02)], M_IVORY, 0.010, true));
        }
    }

    let upper_skull = [
        htx(-0.16, 0.04),
        htx(-0.08, 0.28),
        htx(0.22, 0.36), // prominent lacrimal brow crest
        htx(0.50, 0.28),
        htx(0.86, 0.16), // deep blunt tyrannosaur snout
        htx(0.88, 0.00),
        htx(0.50, -0.06),
        htx(0.04, -0.04),
    ];
    out.push(smooth_poly(&upper_skull, M_REX_BASE, 0.022, true, 4));
    // Sculpted skull fenestra & maxilla shadow plane (adds real paleoart depth!)
    out.push(smooth_poly(
        &[htx(-0.06, 0.04), htx(0.18, 0.12), htx(0.44, 0.06), htx(0.32, -0.03), htx(0.02, -0.03)],
        M_REX_CORE_SHAD,
        0.01,
        true,
        3,
    ));
    out.push(smooth_poly(
        &[htx(-0.04, 0.26), htx(0.22, 0.34), htx(0.78, 0.16), htx(0.44, 0.19), htx(0.16, 0.24)],
        M_REX_HIGHLIGHT,
        0.01,
        true,
        3,
    ));
    for k in 0..6 {
        let tx = 0.22 + k as f32 * 0.11;
        let len = if k == 2 || k == 3 { 0.125 } else { 0.088 };
        out.push(poly(&[htx(tx - 0.028, -0.03), htx(tx, -0.03 - len), htx(tx + 0.028, -0.03)], M_IVORY, 0.010, true));
    }

    out.push(ellipse(htx(0.76, 0.13).x, htx(0.76, 0.13).y, 0.032, 0.018, 8, M_PUPIL, 0.01));
    out.push(tapered_line(&[htx(-0.02, 0.29), htx(0.24, 0.36), htx(0.82, 0.17)], M_REX_RIM, 0.020));
    let eye_c = htx(0.20, 0.18);
    out.push(ellipse(eye_c.x, eye_c.y, 0.056, 0.044, 10, M_EYE_AMBER, 0.012));
    out.push(poly(&[eye_c + v(0.0, -0.035), eye_c + v(0.0, 0.035)], M_PUPIL, 0.016, false));
    out.push(tapered_line(&[htx(0.06, 0.25), htx(0.22, 0.22), htx(0.36, 0.26)], M_CREASE_INK, 0.022));

    // 5. Near Muscular Hind Leg (TWIST-FREE sculpted_limb with quadriceps highlight & calf shadow!)
    draw_trex_leg(&mut out, hip + v(-0.06, -0.02), p.stride, M_REX_BASE, true);

    // 6. Near Two-Fingered Forearm
    let near_arm = chest + rot(v(0.04, -0.26), bp);
    let elbow = near_arm + v(-0.08, -0.17);
    let hand = elbow + v(0.22, -0.04);
    out.push(tapered_line(&[near_arm, elbow, hand], M_REX_BASE, 0.058));
    out.push(poly(&[hand, hand + v(0.08, -0.05)], M_IVORY, 0.014, false));
    out.push(poly(&[hand, hand + v(0.09, 0.02)], M_IVORY, 0.014, false));

    // Organic neck & ribcage skin-fold ink lines
    out.push(tapered_line(&[neck_low + v(-0.04, 0.12), neck_low + v(0.06, -0.14)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[chest + rot(v(-0.16, 0.16), bp), chest + rot(v(-0.02, -0.18), bp)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[chest + rot(v(-0.34, 0.14), bp), chest + rot(v(-0.22, -0.16), bp)], M_CREASE_INK, 0.014));

    out
}

fn draw_trex_leg(out: &mut Vec<Stroke>, hip: Vec2, phase: f32, mat: usize, is_near: bool) {
    let swing = phase.sin() * 0.36;
    let lift = phase.cos().max(0.0) * 0.18;
    let knee = hip + v(0.20 + swing * 0.56, -0.44 + lift * 0.34);
    let calf = knee + v(-0.14 + swing * 0.30, -0.24 + lift * 0.28);
    let ankle = knee + v(-0.22 + swing * 0.22, -0.46 + lift * 0.28);
    let foot = v(ankle.x + 0.14 + swing * 0.16, (-1.22 + lift * 0.48).min(ankle.y - 0.18));

    // Twist-free muscular leg silhouette (right_edge = front of leg, left_edge = rear calf!)
    let (leg_poly, front, back) = sculpted_limb(
        &[
            (hip, 0.28, 0.26),
            (knee, 0.19, 0.17),
            (calf, 0.13, 0.16), // bulging gastrocnemius calf muscle!
            (ankle, 0.085, 0.085),
            (foot, 0.075, 0.065),
        ],
        mat,
        0.020,
    );
    out.push(leg_poly);

    // Three-toed clawed bird-like foot
    out.push(poly(
        &[
            foot + v(-0.14, 0.02),
            foot + v(0.26, -0.02),
            foot + v(0.28, -0.07),
            foot + v(-0.12, -0.06),
        ],
        mat,
        0.016,
        true,
    ));
    out.push(poly(&[foot + v(0.24, -0.02), foot + v(0.40, -0.07), foot + v(0.24, -0.07)], M_IVORY, 0.012, true));

    if is_near {
        // Core shadow along back of thigh & calf + warm highlight on front thigh + ember rim!
        let shad_poly = [
            back[0],
            back[1],
            back[2],
            back[3],
            front[3].lerp(back[3], 0.58),
            front[2].lerp(back[2], 0.55),
            front[1].lerp(back[1], 0.55),
            front[0].lerp(back[0], 0.58),
        ];
        out.push(smooth_poly(&shad_poly, M_REX_CORE_SHAD, 0.01, true, 3));
        out.push(tapered_line(&[front[0].lerp(front[1], 0.15), front[1], front[2]], M_REX_RIM, 0.018));
        out.push(tapered_line(&[back[0].lerp(back[1], 0.15), back[1], back[2]], M_CREASE_INK, 0.018));
    }
}

// ============================================================================
// UNIFIED SEAMLESS TRICERATOPS ANATOMICAL RIG (Facing Left!)
// ============================================================================

#[derive(Clone, Copy)]
struct TriPose {
    hip: Vec2,
    body_pitch: f32,
    head_pitch: f32,
    stride: f32,
}

fn draw_triceratops(p: TriPose) -> Vec<Stroke> {
    let mut out = Vec::new();
    let hip = p.hip;
    let bp = p.body_pitch;

    let chest = hip + rot(v(-0.76, -0.06), bp);
    let head_base = chest + rot(v(-0.34, 0.04), bp);

    // 1. Far pillar legs (occluded shadow)
    draw_tri_leg(&mut out, hip + v(0.32, -0.14), p.stride + PI, M_TRI_FAR, true, false);
    draw_tri_leg(&mut out, chest + v(-0.08, -0.18), p.stride + 0.6, M_TRI_FAR, false, false);

    // 2. UNIFIED SEAMLESS BODY + HEAVY TAIL
    let tri_spine = [
        (hip + rot(v(1.92, -0.46), bp), 0.035, 0.035),
        (hip + rot(v(1.44, -0.34), bp), 0.12, 0.10),
        (hip + rot(v(0.94, -0.14), bp), 0.25, 0.21),
        (hip + rot(v(0.48, 0.00), bp), 0.45, 0.37),
        (hip + rot(v(0.02, 0.08), bp), 0.58, 0.48),
        (chest + rot(v(0.12, 0.06), bp), 0.52, 0.44),
        (head_base + rot(v(0.08, 0.02), bp), 0.35, 0.31),
    ];
    let (body_poly, upper, lower) = sculpted_body(&tri_spine, M_TRI_BASE, 0.022);
    out.push(body_poly);

    // Painterly dorsal highlight plane catching twilight sky
    let mut top_plane: Vec<Vec2> = upper[1..=5].to_vec();
    for i in (1..=5).rev() {
        top_plane.push(upper[i].lerp(tri_spine[i].0, 0.42));
    }
    out.push(smooth_poly(&top_plane, M_TRI_HIGHLIGHT, 0.01, true, 4));

    // Core underside shadow + flank hide-wrinkle ink lines + volcanic rim highlight
    let mut core_shad: Vec<Vec2> = lower[1..=5].to_vec();
    for i in (1..=5).rev() {
        core_shad.push(tri_spine[i].0.lerp(lower[i], 0.54));
    }
    out.push(smooth_poly(&core_shad, M_TRI_CORE_SHAD, 0.01, true, 4));
    out.push(tapered_line(&[upper[1], upper[2], upper[3], upper[4], upper[5]], M_TRI_RIM, 0.024));
    out.push(tapered_line(&[hip + rot(v(-0.08, 0.34), bp), hip + rot(v(0.06, -0.16), bp)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[hip + rot(v(0.26, 0.28), bp), hip + rot(v(0.36, -0.14), bp)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[chest + rot(v(0.06, 0.28), bp), chest + rot(v(0.18, -0.12), bp)], M_CREASE_INK, 0.015));

    // 3. Near Muscular Pillar Legs (TWIST-FREE sculpted_limb!)
    draw_tri_leg(&mut out, hip + v(0.22, -0.10), p.stride, M_TRI_BASE, true, true);
    draw_tri_leg(&mut out, chest + v(0.04, -0.14), p.stride + PI + 0.5, M_TRI_BASE, false, true);

    // 4. Sculpted Triceratops Frill, Hooked Beak, & Three Curved Ivory Horns!
    let ha = bp + p.head_pitch;
    let htx = |lx: f32, lz: f32| head_base + rot(v(lx, lz), ha);

    // Far brow horn (peeking slightly higher behind skull)
    out.push(smooth_poly(
        &[
            htx(-0.22, 0.28),
            htx(-0.76, 0.39),
            htx(-1.20, 0.45),
            htx(-0.74, 0.27),
            htx(-0.20, 0.16),
        ],
        M_IVORY,
        0.016,
        true,
        4,
    ));

    // Massive scalloped frill crest
    let frill = [
        htx(-0.10, -0.20),
        htx(0.36, -0.10),
        htx(0.54, 0.26),
        htx(0.48, 0.68),
        htx(0.18, 0.94),
        htx(-0.14, 0.86),
        htx(-0.28, 0.52),
    ];
    out.push(smooth_poly(&frill, M_TRI_FRILL, 0.024, true, 5));
    // Sculpted frill shading, display blotch, and vascular bone grooves
    out.push(smooth_poly(
        &[htx(-0.08, -0.18), htx(0.34, -0.08), htx(0.46, 0.20), htx(0.10, 0.14)],
        M_TRI_CORE_SHAD,
        0.01,
        true,
        3,
    ));
    out.push(ellipse(htx(0.18, 0.55).x, htx(0.18, 0.55).y, 0.17, 0.13, 12, M_TRI_FRILL_MARK, 0.01));
    out.push(tapered_line(&[htx(0.02, 0.22), htx(0.32, 0.44)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[htx(0.04, 0.36), htx(0.20, 0.76)], M_CREASE_INK, 0.016));
    out.push(tapered_line(&[htx(-0.04, 0.42), htx(-0.06, 0.74)], M_CREASE_INK, 0.014));

    // Epoccipital osteoderm spikes ringing the frill
    for &(sx, sz, dx, dz) in &[
        (0.50, 0.26, 0.10, 0.04),
        (0.46, 0.52, 0.11, 0.06),
        (0.34, 0.80, 0.08, 0.10),
        (0.12, 0.92, 0.02, 0.11),
        (-0.10, 0.84, -0.06, 0.09),
    ] {
        out.push(poly(
            &[
                htx(sx - dz * 0.4, sz + dx * 0.4),
                htx(sx + dx, sz + dz),
                htx(sx + dz * 0.4, sz - dx * 0.4),
            ],
            M_IVORY,
            0.013,
            true,
        ));
    }
    out.push(tapered_line(&[htx(0.46, 0.68), htx(0.18, 0.93), htx(-0.12, 0.85)], M_TRI_RIM, 0.024));

    // Sculpted skull, cheek horn & hooked keratin beak
    let skull = [
        htx(0.04, 0.28),
        htx(-0.26, 0.28),
        htx(-0.58, 0.12),
        htx(-0.85, -0.10),
        htx(-0.74, -0.29),
        htx(-0.34, -0.29),
        htx(0.08, -0.20),
    ];
    out.push(smooth_poly(&skull, M_TRI_BASE, 0.022, true, 4));
    out.push(smooth_poly(
        &[htx(-0.72, -0.27), htx(-0.34, -0.27), htx(0.06, -0.18), htx(-0.36, -0.15)],
        M_TRI_CORE_SHAD,
        0.01,
        true,
        3,
    ));
    // Sculpted epijugal cheek spike & beak line
    out.push(poly(&[htx(-0.04, -0.14), htx(0.10, -0.22), htx(0.04, -0.06)], M_TRI_BASE, 0.016, true));
    out.push(tapered_line(&[htx(-0.80, -0.18), htx(-0.40, -0.15)], M_CREASE_INK, 0.018));

    let eye = htx(-0.18, 0.12);
    out.push(ellipse(eye.x, eye.y, 0.048, 0.038, 10, M_EYE_AMBER, 0.012));
    out.push(ellipse(eye.x - 0.01, eye.y, 0.020, 0.020, 8, M_PUPIL, 0.008));
    out.push(ellipse(htx(-0.58, -0.02).x, htx(-0.58, -0.02).y, 0.032, 0.020, 8, M_PUPIL, 0.01));

    // Nose horn
    out.push(poly(&[htx(-0.58, 0.10), htx(-0.76, 0.35), htx(-0.46, 0.14)], M_IVORY, 0.014, true));

    // Near Long Curved Brow Horn with lower shading & dark weathered keratin tip!
    let horn = [
        htx(-0.14, 0.24),
        htx(-0.72, 0.33),
        htx(-1.32, 0.35),
        htx(-0.72, 0.18),
        htx(-0.16, 0.11),
    ];
    out.push(smooth_poly(&horn, M_IVORY, 0.018, true, 4));
    out.push(smooth_poly(
        &[htx(-0.18, 0.12), htx(-0.72, 0.19), htx(-1.12, 0.30), htx(-0.70, 0.24), htx(-0.18, 0.18)],
        M_HORN_SHADE,
        0.01,
        true,
        3,
    ));
    out.push(poly(&[htx(-1.02, 0.33), htx(-1.32, 0.35), htx(-1.02, 0.24)], M_HORN_TIP, 0.014, true));
    // Weathered keratin growth rings at horn base
    out.push(tapered_line(&[htx(-0.28, 0.25), htx(-0.26, 0.13)], M_CREASE_INK, 0.013));
    out.push(tapered_line(&[htx(-0.42, 0.27), htx(-0.40, 0.15)], M_CREASE_INK, 0.013));

    out
}

fn draw_tri_leg(out: &mut Vec<Stroke>, top: Vec2, phase: f32, mat: usize, is_hind: bool, is_near: bool) {
    let swing = phase.sin() * 0.24;
    let lift = phase.cos().max(0.0) * 0.12;
    let mid = top + v(if is_hind { -0.06 } else { 0.06 } + swing * 0.42, -0.38 + lift * 0.32);
    let foot = v(mid.x + swing * 0.26, (-1.22 + lift * 0.40).min(mid.y - 0.22));

    // Twist-free pillar leg (right = rear side, left = front side facing left!)
    let (leg_poly, right, left) = sculpted_limb(
        &[(top, 0.22, 0.21), (mid, 0.16, 0.15), (foot, 0.13, 0.12)],
        mat,
        0.019,
    );
    out.push(leg_poly);

    if is_near {
        let shad_poly = [
            right[0],
            right[1],
            right[2],
            left[2].lerp(right[2], 0.56),
            left[1].lerp(right[1], 0.56),
            left[0].lerp(right[0], 0.56),
        ];
        out.push(smooth_poly(&shad_poly, M_TRI_CORE_SHAD, 0.01, true, 3));
        out.push(tapered_line(&[left[0], left[1], left[2]], M_TRI_RIM, 0.016));
        out.push(tapered_line(&[right[0], right[1], right[2]], M_CREASE_INK, 0.016));
    }

    // Broad three-hoofed keratin foot
    out.push(poly(
        &[
            foot + v(-0.15, 0.02),
            foot + v(0.11, 0.02),
            foot + v(0.11, -0.06),
            foot + v(-0.17, -0.06),
        ],
        M_HORN_TIP,
        0.014,
        true,
    ));
}

// ============================================================================
// MATHEMATICALLY SPACED COMBAT CHOREOGRAPHY (432 Frames = 36s!)
// ============================================================================
// Exact reach math:
// - T-Rex snout tip = rex.hip.x + 2.42
// - Triceratops horn tip = tri.hip.x - 2.40
// -> Clean jaw-meets-horn lock at tri_x - rex_x ≈ 4.50 (rex_x = -2.18, tri_x = +2.32)!
// -> Clean horn-to-chest charge at tri_x - rex_x ≈ 3.60 (rex_x = -1.95, tri_x = +1.65) with T-Rex rearing UP!

struct BattleState {
    rex: TRexPose,
    tri: TriPose,
    shake_x: f32,
    shake_z: f32,
    impact_pos: Option<Vec2>,
    impact_strength: f32,
    roar_active: bool,
    dust_events: Vec<(Vec2, f32)>,
}

fn smoothstep(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn evaluate_choreography(f: i32) -> BattleState {
    let mut dust = Vec::new();
    let mut shake_x = 0.0f32;
    let mut shake_z = 0.0f32;
    let mut impact_pos = None;
    let mut impact_strength = 0.0f32;
    let mut roar_active = false;

    let (rex, tri) = if f <= 72 {
        // BEAT 1: Standoff & thunderous opening roar
        let u = (f - 1) as f32 / 71.0;
        let walk_u = (u / 0.48).min(1.0);
        let rex_x = -3.75 + smoothstep(walk_u) * 1.10; // ends at -2.65
        let roar_u = if u > 0.50 && u < 0.90 { ((u - 0.50) / 0.40 * PI).sin() } else { 0.0 };
        roar_active = roar_u > 0.45;
        if roar_active {
            shake_x = (f as f32 * 2.7).sin() * 0.032;
            shake_z = (f as f32 * 3.3).cos() * 0.024;
        }
        if walk_u < 1.0 && f % 12 < 4 {
            dust.push((v(rex_x, -1.25), 0.72));
        }

        let tri_u = (u / 0.42).min(1.0);
        let tri_x = 3.70 - smoothstep(tri_u) * 1.00; // ends at +2.70
        let scrape = if u > 0.55 { (f as f32 * 0.7).sin() * 0.45 } else { f as f32 * 0.45 };
        if u > 0.58 && f % 14 < 5 {
            dust.push((v(tri_x - 0.85, -1.24), 0.65));
        }

        (
            TRexPose {
                hip: v(rex_x, -0.18),
                body_pitch: -0.04 + roar_u * 0.24,
                neck_pitch: 0.12 + roar_u * 0.34,
                head_pitch: roar_u * 0.26,
                jaw_open: roar_u * 0.95,
                tail_wave: f as f32 * 0.22,
                tail_whip: 0.0,
                stride: if walk_u < 1.0 { f as f32 * 0.48 } else { 0.0 },
            },
            TriPose {
                hip: v(tri_x, -0.30),
                body_pitch: if u > 0.65 { -0.06 } else { 0.0 },
                head_pitch: if u > 0.55 { -0.10 } else { 0.04 },
                stride: scrape,
            },
        )
    } else if f <= 156 {
        // BEAT 2: JAWS-MEET-HORNS CLASH! (rex_x = -2.18, tri_x = +2.32 -> jaws bite right onto ivory brow horns at x = +0.08!)
        let u = (f - 73) as f32 / 83.0;
        let charge = smoothstep((u / 0.46).min(1.0));
        let strain = if u >= 0.46 { ((u - 0.46) * 18.0).sin() * 0.10 } else { 0.0 };
        let rex_x = -2.65 + charge * 0.47 + strain; // -2.18 at clash!
        let tri_x = 2.70 - charge * 0.38 + strain;  // +2.32 at clash!

        if u >= 0.44 && u <= 0.70 {
            let hit = ((u - 0.44) / 0.26 * PI).sin();
            impact_pos = Some(v(0.08, 0.20)); // Exact jaw-to-horn contact point!
            impact_strength = hit;
            shake_x = (f as f32 * 3.9).sin() * 0.13 * hit;
            shake_z = (f as f32 * 4.7).cos() * 0.09 * hit;
            dust.push((v(rex_x, -1.25), 1.15 * hit));
            dust.push((v(tri_x, -1.25), 1.15 * hit));
        }

        (
            TRexPose {
                hip: v(rex_x, -0.20),
                body_pitch: -0.14 * charge,
                neck_pitch: -0.10 * charge,
                head_pitch: -0.05,
                jaw_open: if u < 0.46 { 0.90 } else { 0.52 },
                tail_wave: f as f32 * 0.35,
                tail_whip: 0.0,
                stride: if u < 0.46 { f as f32 * 0.80 } else { 0.3 },
            },
            TriPose {
                hip: v(tri_x, -0.31),
                body_pitch: -0.08 * charge,
                // Slight upward tilt (-0.06) points horns squarely into T-Rex's snapping jaws!
                head_pitch: -0.06 * charge + if u >= 0.46 { 0.06 * ((u - 0.46) * 12.0).sin() } else { 0.0 },
                stride: if u < 0.46 { f as f32 * 0.78 } else { 0.2 },
            },
        )
    } else if f <= 240 {
        // BEAT 3: T-REX EXPLOSIVE TAIL WHIP & TRICERATOPS STAGGER BACK!
        let u = (f - 157) as f32 / 83.0;
        let whip = if u > 0.22 && u < 0.65 { ((u - 0.22) / 0.43 * PI).sin() } else { 0.0 };
        let tri_skid = smoothstep(((u - 0.38) / 0.45).clamp(0.0, 1.0));
        let rex_x = -2.18 - smoothstep((u / 0.35).min(1.0)) * 0.32; // -2.50
        let tri_x = 2.32 + tri_skid * 0.98; // skids back to +3.30!

        if u > 0.36 && u < 0.56 {
            let hit = ((u - 0.36) / 0.20 * PI).sin();
            impact_pos = Some(v(0.55, 0.05));
            impact_strength = hit * 0.85;
            shake_x = (f as f32 * 4.1).sin() * 0.10 * hit;
            shake_z = (f as f32 * 3.5).cos() * 0.07 * hit;
            dust.push((v(tri_x, -1.25), 1.25 * hit));
        }

        (
            TRexPose {
                hip: v(rex_x, -0.18),
                body_pitch: 0.16 * whip,
                neck_pitch: 0.18 * whip,
                head_pitch: 0.12,
                jaw_open: 0.62 * whip,
                tail_wave: f as f32 * 0.45,
                tail_whip: whip * 1.45,
                stride: f as f32 * 0.35,
            },
            TriPose {
                hip: v(tri_x, -0.30),
                body_pitch: -0.10 * whip,
                head_pitch: -0.14 * whip + 0.14 * tri_skid,
                stride: if tri_skid > 0.0 && tri_skid < 0.95 { f as f32 * 0.65 } else { 0.0 },
            },
        )
    } else if f <= 336 {
        // BEAT 4: TRICERATOPS FULL-SPEED HORN CHARGE & T-REX REARING RECOIL!
        // At impact (u ≈ 0.52): tri_x ≈ +1.72 (horn tip at -0.68), rex_x ≈ -2.05 (chest at -1.15 -> clean horn-to-chest ram!)
        let u = (f - 241) as f32 / 95.0;
        let charge = smoothstep((u / 0.48).min(1.0));
        let hit_recoil = smoothstep(((u - 0.44) / 0.44).clamp(0.0, 1.0));

        let tri_x = 3.30 - charge * 1.58; // charges to +1.72!
        let rex_x = -2.50 + charge * 0.42 - hit_recoil * 0.95; // -2.08 at impact -> knocked back to -3.03!

        if u < 0.48 && f % 6 < 3 {
            dust.push((v(tri_x + 0.4, -1.25), 0.95));
        }
        if u >= 0.45 && u <= 0.68 {
            let hit = ((u - 0.45) / 0.23 * PI).sin();
            impact_pos = Some(v(rex_x + 1.15, 0.16)); // Horn slams cleanly into T-Rex chest/ribcage!
            impact_strength = hit * 1.15;
            shake_x = (f as f32 * 4.5).sin() * 0.15 * hit;
            shake_z = (f as f32 * 5.1).cos() * 0.11 * hit;
            roar_active = hit > 0.4;
            dust.push((v(rex_x, -1.25), 1.35 * hit));
        }

        (
            TRexPose {
                hip: v(rex_x, -0.18 + hit_recoil * (1.0 - hit_recoil) * 0.34),
                body_pitch: -0.10 * (1.0 - hit_recoil) + 0.36 * hit_recoil,
                neck_pitch: 0.42 * hit_recoil,
                head_pitch: 0.30 * hit_recoil,
                jaw_open: if u > 0.42 && u < 0.84 { 0.95 } else { 0.34 },
                tail_wave: f as f32 * 0.42,
                tail_whip: 0.0,
                stride: f as f32 * 0.55,
            },
            TriPose {
                hip: v(tri_x, -0.32),
                body_pitch: 0.08 * (1.0 - hit_recoil) - 0.08 * hit_recoil,
                // Lowers horns horizontally (+0.14) during charge, then thrusts horns UP (-0.22) on impact!
                head_pitch: 0.14 * (1.0 - hit_recoil) - 0.22 * hit_recoil,
                stride: if u < 0.52 { f as f32 * 1.05 } else { 0.0 },
            },
        )
    } else {
        // BEAT 5: HEAVY BREATHING STANDOFF & T-REX RETREAT INTO VOLCANIC MIST!
        let u = (f - 337) as f32 / 95.0;
        let retreat = smoothstep(((u - 0.35) / 0.65).clamp(0.0, 1.0));
        let breath = (f as f32 * 0.30).sin();
        let rex_x = -3.03 - retreat * 1.50;
        let tri_x = 1.72 + smoothstep((u / 0.35).min(1.0)) * 0.35;
        roar_active = u > 0.12 && u < 0.32;

        (
            TRexPose {
                hip: v(rex_x, -0.18 + breath * 0.024),
                body_pitch: 0.06 + breath * 0.04,
                neck_pitch: 0.16 + if roar_active { 0.20 } else { 0.0 },
                head_pitch: 0.08 + if roar_active { 0.15 } else { 0.0 },
                jaw_open: if roar_active { 0.80 } else { 0.12 },
                tail_wave: f as f32 * 0.18,
                tail_whip: 0.0,
                stride: if retreat > 0.0 { f as f32 * 0.42 } else { 0.0 },
            },
            TriPose {
                hip: v(tri_x, -0.30 + breath * 0.02),
                body_pitch: -0.04,
                head_pitch: 0.04 + breath * 0.05,
                stride: 0.0,
            },
        )
    };

    BattleState {
        rex,
        tri,
        shake_x,
        shake_z,
        impact_pos,
        impact_strength,
        roar_active,
        dust_events: dust,
    }
}

fn build_vfx(f: i32, state: &BattleState, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();

    // Drifting glowing volcanic embers
    let mut ember_pts = Vec::new();
    for i in 0..24 {
        let seed = i as f32 * 1.732;
        let ex = -5.2 + ((seed * 11.3 + f as f32 * 0.048) % 10.4);
        let ez = -1.7 + ((seed * 7.9 + f as f32 * 0.034) % 4.6);
        let rad = 0.022 + (seed * 3.1 + f as f32 * 0.2).sin().abs() * 0.024;
        ember_pts.push(StrokePoint::new(ex, 0.0, ez, rad));
    }
    let mut embers = Stroke::new(ember_pts, M_EMBER_DOT);
    embers.hardness = 0.72;
    out.push(embers);

    for &(pos, strength) in &state.dust_events {
        for k in 0..3 {
            let ox = (k as f32 - 1.0) * 0.30 * strength;
            let oz = (k as f32 * 0.12 + 0.08) * strength;
            out.push(ellipse(pos.x + shake.x + ox, pos.y + shake.y + oz, 0.30 * strength, 0.16 * strength, 10, M_DUST, 0.01));
        }
    }

    // Roar saliva spray emitted from the ACTUAL computed T-Rex mouth position!
    if state.roar_active {
        let mouth = trex_mouth_world(state.rex) + shake;
        for k in 0..3 {
            let sp = (f % 8) as f32 * 0.07 + k as f32 * 0.14;
            out.push(tapered_line(
                &[mouth + v(sp, 0.05 - k as f32 * 0.07), mouth + v(sp + 0.24, 0.01 - k as f32 * 0.10)],
                M_SALIVA,
                0.020,
            ));
        }
    }

    if let Some(ip) = state.impact_pos {
        let p = ip + shake;
        let s = state.impact_strength;
        out.push(ellipse(p.x, p.y, 0.42 * s, 0.42 * s, 14, M_LAVA_GLOW, 0.01));
        for k in 0..7 {
            let a = (k as f32 / 7.0) * TAU + (f as f32 * 0.4);
            let p0 = p + Vec2::new(a.cos(), a.sin()) * (0.12 * s);
            let p1 = p + Vec2::new(a.cos(), a.sin()) * (0.64 * s);
            out.push(tapered_line(&[p0, p1], M_SPARK, 0.032 * s));
        }
    }

    out
}

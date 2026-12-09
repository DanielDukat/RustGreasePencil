// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Generates a full 5-minute (3,600 frames @ 12 fps) multi-layer Grease Pencil v3 animated
//! short film: "From Grizzly to Teddy" (8 chapters + Title Card + End Credits).
//!
//! Outputs:
//! - `examples/grizzly_to_teddy_5min.gpencil.json` (editable in RustGreasePencil GUI!)
//! - `examples/grizzly_to_teddy_5min.mp4` (5:00 exact H.264 video @ 12 fps, 854x480)
//! - `examples/grizzly_to_teddy_storyboard.png` (10-panel overview of all acts)

use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Instant;

use glam::Vec3;
use gp_core::{
    io, primitives, CurveType, Drawing, DrawingPlane, GpMaterial, GpProject, GreasePencil,
    KeyframeType, Stroke, StrokePoint, StrokeRenderMode,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

// Material index constants (0..5 are default palette; custom start at 6)
const M_SKY_TITLE: usize = 6;
const M_SKY_FOREST_GLOOM: usize = 7;
const M_SKY_SUNNY: usize = 8;
const M_SKY_RAIN: usize = 9;
const M_SKY_SUNSET: usize = 10;
const M_SKY_MAGIC_NIGHT: usize = 11;
const M_BEDROOM_WALL: usize = 12;
const M_BEDROOM_WALL_DARK: usize = 13;
const M_PINE_DARK: usize = 14;
const M_PINE_MID: usize = 15;
const M_TRUNK_BROWN: usize = 16;
const M_GROUND_FOREST: usize = 17;
const M_GROUND_MEADOW: usize = 18;
const M_GROUND_NIGHT: usize = 19;
const M_CAVE_ROCK: usize = 20;
const M_CAVE_DARK: usize = 21;
const M_RIVER_BLUE: usize = 22;
const M_WATER_SPLASH: usize = 23;
const M_GRIZZLY_DARK: usize = 24;
const M_GRIZZLY_MID: usize = 25;
const M_TEDDY_HONEY: usize = 26;
const M_TEDDY_CREAM: usize = 27;
const M_CLAW_WHITE: usize = 28;
const M_ANGRY_EYE: usize = 29;
const M_DARK_EYE: usize = 30;
const M_NOSE_DARK: usize = 31;
const M_MOUTH_RED: usize = 32;
const M_STITCH_LINE: usize = 33;
const M_BOW_RED: usize = 34;
const M_ROAR_ORANGE: usize = 35;
const M_HIVE_GOLD: usize = 36;
const M_BEE_YELLOW: usize = 37;
const M_THORN_DARK: usize = 38;
const M_PAIN_RED: usize = 39;
const M_RAIN_BLUE: usize = 40;
const M_BUNNY_WHITE: usize = 41;
const M_BUNNY_PINK: usize = 42;
const M_FLOWER_PINK: usize = 43;
const M_BIRD_BLUE: usize = 44;
const M_BERRY_RED: usize = 45;
const M_CHILD_COAT: usize = 46;
const M_CHILD_SKIN: usize = 47;
const M_CHILD_HAIR: usize = 48;
const M_HEART_PINK: usize = 49;
const M_MAGIC_GOLD_STROKE: usize = 50;
const M_MAGIC_DOT: usize = 51;
const M_MAGIC_GLOW: usize = 52;
const M_SUN_GOLD: usize = 53;
const M_MOON_CREAM: usize = 54;
const M_CLOUD_WHITE: usize = 55;
const M_BED_WOOD: usize = 56;
const M_QUILT_BLUE: usize = 57;
const M_PILLOW_WHITE: usize = 58;
const M_LAMP_GLOW: usize = 59;
const M_TEXT_GOLD: usize = 60;
const M_TEXT_WHITE: usize = 61;
const M_TEXT_DARK: usize = 62;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    println!("Building 5-minute (3,600-frame @ 12 fps) Grease Pencil movie: From Grizzly to Teddy...");

    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = 3600;
    project.timeline.current_frame = 1;
    project.timeline.fps = 12.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("GrizzlyToTeddy");
    gp.background_color = [0.10, 0.12, 0.20, 1.0];
    gp.onion_skinning.enabled = false;

    setup_materials(gp);

    gp.root_group.children.clear();
    gp.drawings.clear();

    let layers = [
        ("Backdrop", 2.2),
        ("SkyFX", 1.8),
        ("TreesBack", 1.15),
        ("Ground", 0.30),
        ("PropsBack", 0.10),
        ("Bear", 0.00),
        ("Friends", -0.05),
        ("PropsFront", -0.10),
        ("MagicFX", -0.15),
        ("Overlay", -0.20),
    ];
    for (name, y) in layers {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "Bear".to_string();

    // 10 chapters totaling exactly 3,600 frames @ 12 fps = 5:00
    build_title_card(gp, 1, 96);
    build_act1_grumpy_grizzly(gp, 97, 516);
    build_act2_beehive_disaster(gp, 517, 972);
    build_act3_thorny_paw_rain(gp, 973, 1428);
    build_act4_tiny_bunny_helps(gp, 1429, 1884);
    build_act5_learning_gentle(gp, 1885, 2340);
    build_act6_child_and_ribbon(gp, 2341, 2796);
    build_act7_starlight_transformation(gp, 2797, 3252);
    build_act8_cozy_bedroom_bedtime(gp, 3253, 3540);
    build_end_credits(gp, 3541, 3600);

    println!(
        "Built 3,600-frame GPv3 scene ({} drawings in pool) in {:.2}s",
        gp.drawings.len(),
        t0.elapsed().as_secs_f32()
    );

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    // 1. Save editable GPv3 project JSON
    let json_path = out_dir.join("grizzly_to_teddy_5min.gpencil.json");
    let t_save = Instant::now();
    io::save_project_json(&project, &json_path)?;
    let json_mb = std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        json_mb,
        t_save.elapsed().as_secs_f32()
    );

    // 2. Render full 5:00 MP4 (854x480 @ 12 fps, parallel across CPU cores)
    let mut cam = ViewportCamera::front();
    cam.distance = 7.4;
    let mp4_path = out_dir.join("grizzly_to_teddy_5min.mp4");
    let opts = AnimationExportOptions::from_project(&project, 854, 480, false);
    println!(
        "Rendering 3,600 frames (854x480 @ 12 fps = 5:00) to {}...",
        mp4_path.display()
    );
    let t_vid = Instant::now();
    let rendered = export_video(&project, &cam, &mp4_path, &opts)?;
    let mp4_mb = std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Exported {rendered}-frame 5:00 MP4 ({:.2} MB) in {:.2}s!",
        mp4_mb,
        t_vid.elapsed().as_secs_f32()
    );

    // 3. Render 10-panel (5x2) storyboard overview across every chapter
    let picks = [48, 280, 740, 1220, 1680, 2120, 2600, 3060, 3440, 3570];
    let tw = 320u32;
    let th = 180u32;
    let cols = 5u32;
    let rows = 2u32;
    let sw = tw * cols;
    let sh = th * rows;
    let mut sheet = vec![20u8; (sw * sh * 4) as usize];
    for (i, &f) in picks.iter().enumerate() {
        let col = (i as u32) % cols;
        let row = (i as u32) / cols;
        let frame_rgba = render_scene_rgba(&project, &cam, f, tw, th, false);
        for y in 0..th {
            let s_off = (y * tw * 4) as usize;
            let d_off = (((row * th + y) * sw + col * tw) * 4) as usize;
            sheet[d_off..d_off + (tw * 4) as usize]
                .copy_from_slice(&frame_rgba[s_off..s_off + (tw * 4) as usize]);
        }
    }
    let sheet_path = out_dir.join("grizzly_to_teddy_storyboard.png");
    std::fs::write(&sheet_path, encode_png(&sheet, sw, sh)?)?;
    println!("Saved 10-panel storyboard to {}", sheet_path.display());
    println!("Total elapsed: {:.2}s", t0.elapsed().as_secs_f32());
    Ok(())
}

fn setup_materials(gp: &mut GreasePencil) {
    let add = |gp: &mut GreasePencil, name: &str, s: bool, f: bool, sr: [f32; 4], fr: [f32; 4]| {
        let mut m = GpMaterial::solid_stroke(name, sr);
        m.show_stroke = s;
        m.show_fill = f;
        m.fill_rgba = fr;
        gp.add_material(m)
    };
    assert_eq!(add(gp, "SkyTitle", false, true, [0.0; 4], [0.14, 0.14, 0.24, 1.0]), M_SKY_TITLE);
    assert_eq!(add(gp, "SkyForestGloom", false, true, [0.0; 4], [0.56, 0.66, 0.72, 1.0]), M_SKY_FOREST_GLOOM);
    assert_eq!(add(gp, "SkySunny", false, true, [0.0; 4], [0.64, 0.86, 0.99, 1.0]), M_SKY_SUNNY);
    assert_eq!(add(gp, "SkyRain", false, true, [0.0; 4], [0.30, 0.36, 0.46, 1.0]), M_SKY_RAIN);
    assert_eq!(add(gp, "SkySunset", false, true, [0.0; 4], [0.97, 0.68, 0.48, 1.0]), M_SKY_SUNSET);
    assert_eq!(add(gp, "SkyMagicNight", false, true, [0.0; 4], [0.08, 0.10, 0.24, 1.0]), M_SKY_MAGIC_NIGHT);
    assert_eq!(add(gp, "BedroomWall", false, true, [0.0; 4], [0.95, 0.90, 0.82, 1.0]), M_BEDROOM_WALL);
    assert_eq!(add(gp, "BedroomWallDark", false, true, [0.0; 4], [0.22, 0.24, 0.36, 1.0]), M_BEDROOM_WALL_DARK);
    assert_eq!(add(gp, "PineDark", true, true, [0.08, 0.20, 0.14, 1.0], [0.13, 0.30, 0.20, 1.0]), M_PINE_DARK);
    assert_eq!(add(gp, "PineMid", true, true, [0.12, 0.30, 0.18, 1.0], [0.20, 0.46, 0.26, 1.0]), M_PINE_MID);
    assert_eq!(add(gp, "TrunkBrown", true, true, [0.20, 0.11, 0.06, 1.0], [0.38, 0.22, 0.12, 1.0]), M_TRUNK_BROWN);
    assert_eq!(add(gp, "GroundForest", true, true, [0.16, 0.30, 0.16, 1.0], [0.24, 0.44, 0.22, 1.0]), M_GROUND_FOREST);
    assert_eq!(add(gp, "GroundMeadow", true, true, [0.22, 0.48, 0.20, 1.0], [0.36, 0.70, 0.32, 1.0]), M_GROUND_MEADOW);
    assert_eq!(add(gp, "GroundNight", true, true, [0.08, 0.14, 0.18, 1.0], [0.12, 0.22, 0.24, 1.0]), M_GROUND_NIGHT);
    assert_eq!(add(gp, "CaveRock", true, true, [0.20, 0.20, 0.24, 1.0], [0.38, 0.38, 0.42, 1.0]), M_CAVE_ROCK);
    assert_eq!(add(gp, "CaveDark", false, true, [0.0; 4], [0.14, 0.14, 0.18, 1.0]), M_CAVE_DARK);
    assert_eq!(add(gp, "RiverBlue", true, true, [0.14, 0.42, 0.66, 1.0], [0.24, 0.62, 0.88, 1.0]), M_RIVER_BLUE);
    assert_eq!(add(gp, "WaterSplash", true, false, [0.92, 0.97, 1.0, 0.92], [0.0; 4]), M_WATER_SPLASH);
    assert_eq!(add(gp, "GrizzlyDark", true, true, [0.16, 0.09, 0.05, 1.0], [0.32, 0.20, 0.12, 1.0]), M_GRIZZLY_DARK);
    assert_eq!(add(gp, "GrizzlyMid", true, true, [0.24, 0.14, 0.07, 1.0], [0.50, 0.32, 0.18, 1.0]), M_GRIZZLY_MID);
    assert_eq!(add(gp, "TeddyHoney", true, true, [0.40, 0.24, 0.10, 1.0], [0.76, 0.50, 0.26, 1.0]), M_TEDDY_HONEY);
    assert_eq!(add(gp, "TeddyCream", true, true, [0.48, 0.34, 0.18, 1.0], [0.95, 0.85, 0.68, 1.0]), M_TEDDY_CREAM);
    assert_eq!(add(gp, "ClawWhite", true, true, [0.25, 0.22, 0.20, 1.0], [0.96, 0.94, 0.88, 1.0]), M_CLAW_WHITE);
    assert_eq!(add(gp, "AngryEye", true, true, [0.10, 0.06, 0.04, 1.0], [1.0, 0.88, 0.28, 1.0]), M_ANGRY_EYE);
    assert_eq!(add(gp, "DarkEye", false, true, [0.0; 4], [0.07, 0.07, 0.10, 1.0]), M_DARK_EYE);
    assert_eq!(add(gp, "NoseDark", true, true, [0.08, 0.05, 0.04, 1.0], [0.18, 0.12, 0.10, 1.0]), M_NOSE_DARK);
    assert_eq!(add(gp, "MouthRed", true, true, [0.25, 0.05, 0.06, 1.0], [0.72, 0.18, 0.20, 1.0]), M_MOUTH_RED);
    assert_eq!(add(gp, "StitchLine", true, false, [0.34, 0.20, 0.10, 0.85], [0.0; 4]), M_STITCH_LINE);
    assert_eq!(add(gp, "BowRed", true, true, [0.48, 0.06, 0.08, 1.0], [0.90, 0.18, 0.22, 1.0]), M_BOW_RED);
    assert_eq!(add(gp, "RoarOrange", true, false, [0.98, 0.45, 0.12, 0.90], [0.0; 4]), M_ROAR_ORANGE);
    assert_eq!(add(gp, "HiveGold", true, true, [0.55, 0.36, 0.06, 1.0], [0.94, 0.72, 0.18, 1.0]), M_HIVE_GOLD);
    assert_eq!(add(gp, "BeeYellow", true, true, [0.10, 0.08, 0.05, 1.0], [1.0, 0.86, 0.15, 1.0]), M_BEE_YELLOW);
    assert_eq!(add(gp, "ThornDark", true, true, [0.14, 0.08, 0.06, 1.0], [0.30, 0.18, 0.12, 1.0]), M_THORN_DARK);
    assert_eq!(add(gp, "PainRed", true, false, [0.96, 0.22, 0.18, 0.92], [0.0; 4]), M_PAIN_RED);
    assert_eq!(add(gp, "RainBlue", true, false, [0.72, 0.85, 0.98, 0.75], [0.0; 4]), M_RAIN_BLUE);
    assert_eq!(add(gp, "BunnyWhite", true, true, [0.50, 0.48, 0.52, 1.0], [0.98, 0.97, 0.99, 1.0]), M_BUNNY_WHITE);
    assert_eq!(add(gp, "BunnyPink", false, true, [0.0; 4], [0.98, 0.70, 0.78, 1.0]), M_BUNNY_PINK);
    assert_eq!(add(gp, "FlowerPink", true, true, [0.55, 0.12, 0.35, 1.0], [0.98, 0.48, 0.74, 1.0]), M_FLOWER_PINK);
    assert_eq!(add(gp, "BirdBlue", true, true, [0.12, 0.32, 0.56, 1.0], [0.30, 0.68, 0.98, 1.0]), M_BIRD_BLUE);
    assert_eq!(add(gp, "BerryRed", true, true, [0.40, 0.06, 0.14, 1.0], [0.86, 0.14, 0.28, 1.0]), M_BERRY_RED);
    assert_eq!(add(gp, "ChildCoat", true, true, [0.14, 0.24, 0.48, 1.0], [0.28, 0.50, 0.88, 1.0]), M_CHILD_COAT);
    assert_eq!(add(gp, "ChildSkin", true, true, [0.55, 0.38, 0.28, 1.0], [0.98, 0.82, 0.70, 1.0]), M_CHILD_SKIN);
    assert_eq!(add(gp, "ChildHair", true, true, [0.20, 0.12, 0.06, 1.0], [0.38, 0.24, 0.12, 1.0]), M_CHILD_HAIR);
    assert_eq!(add(gp, "HeartPink", true, true, [0.62, 0.10, 0.24, 1.0], [0.98, 0.36, 0.54, 1.0]), M_HEART_PINK);
    assert_eq!(add(gp, "MagicGoldStroke", true, false, [1.0, 0.88, 0.34, 0.92], [0.0; 4]), M_MAGIC_GOLD_STROKE);
    let mut magic_dot = GpMaterial::solid_stroke("MagicDot", [1.0, 0.94, 0.48, 0.96]);
    magic_dot.mode = StrokeRenderMode::Dot;
    assert_eq!(gp.add_material(magic_dot), M_MAGIC_DOT);
    assert_eq!(add(gp, "MagicGlow", false, true, [0.0; 4], [1.0, 0.88, 0.38, 0.24]), M_MAGIC_GLOW);
    assert_eq!(add(gp, "SunGold", true, true, [0.96, 0.72, 0.12, 1.0], [1.0, 0.88, 0.32, 1.0]), M_SUN_GOLD);
    assert_eq!(add(gp, "MoonCream", true, true, [0.90, 0.84, 0.56, 1.0], [1.0, 0.96, 0.76, 1.0]), M_MOON_CREAM);
    assert_eq!(add(gp, "CloudWhite", false, true, [0.0; 4], [0.99, 0.99, 1.0, 0.94]), M_CLOUD_WHITE);
    assert_eq!(add(gp, "BedWood", true, true, [0.28, 0.16, 0.08, 1.0], [0.56, 0.34, 0.18, 1.0]), M_BED_WOOD);
    assert_eq!(add(gp, "QuiltBlue", true, true, [0.18, 0.32, 0.54, 1.0], [0.42, 0.64, 0.92, 1.0]), M_QUILT_BLUE);
    assert_eq!(add(gp, "PillowWhite", true, true, [0.65, 0.66, 0.74, 1.0], [0.98, 0.98, 1.0, 1.0]), M_PILLOW_WHITE);
    assert_eq!(add(gp, "LampGlow", false, true, [0.0; 4], [1.0, 0.88, 0.42, 0.26]), M_LAMP_GLOW);
    assert_eq!(add(gp, "TextGold", true, false, [1.0, 0.88, 0.34, 1.0], [0.0; 4]), M_TEXT_GOLD);
    assert_eq!(add(gp, "TextWhite", true, false, [0.98, 0.98, 1.0, 0.96], [0.0; 4]), M_TEXT_WHITE);
    assert_eq!(add(gp, "TextDark", true, false, [0.14, 0.18, 0.26, 0.92], [0.0; 4]), M_TEXT_DARK);
}

// ---- Low-level stroke helpers ----

fn poly(pts: &[(f32, f32)], mat: usize, radius: f32, cyclic: bool) -> Stroke {
    let mut s = Stroke::new(
        pts.iter()
            .map(|&(x, z)| StrokePoint::new(x, 0.0, z, radius))
            .collect(),
        mat,
    );
    s.cyclic = cyclic;
    s
}

fn smooth_poly(pts: &[(f32, f32)], mat: usize, radius: f32, cyclic: bool, res: u32) -> Stroke {
    let mut s = poly(pts, mat, radius, cyclic);
    s.curve_type = CurveType::CatmullRom;
    s.resolution = res;
    s
}

fn rect(x0: f32, z0: f32, x1: f32, z1: f32, mat: usize, radius: f32) -> Stroke {
    poly(&[(x0, z0), (x1, z0), (x1, z1), (x0, z1)], mat, radius, true)
}

fn ellipse(cx: f32, cz: f32, rx: f32, rz: f32, segs: usize, mat: usize, radius: f32) -> Stroke {
    primitives::make_ellipse(
        Vec3::new(cx, 0.0, cz),
        rx,
        rz,
        segs,
        DrawingPlane::FrontXZ,
        radius,
        mat,
    )
}

fn put_drawing(gp: &mut GreasePencil, layer: &str, frame: i32, strokes: Vec<Stroke>) {
    let idx = gp
        .insert_frame(layer, frame, KeyframeType::Keyframe)
        .expect("insert_frame failed");
    gp.drawings[idx] = Drawing { strokes };
}

fn clear_layer_at(gp: &mut GreasePencil, layer: &str, frame: i32) {
    let _ = gp.insert_end_frame(layer, frame);
}

fn clear_all_layers_at(gp: &mut GreasePencil, frame: i32) {
    for l in [
        "Backdrop", "SkyFX", "TreesBack", "Ground", "PropsBack", "Bear", "Friends", "PropsFront",
        "MagicFX", "Overlay",
    ] {
        clear_layer_at(gp, l, frame);
    }
}

fn backdrop_rect(mat: usize) -> Vec<Stroke> {
    vec![rect(-8.0, -5.0, 8.0, 5.0, mat, 0.01)]
}

fn pine_tree(x: f32, base_z: f32, sc: f32, mat: usize) -> Vec<Stroke> {
    vec![
        rect(x - 0.11 * sc, base_z, x + 0.11 * sc, base_z + 0.55 * sc, M_TRUNK_BROWN, 0.022),
        poly(&[(x - 0.72 * sc, base_z + 0.45 * sc), (x, base_z + 1.55 * sc), (x + 0.72 * sc, base_z + 0.45 * sc)], mat, 0.024, true),
        poly(&[(x - 0.58 * sc, base_z + 1.05 * sc), (x, base_z + 2.05 * sc), (x + 0.58 * sc, base_z + 1.05 * sc)], mat, 0.024, true),
        poly(&[(x - 0.42 * sc, base_z + 1.58 * sc), (x, base_z + 2.45 * sc), (x + 0.42 * sc, base_z + 1.58 * sc)], mat, 0.024, true),
    ]
}

fn heart(cx: f32, cz: f32, sc: f32) -> Stroke {
    let pts = [
        (cx, cz - 0.18 * sc),
        (cx - 0.18 * sc, cz + 0.02 * sc),
        (cx - 0.14 * sc, cz + 0.18 * sc),
        (cx, cz + 0.08 * sc),
        (cx + 0.14 * sc, cz + 0.18 * sc),
        (cx + 0.18 * sc, cz + 0.02 * sc),
    ];
    smooth_poly(&pts, M_HEART_PINK, 0.016, true, 5)
}

fn chapter_banner(gp: &mut GreasePencil, start_frame: i32, title: &str, dark_bg: bool) {
    let mat = if dark_bg { M_TEXT_WHITE } else { M_TEXT_DARK };
    let strokes = primitives::make_vector_text(
        title,
        Vec3::new(-3.8, 0.0, 1.98),
        0.23,
        DrawingPlane::FrontXZ,
        0.022,
        mat,
    );
    put_drawing(gp, "Overlay", start_frame, strokes);
    clear_layer_at(gp, "Overlay", start_frame + 34);
}

// ============================================================================
// PARAMETRIC GRIZZLY-TO-TEDDY BEAR RIG
// `morph`: 0.0 = fierce huge grizzly -> 0.5 = gentle bear -> 1.0 = stitched plush teddy bear!
// ============================================================================
#[derive(Clone, Copy)]
struct BearPose {
    x: f32,
    z: f32,
    scale: f32,
    facing: f32,       // +1.0 right, -1.0 left
    tilt: f32,         // body lean radians
    walk_phase: f32,
    morph: f32,        // 0.0 (mean grizzly) .. 1.0 (plush teddy bear)
    roaring: bool,
    swiping: bool,
    sad_paw: bool,     // holds sore paw up
    sitting: bool,
    wearing_bow: bool,
    waving: bool,
    sleeping: bool,
}

impl Default for BearPose {
    fn default() -> Self {
        Self {
            x: 0.0,
            z: -0.65,
            scale: 1.0,
            facing: 1.0,
            tilt: 0.0,
            walk_phase: 0.0,
            morph: 0.0,
            roaring: false,
            swiping: false,
            sad_paw: false,
            sitting: false,
            wearing_bow: false,
            waving: false,
            sleeping: false,
        }
    }
}

fn draw_bear(p: BearPose) -> Vec<Stroke> {
    let m = p.morph.clamp(0.0, 1.0);
    let fur_mat = if m < 0.30 {
        M_GRIZZLY_DARK
    } else if m < 0.72 {
        M_GRIZZLY_MID
    } else {
        M_TEDDY_HONEY
    };

    let mut out = Vec::new();
    let (s, c) = p.tilt.sin_cos();
    let tx = |lx: f32, lz: f32| -> (f32, f32) {
        let sx = lx * p.facing * p.scale;
        let sz = lz * p.scale;
        (p.x + sx * c - sz * s, p.z + sx * s + sz * c)
    };
    let r = 0.026 * p.scale;

    let ell_local = |cx: f32, cz: f32, rx: f32, rz: f32, segs: usize, mat: usize, rad: f32| -> Stroke {
        let pts: Vec<(f32, f32)> = (0..segs)
            .map(|i| {
                let th = TAU * i as f32 / segs as f32;
                tx(cx + rx * th.cos(), cz + rz * th.sin())
            })
            .collect();
        poly(&pts, mat, rad, true)
    };

    // Proportions morph smoothly from hulking grizzly (m=0) to cute round teddy (m=1)!
    let body_rx = 0.56 * (1.0 - m) + 0.44 * m;
    let body_rz = 0.68 * (1.0 - m) + 0.48 * m;
    let head_r = 0.36 * (1.0 - m) + 0.40 * m;
    let head_z = 0.78 * (1.0 - m) + 0.66 * m;
    let head_x = 0.14 * (1.0 - m); // grizzly hunches forward; teddy sits upright!

    // 1. Back leg
    if p.sitting {
        out.push(ell_local(0.28, -0.45, 0.24, 0.18, 12, fur_mat, r));
        if m > 0.55 {
            out.push(ell_local(0.32, -0.45, 0.14, 0.10, 10, M_TEDDY_CREAM, r * 0.6));
        }
    } else {
        let sb = (p.walk_phase + PI).sin() * 0.22;
        out.push(ell_local(-0.22 + sb, -0.56, 0.19, 0.26, 12, fur_mat, r));
    }

    // 2. Back arm (raised if roaring/swiping/waving!)
    let back_arm_z = if p.roaring || p.waving {
        0.52 + (p.walk_phase * 2.0).sin() * 0.10
    } else if p.swiping {
        0.30
    } else {
        0.10
    };
    let back_arm_x = if p.swiping { 0.62 } else if p.waving { 0.45 } else { 0.36 };
    out.push(ell_local(back_arm_x, back_arm_z, 0.24, 0.15, 12, fur_mat, r));
    if m < 0.38 && (p.roaring || p.swiping) {
        // Sharp grizzly claws!
        for k in 0..3 {
            let cz = back_arm_z + 0.06 - k as f32 * 0.06;
            out.push(poly(&[tx(back_arm_x + 0.18, cz), tx(back_arm_x + 0.34, cz - 0.04)], M_CLAW_WHITE, r * 0.75, false));
        }
    }

    // 3. Torso + cute plush tan belly patch as bear softens!
    out.push(ell_local(0.0, 0.02, body_rx, body_rz, 18, fur_mat, r));
    if m >= 0.25 {
        let patch_s = ((m - 0.25) / 0.75).clamp(0.2, 1.0);
        out.push(ell_local(0.06, -0.02, 0.28 * patch_s, 0.32 * patch_s, 14, M_TEDDY_CREAM, r * 0.7));
    }
    // Stitched teddy seams appear when morph >= 0.75!
    if m >= 0.75 {
        out.push(poly(&[tx(0.04, -0.34), tx(0.04, 0.30)], M_STITCH_LINE, r * 0.45, false));
        for k in -2..=2 {
            let sz = k as f32 * 0.12;
            out.push(poly(&[tx(-0.02, sz), tx(0.10, sz)], M_STITCH_LINE, r * 0.4, false));
        }
    }

    // 4. Front leg
    if p.sitting {
        out.push(ell_local(-0.24, -0.45, 0.24, 0.18, 12, fur_mat, r));
        if m > 0.55 {
            out.push(ell_local(-0.20, -0.45, 0.14, 0.10, 10, M_TEDDY_CREAM, r * 0.6));
        }
    } else {
        let sf = p.walk_phase.sin() * 0.22;
        out.push(ell_local(0.20 + sf, -0.56, 0.19, 0.26, 12, fur_mat, r));
    }

    // 5. Front arm (holds sore paw up if sad_paw, or waves / hugs!)
    let (fa_x, fa_z) = if p.sad_paw {
        (0.32, 0.16)
    } else if p.roaring {
        (-0.34, 0.46)
    } else if p.waving {
        (-0.38, 0.32 + (p.walk_phase * 2.5).sin() * 0.12)
    } else {
        (-0.26, 0.02 + p.walk_phase.cos() * 0.08)
    };
    out.push(ell_local(fa_x, fa_z, 0.22, 0.14, 12, fur_mat, r));
    if m < 0.38 && !p.sad_paw {
        for k in 0..3 {
            let cz = fa_z + 0.04 - k as f32 * 0.05;
            out.push(poly(&[tx(fa_x + 0.16, cz), tx(fa_x + 0.28, cz - 0.04)], M_CLAW_WHITE, r * 0.65, false));
        }
    }

    // 6. Red Ribbon Bowtie (from Act 6 onward!)
    if p.wearing_bow || m >= 0.85 {
        let bx = head_x + 0.08;
        let bz = head_z - head_r + 0.03;
        out.push(poly(&[tx(bx, bz), tx(bx - 0.20, bz + 0.11), tx(bx - 0.20, bz - 0.11)], M_BOW_RED, r * 0.7, true));
        out.push(poly(&[tx(bx, bz), tx(bx + 0.20, bz + 0.11), tx(bx + 0.20, bz - 0.11)], M_BOW_RED, r * 0.7, true));
        out.push(ell_local(bx, bz, 0.06, 0.06, 8, M_BOW_RED, r * 0.6));
    }

    // 7. Ears (bigger & rounder with cream centers on Teddy!)
    let ear_r = 0.11 * (1.0 - m) + 0.15 * m;
    out.push(ell_local(head_x - 0.24, head_z + 0.28, ear_r, ear_r, 10, fur_mat, r * 0.85));
    out.push(ell_local(head_x + 0.24, head_z + 0.28, ear_r, ear_r, 10, fur_mat, r * 0.85));
    if m >= 0.45 {
        out.push(ell_local(head_x - 0.24, head_z + 0.28, ear_r * 0.55, ear_r * 0.55, 8, M_TEDDY_CREAM, r * 0.5));
        out.push(ell_local(head_x + 0.24, head_z + 0.28, ear_r * 0.55, ear_r * 0.55, 8, M_TEDDY_CREAM, r * 0.5));
    }

    // 8. Head + snout/muzzle
    out.push(ell_local(head_x, head_z, head_r, head_r * 0.94, 16, fur_mat, r));
    let muz_mat = if m < 0.30 { M_GRIZZLY_MID } else { M_TEDDY_CREAM };
    out.push(ell_local(head_x + 0.14, head_z - 0.08, 0.19, 0.15, 12, muz_mat, r * 0.7));
    // Nose
    out.push(ell_local(head_x + 0.20, head_z - 0.02, 0.075, 0.055, 10, M_NOSE_DARK, r * 0.5));

    // 9. Eyes & Eyebrows
    if p.sleeping {
        out.push(poly(&[tx(head_x + 0.02, head_z + 0.08), tx(head_x + 0.10, head_z + 0.04), tx(head_x + 0.17, head_z + 0.08)], M_NOSE_DARK, r * 0.7, false));
    } else if m < 0.30 {
        // Fierce grizzly yellow eyes + angry V-brows
        out.push(ell_local(head_x + 0.04, head_z + 0.10, 0.055, 0.048, 8, M_ANGRY_EYE, r * 0.4));
        out.push(ell_local(head_x + 0.22, head_z + 0.10, 0.050, 0.045, 8, M_ANGRY_EYE, r * 0.4));
        out.push(ell_local(head_x + 0.05, head_z + 0.10, 0.022, 0.022, 6, M_DARK_EYE, r * 0.3));
        out.push(ell_local(head_x + 0.23, head_z + 0.10, 0.022, 0.022, 6, M_DARK_EYE, r * 0.3));
        if !p.sad_paw {
            // Furrowed angry brows!
            out.push(poly(&[tx(head_x - 0.04, head_z + 0.20), tx(head_x + 0.12, head_z + 0.14)], M_NOSE_DARK, r * 0.9, false));
            out.push(poly(&[tx(head_x + 0.28, head_z + 0.20), tx(head_x + 0.16, head_z + 0.14)], M_NOSE_DARK, r * 0.9, false));
        } else {
            // Sad upturned worried brows!
            out.push(poly(&[tx(head_x - 0.04, head_z + 0.14), tx(head_x + 0.10, head_z + 0.20)], M_NOSE_DARK, r * 0.8, false));
        }
    } else {
        // Warm button eyes with white highlights!
        let er = 0.046 + m * 0.014;
        out.push(ell_local(head_x + 0.03, head_z + 0.10, er, er, 10, M_DARK_EYE, r * 0.3));
        out.push(ell_local(head_x + 0.23, head_z + 0.10, er, er, 10, M_DARK_EYE, r * 0.3));
        out.push(ell_local(head_x + 0.05, head_z + 0.12, er * 0.35, er * 0.35, 6, M_CLOUD_WHITE, r * 0.2));
        out.push(ell_local(head_x + 0.25, head_z + 0.12, er * 0.35, er * 0.35, 6, M_CLOUD_WHITE, r * 0.2));
    }

    // 10. Mouth: Roaring with fangs OR gentle teddy smile!
    if p.roaring {
        out.push(ell_local(head_x + 0.18, head_z - 0.15, 0.14, 0.11, 12, M_MOUTH_RED, r * 0.6));
        // Sharp white fangs!
        out.push(poly(&[tx(head_x + 0.10, head_z - 0.08), tx(head_x + 0.14, head_z - 0.16), tx(head_x + 0.18, head_z - 0.08)], M_CLAW_WHITE, r * 0.4, true));
        out.push(poly(&[tx(head_x + 0.20, head_z - 0.08), tx(head_x + 0.24, head_z - 0.16), tx(head_x + 0.28, head_z - 0.08)], M_CLAW_WHITE, r * 0.4, true));
    } else if m < 0.25 {
        // Grumpy frown
        out.push(poly(&[tx(head_x + 0.08, head_z - 0.16), tx(head_x + 0.18, head_z - 0.12), tx(head_x + 0.27, head_z - 0.16)], M_NOSE_DARK, r * 0.7, false));
    } else {
        // Sweet teddy smile!
        out.push(poly(&[tx(head_x + 0.20, head_z - 0.06), tx(head_x + 0.20, head_z - 0.13)], M_NOSE_DARK, r * 0.55, false));
        out.push(poly(&[tx(head_x + 0.11, head_z - 0.12), tx(head_x + 0.20, head_z - 0.17), tx(head_x + 0.29, head_z - 0.12)], M_NOSE_DARK, r * 0.6, false));
    }

    out
}

fn draw_bunny(x: f32, z: f32, sc: f32, facing: f32, hop_tilt: f32) -> Vec<Stroke> {
    let (s, c) = hop_tilt.sin_cos();
    let tx = |lx: f32, lz: f32| (x + (lx * facing * sc) * c - (lz * sc) * s, z + (lx * facing * sc) * s + (lz * sc) * c);
    let ell = |cx: f32, cz: f32, rx: f32, rz: f32, segs: usize, mat: usize, rad: f32| -> Stroke {
        let pts: Vec<(f32, f32)> = (0..segs)
            .map(|i| {
                let th = TAU * i as f32 / segs as f32;
                tx(cx + rx * th.cos(), cz + rz * th.sin())
            })
            .collect();
        poly(&pts, mat, rad, true)
    };
    let r = 0.020 * sc;
    vec![
        ell(-0.26, -0.02, 0.10, 0.10, 8, M_BUNNY_WHITE, r),  // fluffy tail
        ell(0.0, -0.06, 0.26, 0.20, 14, M_BUNNY_WHITE, r),   // body
        ell(0.16, 0.38, 0.07, 0.22, 10, M_BUNNY_WHITE, r),   // back ear
        ell(0.24, 0.40, 0.07, 0.22, 10, M_BUNNY_WHITE, r),   // front ear
        ell(0.24, 0.39, 0.035, 0.14, 8, M_BUNNY_PINK, r * 0.5),
        ell(0.22, 0.14, 0.17, 0.15, 12, M_BUNNY_WHITE, r),   // head
        ell(0.28, 0.17, 0.032, 0.032, 8, M_DARK_EYE, r * 0.4),
        ell(0.37, 0.13, 0.03, 0.024, 6, M_BUNNY_PINK, r * 0.4),
    ]
}

fn draw_child(x: f32, z: f32, sc: f32, facing: f32, arms_hug: bool, crying: bool) -> Vec<Stroke> {
    let tx = |lx: f32, lz: f32| (x + lx * facing * sc, z + lz * sc);
    let ell = |cx: f32, cz: f32, rx: f32, rz: f32, segs: usize, mat: usize, rad: f32| -> Stroke {
        let pts: Vec<(f32, f32)> = (0..segs)
            .map(|i| {
                let th = TAU * i as f32 / segs as f32;
                tx(cx + rx * th.cos(), cz + rz * th.sin())
            })
            .collect();
        poly(&pts, mat, rad, true)
    };
    let r = 0.024 * sc;
    let mut out = vec![
        // Legs
        poly(&[tx(-0.10, -0.45), tx(-0.10, -0.78)], M_DARK_EYE, r * 1.4, false),
        poly(&[tx(0.10, -0.45), tx(0.10, -0.78)], M_DARK_EYE, r * 1.4, false),
        // Blue coat
        poly(&[tx(-0.28, -0.48), tx(0.28, -0.48), tx(0.20, 0.18), tx(-0.20, 0.18)], M_CHILD_COAT, r, true),
        // Head + hair cap
        ell(0.0, 0.42, 0.24, 0.24, 14, M_CHILD_SKIN, r),
        poly(&[tx(-0.25, 0.44), tx(-0.20, 0.65), tx(0.0, 0.70), tx(0.22, 0.62), tx(0.24, 0.46), tx(0.06, 0.56), tx(-0.12, 0.54)], M_CHILD_HAIR, r * 0.8, true),
        // Eyes
        ell(0.08, 0.43, 0.032, 0.032, 8, M_DARK_EYE, r * 0.4),
    ];
    if crying {
        out.push(poly(&[tx(0.04, 0.30), tx(0.12, 0.34), tx(0.18, 0.30)], M_NOSE_DARK, r * 0.6, false));
        out.push(ell(0.10, 0.35, 0.025, 0.04, 6, M_RIVER_BLUE, r * 0.3));
    } else {
        out.push(poly(&[tx(0.04, 0.34), tx(0.12, 0.29), tx(0.19, 0.34)], M_NOSE_DARK, r * 0.6, false));
    }
    if arms_hug {
        out.push(poly(&[tx(0.12, 0.06), tx(0.45, 0.10)], M_CHILD_COAT, r * 1.6, false));
    } else {
        out.push(poly(&[tx(0.10, 0.06), tx(0.28, -0.18)], M_CHILD_COAT, r * 1.5, false));
    }
    out
}

// ============================================================================
// TITLE CARD (Frames 1..96 = 8s)
// ============================================================================
fn build_title_card(gp: &mut GreasePencil, f0: i32, f1: i32) {
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_TITLE));
    let mut title = primitives::make_vector_text("FROM GRIZZLY", Vec3::new(-2.45, 0.0, 1.05), 0.44, DrawingPlane::FrontXZ, 0.034, M_TEXT_WHITE);
    title.extend(primitives::make_vector_text("TO TEDDY", Vec3::new(-1.65, 0.0, 0.40), 0.50, DrawingPlane::FrontXZ, 0.038, M_TEXT_GOLD));
    title.extend(primitives::make_vector_text("A 5 MIN GREASE PENCIL STORY", Vec3::new(-2.65, 0.0, -1.68), 0.22, DrawingPlane::FrontXZ, 0.018, M_TEXT_WHITE));
    put_drawing(gp, "SkyFX", f0, title);

    for f in f0..=f1 {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let morph = (t * 1.3 - 0.15).clamp(0.0, 1.0);
        let bear = draw_bear(BearPose {
            x: 0.0,
            z: -0.62,
            scale: 1.05 - morph * 0.18,
            morph,
            roaring: morph < 0.22,
            waving: morph > 0.78,
            walk_phase: (f - f0) as f32 * 0.4,
            wearing_bow: morph > 0.72,
            ..Default::default()
        });
        put_drawing(gp, "Bear", f, bear);
        if morph > 0.25 && morph < 0.85 {
            let mut sp = Vec::new();
            for i in 0..8 {
                let a = t * TAU * 2.0 + i as f32 * (TAU / 8.0);
                sp.push(StrokePoint::new(a.cos() * 0.95, 0.0, -0.5 + a.sin() * 0.85, 0.055));
            }
            let mut st = Stroke::new(sp, M_MAGIC_DOT);
            st.hardness = 0.90;
            put_drawing(gp, "MagicFX", f, vec![st]);
        } else {
            clear_layer_at(gp, "MagicFX", f);
        }
    }
}

// ============================================================================
// ACT 1: THE GRUMPY KING OF THE PINE FOREST (Frames 97..516 = 35s)
// ============================================================================
fn build_act1_grumpy_grizzly(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_FOREST_GLOOM));
    let mut trees = Vec::new();
    for &(tx, sc) in &[(-3.6, 1.1), (-2.2, 0.95), (-0.4, 1.15), (1.6, 1.0), (3.3, 1.2)] {
        trees.extend(pine_tree(tx, -0.65, sc, M_PINE_DARK));
    }
    put_drawing(gp, "TreesBack", f0, trees);
    put_drawing(gp, "Ground", f0, vec![rect(-5.6, -3.5, 5.6, -0.55, M_GROUND_FOREST, 0.028)]);
    chapter_banner(gp, f0, "1: THE MEAN GRIZZLY", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..419
        let t = lf as f32 / (f1 - f0) as f32;
        let x = -2.4 + (t * 2.0 * PI).sin() * 2.0;
        let facing = if (t * 2.0 * PI).cos() >= 0.0 { 1.0 } else { -1.0 };
        let roaring = (lf % 95) > 55 && (lf % 95) < 82;
        let swiping = (lf % 95) >= 42 && (lf % 95) <= 55;
        let wp = if roaring { 0.0 } else { lf as f32 * 0.45 };

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x,
                z: -0.62 + wp.sin().abs() * 0.06,
                scale: 1.15,
                facing,
                tilt: if roaring { -facing * 0.14 } else { wp.sin() * 0.06 },
                walk_phase: wp,
                morph: 0.0,
                roaring,
                swiping,
                ..Default::default()
            }),
        );

        // Roar shockwave arcs + startled bunny & bluebird fleeing!
        let mut fx = Vec::new();
        if roaring {
            let u = ((lf % 95) - 55) as f32 / 27.0;
            for ring in 0..3 {
                let rad = 0.35 + ((u * 2.0 + ring as f32 * 0.33) % 1.0) * 1.15;
                let a0 = if facing > 0.0 { -0.55 } else { PI - 0.55 };
                let a1 = if facing > 0.0 { 0.55 } else { PI + 0.55 };
                fx.push(primitives::make_arc(Vec3::new(x + facing * 0.55, 0.0, 0.08), rad, rad, a0, a1, 14, DrawingPlane::FrontXZ, 0.026, M_ROAR_ORANGE));
            }
        }
        put_drawing(gp, "MagicFX", f, fx);

        // Woodland critters scurrying away whenever grizzly roars!
        let flee_u = (lf % 95) as f32 / 95.0;
        let bx = 2.6 + flee_u * 2.5;
        let mut friends = draw_bunny(bx.min(4.8), -0.96 + (lf as f32 * 0.9).sin().abs() * 0.25, 0.72, 1.0, 0.15);
        // Startled bluebird flapping away above
        let bdx = -3.4 + (t * 7.8) % 8.5;
        let bdz = 1.15 + (lf as f32 * 0.7).sin() * 0.22;
        friends.push(ellipse(bdx, bdz, 0.16, 0.11, 10, M_BIRD_BLUE, 0.018));
        friends.push(poly(&[(bdx - 0.10, bdz + 0.05), (bdx - 0.22, bdz + 0.18 * (lf as f32 * 1.1).sin())], M_BIRD_BLUE, 0.020, false));
        put_drawing(gp, "Friends", f, friends);
    }
}

// ============================================================================
// ACT 2: THE BEEHIVE DISASTER (Frames 517..972 = 38s)
// ============================================================================
fn build_act2_beehive_disaster(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_SUNNY));
    let mut trees = Vec::new();
    trees.extend(pine_tree(-3.2, -0.58, 1.15, M_PINE_MID));
    trees.extend(pine_tree(3.2, -0.58, 1.10, M_PINE_DARK));
    // Big tree branch holding beehive on left
    trees.push(poly(&[(-3.2, 0.65), (-1.75, 0.85)], M_TRUNK_BROWN, 0.055, false));
    put_drawing(gp, "TreesBack", f0, trees);
    put_drawing(
        gp,
        "Ground",
        f0,
        vec![
            rect(-5.6, -3.5, 5.6, -0.55, M_GROUND_MEADOW, 0.028),
            // River pool on the right to dive into!
            ellipse(2.35, -1.20, 1.75, 0.52, 28, M_RIVER_BLUE, 0.028),
        ],
    );
    chapter_banner(gp, f0, "2: THE BEEHIVE DISASTER", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Beehive hanging (lf < 105), knocked down (105..140), lying on ground!
        let hive = if lf < 105 {
            vec![
                ellipse(-1.85, 0.45, 0.26, 0.34, 14, M_HIVE_GOLD, 0.024),
                poly(&[(-2.08, 0.52), (-1.62, 0.52)], M_TRUNK_BROWN, 0.015, false),
                poly(&[(-2.08, 0.36), (-1.62, 0.36)], M_TRUNK_BROWN, 0.015, false),
            ]
        } else {
            let fall = ((lf - 105) as f32 / 24.0).min(1.0);
            let hz = 0.45 - fall * fall * 1.45;
            vec![ellipse(-1.85 + fall * 0.25, hz, 0.28, 0.24, 14, M_HIVE_GOLD, 0.024)]
        };
        put_drawing(gp, "PropsBack", f, hive);

        let mut fx = Vec::new();
        if lf < 105 {
            // Walk up to beehive & angrily swipe at it!
            let u = (lf as f32 / 80.0).min(1.0);
            let x = 0.8 - u * 1.85;
            put_drawing(
                gp,
                "Bear",
                f,
                draw_bear(BearPose {
                    x,
                    z: -0.62,
                    scale: 1.12,
                    facing: -1.0,
                    walk_phase: if u < 1.0 { lf as f32 * 0.45 } else { 0.0 },
                    swiping: lf >= 82,
                    roaring: lf >= 92,
                    ..Default::default()
                }),
            );
        } else if lf < 340 {
            // Chaotic chase! Angry bees chase grizzly left & right across the clearing!
            let u = (lf - 105) as f32 / 235.0;
            let x = -1.05 + (u * 3.0 * PI).sin() * 2.15 + u * 1.4;
            let facing = if (u * 3.0 * PI).cos() >= 0.0 { 1.0 } else { -1.0 };
            let wp = lf as f32 * 0.95;
            put_drawing(
                gp,
                "Bear",
                f,
                draw_bear(BearPose {
                    x,
                    z: -0.58 + wp.sin().abs() * 0.16,
                    scale: 1.12,
                    facing,
                    tilt: -facing * 0.18,
                    walk_phase: wp,
                    roaring: true,
                    ..Default::default()
                }),
            );
            // Swarm of 7 angry buzzing bees chasing right behind!
            for b in 0..7 {
                let ang = lf as f32 * 0.6 + b as f32 * 0.9;
                let bx = x - facing * (0.85 + (b as f32 * 0.18)) + ang.cos() * 0.28;
                let bz = 0.05 + ang.sin() * 0.35;
                fx.push(ellipse(bx, bz, 0.075, 0.055, 8, M_BEE_YELLOW, 0.016));
                fx.push(poly(&[(bx, bz - 0.05), (bx, bz + 0.05)], M_DARK_EYE, 0.016, false));
            }
        } else {
            // Dives headfirst into the river pool to escape the bees (only nose/ears peeking out + splash!)
            let u = (lf - 340) as f32 / 115.0;
            let dive = (u * 3.0).min(1.0);
            let x = 1.65 + dive * 0.65;
            let z = -0.60 - dive * 0.72 + ((dive * PI).sin() * 0.35);
            put_drawing(
                gp,
                "Bear",
                f,
                draw_bear(BearPose {
                    x,
                    z,
                    scale: 1.05,
                    facing: 1.0,
                    tilt: -0.25 * (1.0 - dive),
                    sad_paw: dive > 0.7,
                    ..Default::default()
                }),
            );
            if u > 0.25 && u < 0.60 {
                let sp = (u - 0.25) * 1.4;
                fx.push(poly(&[(x - 0.5 - sp, -1.05 + sp), (x, -1.15), (x + 0.5 + sp, -1.05 + sp)], M_WATER_SPLASH, 0.028, false));
            }
            // Bees buzz away back to the left
            for b in 0..5 {
                let bx = 2.0 - u * 5.8 + (b as f32 * 0.28);
                let bz = 0.85 + (lf as f32 * 0.5 + b as f32).sin() * 0.22;
                fx.push(ellipse(bx, bz, 0.065, 0.05, 8, M_BEE_YELLOW, 0.014));
            }
        }
        let _ = t;
        put_drawing(gp, "MagicFX", f, fx);
    }
}

// ============================================================================
// ACT 3: THE THORNY PAW & A LONELY STORM (Frames 973..1428 = 38s)
// ============================================================================
fn build_act3_thorny_paw_rain(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_RAIN));
    let mut cave = vec![
        // Rock cave arch on the right
        smooth_poly(&[(0.2, -1.2), (0.5, 0.95), (2.3, 1.55), (4.6, 1.15), (5.0, -1.2)], M_CAVE_ROCK, 0.032, true, 8),
        smooth_poly(&[(0.8, -1.1), (1.05, 0.45), (2.3, 0.92), (3.8, 0.45), (4.0, -1.1)], M_CAVE_DARK, 0.020, true, 8),
    ];
    cave.extend(pine_tree(-3.3, -0.60, 1.1, M_PINE_DARK));
    put_drawing(gp, "TreesBack", f0, cave);
    put_drawing(gp, "Ground", f0, vec![rect(-5.6, -3.5, 5.6, -0.58, M_GROUND_FOREST, 0.028)]);
    chapter_banner(gp, f0, "3: A THORNY PAW", true);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Grizzly limps into cave holding sore paw with big thorn!
        let (x, z, sitting) = if t < 0.45 {
            let u = t / 0.45;
            let wp = lf as f32 * 0.32;
            (-2.6 + u * 4.55, -0.64 + (wp.sin().max(0.0)) * 0.05, false)
        } else {
            (1.95, -0.66, true)
        };

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x,
                z,
                scale: 1.08,
                facing: -1.0,
                tilt: 0.08 + (lf as f32 * 0.14).sin() * 0.03,
                walk_phase: if sitting { 0.0 } else { lf as f32 * 0.30 },
                morph: 0.05,
                sad_paw: true,
                sitting,
                ..Default::default()
            }),
        );

        // Thorn sticking out of sore paw + throbbing red pain arcs!
        let px = x - 0.38;
        let pz = z + 0.16;
        let mut front = vec![poly(&[(px, pz), (px - 0.24, pz + 0.08), (px - 0.04, pz - 0.05)], M_THORN_DARK, 0.020, true)];
        if lf % 24 < 12 {
            front.push(primitives::make_arc(Vec3::new(px - 0.15, 0.0, pz + 0.04), 0.24, 0.24, 2.2, 4.1, 10, DrawingPlane::FrontXZ, 0.020, M_PAIN_RED));
            front.push(primitives::make_arc(Vec3::new(px - 0.15, 0.0, pz + 0.04), 0.38, 0.38, 2.3, 4.0, 10, DrawingPlane::FrontXZ, 0.016, M_PAIN_RED));
        }
        put_drawing(gp, "PropsFront", f, front);

        // Falling raindrops outside the cave
        let mut rain = Vec::new();
        for r in 0..22 {
            let s = r as f32 * 1.71;
            let rx = -4.2 + ((s * 9.1 + lf as f32 * 0.04) % 4.8);
            let rz = 2.2 - ((s * 7.3 + lf as f32 * 0.30) % 3.6);
            rain.push(poly(&[(rx, rz), (rx - 0.10, rz - 0.26)], M_RAIN_BLUE, 0.014, false));
        }
        put_drawing(gp, "MagicFX", f, rain);
    }
}

// ============================================================================
// ACT 4: A TINY BUNNY PULLS THE THORN (Frames 1429..1884 = 38s)
// ============================================================================
fn build_act4_tiny_bunny_helps(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_SUNNY));
    put_drawing(gp, "SkyFX", f0, vec![ellipse(-2.9, 1.70, 0.42, 0.42, 20, M_SUN_GOLD, 0.026)]);
    let mut bg = vec![
        smooth_poly(&[(0.2, -1.2), (0.5, 0.95), (2.3, 1.55), (4.6, 1.15), (5.0, -1.2)], M_CAVE_ROCK, 0.032, true, 8),
        smooth_poly(&[(0.8, -1.1), (1.05, 0.45), (2.3, 0.92), (3.8, 0.45), (4.0, -1.1)], M_CAVE_DARK, 0.020, true, 8),
    ];
    bg.extend(pine_tree(-3.2, -0.58, 1.1, M_PINE_MID));
    put_drawing(gp, "TreesBack", f0, bg);
    put_drawing(gp, "Ground", f0, vec![rect(-5.6, -3.5, 5.6, -0.58, M_GROUND_MEADOW, 0.028)]);
    chapter_banner(gp, f0, "4: A TINY KINDNESS", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;
        let thorn_out = t >= 0.56;

        // Morph begins gently after thorn is pulled (0.05 -> 0.32)!
        let morph = if !thorn_out {
            0.05
        } else {
            0.05 + ((t - 0.56) / 0.44) * 0.28
        };

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x: 1.65,
                z: -0.66,
                scale: 1.06 - (morph - 0.05) * 0.15,
                facing: -1.0,
                tilt: if thorn_out { 0.04 * (lf as f32 * 0.25).sin() } else { 0.08 },
                morph,
                sad_paw: !thorn_out,
                sitting: true,
                waving: t > 0.78,
                walk_phase: lf as f32 * 0.35,
                ..Default::default()
            }),
        );

        // Tiny bunny hops cautiously toward grizzly (0..0.42), tugs thorn out (0.42..0.58), gives flower & hops happily!
        let (bx, bz, b_tilt) = if t < 0.42 {
            let u = t / 0.42;
            let hop = (lf as f32 * 0.55).sin().abs() * 0.22;
            (-3.4 + u * 4.05, -0.95 + hop, 0.12)
        } else if t < 0.58 {
            let tug = ((lf as f32 * 1.1).sin()) * 0.10;
            (0.65 - tug, -0.95, -0.15)
        } else {
            let hop = (lf as f32 * 0.65).sin().abs() * 0.26;
            (0.35 + (t - 0.58) * 0.2, -0.95 + hop, 0.06)
        };
        put_drawing(gp, "Friends", f, draw_bunny(bx, bz, 0.78, 1.0, b_tilt));

        // Thorn & pink wildflower + first floating heart!
        let mut front = Vec::new();
        if !thorn_out {
            front.push(poly(&[(1.25, -0.50), (1.02, -0.42), (1.22, -0.55)], M_THORN_DARK, 0.020, true));
        } else {
            // Pink flower placed gently beside bear + warm heart rising!
            front.push(poly(&[(0.95, -1.00), (0.95, -0.72)], M_PINE_MID, 0.018, false));
            front.push(ellipse(0.95, -0.70, 0.12, 0.12, 10, M_FLOWER_PINK, 0.016));
            front.push(ellipse(0.95, -0.70, 0.05, 0.05, 8, M_SUN_GOLD, 0.01));
            let hu = ((t - 0.56) / 0.44).clamp(0.0, 1.0);
            front.push(heart(1.15, 0.35 + hu * 0.85, 0.95));
        }
        put_drawing(gp, "PropsFront", f, front);
    }
}

// ============================================================================
// ACT 5: LEARNING TO BE GENTLE — BERRIES & BLUEBIRDS (Frames 1885..2340 = 38s)
// ============================================================================
fn build_act5_learning_gentle(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_SUNNY));
    put_drawing(gp, "SkyFX", f0, vec![ellipse(2.8, 1.72, 0.42, 0.42, 20, M_SUN_GOLD, 0.026)]);
    let mut trees = Vec::new();
    trees.extend(pine_tree(-3.4, -0.55, 1.05, M_PINE_MID));
    trees.extend(pine_tree(3.4, -0.55, 1.05, M_PINE_MID));
    put_drawing(gp, "TreesBack", f0, trees);
    let mut ground = vec![rect(-5.6, -3.5, 5.6, -0.52, M_GROUND_MEADOW, 0.028)];
    // Berry bush on left
    ground.push(ellipse(-2.4, -0.82, 0.55, 0.40, 16, M_PINE_MID, 0.024));
    for &(bx, bz) in &[(-2.6, -0.72), (-2.3, -0.64), (-2.15, -0.84), (-2.5, -0.92)] {
        ground.push(ellipse(bx, bz, 0.06, 0.06, 8, M_BERRY_RED, 0.012));
    }
    put_drawing(gp, "Ground", f0, ground);
    chapter_banner(gp, f0, "5: LEARNING TO BE GENTLE", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;
        let morph = 0.33 + t * 0.27; // 0.33 -> 0.60

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x: -0.65,
                z: -0.62,
                scale: 1.02 - (morph - 0.33) * 0.25,
                facing: 1.0,
                tilt: (lf as f32 * 0.16).sin() * 0.04,
                morph,
                sitting: true,
                waving: t > 0.65,
                walk_phase: lf as f32 * 0.30,
                ..Default::default()
            }),
        );

        // Bunny happily nibbling shared berries + bluebird fluttering down to perch right on bear's nose!
        let mut friends = draw_bunny(1.35, -0.94 + (lf as f32 * 0.45).sin().abs() * 0.14, 0.78, -1.0, 0.04);
        // Shared pile of red berries between them
        for &(bx, bz) in &[(0.45, -1.02), (0.58, -1.04), (0.52, -0.94)] {
            friends.push(ellipse(bx, bz, 0.06, 0.06, 8, M_BERRY_RED, 0.012));
        }

        let (bdx, bdz) = if t < 0.48 {
            let u = t / 0.48;
            (3.6 - u * 3.85, 1.35 - u * 1.15 + (lf as f32 * 0.5).sin() * 0.22)
        } else {
            (-0.22, 0.20) // perched gently right near bear's nose!
        };
        friends.push(ellipse(bdx, bdz, 0.16, 0.11, 10, M_BIRD_BLUE, 0.018));
        friends.push(poly(&[(bdx - 0.14, bdz), (bdx - 0.22, bdz - 0.02), (bdx - 0.14, bdz - 0.05)], M_SUN_GOLD, 0.012, true));
        if t > 0.55 {
            friends.push(heart(0.35, 0.45 + ((lf as f32 * 0.2).sin().abs()) * 0.25, 0.85));
        }
        put_drawing(gp, "Friends", f, friends);
    }
}

// ============================================================================
// ACT 6: A LOST CHILD & THE RED RIBBON BOWTIE (Frames 2341..2796 = 38s)
// ============================================================================
fn build_act6_child_and_ribbon(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_SUNSET));
    put_drawing(gp, "SkyFX", f0, vec![ellipse(0.0, 0.52, 0.66, 0.66, 26, M_SUN_GOLD, 0.024)]);
    let mut trees = Vec::new();
    trees.extend(pine_tree(-3.3, -0.55, 1.15, M_PINE_DARK));
    trees.extend(pine_tree(3.3, -0.55, 1.15, M_PINE_DARK));
    put_drawing(gp, "TreesBack", f0, trees);
    let mut ground = vec![rect(-5.6, -3.5, 5.6, -0.52, M_GROUND_FOREST, 0.028)];
    // Fallen forest log where the lost child sits
    ground.push(rect(0.95, -1.10, 2.35, -0.78, M_TRUNK_BROWN, 0.024));
    put_drawing(gp, "Ground", f0, ground);
    chapter_banner(gp, f0, "6: THE RED RIBBON", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;
        let got_bow = t >= 0.48;
        let hugging = t >= 0.62;
        let morph = 0.60 + t * 0.18; // 0.60 -> 0.78

        let bx = if t < 0.35 {
            -2.9 + (t / 0.35) * 3.35
        } else {
            0.45
        };

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x: bx,
                z: -0.62,
                scale: 0.94 - (morph - 0.60) * 0.20,
                facing: 1.0,
                tilt: if hugging { 0.08 } else { 0.0 },
                walk_phase: if t < 0.35 { lf as f32 * 0.45 } else { 0.0 },
                morph,
                sitting: t >= 0.35,
                wearing_bow: got_bow,
                waving: got_bow && !hugging,
                ..Default::default()
            }),
        );

        let cx = if hugging { 1.15 } else { 1.65 };
        let mut friends = draw_child(cx, -0.48, 0.95, -1.0, hugging, !got_bow);
        // Dropped red ribbon on ground before bear puts it on!
        if !got_bow {
            friends.push(poly(&[(0.75, -1.04), (0.98, -0.96), (1.18, -1.05)], M_BOW_RED, 0.026, false));
        }
        if hugging {
            for k in 0..3 {
                let hu = ((t - 0.62) * 3.0 + k as f32 * 0.33) % 1.0;
                friends.push(heart(0.80 + (k as f32 - 1.0) * 0.35, 0.25 + hu * 1.10, 0.85));
            }
        }
        put_drawing(gp, "Friends", f, friends);
    }
}

// ============================================================================
// ACT 7: THE STARLIGHT WISH — MAGICAL TRANSFORMATION! (Frames 2797..3252 = 38s)
// ============================================================================
fn build_act7_starlight_transformation(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_MAGIC_NIGHT));
    let mut trees = Vec::new();
    trees.extend(pine_tree(-3.4, -0.55, 1.15, M_PINE_DARK));
    trees.extend(pine_tree(3.4, -0.55, 1.15, M_PINE_DARK));
    put_drawing(gp, "TreesBack", f0, trees);
    put_drawing(gp, "Ground", f0, vec![rect(-5.6, -3.5, 5.6, -0.52, M_GROUND_NIGHT, 0.028)]);
    chapter_banner(gp, f0, "7: THE STARLIGHT WISH", true);

    let stars = [(-3.2, 1.85), (-1.9, 1.55), (-0.5, 1.92), (0.8, 1.65), (2.0, 1.88), (3.3, 1.52)];

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        if lf % 3 == 0 {
            let mut sky = vec![ellipse(0.0, 1.62, 0.46, 0.46, 24, M_MOON_CREAM, 0.022)];
            for (i, &(sx, sz)) in stars.iter().enumerate() {
                let tw = 0.07 + ((lf as f32 * 0.22 + i as f32).sin().abs()) * 0.06;
                sky.push(primitives::make_star(Vec3::new(sx, 0.0, sz), tw, tw * 0.4, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM));
            }
            put_drawing(gp, "SkyFX", f, sky);
        }

        // Smooth magical transformation into plush stitched Teddy Bear!
        let m_u = ((t - 0.18) / 0.58).clamp(0.0, 1.0);
        let smooth_u = m_u * m_u * (3.0 - 2.0 * m_u);
        let morph = 0.78 + smooth_u * 0.22; // crosses 0.75 stitch threshold & 1.0 plush teddy!
        let scale = 0.90 - smooth_u * 0.28; // shrinks to adorable huggable teddy bear size!
        let float_z = if m_u > 0.0 && m_u < 1.0 {
            (m_u * PI).sin() * 0.52
        } else {
            0.0
        };

        put_drawing(
            gp,
            "Bear",
            f,
            draw_bear(BearPose {
                x: -0.35,
                z: -0.68 + float_z,
                scale,
                facing: 1.0,
                tilt: if m_u > 0.0 && m_u < 1.0 { (lf as f32 * 0.35).sin() * 0.14 } else { 0.0 },
                morph,
                sitting: true,
                wearing_bow: true,
                waving: m_u >= 1.0,
                walk_phase: lf as f32 * 0.35,
                ..Default::default()
            }),
        );

        put_drawing(gp, "Friends", f, draw_child(1.35, -0.52, 0.95, -1.0, m_u > 0.85, false));

        // Swirling golden starlight magic vortex around the bear during transformation!
        let mut magic = Vec::new();
        if m_u > 0.0 && m_u < 1.0 {
            let glow_r = 0.95 + (m_u * PI).sin() * 0.55;
            magic.push(ellipse(-0.35, -0.45 + float_z, glow_r, glow_r, 24, M_MAGIC_GLOW, 0.01));
            for ring in 0..2 {
                let rad = 0.55 + ring as f32 * 0.38;
                let a0 = lf as f32 * 0.25 + ring as f32 * PI;
                magic.push(primitives::make_arc(
                    Vec3::new(-0.35, 0.0, -0.45 + float_z),
                    rad,
                    rad * 0.65,
                    a0,
                    a0 + 2.4,
                    16,
                    DrawingPlane::FrontXZ,
                    0.028,
                    M_MAGIC_GOLD_STROKE,
                ));
            }
            let mut dots = Vec::new();
            for i in 0..12 {
                let a = lf as f32 * 0.18 + i as f32 * (TAU / 12.0);
                let rr = 0.45 + ((i as f32 * 0.37 + t * 4.0).sin().abs()) * 0.95;
                dots.push(StrokePoint::new(-0.35 + a.cos() * rr, 0.0, -0.45 + float_z + a.sin() * rr * 0.85, 0.055));
            }
            let mut dst = Stroke::new(dots, M_MAGIC_DOT);
            dst.hardness = 0.88;
            magic.push(dst);
        }
        put_drawing(gp, "MagicFX", f, magic);
    }
}

// ============================================================================
// ACT 8: COZY BEDROOM & GOODNIGHT HUG (Frames 3253..3540 = 24s)
// ============================================================================
fn build_act8_cozy_bedroom_bedtime(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    let lamp_off_frame = f0 + 160;
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_BEDROOM_WALL));
    put_drawing(gp, "Backdrop", lamp_off_frame, backdrop_rect(M_BEDROOM_WALL_DARK));

    // Bedroom window looking out at the starry night sky + cozy wooden bed + nightstand & lamp
    let bedroom_bg = vec![
        // Starry night window on left wall
        rect(-3.1, 0.15, -1.45, 1.55, M_SKY_MAGIC_NIGHT, 0.032),
        ellipse(-2.55, 1.15, 0.22, 0.22, 16, M_MOON_CREAM, 0.016),
        primitives::make_star(Vec3::new(-1.85, 0.0, 1.22), 0.09, 0.04, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM),
        poly(&[(-2.275, 0.15), (-2.275, 1.55)], M_BED_WOOD, 0.028, false),
        poly(&[(-3.1, 0.85), (-1.45, 0.85)], M_BED_WOOD, 0.028, false),
        // Wooden bedroom floor
        rect(-5.6, -3.5, 5.6, -1.25, M_TRUNK_BROWN, 0.028),
        // Nightstand + bedside lamp on right
        rect(2.15, -1.25, 3.15, -0.45, M_BED_WOOD, 0.026),
        poly(&[(2.65, -0.45), (2.65, -0.05)], M_NOSE_DARK, 0.024, false),
        poly(&[(2.35, -0.05), (2.95, -0.05), (2.82, 0.35), (2.48, 0.35)], M_SUN_GOLD, 0.024, true),
    ];
    put_drawing(gp, "TreesBack", f0, bedroom_bg);

    // Bed frame + fluffy white pillow
    let bed_back = vec![
        rect(-1.25, -1.25, 1.75, -0.55, M_BED_WOOD, 0.030),
        rect(-1.25, -0.60, -1.02, 0.35, M_BED_WOOD, 0.028),
        rect(1.55, -0.60, 1.75, -0.15, M_BED_WOOD, 0.028),
        ellipse(-0.62, -0.42, 0.42, 0.20, 16, M_PILLOW_WHITE, 0.022),
    ];
    put_drawing(gp, "Ground", f0, bed_back);
    chapter_banner(gp, f0, "8: GOODNIGHT TEDDY", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..287
        let lights_on = f < lamp_off_frame;

        // Sleeping child tucked in bed + plush Teddy Bear snuggled right beside them!
        let mut sleepers = draw_child(-0.25, -0.55, 0.88, 1.0, true, false);
        sleepers.extend(draw_bear(BearPose {
            x: 0.48,
            z: -0.46,
            scale: 0.56,
            facing: -1.0,
            tilt: -0.10,
            morph: 1.0,
            sitting: true,
            wearing_bow: true,
            sleeping: !lights_on,
            ..Default::default()
        }));
        put_drawing(gp, "Bear", f, sleepers);

        // Cozy blue quilt tucked cleanly over both of them!
        let mut front = vec![
            smooth_poly(&[(-0.98, -0.56), (-0.35, -0.45), (0.55, -0.48), (1.55, -0.58), (1.55, -1.10), (-0.98, -1.10)], M_QUILT_BLUE, 0.028, true, 6),
        ];
        if lights_on {
            front.push(ellipse(2.65, 0.15, 1.25, 1.15, 24, M_LAMP_GLOW, 0.01));
            let hu = (lf as f32 * 0.02) % 1.0;
            front.push(heart(0.18, 0.25 + hu * 0.85, 0.80));
        } else {
            let u = (f - lamp_off_frame) as f32 / 60.0;
            for i in 0..3 {
                let lift = ((u + i as f32 * 0.33) % 1.0) * 1.15;
                front.extend(primitives::make_vector_text(
                    "Z",
                    Vec3::new(0.15 + i as f32 * 0.22 + (lift * 3.0).sin() * 0.12, 0.0, 0.18 + lift),
                    0.18 + lift * 0.12,
                    DrawingPlane::FrontXZ,
                    0.020,
                    M_TEXT_GOLD,
                ));
            }
        }
        put_drawing(gp, "PropsFront", f, front);
    }
}

// ============================================================================
// END CREDITS (Frames 3541..3600 = 5s)
// ============================================================================
fn build_end_credits(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "Backdrop", f0, backdrop_rect(M_SKY_TITLE));
    let mut credits = primitives::make_vector_text("THE END", Vec3::new(-1.55, 0.0, 0.85), 0.56, DrawingPlane::FrontXZ, 0.040, M_TEXT_GOLD);
    credits.extend(primitives::make_vector_text("EVERY GRIZZLY HAS A SOFT HEART", Vec3::new(-3.25, 0.0, -1.62), 0.22, DrawingPlane::FrontXZ, 0.018, M_TEXT_WHITE));
    put_drawing(gp, "SkyFX", f0, credits);

    for f in f0..=f1 {
        let wp = (f - f0) as f32 * 0.35;
        let mut teddy = draw_bear(BearPose {
            x: 0.0,
            z: -0.58,
            scale: 0.82,
            facing: 1.0,
            tilt: wp.sin() * 0.06,
            walk_phase: wp,
            morph: 1.0,
            sitting: true,
            wearing_bow: true,
            waving: true,
            ..Default::default()
        });
        teddy.push(heart(0.85, 0.05 + (wp * 0.6).sin().abs() * 0.25, 0.90));
        put_drawing(gp, "Bear", f, teddy);
    }
}

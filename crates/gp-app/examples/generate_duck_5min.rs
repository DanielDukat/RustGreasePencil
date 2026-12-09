// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Generates a full 5-minute (3,600 frames @ 12 fps) multi-layer Grease Pencil v3 animated
//! short film: "A Day in the Life of Duck" (8 chapters + title card + end credits).
//!
//! Outputs:
//! - `examples/duck_5min_movie.gpencil.json` (editable in RustGreasePencil GUI!)
//! - `examples/duck_5min_movie.mp4` (5:00 exact H.264 video @ 12 fps, 854x480)
//! - `examples/duck_5min_storyboard.png` (10-panel overview of all acts)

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

// Material index constants
const M_SKY_TITLE: usize = 6;
const M_SKY_MORNING: usize = 7;
const M_SKY_NOON: usize = 8;
const M_SKY_STORM: usize = 9;
const M_SKY_SUNSET: usize = 10;
const M_SKY_NIGHT: usize = 11;
const M_SUN_GOLD: usize = 12;
const M_CLOUD_WHITE: usize = 13;
const M_CLOUD_DARK: usize = 14;
const M_HILL_GREEN: usize = 15;
const M_HILL_NIGHT: usize = 16;
const M_GRASS_GREEN: usize = 17;
const M_GRASS_NIGHT: usize = 18;
const M_POND_WATER: usize = 19;
const M_POND_SURFACE: usize = 20;
const M_POND_NIGHT: usize = 21;
const M_RIPPLE_WHITE: usize = 22;
const M_PATH_STONE: usize = 23;
const M_HOUSE_WALL: usize = 24;
const M_HOUSE_ROOF: usize = 25;
const M_DOOR_INTERIOR: usize = 26;
const M_WOOD_DOOR: usize = 27;
const M_BRASS_KNOB: usize = 28;
const M_WINDOW_DAY: usize = 29;
const M_WINDOW_LIT: usize = 30;
const M_WINDOW_DARK: usize = 31;
const M_WALL_MASK: usize = 32;
const M_DUCK_YELLOW: usize = 33;
const M_DUCK_WING: usize = 34;
const M_DUCK_ORANGE: usize = 35;
const M_DUCK_EYE: usize = 36;
const M_DUCKLING_YELLOW: usize = 37;
const M_REED_GREEN: usize = 38;
const M_CATTAIL_BROWN: usize = 39;
const M_SMOKE_GRAY: usize = 40;
const M_BUTTERFLY_PINK: usize = 41;
const M_BUTTERFLY_PURPLE: usize = 42;
const M_PAPER_BOAT: usize = 43;
const M_FISH_SILVER: usize = 44;
const M_BOOT_BROWN: usize = 45;
const M_ROD_WOOD: usize = 46;
const M_UMBRELLA_RED: usize = 47;
const M_RAIN_BLUE: usize = 48;
const M_RAINBOW_RED: usize = 49;
const M_RAINBOW_ORANGE: usize = 50;
const M_RAINBOW_YELLOW: usize = 51;
const M_RAINBOW_GREEN: usize = 52;
const M_RAINBOW_BLUE: usize = 53;
const M_RAINBOW_VIOLET: usize = 54;
const M_KITE_TEAL: usize = 55;
const M_BLANKET_RED: usize = 56;
const M_FLAME_OUTER: usize = 57;
const M_FLAME_INNER: usize = 58;
const M_WARM_GLOW: usize = 59;
const M_FIREFLY_DOT: usize = 60;
const M_TEXT_WHITE: usize = 61;
const M_TEXT_DARK: usize = 62;
const M_MOON_CREAM: usize = 63;
const M_TEXT_GOLD: usize = 64;
const M_RIBBON_RED: usize = 65;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    println!("Building 5-minute (3,600-frame @ 12 fps) Grease Pencil short film...");

    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = 3600;
    project.timeline.current_frame = 1;
    project.timeline.fps = 12.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("Duck5MinMovie");
    gp.background_color = [0.08, 0.11, 0.22, 1.0];
    gp.onion_skinning.enabled = false;

    setup_materials(gp);

    // Clear default layers and build our clean depth-ordered studio layer stack
    gp.root_group.children.clear();
    gp.drawings.clear();

    let layers = [
        ("SkyBack", 2.2),
        ("SkyFX", 1.8),
        ("Hills", 1.15),
        ("Ground", 0.28),
        ("HouseBack", 0.12),
        ("Door", 0.04),
        ("PropsBack", 0.01),
        ("Duck", -0.02),
        ("PropsFront", -0.05),
        ("PondFront", -0.08),
        ("Overlay", -0.14),
    ];
    for (name, y) in layers {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "Duck".to_string();

    // Populate all 10 chapters (3,600 frames exact = 5:00 @ 12 fps)
    build_title_card(gp, 1, 96);
    build_act1_morning_swim_and_dive(gp, 97, 516);
    build_act2_butterfly_meadow(gp, 517, 972);
    build_act3_sailboat_and_fishing(gp, 973, 1428);
    build_act4_rainstorm_and_rainbow(gp, 1429, 1884);
    build_act5_kite_windy_hill(gp, 1885, 2340);
    build_act6_picnic_and_duckling(gp, 2341, 2796);
    build_act7_campfire_and_stars(gp, 2797, 3252);
    build_act8_heading_home_bedtime(gp, 3253, 3540);
    build_end_credits(gp, 3541, 3600);

    println!(
        "Built 3,600-frame GPv3 scene ({} drawings in pool) in {:.2}s",
        gp.drawings.len(),
        t0.elapsed().as_secs_f32()
    );

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    // 1. Save editable .gpencil.json
    let json_path = out_dir.join("duck_5min_movie.gpencil.json");
    let t_save = Instant::now();
    io::save_project_json(&project, &json_path)?;
    let json_mb = std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0);
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        json_mb,
        t_save.elapsed().as_secs_f32()
    );

    // 2. Render full 5:00 MP4 (854x480 @ 12 fps, parallel across all CPU cores!)
    let mut cam = ViewportCamera::front();
    cam.distance = 7.4;
    let mp4_path = out_dir.join("duck_5min_movie.mp4");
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

    // 3. Render 10-panel (5x2) storyboard overview across every act for instant visual QA
    let picks: &[(i32, &str)] = &[
        (48, "Title"),
        (300, "Act 1: Dive"),
        (740, "Act 2: Butterfly"),
        (1200, "Act 3: Sail & Fish"),
        (1620, "Act 4: Rain"),
        (1820, "Act 4: Rainbow"),
        (2120, "Act 5: Kite"),
        (2600, "Act 6: Picnic"),
        (3040, "Act 7: Campfire"),
        (3490, "Act 8: Bedtime"),
    ];
    let tw = 320u32;
    let th = 180u32;
    let cols = 5u32;
    let rows = 2u32;
    let sw = tw * cols;
    let sh = th * rows;
    let mut sheet = vec![24u8; (sw * sh * 4) as usize];
    for (i, &(f, _)) in picks.iter().enumerate() {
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
    let sheet_path = out_dir.join("duck_5min_storyboard.png");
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
    assert_eq!(add(gp, "SkyTitle", false, true, [0.0; 4], [0.14, 0.22, 0.36, 1.0]), M_SKY_TITLE);
    assert_eq!(add(gp, "SkyMorning", false, true, [0.0; 4], [0.74, 0.88, 0.99, 1.0]), M_SKY_MORNING);
    assert_eq!(add(gp, "SkyNoon", false, true, [0.0; 4], [0.58, 0.84, 0.99, 1.0]), M_SKY_NOON);
    assert_eq!(add(gp, "SkyStorm", false, true, [0.0; 4], [0.35, 0.43, 0.55, 1.0]), M_SKY_STORM);
    assert_eq!(add(gp, "SkySunset", false, true, [0.0; 4], [0.97, 0.70, 0.46, 1.0]), M_SKY_SUNSET);
    assert_eq!(add(gp, "SkyNight", false, true, [0.0; 4], [0.07, 0.10, 0.22, 1.0]), M_SKY_NIGHT);
    assert_eq!(add(gp, "SunGold", true, true, [0.96, 0.72, 0.12, 1.0], [1.0, 0.88, 0.32, 1.0]), M_SUN_GOLD);
    assert_eq!(add(gp, "CloudWhite", false, true, [0.0; 4], [0.99, 0.99, 1.0, 0.95]), M_CLOUD_WHITE);
    assert_eq!(add(gp, "CloudDark", true, true, [0.22, 0.26, 0.34, 1.0], [0.32, 0.38, 0.48, 0.96]), M_CLOUD_DARK);
    assert_eq!(add(gp, "HillGreen", true, true, [0.34, 0.60, 0.32, 1.0], [0.48, 0.76, 0.42, 1.0]), M_HILL_GREEN);
    assert_eq!(add(gp, "HillNight", true, true, [0.12, 0.20, 0.26, 1.0], [0.15, 0.25, 0.30, 1.0]), M_HILL_NIGHT);
    assert_eq!(add(gp, "GrassGreen", true, true, [0.20, 0.46, 0.18, 1.0], [0.33, 0.68, 0.29, 1.0]), M_GRASS_GREEN);
    assert_eq!(add(gp, "GrassNight", true, true, [0.08, 0.18, 0.14, 1.0], [0.12, 0.24, 0.18, 1.0]), M_GRASS_NIGHT);
    assert_eq!(add(gp, "PondWater", true, true, [0.14, 0.44, 0.68, 1.0], [0.22, 0.60, 0.86, 1.0]), M_POND_WATER);
    assert_eq!(add(gp, "PondSurface", false, true, [0.0; 4], [0.24, 0.64, 0.90, 0.82]), M_POND_SURFACE);
    assert_eq!(add(gp, "PondNight", true, true, [0.08, 0.18, 0.34, 1.0], [0.11, 0.24, 0.42, 1.0]), M_POND_NIGHT);
    assert_eq!(add(gp, "RippleWhite", true, false, [0.92, 0.97, 1.0, 0.92], [0.0; 4]), M_RIPPLE_WHITE);
    assert_eq!(add(gp, "PathStone", true, true, [0.45, 0.42, 0.38, 1.0], [0.76, 0.72, 0.65, 1.0]), M_PATH_STONE);
    assert_eq!(add(gp, "HouseWall", true, true, [0.38, 0.28, 0.20, 1.0], [0.96, 0.90, 0.78, 1.0]), M_HOUSE_WALL);
    assert_eq!(add(gp, "HouseRoof", true, true, [0.45, 0.14, 0.10, 1.0], [0.78, 0.27, 0.20, 1.0]), M_HOUSE_ROOF);
    assert_eq!(add(gp, "DoorInterior", true, true, [0.10, 0.07, 0.05, 1.0], [0.12, 0.08, 0.06, 1.0]), M_DOOR_INTERIOR);
    assert_eq!(add(gp, "WoodDoor", true, true, [0.28, 0.15, 0.07, 1.0], [0.58, 0.34, 0.17, 1.0]), M_WOOD_DOOR);
    assert_eq!(add(gp, "BrassKnob", true, true, [0.55, 0.40, 0.06, 1.0], [0.98, 0.82, 0.24, 1.0]), M_BRASS_KNOB);
    assert_eq!(add(gp, "WindowDay", true, true, [0.35, 0.24, 0.16, 1.0], [0.62, 0.82, 0.94, 1.0]), M_WINDOW_DAY);
    assert_eq!(add(gp, "WindowLit", true, true, [0.38, 0.26, 0.14, 1.0], [1.0, 0.88, 0.38, 1.0]), M_WINDOW_LIT);
    assert_eq!(add(gp, "WindowDark", true, true, [0.24, 0.18, 0.14, 1.0], [0.14, 0.18, 0.28, 1.0]), M_WINDOW_DARK);
    assert_eq!(add(gp, "WallMask", false, true, [0.0; 4], [0.96, 0.90, 0.78, 1.0]), M_WALL_MASK);
    assert_eq!(add(gp, "DuckYellow", true, true, [0.52, 0.35, 0.04, 1.0], [1.0, 0.84, 0.18, 1.0]), M_DUCK_YELLOW);
    assert_eq!(add(gp, "DuckWing", true, true, [0.52, 0.34, 0.04, 1.0], [0.94, 0.73, 0.12, 1.0]), M_DUCK_WING);
    assert_eq!(add(gp, "DuckOrange", true, true, [0.50, 0.20, 0.04, 1.0], [0.96, 0.46, 0.10, 1.0]), M_DUCK_ORANGE);
    assert_eq!(add(gp, "DuckEye", false, true, [0.0; 4], [0.08, 0.08, 0.12, 1.0]), M_DUCK_EYE);
    assert_eq!(add(gp, "DucklingYellow", true, true, [0.55, 0.42, 0.08, 1.0], [1.0, 0.93, 0.45, 1.0]), M_DUCKLING_YELLOW);
    assert_eq!(add(gp, "ReedGreen", true, false, [0.16, 0.44, 0.18, 1.0], [0.0; 4]), M_REED_GREEN);
    assert_eq!(add(gp, "CattailBrown", true, true, [0.28, 0.14, 0.06, 1.0], [0.48, 0.26, 0.12, 1.0]), M_CATTAIL_BROWN);
    assert_eq!(add(gp, "SmokeGray", false, true, [0.0; 4], [0.95, 0.96, 0.98, 0.65]), M_SMOKE_GRAY);
    assert_eq!(add(gp, "ButterflyPink", true, true, [0.55, 0.10, 0.32, 1.0], [0.98, 0.42, 0.72, 1.0]), M_BUTTERFLY_PINK);
    assert_eq!(add(gp, "ButterflyPurple", true, true, [0.32, 0.12, 0.55, 1.0], [0.72, 0.42, 0.98, 1.0]), M_BUTTERFLY_PURPLE);
    assert_eq!(add(gp, "PaperBoat", true, true, [0.45, 0.50, 0.60, 1.0], [0.97, 0.97, 0.99, 1.0]), M_PAPER_BOAT);
    assert_eq!(add(gp, "FishSilver", true, true, [0.16, 0.34, 0.54, 1.0], [0.56, 0.80, 0.96, 1.0]), M_FISH_SILVER);
    assert_eq!(add(gp, "BootBrown", true, true, [0.22, 0.14, 0.08, 1.0], [0.44, 0.30, 0.18, 1.0]), M_BOOT_BROWN);
    assert_eq!(add(gp, "RodWood", true, false, [0.40, 0.24, 0.10, 1.0], [0.0; 4]), M_ROD_WOOD);
    assert_eq!(add(gp, "UmbrellaRed", true, true, [0.52, 0.08, 0.10, 1.0], [0.92, 0.20, 0.22, 1.0]), M_UMBRELLA_RED);
    assert_eq!(add(gp, "RainBlue", true, false, [0.72, 0.86, 1.0, 0.75], [0.0; 4]), M_RAIN_BLUE);
    assert_eq!(add(gp, "RainbowRed", true, false, [0.96, 0.24, 0.22, 0.78], [0.0; 4]), M_RAINBOW_RED);
    assert_eq!(add(gp, "RainbowOrange", true, false, [0.98, 0.58, 0.16, 0.78], [0.0; 4]), M_RAINBOW_ORANGE);
    assert_eq!(add(gp, "RainbowYellow", true, false, [0.98, 0.88, 0.20, 0.78], [0.0; 4]), M_RAINBOW_YELLOW);
    assert_eq!(add(gp, "RainbowGreen", true, false, [0.24, 0.80, 0.36, 0.78], [0.0; 4]), M_RAINBOW_GREEN);
    assert_eq!(add(gp, "RainbowBlue", true, false, [0.22, 0.56, 0.96, 0.78], [0.0; 4]), M_RAINBOW_BLUE);
    assert_eq!(add(gp, "RainbowViolet", true, false, [0.62, 0.32, 0.92, 0.78], [0.0; 4]), M_RAINBOW_VIOLET);
    assert_eq!(add(gp, "KiteTeal", true, true, [0.08, 0.36, 0.42, 1.0], [0.18, 0.78, 0.82, 1.0]), M_KITE_TEAL);
    assert_eq!(add(gp, "BlanketRed", true, true, [0.55, 0.10, 0.14, 1.0], [0.90, 0.24, 0.26, 1.0]), M_BLANKET_RED);
    assert_eq!(add(gp, "FlameOuter", true, true, [0.95, 0.32, 0.08, 1.0], [1.0, 0.48, 0.10, 0.94]), M_FLAME_OUTER);
    assert_eq!(add(gp, "FlameInner", false, true, [0.0; 4], [1.0, 0.90, 0.32, 0.96]), M_FLAME_INNER);
    assert_eq!(add(gp, "WarmGlow", false, true, [0.0; 4], [1.0, 0.64, 0.18, 0.22]), M_WARM_GLOW);
    let mut firefly = GpMaterial::solid_stroke("FireflyDot", [1.0, 0.95, 0.45, 0.96]);
    firefly.mode = StrokeRenderMode::Dot;
    assert_eq!(gp.add_material(firefly), M_FIREFLY_DOT);
    assert_eq!(add(gp, "TextWhite", true, false, [0.98, 0.98, 1.0, 0.96], [0.0; 4]), M_TEXT_WHITE);
    assert_eq!(add(gp, "TextDark", true, false, [0.14, 0.18, 0.26, 0.92], [0.0; 4]), M_TEXT_DARK);
    assert_eq!(add(gp, "MoonCream", true, true, [0.92, 0.86, 0.56, 1.0], [1.0, 0.96, 0.74, 1.0]), M_MOON_CREAM);
    assert_eq!(add(gp, "TextGold", true, false, [1.0, 0.88, 0.32, 1.0], [0.0; 4]), M_TEXT_GOLD);
    assert_eq!(add(gp, "RibbonRed", true, false, [0.92, 0.20, 0.22, 1.0], [0.0; 4]), M_RIBBON_RED);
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
        "SkyBack", "SkyFX", "Hills", "Ground", "HouseBack", "Door", "PropsBack", "Duck",
        "PropsFront", "PondFront", "Overlay",
    ] {
        clear_layer_at(gp, l, frame);
    }
}

fn sky_rect(mat: usize) -> Vec<Stroke> {
    vec![rect(-8.0, -5.0, 8.0, 5.0, mat, 0.01)]
}

fn cloud(cx: f32, cz: f32, sc: f32, mat: usize) -> Vec<Stroke> {
    vec![
        ellipse(cx - 0.35 * sc, cz, 0.40 * sc, 0.21 * sc, 14, mat, 0.02),
        ellipse(cx, cz + 0.13 * sc, 0.36 * sc, 0.24 * sc, 14, mat, 0.02),
        ellipse(cx + 0.34 * sc, cz - 0.01 * sc, 0.32 * sc, 0.19 * sc, 14, mat, 0.02),
    ]
}

fn chapter_banner(gp: &mut GreasePencil, start_frame: i32, title: &str, dark_bg: bool) {
    let mat = if dark_bg { M_TEXT_WHITE } else { M_TEXT_DARK };
    let strokes = primitives::make_vector_text(
        title,
        Vec3::new(-3.8, 0.0, 1.98),
        0.24,
        DrawingPlane::FrontXZ,
        0.022,
        mat,
    );
    put_drawing(gp, "Overlay", start_frame, strokes);
    clear_layer_at(gp, "Overlay", start_frame + 32);
}

// ---- Expressive Duck Rig ----

#[derive(Clone, Copy)]
struct DuckPose {
    x: f32,
    z: f32,
    scale: f32,
    facing: f32, // +1.0 right, -1.0 left
    tilt: f32,   // radians
    walk_phase: f32,
    show_feet: bool,
    quack: bool,
    reach_wing: bool,
    sleeping: bool,
    body_mat: usize,
    opacity: f32,
}

impl Default for DuckPose {
    fn default() -> Self {
        Self {
            x: 0.0,
            z: -0.78,
            scale: 0.85,
            facing: 1.0,
            tilt: 0.0,
            walk_phase: 0.0,
            show_feet: true,
            quack: false,
            reach_wing: false,
            sleeping: false,
            body_mat: M_DUCK_YELLOW,
            opacity: 1.0,
        }
    }
}

fn draw_duck(p: DuckPose) -> Vec<Stroke> {
    let mut out = Vec::new();
    let (s, c) = p.tilt.sin_cos();
    let tx = |lx: f32, lz: f32| -> (f32, f32) {
        let sx = lx * p.facing * p.scale;
        let sz = lz * p.scale;
        (p.x + sx * c - sz * s, p.z + sx * s + sz * c)
    };
    let r_line = 0.025 * p.scale;
    let apply_op = |mut st: Stroke| -> Stroke {
        for pt in &mut st.points {
            pt.opacity = p.opacity;
        }
        st.fill_opacity = p.opacity;
        st
    };

    // Back foot
    if p.show_feet {
        let sb = (p.walk_phase + PI).sin() * 0.16;
        let lb = (p.walk_phase + PI).cos().max(0.0) * 0.07;
        let hip = tx(-0.06, -0.18);
        let ank = tx(-0.04 + sb, -0.39 + lb);
        let t1 = tx(0.10 + sb, -0.40 + lb);
        let t2 = tx(0.07 + sb, -0.34 + lb);
        out.push(apply_op(poly(&[hip, ank, t1], M_DUCK_ORANGE, r_line, false)));
        out.push(apply_op(poly(&[ank, t1, t2], M_DUCK_ORANGE, r_line * 0.8, true)));
    }

    // Body
    let body_local = [
        (-0.46, 0.14),
        (-0.34, 0.08),
        (-0.32, -0.10),
        (-0.14, -0.22),
        (0.14, -0.22),
        (0.34, -0.10),
        (0.36, 0.08),
        (0.18, 0.18),
        (-0.14, 0.16),
        (-0.32, 0.18),
    ];
    let body_pts: Vec<(f32, f32)> = body_local.iter().map(|&(a, b)| tx(a, b)).collect();
    out.push(apply_op(smooth_poly(&body_pts, p.body_mat, r_line, true, 6)));

    // Front foot
    if p.show_feet {
        let sf = p.walk_phase.sin() * 0.16;
        let lf = p.walk_phase.cos().max(0.0) * 0.07;
        let hip = tx(0.06, -0.18);
        let ank = tx(0.06 + sf, -0.39 + lf);
        let t1 = tx(0.20 + sf, -0.40 + lf);
        let t2 = tx(0.17 + sf, -0.34 + lf);
        out.push(apply_op(poly(&[hip, ank, t1], M_DUCK_ORANGE, r_line, false)));
        out.push(apply_op(poly(&[ank, t1, t2], M_DUCK_ORANGE, r_line * 0.8, true)));
    }

    // Wing
    let flap = (p.walk_phase * 1.4).sin() * 0.03;
    let wing_local: Vec<(f32, f32)> = if p.reach_wing {
        vec![(-0.08, 0.04), (0.20, 0.12), (0.52, 0.14), (0.48, 0.0), (0.14, -0.06), (-0.10, -0.05)]
    } else {
        vec![(-0.24, 0.06), (0.06, 0.10 + flap), (0.20, 0.01 + flap), (0.06, -0.10), (-0.20, -0.06)]
    };
    let wing_pts: Vec<(f32, f32)> = wing_local.iter().map(|&(a, b)| tx(a, b)).collect();
    let wing_mat = if p.body_mat == M_DUCKLING_YELLOW { M_DUCK_YELLOW } else { M_DUCK_WING };
    out.push(apply_op(smooth_poly(&wing_pts, wing_mat, r_line * 0.88, true, 5)));

    // Head
    let head_pts: Vec<(f32, f32)> = (0..14)
        .map(|i| {
            let th = TAU * i as f32 / 14.0;
            tx(0.28 + 0.19 * th.cos(), 0.34 + 0.18 * th.sin())
        })
        .collect();
    out.push(apply_op(poly(&head_pts, p.body_mat, r_line, true)));

    // Beak
    if p.quack {
        let up = [tx(0.44, 0.38), tx(0.64, 0.44), tx(0.62, 0.36), tx(0.44, 0.34)];
        let dn = [tx(0.44, 0.33), tx(0.61, 0.29), tx(0.58, 0.23), tx(0.43, 0.28)];
        out.push(apply_op(poly(&up, M_DUCK_ORANGE, r_line * 0.78, true)));
        out.push(apply_op(poly(&dn, M_DUCK_ORANGE, r_line * 0.78, true)));
    } else {
        let bk = [tx(0.44, 0.37), tx(0.65, 0.35), tx(0.63, 0.28), tx(0.44, 0.29)];
        out.push(apply_op(poly(&bk, M_DUCK_ORANGE, r_line * 0.78, true)));
    }

    // Eye
    if p.sleeping {
        let arc = [tx(0.30, 0.38), tx(0.35, 0.35), tx(0.40, 0.38)];
        out.push(apply_op(poly(&arc, M_TEXT_DARK, r_line * 0.7, false)));
    } else {
        let eye_pts: Vec<(f32, f32)> = (0..10)
            .map(|i| {
                let th = TAU * i as f32 / 10.0;
                tx(0.34 + 0.042 * th.cos(), 0.39 + 0.042 * th.sin())
            })
            .collect();
        out.push(apply_op(poly(&eye_pts, M_DUCK_EYE, r_line * 0.4, true)));
        let sp_pts: Vec<(f32, f32)> = (0..6)
            .map(|i| {
                let th = TAU * i as f32 / 6.0;
                tx(0.355 + 0.015 * th.cos(), 0.405 + 0.015 * th.sin())
            })
            .collect();
        out.push(apply_op(poly(&sp_pts, M_CLOUD_WHITE, r_line * 0.3, true)));
    }

    out
}

fn draw_home_ground_and_pond(night: bool) -> Vec<Stroke> {
    let grass_m = if night { M_GRASS_NIGHT } else { M_GRASS_GREEN };
    let pond_m = if night { M_POND_NIGHT } else { M_POND_WATER };
    vec![
        poly(&[(-5.6, -3.5), (5.6, -3.5), (5.6, -0.45), (1.2, -0.40), (-0.8, -0.52), (-5.6, -0.55)], grass_m, 0.028, true),
        ellipse(-2.55, -1.18, 1.95, 0.62, 32, pond_m, 0.032),
        ellipse(-0.25, -1.12, 0.24, 0.09, 12, M_PATH_STONE, 0.02),
        ellipse(0.35, -1.14, 0.24, 0.09, 12, M_PATH_STONE, 0.02),
        ellipse(0.95, -1.13, 0.24, 0.09, 12, M_PATH_STONE, 0.02),
        ellipse(1.55, -1.12, 0.24, 0.09, 12, M_PATH_STONE, 0.02),
        ellipse(2.25, -1.10, 0.34, 0.11, 14, M_PATH_STONE, 0.02),
        poly(&[(-3.95, -0.78), (-4.02, -0.25), (-4.10, 0.22)], M_REED_GREEN, 0.025, false),
        poly(&[(-3.75, -0.72), (-3.72, -0.15), (-3.65, 0.34)], M_REED_GREEN, 0.025, false),
        ellipse(-4.08, 0.12, 0.055, 0.15, 10, M_CATTAIL_BROWN, 0.02),
        ellipse(-3.66, 0.24, 0.055, 0.16, 10, M_CATTAIL_BROWN, 0.02),
    ]
}

fn draw_pond_front_lip() -> Stroke {
    poly(
        &[
            (-4.26, -1.18), (-4.10, -1.44), (-3.45, -1.66), (-2.48, -1.72),
            (-1.48, -1.65), (-0.88, -1.44), (-0.68, -1.16), (-1.30, -1.08),
            (-2.48, -1.05), (-3.65, -1.08),
        ],
        M_POND_SURFACE,
        0.01,
        true,
    )
}

fn draw_house_back(win_mat: usize, smoke_phase: f32) -> Vec<Stroke> {
    let s1z = 1.65 + (smoke_phase % 1.0) * 0.72;
    let s1x = 3.25 + (smoke_phase * 4.0).sin() * 0.10;
    let s2z = 1.65 + ((smoke_phase + 0.5) % 1.0) * 0.72;
    let s2x = 3.32 + (smoke_phase * 4.0).cos() * 0.12;
    vec![
        ellipse(s1x, s1z, 0.14, 0.11, 10, M_SMOKE_GRAY, 0.015),
        ellipse(s2x, s2z, 0.18, 0.13, 10, M_SMOKE_GRAY, 0.015),
        rect(3.05, 0.85, 3.42, 1.55, M_HOUSE_ROOF, 0.026),
        rect(1.55, -1.05, 3.85, 0.65, M_HOUSE_WALL, 0.032),
        poly(&[(1.28, 0.58), (2.70, 1.58), (4.12, 0.58)], M_HOUSE_ROOF, 0.034, true),
        rect(1.92, -1.05, 2.62, 0.15, M_DOOR_INTERIOR, 0.028),
        rect(2.95, -0.35, 3.55, 0.22, win_mat, 0.026),
        poly(&[(3.25, -0.35), (3.25, 0.22)], M_HOUSE_WALL, 0.020, false),
        poly(&[(2.95, -0.065), (3.55, -0.065)], M_HOUSE_WALL, 0.020, false),
    ]
}

fn draw_door(open_amt: f32) -> Vec<Stroke> {
    let angle = open_amt * 1.25;
    let w = 0.70 * angle.cos();
    let x_right = 2.62;
    let x_left = x_right - w;
    let persp = 0.10 * angle.sin();
    let knob_x = x_left + (x_right - x_left) * 0.16;
    let knob_z = -0.46 + persp * 0.15;
    vec![
        poly(
            &[
                (x_left, -1.05 + persp),
                (x_right, -1.05),
                (x_right, 0.15),
                (x_left, 0.15 - persp),
            ],
            M_WOOD_DOOR,
            0.026,
            true,
        ),
        ellipse(knob_x, knob_z, 0.042, 0.042, 10, M_BRASS_KNOB, 0.016),
    ]
}

fn draw_house_front_mask(night: bool) -> Vec<Stroke> {
    let bush_m = if night { M_GRASS_NIGHT } else { M_GRASS_GREEN };
    vec![
        rect(2.60, -1.00, 2.86, 0.20, M_WALL_MASK, 0.01),
        ellipse(3.82, -0.96, 0.32, 0.24, 14, bush_m, 0.024),
        ellipse(3.52, -1.00, 0.24, 0.18, 12, bush_m, 0.024),
    ]
}

// ============================================================================
// TITLE CARD (Frames 1..96 = 8s)
// ============================================================================
fn build_title_card(gp: &mut GreasePencil, f0: i32, f1: i32) {
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_TITLE));
    let mut title_strokes = primitives::make_vector_text(
        "A DAY IN THE LIFE",
        Vec3::new(-3.2, 0.0, 0.85),
        0.46,
        DrawingPlane::FrontXZ,
        0.036,
        M_TEXT_GOLD,
    );
    title_strokes.extend(primitives::make_vector_text(
        "OF DUCK",
        Vec3::new(-1.45, 0.0, 0.18),
        0.52,
        DrawingPlane::FrontXZ,
        0.040,
        M_TEXT_WHITE,
    ));
    title_strokes.extend(primitives::make_vector_text(
        "5 MIN GREASE PENCIL SHORT",
        Vec3::new(-2.45, 0.0, -1.65),
        0.24,
        DrawingPlane::FrontXZ,
        0.020,
        M_RIPPLE_WHITE,
    ));
    put_drawing(gp, "SkyFX", f0, title_strokes);

    for f in f0..=f1 {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let x = -3.8 + t * 7.6;
        let wp = (f - f0) as f32 * 0.65;
        let quack = (f >= 44 && f <= 52) || (f >= 68 && f <= 74);
        let duck = draw_duck(DuckPose {
            x,
            z: -0.78 + wp.sin().abs() * 0.10,
            scale: 1.05,
            tilt: wp.sin() * 0.08,
            walk_phase: wp,
            quack,
            ..Default::default()
        });
        put_drawing(gp, "Duck", f, duck);
    }
}

// ============================================================================
// ACT 1: MORNING SWIM & DIVING FOR BREAKFAST (Frames 97..516 = 35s)
// ============================================================================
fn build_act1_morning_swim_and_dive(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_MORNING));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.2, -1.2), (-3.5, 0.45), (-1.4, 0.10), (0.6, 0.58), (2.6, 0.18), (5.2, 0.40), (5.2, -1.5), (-5.2, -1.5)],
            M_HILL_GREEN,
            0.025,
            true,
            8,
        )],
    );
    put_drawing(gp, "Ground", f0, draw_home_ground_and_pond(false));
    put_drawing(gp, "PropsFront", f0, draw_house_front_mask(false));
    put_drawing(gp, "Door", f0, draw_door(0.0));
    chapter_banner(gp, f0, "1: MORNING SWIM", false);

    // Rising sun & drifting clouds every 4 frames
    for f in (f0..=f1).step_by(4) {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let mut sky = vec![ellipse(-3.2, 0.55 + t * 1.25, 0.44, 0.44, 22, M_SUN_GOLD, 0.028)];
        sky.extend(cloud(-1.8 + t * 2.4, 1.65, 1.0, M_CLOUD_WHITE));
        sky.extend(cloud(1.0 + t * 1.6, 1.82, 0.9, M_CLOUD_WHITE));
        put_drawing(gp, "SkyFX", f, sky);
        put_drawing(gp, "HouseBack", f, draw_house_back(M_WINDOW_DAY, t * 4.0));
    }

    for f in f0..=f1 {
        let lf = f - f0; // 0..419
        let mut pond_front = vec![draw_pond_front_lip()];
        let mut duck_strokes = Vec::new();

        if lf < 100 {
            // Walk left from house to pond shore (x: 1.7 -> -0.65)
            let t = lf as f32 / 100.0;
            let x = 1.7 - t * 2.35;
            let wp = lf as f32 * 0.55;
            duck_strokes = draw_duck(DuckPose {
                x,
                z: -0.76 + wp.sin().abs() * 0.07,
                facing: -1.0,
                tilt: wp.sin() * 0.07,
                walk_phase: wp,
                quack: (lf >= 20 && lf <= 28),
                ..Default::default()
            });
        } else if lf < 140 {
            // Jump into pond!
            let t = (lf - 100) as f32 / 40.0;
            let x = -0.65 - t * 1.25;
            let arc = (t * PI).sin() * 0.65;
            let z = -0.76 - t * 0.22 + arc;
            duck_strokes = draw_duck(DuckPose {
                x,
                z,
                facing: -1.0,
                tilt: -0.25 * (t * PI).cos(),
                show_feet: t < 0.75,
                ..Default::default()
            });
            if t > 0.78 {
                let sp = (t - 0.78) * 3.0;
                pond_front.push(poly(&[(x - 0.3 - sp, -1.05 + sp), (x - 0.1, -1.12), (x + 0.3 + sp, -1.05 + sp)], M_RIPPLE_WHITE, 0.025, false));
            }
        } else if lf < 220 {
            // Swim happily back and forth across the pond
            let t = (lf - 140) as f32 / 80.0;
            let x = -1.9 - (t * TAU).sin() * 1.15;
            let facing = if (t * TAU).cos() > 0.0 { -1.0 } else { 1.0 };
            let z = -0.96 + (lf as f32 * 0.35).sin() * 0.04;
            duck_strokes = draw_duck(DuckPose {
                x,
                z,
                facing,
                tilt: (lf as f32 * 0.35).sin() * 0.06,
                show_feet: false,
                quack: (lf % 36 < 6),
                ..Default::default()
            });
            pond_front.push(poly(&[(x - 0.45, -1.15), (x, -1.19), (x + 0.45, -1.15)], M_RIPPLE_WHITE, 0.020, false));
        } else if lf < 290 {
            // Dive underwater with splash + rising bubbles!
            let t = (lf - 220) as f32 / 70.0;
            let x = -2.45;
            if t < 0.25 {
                let u = t / 0.25;
                duck_strokes = draw_duck(DuckPose {
                    x,
                    z: -0.96 - u * 0.55,
                    facing: 1.0,
                    tilt: -1.35 * u,
                    show_feet: false,
                    ..Default::default()
                });
            } else if t < 0.75 {
                // Bubbles rising while duck is underwater!
                let u = (t - 0.25) / 0.50;
                for b in 0..4 {
                    let bz = -1.25 + ((u * 2.5 + b as f32 * 0.25) % 1.0) * 0.95;
                    let bx = x + ((b as f32 * 1.7 + u * 8.0).sin()) * 0.25;
                    pond_front.push(ellipse(bx, bz, 0.055, 0.055, 10, M_RIPPLE_WHITE, 0.018));
                }
            } else {
                // Pop back up triumphantly holding a shiny silver fish!
                let u = (t - 0.75) / 0.25;
                let z = -1.45 + u * 0.55 + (u * PI).sin() * 0.20;
                duck_strokes = draw_duck(DuckPose {
                    x,
                    z,
                    facing: 1.0,
                    tilt: 0.15 * (1.0 - u),
                    show_feet: false,
                    ..Default::default()
                });
                // Little silver fish in beak!
                duck_strokes.push(ellipse(x + 0.55, z + 0.25, 0.14, 0.07, 12, M_FISH_SILVER, 0.018));
                duck_strokes.push(poly(&[(x + 0.67, z + 0.25), (x + 0.78, z + 0.33), (x + 0.78, z + 0.17)], M_FISH_SILVER, 0.016, true));
            }
            pond_front.push(poly(&[(x - 0.6, -1.12), (x, -1.20), (x + 0.6, -1.12)], M_RIPPLE_WHITE, 0.022, false));
        } else {
            // Gobble fish + joyful celebration spin/flip in the pond!
            let t = (lf - 290) as f32 / 130.0;
            let x = -2.45 + t * 1.15;
            let flip = if t > 0.30 && t < 0.65 {
                let u = (t - 0.30) / 0.35;
                u * TAU
            } else {
                (lf as f32 * 0.4).sin() * 0.07
            };
            let flip_jump = if t > 0.30 && t < 0.65 {
                (((t - 0.30) / 0.35) * PI).sin() * 0.65
            } else {
                0.0
            };
            duck_strokes = draw_duck(DuckPose {
                x,
                z: -0.96 + flip_jump,
                facing: 1.0,
                tilt: flip,
                show_feet: false,
                quack: (t < 0.22) || (t > 0.75 && lf % 20 < 8),
                ..Default::default()
            });
            pond_front.push(poly(&[(x - 0.55, -1.16), (x, -1.20), (x + 0.55, -1.16)], M_RIPPLE_WHITE, 0.020, false));
        }

        put_drawing(gp, "Duck", f, duck_strokes);
        put_drawing(gp, "PondFront", f, pond_front);
    }
}

// ============================================================================
// ACT 2: BUTTERFLY CHASE IN THE FLOWER MEADOW (Frames 517..972 = 38s)
// ============================================================================
fn build_act2_butterfly_meadow(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_NOON));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.5, -1.2), (-2.8, 0.65), (-0.4, 0.25), (2.2, 0.75), (5.5, 0.15), (5.5, -1.6), (-5.5, -1.6)],
            M_HILL_GREEN,
            0.026,
            true,
            8,
        )],
    );

    // Meadow lawn + colorful wildflowers
    let mut ground = vec![rect(-5.6, -3.5, 5.6, -0.45, M_GRASS_GREEN, 0.028)];
    let flower_pos = [
        (-3.4, -1.15, M_BUTTERFLY_PINK),
        (-2.2, -1.42, M_SUN_GOLD),
        (-1.1, -1.05, M_BUTTERFLY_PURPLE),
        (0.3, -1.48, M_BUTTERFLY_PINK),
        (1.6, -1.10, M_SUN_GOLD),
        (2.8, -1.35, M_BUTTERFLY_PURPLE),
        (3.6, -0.95, M_BUTTERFLY_PINK),
    ];
    for (fx, fz, fm) in flower_pos {
        ground.push(poly(&[(fx, fz - 0.26), (fx, fz)], M_REED_GREEN, 0.018, false));
        ground.push(ellipse(fx, fz, 0.10, 0.10, 10, fm, 0.015));
        ground.push(ellipse(fx, fz, 0.04, 0.04, 8, M_SUN_GOLD, 0.01));
    }
    put_drawing(gp, "Ground", f0, ground);
    chapter_banner(gp, f0, "2: BUTTERFLY CHASE", false);

    for f in (f0..=f1).step_by(6) {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let mut sky = vec![ellipse(2.9, 1.72, 0.42, 0.42, 20, M_SUN_GOLD, 0.026)];
        sky.extend(cloud(-2.5 + t * 2.2, 1.70, 1.0, M_CLOUD_WHITE));
        sky.extend(cloud(0.3 + t * 1.5, 1.88, 0.85, M_CLOUD_WHITE));
        put_drawing(gp, "SkyFX", f, sky);
    }

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Butterfly figure-8 dance until t = 0.82, then lands gently on the duck's head!
        let (dx, dz, facing, tilt, wp, quack, bx, bz) = if t < 0.80 {
            let u = t / 0.80;
            let bx = (u * 3.0 * TAU).sin() * 2.6;
            let bz = 0.35 + (u * 6.0 * TAU).sin() * 0.55;
            let dx = (u * 3.0 * TAU - 0.45).sin() * 2.35;
            let vel = (u * 3.0 * TAU - 0.45).cos();
            let facing = if vel >= 0.0 { 1.0 } else { -1.0 };
            let wp = lf as f32 * 0.72;
            // Periodic joyful leap toward butterfly!
            let leap = if (lf % 90) > 62 && (lf % 90) < 84 {
                (((lf % 90 - 62) as f32 / 22.0) * PI).sin() * 0.72
            } else {
                0.0
            };
            let dz = -0.82 + wp.sin().abs() * 0.09 + leap;
            let tilt = if leap > 0.1 { facing * 0.22 } else { wp.sin() * 0.09 };
            (dx, dz, facing, tilt, wp, leap > 0.35, bx, bz)
        } else {
            // Duck slows down, sits happily, butterfly flutters down and lands right on duck's head!
            let u = (t - 0.80) / 0.20;
            let dx = 0.0;
            let dz = -0.82;
            let bx = (1.0 - u) * 1.2 * (u * 8.0).cos() + 0.24;
            let bz = (1.0 - u) * 0.95 + (dz + 0.50);
            (dx, dz, 1.0, 0.03 * (lf as f32 * 0.3).sin(), 0.0, u > 0.65 && lf % 18 < 7, bx, bz)
        };

        put_drawing(
            gp,
            "Duck",
            f,
            draw_duck(DuckPose {
                x: dx,
                z: dz,
                scale: 0.90,
                facing,
                tilt,
                walk_phase: wp,
                quack,
                ..Default::default()
            }),
        );

        // Butterfly with animated flapping wings!
        let flap = 0.35 + (lf as f32 * 0.9).sin().abs() * 0.65;
        let b_strokes = vec![
            ellipse(bx - 0.14 * flap, bz + 0.06, 0.16 * flap, 0.12, 12, M_BUTTERFLY_PINK, 0.016),
            ellipse(bx + 0.14 * flap, bz + 0.06, 0.16 * flap, 0.12, 12, M_BUTTERFLY_PINK, 0.016),
            ellipse(bx - 0.10 * flap, bz - 0.06, 0.11 * flap, 0.09, 10, M_BUTTERFLY_PURPLE, 0.015),
            ellipse(bx + 0.10 * flap, bz - 0.06, 0.11 * flap, 0.09, 10, M_BUTTERFLY_PURPLE, 0.015),
            poly(&[(bx, bz - 0.11), (bx, bz + 0.12)], M_TEXT_DARK, 0.018, false),
        ];
        put_drawing(gp, "PropsFront", f, b_strokes);
    }
}

// ============================================================================
// ACT 3: SAILING A PAPER BOAT & CATCHING A FISH (Frames 973..1428 = 38s)
// ============================================================================
fn build_act3_sailboat_and_fishing(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_NOON));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.5, -1.0), (-3.0, 0.55), (0.0, 0.20), (3.0, 0.65), (5.5, 0.10), (5.5, -1.5), (-5.5, -1.5)],
            M_HILL_GREEN,
            0.025,
            true,
            8,
        )],
    );
    // Wide panoramic pond across the whole scene!
    put_drawing(
        gp,
        "Ground",
        f0,
        vec![
            rect(-5.6, -3.5, 5.6, -0.55, M_POND_WATER, 0.028),
            // Far grassy bank strip
            poly(&[(-5.6, -0.58), (5.6, -0.58), (5.6, -0.25), (-5.6, -0.25)], M_GRASS_GREEN, 0.025, true),
        ],
    );
    chapter_banner(gp, f0, "3: PAPER BOAT & FISHING", false);

    for f in (f0..=f1).step_by(6) {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let mut sky = vec![ellipse(-2.8, 1.75, 0.40, 0.40, 20, M_SUN_GOLD, 0.026)];
        sky.extend(cloud(-1.5 + t * 2.5, 1.68, 1.0, M_CLOUD_WHITE));
        sky.extend(cloud(1.6 + t * 1.4, 1.80, 0.9, M_CLOUD_WHITE));
        put_drawing(gp, "SkyFX", f, sky);
    }

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Boat sails in from left to center (t: 0..0.32), anchors to fish (0.32..0.85), sails on!
        let bx = if t < 0.30 {
            -3.6 + (t / 0.30) * 3.1
        } else if t < 0.85 {
            -0.5 + ((lf as f32) * 0.08).sin() * 0.12
        } else {
            -0.5 + ((t - 0.85) / 0.15) * 3.8
        };
        let bz = -1.05 + (lf as f32 * 0.25).sin() * 0.06;
        let bob_tilt = (lf as f32 * 0.25).cos() * 0.05;

        // Paper sailboat hull + crisp triangular sail
        let boat = vec![
            poly(&[(bx - 0.95, bz + 0.05), (bx - 0.65, bz - 0.32), (bx + 0.72, bz - 0.32), (bx + 1.02, bz + 0.05)], M_PAPER_BOAT, 0.028, true),
            poly(&[(bx - 0.10, bz + 0.05), (bx - 0.10, bz + 1.25), (bx + 0.65, bz + 0.20)], M_PAPER_BOAT, 0.024, true),
            poly(&[(bx - 0.10, bz + 0.05), (bx - 0.10, bz + 1.30)], M_ROD_WOOD, 0.026, false),
        ];
        put_drawing(gp, "PropsBack", f, boat);

        let tug = (t > 0.44 && t < 0.56) || (t > 0.68 && t < 0.80);
        let duck = draw_duck(DuckPose {
            x: bx + 0.18,
            z: bz + 0.30,
            scale: 0.82,
            facing: 1.0,
            tilt: if tug { 0.18 + (lf as f32 * 1.4).sin() * 0.08 } else { bob_tilt },
            show_feet: false,
            quack: (t > 0.56 && t < 0.62) || (t > 0.79 && t < 0.86),
            reach_wing: t >= 0.30 && t < 0.85,
            ..Default::default()
        });
        put_drawing(gp, "Duck", f, duck);

        // Fishing rod, line, bobber, boot surprise, and giant leaping fish!
        let mut front = Vec::new();
        if t >= 0.30 && t < 0.85 {
            let rod_base = (bx + 0.48, bz + 0.36);
            let rod_tip = (bx + 1.55, bz + 0.92 - if tug { 0.25 } else { 0.0 });
            front.push(poly(&[rod_base, rod_tip], M_ROD_WOOD, 0.026, false));

            if t < 0.52 {
                // Bobber floating & dipping!
                let dip = if t > 0.44 { ((lf as f32) * 1.5).sin() * 0.12 - 0.10 } else { 0.0 };
                let bob = (bx + 1.95, -1.28 + dip);
                front.push(poly(&[rod_tip, bob], M_RIPPLE_WHITE, 0.012, false));
                front.push(ellipse(bob.0, bob.1, 0.08, 0.08, 10, M_UMBRELLA_RED, 0.016));
            } else if t < 0.64 {
                // Reels up a funny old brown rubber boot!
                let u = (t - 0.52) / 0.12;
                let boot_z = -1.35 + (u * PI).sin() * 1.35;
                let boot_x = bx + 1.90 - u * 0.25;
                front.push(poly(&[rod_tip, (boot_x, boot_z + 0.22)], M_RIPPLE_WHITE, 0.012, false));
                front.push(poly(&[
                    (boot_x - 0.10, boot_z + 0.22), (boot_x + 0.10, boot_z + 0.22),
                    (boot_x + 0.10, boot_z - 0.06), (boot_x + 0.28, boot_z - 0.08),
                    (boot_x + 0.28, boot_z - 0.20), (boot_x - 0.10, boot_z - 0.20),
                ], M_BOOT_BROWN, 0.022, true));
            } else if t < 0.72 {
                let dip = ((lf as f32) * 1.8).sin() * 0.14 - 0.10;
                let bob = (bx + 1.95, -1.28 + dip);
                front.push(poly(&[rod_tip, bob], M_RIPPLE_WHITE, 0.012, false));
                front.push(ellipse(bob.0, bob.1, 0.08, 0.08, 10, M_UMBRELLA_RED, 0.016));
            } else {
                // Giant shiny silver fish leaps in a glorious arc right over the bow and splashes!
                let u = (t - 0.72) / 0.13;
                let fx = bx + 2.15 - u * 0.75;
                let fz = -1.35 + (u * PI).sin() * 1.65;
                front.push(ellipse(fx, fz, 0.34, 0.16, 16, M_FISH_SILVER, 0.024));
                front.push(poly(&[(fx + 0.30, fz), (fx + 0.52, fz + 0.18), (fx + 0.52, fz - 0.18)], M_FISH_SILVER, 0.022, true));
                front.push(ellipse(fx - 0.18, fz + 0.04, 0.035, 0.035, 8, M_DUCK_EYE, 0.01));
            }
        }
        put_drawing(gp, "PropsFront", f, front);

        // Animated shimmering water waves across the foreground
        let mut ripples = Vec::new();
        for r in 0..4 {
            let rx = -3.2 + r as f32 * 2.1 + (lf as f32 * 0.12 + r as f32).sin() * 0.25;
            let rz = -1.55 - (r % 2) as f32 * 0.35;
            ripples.push(poly(&[(rx - 0.45, rz), (rx, rz - 0.05), (rx + 0.45, rz)], M_RIPPLE_WHITE, 0.018, false));
        }
        put_drawing(gp, "PondFront", f, ripples);
    }
}

// ============================================================================
// ACT 4: SUMMER RAINSTORM, UMBRELLA DANCE & RAINBOW (Frames 1429..1884 = 38s)
// ============================================================================
fn build_act4_rainstorm_and_rainbow(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_STORM));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.5, -1.2), (-3.0, 0.50), (-0.5, 0.15), (2.2, 0.65), (5.5, 0.20), (5.5, -1.5), (-5.5, -1.5)],
            M_HILL_GREEN,
            0.025,
            true,
            8,
        )],
    );
    put_drawing(
        gp,
        "Ground",
        f0,
        vec![
            rect(-5.6, -3.5, 5.6, -0.45, M_GRASS_GREEN, 0.028),
            // Rain puddles to jump in!
            ellipse(-1.4, -1.18, 0.85, 0.18, 20, M_POND_WATER, 0.022),
            ellipse(1.2, -1.22, 0.95, 0.20, 20, M_POND_WATER, 0.022),
        ],
    );
    chapter_banner(gp, f0, "4: RAINSTORM & RAINBOW", true);

    let clear_frame = f0 + 300; // Rain clears and vibrant rainbow appears!
    put_drawing(gp, "SkyBack", clear_frame, sky_rect(M_SKY_NOON));

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let is_raining = f < clear_frame;

        // Sky clouds / rainbow every 4 frames
        if lf % 4 == 0 {
            if is_raining {
                let drift = lf as f32 * 0.012;
                let mut clouds = Vec::new();
                clouds.extend(cloud(-2.8 + (drift % 6.0), 1.65, 1.35, M_CLOUD_DARK));
                clouds.extend(cloud(0.2 + (drift % 6.0), 1.75, 1.45, M_CLOUD_DARK));
                clouds.extend(cloud(2.6 - (drift % 4.0), 1.62, 1.25, M_CLOUD_DARK));
                put_drawing(gp, "SkyFX", f, clouds);
            } else {
                // Vibrant 6-band rainbow arc + sunny sky!
                let u = ((f - clear_frame) as f32 / 60.0).clamp(0.0, 1.0);
                let mut sky = vec![ellipse(-3.1, 1.72, 0.42, 0.42, 20, M_SUN_GOLD, 0.026)];
                let bands = [
                    (2.85, M_RAINBOW_RED),
                    (2.68, M_RAINBOW_ORANGE),
                    (2.51, M_RAINBOW_YELLOW),
                    (2.34, M_RAINBOW_GREEN),
                    (2.17, M_RAINBOW_BLUE),
                    (2.00, M_RAINBOW_VIOLET),
                ];
                let end_ang = PI * (1.0 - u);
                for (rad, mat) in bands {
                    sky.push(primitives::make_arc(
                        Vec3::new(0.0, 0.0, -0.55),
                        rad,
                        rad * 0.82,
                        PI,
                        end_ang,
                        28,
                        DrawingPlane::FrontXZ,
                        0.085,
                        mat,
                    ));
                }
                sky.extend(cloud(-2.5, -0.52, 0.9, M_CLOUD_WHITE));
                sky.extend(cloud(2.5, -0.52, 0.9, M_CLOUD_WHITE));
                put_drawing(gp, "SkyFX", f, sky);
            }
        }

        // Duck splashing joyfully through puddles with red umbrella, then admiring the rainbow!
        let dx = if is_raining {
            ((lf as f32) * 0.04).sin() * 1.9
        } else {
            ((clear_frame - f0) as f32 * 0.04).sin() * 1.9 * (1.0 - ((f - clear_frame) as f32 / 80.0).min(1.0))
        };
        let facing = if is_raining {
            if ((lf as f32) * 0.04).cos() >= 0.0 { 1.0 } else { -1.0 }
        } else {
            1.0
        };
        let jump = if is_raining && (lf % 48) < 20 {
            ((lf % 48) as f32 / 20.0 * PI).sin() * 0.55
        } else {
            0.0
        };
        let wp = lf as f32 * 0.65;
        let dz = -0.80 + jump + if is_raining { wp.sin().abs() * 0.06 } else { 0.0 };

        put_drawing(
            gp,
            "Duck",
            f,
            draw_duck(DuckPose {
                x: dx,
                z: dz,
                scale: 0.90,
                facing,
                tilt: if jump > 0.1 { facing * 0.14 } else { wp.sin() * 0.07 },
                walk_phase: if is_raining { wp } else { 0.0 },
                quack: !is_raining && (lf % 35 < 8),
                reach_wing: is_raining,
                ..Default::default()
            }),
        );

        let mut props = Vec::new();
        if is_raining {
            // Red umbrella held overhead!
            let ux = dx + facing * 0.25;
            let uz = dz + 0.98;
            props.push(poly(&[(ux, dz + 0.05), (ux, uz + 0.05)], M_ROD_WOOD, 0.024, false));
            let mut canopy: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let th = PI * i as f32 / 14.0;
                    (ux + 0.68 * th.cos(), uz - 0.05 + 0.42 * th.sin())
                })
                .collect();
            canopy.push((ux + 0.68, uz - 0.05));
            props.push(poly(&canopy, M_UMBRELLA_RED, 0.026, true));

            // Puddle splash crown when landing!
            if (lf % 48) >= 18 && (lf % 48) <= 28 {
                let sp = ((lf % 48) - 18) as f32 * 0.05;
                props.push(poly(&[(dx - 0.35 - sp, -1.15 + sp), (dx, -1.20), (dx + 0.35 + sp, -1.15 + sp)], M_RIPPLE_WHITE, 0.022, false));
            }
        }
        put_drawing(gp, "PropsFront", f, props);

        // Diagonal animated raindrops
        if is_raining {
            let mut rain = Vec::new();
            for r in 0..24 {
                let seed = r as f32 * 1.618;
                let rx = -4.2 + ((seed * 13.7 + lf as f32 * 0.05) % 8.4);
                let rz = 2.2 - (((seed * 9.3 + lf as f32 * 0.32) % 3.8));
                rain.push(poly(&[(rx, rz), (rx - 0.12, rz - 0.28)], M_RAIN_BLUE, 0.014, false));
            }
            put_drawing(gp, "PondFront", f, rain);
        } else if f == clear_frame {
            clear_layer_at(gp, "PondFront", f);
        }
    }
}

// ============================================================================
// ACT 5: FLYING A KITE ON THE WINDY HILL (Frames 1885..2340 = 38s)
// ============================================================================
fn build_act5_kite_windy_hill(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_MORNING));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.6, -1.6), (-3.5, 0.35), (0.0, 0.72), (3.4, 0.25), (5.6, -0.40), (5.6, -2.5), (-5.6, -2.5)],
            M_HILL_GREEN,
            0.026,
            true,
            8,
        )],
    );
    put_drawing(
        gp,
        "Ground",
        f0,
        vec![smooth_poly(
            &[(-5.6, -3.5), (5.6, -3.5), (5.6, -0.85), (1.8, -0.35), (-1.4, -0.45), (-5.6, -1.05)],
            M_GRASS_GREEN,
            0.028,
            true,
            8,
        )],
    );
    chapter_banner(gp, f0, "5: FLYING A KITE", false);

    for f in (f0..=f1).step_by(5) {
        let t = (f - f0) as f32 / (f1 - f0) as f32;
        let mut sky = vec![ellipse(-3.2, 1.75, 0.40, 0.40, 20, M_SUN_GOLD, 0.025)];
        sky.extend(cloud(-3.4 + t * 5.2, 1.65, 1.0, M_CLOUD_WHITE));
        sky.extend(cloud(0.2 + t * 4.4, 1.85, 0.85, M_CLOUD_WHITE));
        put_drawing(gp, "SkyFX", f, sky);
    }

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Duck runs left-to-right on the breezy hilltop, gets briefly lifted by a gust around t=0.58..0.76!
        let dx = -2.4 + (t * 2.2).min(1.0) * 1.8 + (t * 4.0).sin() * 0.45;
        let gust_lift = if t > 0.55 && t < 0.78 {
            (((t - 0.55) / 0.23) * PI).sin() * 0.82
        } else {
            0.0
        };
        let wp = lf as f32 * 0.78;
        let dz = -0.30 + gust_lift + if gust_lift < 0.05 { wp.sin().abs() * 0.07 } else { 0.0 };

        put_drawing(
            gp,
            "Duck",
            f,
            draw_duck(DuckPose {
                x: dx,
                z: dz,
                scale: 0.88,
                facing: 1.0,
                tilt: if gust_lift > 0.1 { 0.28 } else { wp.sin() * 0.08 },
                walk_phase: wp,
                quack: gust_lift > 0.35,
                reach_wing: true,
                ..Default::default()
            }),
        );

        // Diamond kite soaring & looping high in the sky with waving ribbon tail!
        let kx = dx + 1.85 + (lf as f32 * 0.16).sin() * 0.95;
        let kz = 1.15 + (lf as f32 * 0.24).cos() * 0.48 + gust_lift * 0.35;
        let ktilt = (lf as f32 * 0.16).cos() * 0.25;
        let (ks, kc) = ktilt.sin_cos();
        let ktx = |lx: f32, lz: f32| (kx + lx * kc - lz * ks, kz + lx * ks + lz * kc);

        let hand = (dx + 0.42, dz + 0.12);
        let mid_str = ((hand.0 + kx) * 0.5 + 0.15, (hand.1 + kz) * 0.5 - 0.22);
        let mut kite = vec![
            smooth_poly(&[hand, mid_str, ktx(0.0, -0.35)], M_TEXT_DARK, 0.012, false, 8),
            // Kite diamond + cross spars
            poly(&[ktx(0.0, 0.42), ktx(0.32, 0.0), ktx(0.0, -0.42), ktx(-0.32, 0.0)], M_KITE_TEAL, 0.024, true),
            poly(&[ktx(0.0, 0.42), ktx(0.0, -0.42)], M_DUCK_ORANGE, 0.016, false),
            poly(&[ktx(-0.32, 0.0), ktx(0.32, 0.0)], M_DUCK_ORANGE, 0.016, false),
        ];
        // Waving tail + colorful bows
        let tail_pts: Vec<(f32, f32)> = (0..6)
            .map(|i| {
                let u = i as f32 / 5.0;
                (
                    kx - 0.05 - u * 0.85,
                    kz - 0.42 - u * 0.42 + (lf as f32 * 0.45 + i as f32).sin() * 0.14,
                )
            })
            .collect();
        kite.push(smooth_poly(&tail_pts, M_RIBBON_RED, 0.020, false, 6));
        for idx in [2usize, 4] {
            let (bx, bz) = tail_pts[idx];
            kite.push(ellipse(bx, bz, 0.07, 0.05, 8, M_SUN_GOLD, 0.014));
        }

        // Breezy wind swoosh lines
        let wx = -3.8 + ((lf as f32 * 0.28) % 8.5);
        kite.push(smooth_poly(&[(wx, 0.95), (wx + 0.65, 1.05), (wx + 1.15, 0.98)], M_RIPPLE_WHITE, 0.016, false, 6));
        put_drawing(gp, "PropsFront", f, kite);
    }
}

// ============================================================================
// ACT 6: GOLDEN-HOUR PICNIC & MEETING A DUCKLING FRIEND (Frames 2341..2796 = 38s)
// ============================================================================
fn build_act6_picnic_and_duckling(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_SUNSET));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.5, -1.2), (-2.6, 0.45), (0.4, 0.12), (2.8, 0.55), (5.5, 0.05), (5.5, -1.6), (-5.5, -1.6)],
            M_HILL_GREEN,
            0.025,
            true,
            8,
        )],
    );
    // Warm sunset sun sitting low over the hills
    put_drawing(gp, "SkyFX", f0, vec![ellipse(0.0, 0.55, 0.68, 0.68, 28, M_SUN_GOLD, 0.025)]);

    // Meadow + red-and-white checkered picnic blanket + picnic basket!
    let mut ground = vec![rect(-5.6, -3.5, 5.6, -0.45, M_GRASS_GREEN, 0.028)];
    ground.push(poly(&[(-1.35, -1.22), (1.35, -1.22), (1.05, -0.78), (-1.05, -0.78)], M_BLANKET_RED, 0.024, true));
    // White stripes on blanket
    ground.push(poly(&[(-0.45, -1.22), (-0.10, -1.22), (-0.08, -0.78), (-0.36, -0.78)], M_CLOUD_WHITE, 0.01, true));
    ground.push(poly(&[(0.28, -1.22), (0.62, -1.22), (0.50, -0.78), (0.22, -0.78)], M_CLOUD_WHITE, 0.01, true));
    // Picnic basket on left corner of blanket
    ground.push(rect(-1.15, -0.95, -0.58, -0.55, M_BOOT_BROWN, 0.022));
    ground.push(primitives::make_arc(Vec3::new(-0.865, 0.0, -0.55), 0.24, 0.24, 0.0, PI, 14, DrawingPlane::FrontXZ, 0.022, M_ROD_WOOD));
    put_drawing(gp, "Ground", f0, ground);
    chapter_banner(gp, f0, "6: PICNIC WITH A FRIEND", false);

    for f in f0..=f1 {
        let lf = f - f0; // 0..455
        let t = lf as f32 / (f1 - f0) as f32;

        // Big Duck sits happily on left side of blanket, then does a joyful synchronized dance with the duckling!
        let dancing = t > 0.60;
        let hop1 = if dancing { ((lf as f32 * 0.55).sin().abs()) * 0.28 } else { 0.0 };
        let tilt1 = if dancing { (lf as f32 * 0.55).sin() * 0.14 } else { (lf as f32 * 0.15).sin() * 0.04 };
        let mut chars = draw_duck(DuckPose {
            x: -0.38,
            z: -0.76 + hop1,
            scale: 0.90,
            facing: 1.0,
            tilt: tilt1,
            walk_phase: if dancing { lf as f32 * 0.65 } else { 0.0 },
            quack: (t > 0.28 && t < 0.36) || (dancing && lf % 24 < 6),
            ..Default::default()
        });

        // Cute little Duckling waddles in from the right (t: 0.08..0.38), eats snacks (0.38..0.60), dances!
        if t >= 0.08 {
            let u = ((t - 0.08) / 0.30).clamp(0.0, 1.0);
            let lx = 3.8 - u * 3.15;
            let lwp = if u < 1.0 || dancing { lf as f32 * 0.85 } else { 0.0 };
            let hop2 = if dancing { ((lf as f32 * 0.55 + PI * 0.5).sin().abs()) * 0.32 } else { lwp.sin().abs() * 0.06 };
            let peck = if t > 0.40 && t < 0.58 { ((lf as f32 * 0.6).sin().max(0.0)) * 0.35 } else { 0.0 };
            chars.extend(draw_duck(DuckPose {
                x: lx,
                z: -0.84 + hop2,
                scale: 0.54,
                facing: -1.0,
                tilt: peck + if dancing { (lf as f32 * 0.55).cos() * 0.16 } else { 0.0 },
                walk_phase: lwp,
                quack: (t > 0.34 && t < 0.42) || (dancing && lf % 24 >= 12 && lf % 24 < 18),
                body_mat: M_DUCKLING_YELLOW,
                ..Default::default()
            }));
        }
        put_drawing(gp, "Duck", f, chars);

        // Little golden crumbs & happy heart/stars when they dance!
        let mut props = vec![
            ellipse(0.10, -0.96, 0.08, 0.05, 8, M_SUN_GOLD, 0.014),
            ellipse(0.24, -0.98, 0.07, 0.04, 8, M_SUN_GOLD, 0.014),
        ];
        if dancing {
            let sy = 0.25 + ((lf as f32 * 0.35).sin().abs()) * 0.25;
            props.push(primitives::make_star(Vec3::new(0.14, 0.0, sy), 0.16, 0.07, 5, PI * 0.5, DrawingPlane::FrontXZ, 0.018, M_SUN_GOLD));
        }
        put_drawing(gp, "PropsFront", f, props);
    }
}

// ============================================================================
// ACT 7: CAMPFIRE & STARGAZING (Frames 2797..3252 = 38s)
// ============================================================================
fn build_act7_campfire_and_stars(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_NIGHT));
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.5, -1.2), (-2.8, 0.70), (-0.4, 0.15), (2.4, 0.80), (5.5, 0.10), (5.5, -1.6), (-5.5, -1.6)],
            M_HILL_NIGHT,
            0.025,
            true,
            8,
        )],
    );
    put_drawing(
        gp,
        "Ground",
        f0,
        vec![
            rect(-5.6, -3.5, 5.6, -0.45, M_GRASS_NIGHT, 0.028),
            // Campfire crossed logs + stone ring
            poly(&[(-0.55, -1.08), (0.55, -0.88), (0.60, -1.00), (-0.50, -1.18)], M_BOOT_BROWN, 0.022, true),
            poly(&[(-0.48, -0.88), (0.58, -1.10), (0.52, -1.20), (-0.54, -0.98)], M_BOOT_BROWN, 0.022, true),
            ellipse(-0.48, -1.18, 0.16, 0.09, 10, M_PATH_STONE, 0.018),
            ellipse(-0.14, -1.22, 0.17, 0.09, 10, M_PATH_STONE, 0.018),
            ellipse(0.20, -1.22, 0.17, 0.09, 10, M_PATH_STONE, 0.018),
            ellipse(0.52, -1.17, 0.16, 0.09, 10, M_PATH_STONE, 0.018),
        ],
    );
    chapter_banner(gp, f0, "7: CAMPFIRE & STARGAZING", true);

    let star_coords = [(-3.3, 1.85), (-2.1, 1.45), (-0.8, 1.92), (0.7, 1.55), (1.8, 1.95), (3.4, 1.42)];

    for f in f0..=f1 {
        let lf = f - f0; // 0..455

        // Moon, twinkling stars & shooting star streaks!
        if lf % 3 == 0 {
            let mut sky = vec![ellipse(2.65, 1.62, 0.40, 0.40, 22, M_MOON_CREAM, 0.022)];
            for (i, &(sx, sz)) in star_coords.iter().enumerate() {
                let tw = 0.07 + ((lf as f32 * 0.25 + i as f32 * 1.4).sin().abs()) * 0.06;
                sky.push(primitives::make_star(Vec3::new(sx, 0.0, sz), tw, tw * 0.4, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM));
            }
            // Shooting star streaking across the sky twice!
            for trigger in [120, 310] {
                if lf >= trigger && lf < trigger + 30 {
                    let u = (lf - trigger) as f32 / 30.0;
                    let sx = -3.2 + u * 5.2;
                    let sz = 2.05 - u * 0.85;
                    sky.push(poly(&[(sx - 0.65, sz + 0.12), (sx, sz)], M_TEXT_WHITE, 0.024, false));
                    sky.push(primitives::make_star(Vec3::new(sx, 0.0, sz), 0.13, 0.05, 4, 0.0, DrawingPlane::FrontXZ, 0.016, M_SUN_GOLD));
                }
            }
            put_drawing(gp, "SkyFX", f, sky);
        }

        // Duck (left) & Duckling (right) roasting marshmallows around the warm fire!
        let sway = (lf as f32 * 0.18).sin() * 0.05;
        let mut chars = draw_duck(DuckPose {
            x: -1.45,
            z: -0.78,
            scale: 0.90,
            facing: 1.0,
            tilt: sway,
            reach_wing: true,
            quack: (lf % 90 > 65 && lf % 90 < 78),
            ..Default::default()
        });
        chars.extend(draw_duck(DuckPose {
            x: 1.38,
            z: -0.88,
            scale: 0.56,
            facing: -1.0,
            tilt: -sway,
            reach_wing: true,
            body_mat: M_DUCKLING_YELLOW,
            ..Default::default()
        }));
        put_drawing(gp, "Duck", f, chars);

        // Flickering campfire glow, flames, roasting sticks with marshmallows, and drifting fireflies!
        let flk = (lf as f32 * 0.75).sin() * 0.09;
        let flk2 = (lf as f32 * 1.15).cos() * 0.08;
        let mut fire = vec![
            ellipse(0.0, -0.58, 1.48 + flk * 0.5, 1.25 + flk * 0.4, 24, M_WARM_GLOW, 0.01),
            smooth_poly(&[
                (-0.42, -0.95), (-0.48, -0.52), (-0.22 + flk, -0.18),
                (-0.02 + flk2, 0.35 + flk), (0.20, -0.15), (0.40, -0.50), (0.34, -0.95),
            ], M_FLAME_OUTER, 0.024, true, 6),
            smooth_poly(&[
                (-0.20, -0.92), (-0.22, -0.58), (-0.02 + flk * 0.6, -0.05 + flk2), (0.16, -0.56), (0.18, -0.92),
            ], M_FLAME_INNER, 0.018, true, 6),
            // Roasting sticks + marshmallows!
            poly(&[(-1.02, -0.68), (-0.36, -0.50 + sway)], M_ROD_WOOD, 0.020, false),
            ellipse(-0.34, -0.49 + sway, 0.07, 0.06, 8, M_CLOUD_WHITE, 0.014),
            poly(&[(1.08, -0.80), (0.42, -0.56 - sway)], M_ROD_WOOD, 0.018, false),
            ellipse(0.40, -0.55 - sway, 0.06, 0.05, 8, M_CLOUD_WHITE, 0.014),
        ];
        // Drifting glowing fireflies (Dot mode!)
        let mut ff_pts = Vec::new();
        for i in 0..8 {
            let phase = lf as f32 * 0.08 + i as f32 * 1.3;
            let fx = -3.0 + i as f32 * 0.85 + phase.sin() * 0.35;
            let fz = 0.25 + (phase * 1.4).cos() * 0.55;
            ff_pts.push(StrokePoint::new(fx, 0.0, fz, 0.045));
        }
        let mut ff_stroke = Stroke::new(ff_pts, M_FIREFLY_DOT);
        ff_stroke.hardness = 0.88;
        fire.push(ff_stroke);
        put_drawing(gp, "PropsFront", f, fire);
    }
}

// ============================================================================
// ACT 8: HEADING HOME & BEDTIME (Frames 3253..3540 = 24s)
// ============================================================================
fn build_act8_heading_home_bedtime(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_NIGHT));
    put_drawing(
        gp,
        "SkyFX",
        f0,
        vec![
            ellipse(-2.9, 1.68, 0.38, 0.38, 22, M_MOON_CREAM, 0.022),
            primitives::make_star(Vec3::new(-1.2, 0.0, 1.85), 0.11, 0.04, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM),
            primitives::make_star(Vec3::new(0.4, 0.0, 1.92), 0.09, 0.04, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM),
            primitives::make_star(Vec3::new(1.8, 0.0, 1.80), 0.10, 0.04, 4, 0.0, DrawingPlane::FrontXZ, 0.014, M_MOON_CREAM),
        ],
    );
    put_drawing(
        gp,
        "Hills",
        f0,
        vec![smooth_poly(
            &[(-5.2, -1.2), (-3.5, 0.45), (-1.4, 0.10), (0.6, 0.58), (2.6, 0.18), (5.2, 0.40), (5.2, -1.5), (-5.2, -1.5)],
            M_HILL_NIGHT,
            0.025,
            true,
            8,
        )],
    );
    put_drawing(gp, "Ground", f0, draw_home_ground_and_pond(true));
    put_drawing(gp, "PropsFront", f0, draw_house_front_mask(true));
    chapter_banner(gp, f0, "8: SWEET DREAMS", true);

    for f in f0..=f1 {
        let lf = f - f0; // 0..287

        // Cottage window lights up warm yellow when duck enters (lf 165..225), then clicks OFF for sleep!
        if lf % 4 == 0 {
            let win_m = if lf >= 165 && lf < 225 {
                M_WINDOW_LIT
            } else {
                M_WINDOW_DARK
            };
            put_drawing(gp, "HouseBack", f, draw_house_back(win_m, lf as f32 * 0.04));
        }

        // Door animation: open lf 95..125, stay open 125..160, close 160..180
        let open_amt = if lf < 95 {
            0.0
        } else if lf < 125 {
            let u = (lf - 95) as f32 / 30.0;
            u * u * (3.0 - 2.0 * u)
        } else if lf < 160 {
            1.0
        } else if lf < 180 {
            let u = (lf - 160) as f32 / 20.0;
            1.0 - u * u * (3.0 - 2.0 * u)
        } else {
            0.0
        };
        if lf == 0 || (lf >= 95 && lf <= 182) {
            put_drawing(gp, "Door", f, draw_door(open_amt));
        }

        if lf < 95 {
            // Waddle home along stepping stones (x: -1.4 -> 1.54)
            let t = lf as f32 / 95.0;
            let x = -1.4 + t * 2.94;
            let wp = lf as f32 * 0.52;
            put_drawing(
                gp,
                "Duck",
                f,
                draw_duck(DuckPose {
                    x,
                    z: -0.76 + wp.sin().abs() * 0.07,
                    facing: 1.0,
                    tilt: wp.sin() * 0.07,
                    walk_phase: wp,
                    ..Default::default()
                }),
            );
        } else if lf < 125 {
            // Reach out & open front door
            put_drawing(
                gp,
                "Duck",
                f,
                draw_duck(DuckPose {
                    x: 1.56,
                    z: -0.76,
                    facing: 1.0,
                    tilt: -0.06,
                    reach_wing: true,
                    ..Default::default()
                }),
            );
        } else if lf < 162 {
            // Step into cozy house
            let u = (lf - 125) as f32 / 37.0;
            let wp = lf as f32 * 0.65;
            put_drawing(
                gp,
                "Duck",
                f,
                draw_duck(DuckPose {
                    x: 1.56 + u * 0.90,
                    z: -0.76 + u * 0.06 + wp.sin().abs() * 0.05,
                    scale: 0.85 - u * 0.24,
                    facing: 1.0,
                    walk_phase: wp,
                    opacity: if u > 0.78 { 1.0 - (u - 0.78) * 3.5 } else { 1.0 },
                    ..Default::default()
                }),
            );
        } else if lf < 225 {
            clear_layer_at(gp, "Duck", f);
        } else {
            // Floating peaceful "Z Z Z" rising above the sleeping cottage!
            let u = (lf - 225) as f32 / 62.0;
            let mut zzz = Vec::new();
            for i in 0..3 {
                let lift = ((u * 1.4 + i as f32 * 0.33) % 1.0) * 1.25;
                let zx = 2.55 + (lift * 3.5).sin() * 0.18 + i as f32 * 0.15;
                let zz = 0.75 + lift;
                let h = 0.20 + lift * 0.14;
                zzz.extend(primitives::make_vector_text("Z", Vec3::new(zx, 0.0, zz), h, DrawingPlane::FrontXZ, 0.022, M_TEXT_GOLD));
            }
            put_drawing(gp, "Duck", f, zzz);
        }
    }
}

// ============================================================================
// END CREDITS (Frames 3541..3600 = 5s)
// ============================================================================
fn build_end_credits(gp: &mut GreasePencil, f0: i32, f1: i32) {
    clear_all_layers_at(gp, f0);
    put_drawing(gp, "SkyBack", f0, sky_rect(M_SKY_TITLE));

    let mut credits = primitives::make_vector_text(
        "THE END",
        Vec3::new(-1.55, 0.0, 0.55),
        0.58,
        DrawingPlane::FrontXZ,
        0.042,
        M_TEXT_GOLD,
    );
    credits.extend(primitives::make_vector_text(
        "MADE WITH RUSTGREASEPENCIL",
        Vec3::new(-2.85, 0.0, -1.45),
        0.24,
        DrawingPlane::FrontXZ,
        0.020,
        M_TEXT_WHITE,
    ));
    credits.push(ellipse(2.6, 1.55, 0.36, 0.36, 20, M_MOON_CREAM, 0.02));
    put_drawing(gp, "SkyFX", f0, credits);

    for f in f0..=f1 {
        let sway = ((f - f0) as f32 * 0.2).sin() * 0.05;
        let mut s = draw_duck(DuckPose {
            x: 0.0,
            z: -0.45,
            scale: 1.05,
            tilt: sway,
            sleeping: true,
            show_feet: false,
            ..Default::default()
        });
        let lift = (((f - f0) as f32) * 0.025) % 0.8;
        s.extend(primitives::make_vector_text("Z", Vec3::new(0.65, 0.0, 0.05 + lift), 0.22, DrawingPlane::FrontXZ, 0.020, M_TEXT_GOLD));
        put_drawing(gp, "Duck", f, s);
    }
}

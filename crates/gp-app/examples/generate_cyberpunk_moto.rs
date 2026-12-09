// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! 2-Minute (1,440 frames @ 12 fps) Fun Cyberpunk City Motorcycle Grease Pencil Animation!
//!
//! Six 20-second acts packed with neon atmosphere, stunts, and visual comedy:
//! - Act 1 (f1..=240,    0:00-0:20): Neon Skyline Cruise, winking Hologram Cyber-Cat, turbo wheelie!
//! - Act 2 (f241..=480,  0:20-0:40): Ramen Market Alley, floating noodle hologram, dodging delivery drones & mid-ride ramen grab!
//! - Act 3 (f481..=720,  0:40-1:00): Elevated Skyway Ramp, 360° backflip over a Hover-Bus under a giant Neon Holo-Whale!
//! - Act 4 (f721..=960,  1:00-1:20): Goofy Cyber-Cop Drone Chase, Akira-style neon light-trail turbo drift, drones bonk sign!
//! - Act 5 (f961..=1200, 1:20-1:40): Arcade District (Cyber-Ducky billboard!), High-Five with Giant Friendly Mech & Synthwave Bridge!
//! - Act 6 (f1201..=1440,1:40-2:00): Rooftop Overlook Akira-Slide Stop, Helmet Visor Victory & Cyberpunk Fireworks Finale!

use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Instant;

use glam::{Vec2, Vec3};
use gp_core::{
    primitives, CurveType, Drawing, DrawingPlane, GpMaterial, GpProject, GreasePencil,
    KeyframeType, Stroke, StrokePoint, StrokeRenderMode,
};
use gp_render::{
    encode_png, export_video, render_scene_rgba, AnimationExportOptions, ViewportCamera,
};

// Material palette (custom start at 6)
const M_SKY_START: usize = 6; // 10 smooth cyberpunk twilight sky gradient bands (6..16)
const SKY_BANDS: usize = 10;

const M_CITY_FAR: usize = M_SKY_START + SKY_BANDS; // 16
const M_CITY_MID: usize = 17;
const M_CITY_WINDOW_CYAN: usize = 18;
const M_CITY_WINDOW_PINK: usize = 19;
const M_CITY_WINDOW_GOLD: usize = 20;
const M_NEON_CYAN: usize = 21;
const M_NEON_MAGENTA: usize = 22;
const M_NEON_YELLOW: usize = 23;
const M_NEON_GREEN: usize = 24;
const M_NEON_ORANGE: usize = 25;
const M_HOLO_CYAN: usize = 26;
const M_HOLO_PINK: usize = 27;
const M_HOLO_GOLD: usize = 28;
const M_ROAD_DARK: usize = 29;
const M_ROAD_REFLECT_PINK: usize = 30;
const M_ROAD_REFLECT_CYAN: usize = 31;
const M_ROAD_STRIPE: usize = 32;
const M_BIKE_RED: usize = 33;
const M_BIKE_DARK: usize = 34;
const M_BIKE_CHROME: usize = 35;
const M_TIRE: usize = 36;
const M_RIDER_SUIT: usize = 37;
const M_JACKET_PINK: usize = 38;
const M_VISOR_CYAN: usize = 39;
const M_TURBO_CORE: usize = 40;
const M_TRAIL_RED: usize = 41;
const M_TRAIL_CYAN: usize = 42;
const M_RAIN: usize = 43;
const M_SPARK_GOLD: usize = 44;
const M_SUN_TOP: usize = 45;
const M_SUN_MID: usize = 46;
const M_SUN_BOT: usize = 47;
const M_WATER_DARK: usize = 48;
const M_DRONE_BODY: usize = 49;
const M_SIREN_RED: usize = 50;
const M_SIREN_BLUE: usize = 51;
const M_MECH_BODY: usize = 52;
const M_BUS_BODY: usize = 53;
const M_HUD_BOX: usize = 54;
const M_FIREWORK_DOT: usize = 55;
const M_INK: usize = 56;
const M_RAMEN_BOWL: usize = 57;
const M_CHROME_LINE: usize = 58;
const M_JACKET_LINE: usize = 59;
const M_MECH_LINE: usize = 60;

const TOTAL_FRAMES: i32 = 1440; // Exactly 2 minutes @ 12 fps!

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    println!("Building 2-minute Cyberpunk City Motorcycle animation ({TOTAL_FRAMES} frames @ 12 fps)...");

    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = TOTAL_FRAMES;
    project.timeline.current_frame = 1;
    project.timeline.fps = 12.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("CyberpunkMoto2Min");
    gp.background_color = [0.04, 0.02, 0.10, 1.0];
    gp.onion_skinning.enabled = false;

    setup_materials(gp);
    gp.root_group.children.clear();
    gp.drawings.clear();

    let layers = [
        ("SkyBackdrop", 3.0f32),
        ("SkylineFar", 2.1),
        ("MidCityProps", 1.1),
        ("RoadSurface", 0.32),
        ("BikerHero", 0.0),
        ("VfxForeground", -0.18),
    ];
    for (name, y) in layers {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "BikerHero".to_string();

    // Static twilight sky gradient on frame 1 (plus synthwave sunset update for bridge & finale!)
    put_drawing(gp, "SkyBackdrop", 1, build_cyber_sky(false));
    put_drawing(gp, "SkyBackdrop", 1040, build_cyber_sky(true));

    // Parallax far skyline updates every 2 frames for buttery 2-min performance + compact JSON!
    for f in (1..=TOTAL_FRAMES).step_by(2) {
        let dist = cumulative_distance(f);
        put_drawing(gp, "SkylineFar", f, build_skyline_far(f, dist));
    }

    // Main dynamic layers at full 12 fps across all 1,440 frames
    for f in 1..=TOTAL_FRAMES {
        let state = evaluate_ride(f);
        put_drawing(gp, "MidCityProps", f, build_mid_city_and_fun(f, &state));
        put_drawing(gp, "RoadSurface", f, build_road_surface(f, &state));
        put_drawing(gp, "BikerHero", f, build_biker_and_moto(f, &state));
        put_drawing(gp, "VfxForeground", f, build_vfx_layer(f, &state));
    }

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    let json_path = out_dir.join("cyberpunk_moto_2min.gpencil.json");
    std::fs::write(&json_path, serde_json::to_string(&project)?)?;
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f32()
    );

    let mut cam = ViewportCamera::front();
    cam.distance = 8.5;
    let mp4_path = out_dir.join("cyberpunk_moto_2min.mp4");
    let opts = AnimationExportOptions::from_project(&project, 1024, 576, false);
    println!("Rendering {TOTAL_FRAMES}-frame 2-minute HD 16:9 MP4 (1024x576 @ 12 fps)...");
    let t_vid = Instant::now();
    export_video(&project, &cam, &mp4_path, &opts)?;
    println!(
        "Exported {} ({:.2} MB) in {:.2}s!",
        mp4_path.display(),
        std::fs::metadata(&mp4_path)?.len() as f64 / (1024.0 * 1024.0),
        t_vid.elapsed().as_secs_f32()
    );

    // 8-panel storyboard across the entire 2-minute ride + 4 hero stills for visual QA
    let picks = [96i32, 340, 560, 616, 810, 1020, 1140, 1380];
    let tw = 400u32;
    let th = 225u32;
    let mut sheet = vec![10u8; (tw * 4 * th * 2 * 4) as usize];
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
    std::fs::write(out_dir.join("cyberpunk_moto_storyboard.png"), encode_png(&sheet, tw * 4, th * 2)?)?;

    for &hf in &[96i32, 608, 1025, 1385] {
        let rgba = render_scene_rgba(&project, &cam, hf, 960, 540, false);
        std::fs::write(
            out_dir.join(format!("cyberpunk_hero_f{hf:04}.png")),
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

    // 10-band synthwave/cyberpunk midnight -> violet -> electric magenta horizon sky
    let stops: [(f32, [f32; 3]); 4] = [
        (0.00, [0.03, 0.02, 0.09]),
        (0.40, [0.09, 0.04, 0.22]),
        (0.75, [0.24, 0.06, 0.34]),
        (1.00, [0.56, 0.12, 0.42]),
    ];
    for i in 0..SKY_BANDS {
        let u = i as f32 / (SKY_BANDS - 1) as f32;
        let mut col = [0.03, 0.02, 0.09, 1.0];
        for w in stops.windows(2) {
            if u >= w[0].0 && u <= w[1].0 {
                let lt = (u - w[0].0) / (w[1].0 - w[0].0);
                col = lerp_rgb(w[0].1, w[1].1, lt);
                break;
            }
        }
        assert_eq!(add(gp, &format!("CyberSky{i}"), false, true, [0.0; 4], col), M_SKY_START + i);
    }

    assert_eq!(add(gp, "CityFar", true, true, [0.16, 0.09, 0.30, 0.75], [0.08, 0.05, 0.18, 1.0]), M_CITY_FAR);
    assert_eq!(add(gp, "CityMid", true, true, [0.08, 0.06, 0.16, 0.95], [0.12, 0.08, 0.22, 1.0]), M_CITY_MID);
    assert_eq!(add(gp, "WinCyan", false, true, [0.0; 4], [0.14, 0.92, 0.98, 0.78]), M_CITY_WINDOW_CYAN);
    assert_eq!(add(gp, "WinPink", false, true, [0.0; 4], [1.0, 0.22, 0.74, 0.78]), M_CITY_WINDOW_PINK);
    assert_eq!(add(gp, "WinGold", false, true, [0.0; 4], [1.0, 0.84, 0.22, 0.80]), M_CITY_WINDOW_GOLD);

    // Pure glowing neon strokes (open lines & outlines)
    assert_eq!(add(gp, "NeonCyan", true, false, [0.12, 0.96, 1.0, 0.98], [0.0; 4]), M_NEON_CYAN);
    assert_eq!(add(gp, "NeonMagenta", true, false, [1.0, 0.18, 0.78, 0.98], [0.0; 4]), M_NEON_MAGENTA);
    assert_eq!(add(gp, "NeonYellow", true, false, [1.0, 0.90, 0.22, 0.98], [0.0; 4]), M_NEON_YELLOW);
    assert_eq!(add(gp, "NeonGreen", true, false, [0.22, 1.0, 0.48, 0.98], [0.0; 4]), M_NEON_GREEN);
    assert_eq!(add(gp, "NeonOrange", true, false, [1.0, 0.48, 0.14, 0.98], [0.0; 4]), M_NEON_ORANGE);

    // Translucent holographic fills with glowing borders
    assert_eq!(add(gp, "HoloCyan", true, true, [0.18, 0.98, 1.0, 0.92], [0.12, 0.88, 1.0, 0.26]), M_HOLO_CYAN);
    assert_eq!(add(gp, "HoloPink", true, true, [1.0, 0.24, 0.80, 0.92], [1.0, 0.18, 0.74, 0.28]), M_HOLO_PINK);
    assert_eq!(add(gp, "HoloGold", true, true, [1.0, 0.88, 0.24, 0.92], [1.0, 0.82, 0.18, 0.26]), M_HOLO_GOLD);

    // Wet neon asphalt road & reflections
    assert_eq!(add(gp, "RoadDark", true, true, [0.16, 0.92, 1.0, 0.65], [0.07, 0.06, 0.13, 1.0]), M_ROAD_DARK);
    assert_eq!(add(gp, "ReflectPink", false, true, [0.0; 4], [1.0, 0.16, 0.72, 0.22]), M_ROAD_REFLECT_PINK);
    assert_eq!(add(gp, "ReflectCyan", false, true, [0.0; 4], [0.10, 0.94, 1.0, 0.22]), M_ROAD_REFLECT_CYAN);
    assert_eq!(add(gp, "RoadStripe", false, true, [0.0; 4], [1.0, 0.86, 0.22, 0.85]), M_ROAD_STRIPE);

    // Hero Akira-style Cyberpunk Motorcycle & Rider
    assert_eq!(add(gp, "BikeRed", true, true, [0.14, 0.03, 0.08, 1.0], [0.96, 0.14, 0.24, 1.0]), M_BIKE_RED);
    assert_eq!(add(gp, "BikeDark", true, true, [0.06, 0.06, 0.10, 1.0], [0.16, 0.17, 0.24, 1.0]), M_BIKE_DARK);
    assert_eq!(add(gp, "BikeChrome", true, true, [0.12, 0.15, 0.22, 1.0], [0.76, 0.84, 0.94, 1.0]), M_BIKE_CHROME);
    assert_eq!(add(gp, "Tire", true, true, [0.04, 0.04, 0.06, 1.0], [0.10, 0.10, 0.14, 1.0]), M_TIRE);
    assert_eq!(add(gp, "RiderSuit", true, true, [0.06, 0.06, 0.12, 1.0], [0.14, 0.15, 0.24, 1.0]), M_RIDER_SUIT);
    assert_eq!(add(gp, "JacketPink", true, true, [0.18, 0.04, 0.14, 1.0], [0.98, 0.22, 0.64, 1.0]), M_JACKET_PINK);
    assert_eq!(add(gp, "VisorCyan", true, true, [0.06, 0.22, 0.30, 1.0], [0.16, 0.96, 1.0, 1.0]), M_VISOR_CYAN);
    assert_eq!(add(gp, "TurboCore", false, true, [0.0; 4], [0.80, 0.98, 1.0, 0.95]), M_TURBO_CORE);
    assert_eq!(add(gp, "TrailRed", true, false, [1.0, 0.18, 0.28, 0.88], [0.0; 4]), M_TRAIL_RED);
    assert_eq!(add(gp, "TrailCyan", true, false, [0.14, 0.94, 1.0, 0.78], [0.0; 4]), M_TRAIL_CYAN);
    assert_eq!(add(gp, "Rain", true, false, [0.55, 0.88, 1.0, 0.36], [0.0; 4]), M_RAIN);
    assert_eq!(add(gp, "SparkGold", true, false, [1.0, 0.88, 0.32, 0.96], [0.0; 4]), M_SPARK_GOLD);

    // Synthwave sun & harbor water
    assert_eq!(add(gp, "SunTop", false, true, [0.0; 4], [1.0, 0.92, 0.28, 0.96]), M_SUN_TOP);
    assert_eq!(add(gp, "SunMid", false, true, [0.0; 4], [1.0, 0.48, 0.22, 0.96]), M_SUN_MID);
    assert_eq!(add(gp, "SunBot", false, true, [0.0; 4], [0.96, 0.16, 0.56, 0.96]), M_SUN_BOT);
    assert_eq!(add(gp, "WaterDark", false, true, [0.0; 4], [0.05, 0.04, 0.16, 1.0]), M_WATER_DARK);

    // Fun characters & props
    assert_eq!(add(gp, "DroneBody", true, true, [0.10, 0.12, 0.18, 1.0], [0.74, 0.78, 0.88, 1.0]), M_DRONE_BODY);
    assert_eq!(add(gp, "SirenRed", false, true, [0.0; 4], [1.0, 0.14, 0.18, 0.95]), M_SIREN_RED);
    assert_eq!(add(gp, "SirenBlue", false, true, [0.0; 4], [0.14, 0.54, 1.0, 0.95]), M_SIREN_BLUE);
    assert_eq!(add(gp, "MechBody", true, true, [0.08, 0.12, 0.20, 1.0], [0.24, 0.30, 0.46, 1.0]), M_MECH_BODY);
    assert_eq!(add(gp, "BusBody", true, true, [0.10, 0.10, 0.18, 1.0], [0.95, 0.72, 0.18, 1.0]), M_BUS_BODY);
    assert_eq!(add(gp, "HudBox", true, true, [0.14, 0.96, 1.0, 0.95], [0.06, 0.04, 0.16, 0.88]), M_HUD_BOX);

    let mut fw = GpMaterial::solid_stroke("FireworkDot", [1.0, 0.90, 0.34, 0.95]);
    fw.mode = StrokeRenderMode::Dot;
    assert_eq!(gp.add_material(fw), M_FIREWORK_DOT);

    assert_eq!(add(gp, "Ink", true, false, [0.08, 0.07, 0.14, 0.95], [0.0; 4]), M_INK);
    assert_eq!(add(gp, "RamenBowl", true, true, [0.14, 0.04, 0.06, 1.0], [0.92, 0.22, 0.20, 1.0]), M_RAMEN_BOWL);
    assert_eq!(add(gp, "ChromeLine", true, false, [0.80, 0.88, 0.96, 1.0], [0.0; 4]), M_CHROME_LINE);
    assert_eq!(add(gp, "JacketLine", true, false, [0.98, 0.22, 0.64, 1.0], [0.0; 4]), M_JACKET_LINE);
    assert_eq!(add(gp, "MechLine", true, false, [0.28, 0.36, 0.54, 1.0], [0.0; 4]), M_MECH_LINE);
}

// ---- Geometry Helpers ----

#[inline]
fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[inline]
fn rot(p: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

fn smoothstep(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn poly(pts: &[Vec2], mat: usize, radius: f32, cyclic: bool) -> Stroke {
    let mut s = Stroke::new(
        pts.iter().map(|p| StrokePoint::new(p.x, 0.0, p.y, radius)).collect(),
        mat,
    );
    s.cyclic = cyclic;
    s.hardness = 0.88;
    s
}

fn smooth_poly(pts: &[Vec2], mat: usize, radius: f32, cyclic: bool, res: u32) -> Stroke {
    let mut s = poly(pts, mat, radius, cyclic);
    s.curve_type = CurveType::CatmullRom;
    s.resolution = res;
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

fn rect_fill(x0: f32, z0: f32, x1: f32, z1: f32, mat: usize, r: f32) -> Stroke {
    poly(&[v(x0, z0), v(x1, z0), v(x1, z1), v(x0, z1)], mat, r, true)
}

fn put_drawing(gp: &mut GreasePencil, layer: &str, frame: i32, strokes: Vec<Stroke>) {
    let idx = gp.insert_frame(layer, frame, KeyframeType::Keyframe).expect("insert_frame");
    gp.drawings[idx] = Drawing { strokes };
}

// ============================================================================
// RIDE CHOREOGRAPHY STATE ACROSS ALL 6 ACTS (1,440 FRAMES = 2 MINUTES)
// ============================================================================

struct RideState {
    speed: f32,       // world units/frame scrolling speed
    dist: f32,        // cumulative horizontal travel distance
    bike_x: f32,      // bike horizontal screen pos
    bike_z: f32,      // bike altitude above road (-1.28 is ground contact!)
    bike_pitch: f32,  // wheelie / flip angle (radians)
    wheel_rot: f32,   // wheel spin angle
    turbo: f32,       // 0..1.5 nitro exhaust & Akira light trail intensity
    akira_slide: f32, // 0..1 dramatic spark slide!
    holding_ramen: bool,
    high_five: f32,   // 0..1 arm raised for Mech high-five!
    victory: f32,     // 0..1 Act 6 victory pose!
    on_bridge: bool,
    on_rooftop: bool,
    shake: Vec2,
}

fn speed_at(f: i32) -> f32 {
    if f <= 36 {
        // Revving & launching out of alley
        smoothstep(f as f32 / 36.0) * 0.24
    } else if f <= 720 {
        0.25
    } else if f <= 930 {
        // Act 4 HYPER-TURBO cop chase!
        0.38
    } else if f <= 1220 {
        0.26
    } else if f <= 1285 {
        // Act 6 Akira skid stop onto rooftop overlook!
        let u = (f - 1220) as f32 / 65.0;
        0.26 * (1.0 - smoothstep(u))
    } else {
        0.0
    }
}

fn cumulative_distance(f: i32) -> f32 {
    let mut d = 0.0f32;
    for k in 1..=f {
        d += speed_at(k);
    }
    d
}

fn evaluate_ride(f: i32) -> RideState {
    let speed = speed_at(f);
    let dist = cumulative_distance(f);
    let ground_z = -1.26f32;

    let mut bike_x = -1.45f32;
    let mut bike_z = ground_z;
    let mut bike_pitch = 0.0f32;
    let mut turbo = 0.35f32;
    let mut akira_slide = 0.0f32;
    let mut holding_ramen = false;
    let mut high_five = 0.0f32;
    let mut victory = 0.0f32;
    let mut shake = Vec2::ZERO;

    // Act 1 (f1..=240): Ignition, Neon Skyline Cruise & Big Turbo Wheelie!
    if f <= 240 {
        if f <= 36 {
            let u = smoothstep(f as f32 / 36.0);
            bike_x = -2.8 + u * 1.35;
            turbo = 0.9 * u;
            bike_pitch = (u * PI).sin() * 0.22;
        } else if (80..=155).contains(&f) {
            // Heroic wheelie under the giant winking Cyber-Cat!
            let wu = ((f - 80) as f32 / 75.0 * PI).sin();
            bike_pitch = wu * 0.44;
            bike_z = ground_z + wu * 0.14;
            turbo = 0.85 + wu * 0.45;
            bike_x = -1.45 + wu * 0.45;
        }
    }
    // Act 2 (f241..=480): Ramen Alley — weaving & grabbing steaming Cyber-Ramen mid-ride!
    else if f <= 480 {
        let u = (f - 241) as f32 / 239.0;
        bike_x = -1.45 + (u * 3.0 * PI).sin() * 0.38;
        if (315..=430).contains(&f) {
            holding_ramen = true;
            if (325..=365).contains(&f) {
                bike_pitch = ((f - 325) as f32 / 40.0 * PI).sin() * 0.24;
            }
        }
    }
    // Act 3 (f481..=720): Highway Ramp Jump + 360° Mid-Air Backflip over Hover-Bus under Holo-Whale!
    else if f <= 720 {
        if (535..=565).contains(&f) {
            // Climbing neon launch ramp
            let ru = (f - 535) as f32 / 30.0;
            bike_z = ground_z + ru * 0.95;
            bike_pitch = 0.38;
            turbo = 1.2;
        } else if (566..=650).contains(&f) {
            // Huge graceful parabolic arc + full 360° backflip!
            let ju = (f - 566) as f32 / 84.0;
            let arc = (ju * PI).sin();
            bike_z = ground_z + 0.95 * (1.0 - ju) + arc * 1.85;
            bike_pitch = 0.38 + smoothstep(ju) * TAU; // Full 360-degree backflip!
            bike_x = -1.45 + arc * 1.25;
            turbo = 1.35;
        } else if (651..=668).contains(&f) {
            // Spark-shower touchdown!
            let lu = 1.0 - (f - 651) as f32 / 17.0;
            akira_slide = lu * 0.85;
            shake = v((f as f32 * 4.5).sin() * 0.06 * lu, (f as f32 * 5.2).cos() * 0.05 * lu);
        }
    }
    // Act 4 (f721..=960): Goofy Cop Drone Chase + HYPER-TURBO + Akira Power-Slide!
    else if f <= 960 {
        turbo = 1.45;
        let u = (f - 721) as f32 / 239.0;
        bike_x = -1.20 + smoothstep((u / 0.65).min(1.0)) * 1.15 - smoothstep(((u - 0.72) / 0.28).clamp(0.0, 1.0)) * 1.30;
        if (825..=885).contains(&f) {
            let su = ((f - 825) as f32 / 60.0 * PI).sin();
            akira_slide = su;
            bike_pitch = -su * 0.12;
            shake = v((f as f32 * 5.0).sin() * 0.045 * su, (f as f32 * 6.0).cos() * 0.035 * su);
        }
    }
    // Act 5 (f961..=1200): Arcade District + Giant Mech High-Five + Synthwave Sunset Bridge!
    else if f <= 1200 {
        if (995..=1055).contains(&f) {
            // Wheelie up to high-five the Giant Friendly Neon Mech!
            let hu = ((f - 995) as f32 / 60.0 * PI).sin();
            bike_pitch = hu * 0.36;
            bike_z = ground_z + hu * 0.16;
            high_five = hu;
            turbo = 0.85;
        } else {
            // Cruising across the Synthwave Sunset Bridge!
            let bu = ((f - 1055) as f32 / 145.0).clamp(0.0, 1.0);
            bike_x = -1.45 + (bu * 2.0 * PI).sin() * 0.30;
            turbo = 0.65;
        }
    }
    // Act 6 (f1201..=1440): Rooftop Overlook Akira-Slide Stop & Fireworks Celebration!
    else {
        if f <= 1285 {
            let u = (f - 1201) as f32 / 84.0;
            bike_x = -1.45 + smoothstep(u) * 1.65;
            if f >= 1225 {
                let su = ((f - 1225) as f32 / 60.0 * PI).sin();
                akira_slide = su * 1.1;
                shake = v((f as f32 * 4.2).sin() * 0.05 * su, (f as f32 * 5.0).cos() * 0.04 * su);
            }
            turbo = (1.0 - u) * 0.8;
        } else {
            // Parked heroically on rooftop overlook celebrating under neon fireworks!
            bike_x = 0.20;
            turbo = 0.0;
            victory = smoothstep(((f - 1290) as f32 / 24.0).min(1.0));
        }
    }

    // Subtle engine hum & road suspension bounce while moving
    let road_bounce = if speed > 0.02 && (bike_z - ground_z).abs() < 0.02 {
        (f as f32 * 1.35).sin() * 0.022
    } else {
        0.0
    };

    RideState {
        speed,
        dist,
        bike_x,
        bike_z: bike_z + road_bounce,
        bike_pitch,
        wheel_rot: -dist * 2.8,
        turbo,
        akira_slide,
        holding_ramen,
        high_five,
        victory,
        on_bridge: (1060..=1205).contains(&f),
        on_rooftop: f >= 1215,
        shake,
    }
}

// ============================================================================
// LAYER 1: SYNTHWAVE CYBERPUNK SKY & OPTIONAL RETRO STRIPED SUN
// ============================================================================

fn build_cyber_sky(show_synth_sun: bool) -> Vec<Stroke> {
    let mut out = Vec::with_capacity(SKY_BANDS + 12);
    let z_top = 4.6f32;
    let z_bot = -1.3f32;
    for i in 0..SKY_BANDS {
        let u0 = i as f32 / SKY_BANDS as f32;
        let u1 = (i + 1) as f32 / SKY_BANDS as f32;
        let y0 = z_top + (z_bot - z_top) * u0;
        let y1 = z_top + (z_bot - z_top) * u1 - 0.06;
        out.push(rect_fill(-10.5, y1, 10.5, y0, M_SKY_START + i, 0.01));
    }

    // Giant iconic striped Synthwave Sun for the Bridge & Rooftop Finale!
    if show_synth_sun {
        let sc = v(2.2, 0.72);
        let sr = 1.68;
        out.push(ellipse(sc.x, sc.y, sr, sr, 28, M_SUN_BOT, 0.01));
        // Upper yellow/orange halves layered over
        out.push(smooth_poly(
            &[
                sc + v(-sr, 0.0),
                sc + v(-sr * 0.85, sr * 0.55),
                sc + v(0.0, sr),
                sc + v(sr * 0.85, sr * 0.55),
                sc + v(sr, 0.0),
            ],
            M_SUN_MID,
            0.01,
            true,
            5,
        ));
        out.push(smooth_poly(
            &[
                sc + v(-sr * 0.88, sr * 0.35),
                sc + v(-sr * 0.55, sr * 0.84),
                sc + v(0.0, sr),
                sc + v(sr * 0.55, sr * 0.84),
                sc + v(sr * 0.88, sr * 0.35),
            ],
            M_SUN_TOP,
            0.01,
            true,
            5,
        ));
        // Horizontal synthwave scanline cuts across lower half of the sun
        for k in 0..4 {
            let y = sc.y - 0.15 - k as f32 * 0.30;
            let thick = 0.045 + k as f32 * 0.022;
            out.push(rect_fill(sc.x - sr - 0.1, y - thick, sc.x + sr + 0.1, y + thick, M_SKY_START + 8, 0.01));
        }
    }
    out
}

// ============================================================================
// LAYER 2: PARALLAX MEGACITY SKYLINE + FLYING SPINNER TRAFFIC
// ============================================================================

fn build_skyline_far(f: i32, dist: f32) -> Vec<Stroke> {
    let mut out = Vec::new();
    let span = 18.0f32;
    let scroll = (dist * 0.18) % span;

    // 12 repeating procedural cyberpunk megatowers
    for i in 0..12 {
        let base_x = -9.0 + i as f32 * 1.55;
        let mut x = base_x - scroll;
        if x < -9.5 {
            x += span;
        }
        let h = 1.6 + ((i as f32 * 2.13).sin().abs()) * 2.6;
        let w = 0.55 + ((i as f32 * 1.37).cos().abs()) * 0.38;
        let top = -1.2 + h;

        out.push(rect_fill(x - w, -1.5, x + w, top, M_CITY_FAR, 0.018));
        // Spire antenna on tall towers
        if i % 3 == 0 {
            out.push(poly(&[v(x, top), v(x, top + 0.55)], M_NEON_MAGENTA, 0.018, false));
            if (f / 8 + i) % 2 == 0 {
                out.push(ellipse(x, top + 0.58, 0.05, 0.05, 6, M_SIREN_RED, 0.01));
            }
        }
        // Neon roof trim + glowing window bars
        let trim_mat = match i % 3 {
            0 => M_NEON_CYAN,
            1 => M_NEON_MAGENTA,
            _ => M_NEON_YELLOW,
        };
        out.push(poly(&[v(x - w, top), v(x + w, top)], trim_mat, 0.022, false));

        let win_mat = match i % 3 {
            0 => M_CITY_WINDOW_CYAN,
            1 => M_CITY_WINDOW_PINK,
            _ => M_CITY_WINDOW_GOLD,
        };
        let rows = ((h * 2.2) as i32).min(5);
        for r in 0..rows {
            let wy = -0.75 + r as f32 * 0.44;
            if wy < top - 0.18 {
                out.push(rect_fill(x - w * 0.65, wy, x + w * 0.65, wy + 0.12, win_mat, 0.01));
            }
        }
    }

    // Distant flying hover-cars zipping across the skyline!
    for k in 0..5 {
        let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
        let cy = 0.45 + (k as f32 * 0.48);
        let cx = ((k as f32 * 3.7 + f as f32 * 0.14 * dir) % 12.0 + 12.0) % 12.0 - 6.0;
        let mat = if dir > 0.0 { M_NEON_CYAN } else { M_NEON_MAGENTA };
        out.push(poly(&[v(cx - 0.45 * dir, cy), v(cx + 0.18 * dir, cy)], mat, 0.024, false));
    }

    out
}

// ============================================================================
// LAYER 3: MID-CITY DISTRICTS & ALL THE FUN SET PIECES ACROSS THE 6 ACTS!
// ============================================================================

fn build_mid_city_and_fun(f: i32, st: &RideState) -> Vec<Stroke> {
    let mut out = Vec::new();
    let off = st.shake;

    // 1. Mid-ground parallax neon buildings (skipped on open ocean Synthwave Bridge!)
    if !st.on_bridge {
        let span = 16.0f32;
        let scroll = (st.dist * 0.45) % span;
        for i in 0..7 {
            let mut x = -7.5 + i as f32 * 2.30 - scroll;
            if x < -8.5 {
                x += span;
            }
            let h = 1.3 + ((i as f32 * 1.9 + 0.5).sin().abs()) * 1.9;
            let w = 0.72;
            let top = -1.25 + h;
            out.push(rect_fill(x - w + off.x, -1.45 + off.y, x + w + off.x, top + off.y, M_CITY_MID, 0.022));
            // Vertical neon kanji-style sign bar on alternating buildings
            let sx = x + w * 0.78 + off.x;
            let s_mat = if i % 2 == 0 { M_HOLO_PINK } else { M_HOLO_CYAN };
            out.push(rect_fill(sx - 0.14, top - 1.05 + off.y, sx + 0.14, top - 0.12 + off.y, s_mat, 0.016));
        }
    }

    // ---- ACT 1 (f1..=240): Giant Winking Hologram Cyber-Cat Billboard + "NEO-CITY" Sign ----
    if f <= 250 {
        let cx = (3.8 - (f as f32 * 0.028)).clamp(-5.5, 5.5) + off.x;
        let cz = 1.18 + (f as f32 * 0.14).sin() * 0.08 + off.y;
        // Giant glowing holographic Cyber-Cat!
        out.push(poly(&[v(cx - 0.58, cz + 0.25), v(cx - 0.72, cz + 0.92), v(cx - 0.18, cz + 0.55)], M_HOLO_PINK, 0.022, true));
        out.push(poly(&[v(cx + 0.58, cz + 0.25), v(cx + 0.72, cz + 0.92), v(cx + 0.18, cz + 0.55)], M_HOLO_PINK, 0.022, true));
        out.push(ellipse(cx, cz, 0.78, 0.62, 18, M_HOLO_PINK, 0.024));
        // Cyber-visor sunglasses + winking eye!
        let wink = (f / 14) % 4 == 0;
        out.push(ellipse(cx - 0.28, cz + 0.10, 0.14, 0.14, 10, M_NEON_CYAN, 0.024));
        if wink {
            out.push(poly(&[v(cx + 0.14, cz + 0.10), v(cx + 0.42, cz + 0.10)], M_NEON_CYAN, 0.032, false));
        } else {
            out.push(ellipse(cx + 0.28, cz + 0.10, 0.14, 0.14, 10, M_NEON_CYAN, 0.024));
        }
        // Cute cat smile & glowing whiskers
        out.push(poly(&[v(cx - 0.18, cz - 0.16), v(cx, cz - 0.24), v(cx + 0.18, cz - 0.16)], M_NEON_YELLOW, 0.024, false));
        out.push(poly(&[v(cx - 0.55, cz - 0.04), v(cx - 0.95, cz + 0.02)], M_NEON_CYAN, 0.018, false));
        out.push(poly(&[v(cx - 0.55, cz - 0.16), v(cx - 0.92, cz - 0.24)], M_NEON_CYAN, 0.018, false));
        out.push(poly(&[v(cx + 0.55, cz - 0.04), v(cx + 0.95, cz + 0.02)], M_NEON_CYAN, 0.018, false));
        out.push(poly(&[v(cx + 0.55, cz - 0.16), v(cx + 0.92, cz - 0.24)], M_NEON_CYAN, 0.018, false));
    }

    // ---- ACT 2 (f241..=480): Neon Ramen Alley, Giant Floating Noodle Bowl & Delivery Drones! ----
    if (241..=480).contains(&f) {
        let u = (f - 241) as f32 / 239.0;
        // Glowing street lanterns string overhead
        for k in 0..7 {
            let lx = -4.2 + ((k as f32 * 1.65 - u * 14.0).rem_euclid(11.0));
            let lz = 1.95 + (k as f32 * 0.9).sin() * 0.12;
            out.push(ellipse(lx, lz, 0.18, 0.24, 10, if k % 2 == 0 { M_HOLO_PINK } else { M_HOLO_GOLD }, 0.018));
        }
        // Giant Holographic Steaming Ramen Bowl billboard!
        let rx = 4.6 - u * 9.2;
        let rz = 0.72 + (f as f32 * 0.18).sin() * 0.10;
        out.push(smooth_poly(
            &[v(rx - 0.85, rz + 0.10), v(rx + 0.85, rz + 0.10), v(rx + 0.58, rz - 0.52), v(rx - 0.58, rz - 0.52)],
            M_HOLO_PINK,
            0.024,
            true,
            4,
        ));
        // Chopsticks lifting neon noodles!
        let lift = (f as f32 * 0.22).sin() * 0.14;
        out.push(poly(&[v(rx - 0.35, rz + 0.65 + lift), v(rx + 0.75, rz + 0.92 + lift)], M_NEON_YELLOW, 0.026, false));
        out.push(poly(&[v(rx - 0.35, rz + 0.52 + lift), v(rx + 0.78, rz + 0.72 + lift)], M_NEON_YELLOW, 0.026, false));
        for n in -1..=1 {
            let nx = rx + n as f32 * 0.14;
            out.push(poly(&[v(nx, rz + 0.12), v(nx + 0.06, rz + 0.38 + lift), v(nx, rz + 0.60 + lift)], M_NEON_YELLOW, 0.022, false));
        }

        // Goofy delivery drones buzzing past carrying glowing packages!
        for k in 0..3 {
            let dx = 5.4 - (((u * 2.2 + k as f32 * 0.36) % 1.0) * 11.2);
            let dz = 0.15 + k as f32 * 0.55 + (f as f32 * 0.35 + k as f32).sin() * 0.18;
            out.push(ellipse(dx, dz, 0.34, 0.12, 12, M_DRONE_BODY, 0.018));
            out.push(poly(&[v(dx - 0.44, dz + 0.14), v(dx - 0.16, dz + 0.14)], M_NEON_CYAN, 0.020, false));
            out.push(poly(&[v(dx + 0.16, dz + 0.14), v(dx + 0.44, dz + 0.14)], M_NEON_CYAN, 0.020, false));
            out.push(rect_fill(dx - 0.16, dz - 0.38, dx + 0.16, dz - 0.12, M_HOLO_GOLD, 0.016));
        }
    }

    // ---- ACT 3 (f481..=720): Neon Launch Ramp, Hover-Bus & Giant Holographic Space-Whale! ----
    if (481..=720).contains(&f) {
        let u = (f - 481) as f32 / 239.0;

        // Giant translucent glowing Hologram Whale swimming majestically above the highway!
        let wx = 5.5 - u * 11.5;
        let wz = 1.65 + (u * 3.0 * PI).sin() * 0.28;
        let tail_w = (f as f32 * 0.22).sin() * 0.26;
        out.push(smooth_poly(
            &[
                v(wx - 1.65, wz + 0.05),
                v(wx - 0.95, wz + 0.56),
                v(wx + 0.45, wz + 0.42),
                v(wx + 1.55, wz + 0.06 + tail_w * 0.5),
                v(wx + 2.15, wz + 0.48 + tail_w),
                v(wx + 1.85, wz + 0.02 + tail_w * 0.6),
                v(wx + 2.12, wz - 0.42 + tail_w),
                v(wx + 1.45, wz - 0.12 + tail_w * 0.5),
                v(wx + 0.35, wz - 0.38),
                v(wx - 1.05, wz - 0.36),
            ],
            M_HOLO_CYAN,
            0.024,
            true,
            5,
        ));
        out.push(ellipse(wx - 1.05, wz + 0.05, 0.07, 0.07, 8, M_NEON_YELLOW, 0.018));

        // Glowing neon boost ramp approaching at f510..=580
        if (505..=590).contains(&f) {
            let rx = 4.5 - ((f - 505) as f32 / 85.0) * 10.5;
            out.push(poly(
                &[v(rx - 1.2, -1.45), v(rx + 1.1, -1.45), v(rx + 1.1, -0.35)],
                M_HOLO_PINK,
                0.028,
                true,
            ));
            out.push(poly(&[v(rx - 1.1, -1.42), v(rx + 1.08, -0.35)], M_NEON_YELLOW, 0.036, false));
        }

        // Hover-Bus cruising underneath the backflipping motorcycle at f560..=665!
        if (555..=670).contains(&f) {
            let bx = 5.4 - ((f - 555) as f32 / 115.0) * 11.4;
            let bz = -0.82 + (f as f32 * 0.25).sin() * 0.05;
            out.push(rect_fill(bx - 1.35, bz - 0.42, bx + 1.35, bz + 0.44, M_BUS_BODY, 0.024));
            out.push(poly(&[v(bx - 1.30, bz - 0.44), v(bx + 1.30, bz - 0.44)], M_NEON_CYAN, 0.032, false));
            for w in 0..5 {
                let wx = bx - 1.05 + w as f32 * 0.50;
                out.push(rect_fill(wx, bz - 0.02, wx + 0.34, bz + 0.28, M_HOLO_CYAN, 0.014));
            }
        }
    }

    // ---- ACT 4 (f721..=960): Goofy Hovering Cyber-Cop Drones Chasing & Bonking a Neon Sign! ----
    if (721..=960).contains(&f) {
        let u = (f - 721) as f32 / 239.0;
        let bonk_u = ((f - 880) as f32 / 80.0).clamp(0.0, 1.0);
        let flash = (f / 4) % 2 == 0;

        for k in 0..2 {
            let base_x = -4.8 + smoothstep((u / 0.35).min(1.0)) * (1.85 - k as f32 * 1.15);
            let dx = if bonk_u > 0.0 {
                base_x - bonk_u * 2.4 + (f as f32 * 1.6).sin() * 0.14
            } else {
                base_x + (f as f32 * 0.2 + k as f32).sin() * 0.25
            };
            let dz = 0.25 + k as f32 * 0.62 + (f as f32 * 0.3 + k as f32).cos() * 0.16;

            // Sweeping searchlight beam toward biker
            if bonk_u == 0.0 {
                out.push(poly(&[v(dx + 0.35, dz - 0.05), v(dx + 2.35, -1.35), v(dx + 1.45, -1.35)], M_HOLO_CYAN, 0.01, true));
            }
            // Hover-cop pod + flashing red/blue sirens!
            out.push(ellipse(dx, dz, 0.48, 0.24, 14, M_DRONE_BODY, 0.022));
            out.push(ellipse(dx + 0.14, dz + 0.02, 0.18, 0.11, 10, M_VISOR_CYAN, 0.014));
            out.push(ellipse(dx - 0.12, dz + 0.26, 0.09, 0.07, 8, if flash { M_SIREN_RED } else { M_SIREN_BLUE }, 0.01));
            out.push(ellipse(dx + 0.12, dz + 0.26, 0.09, 0.07, 8, if flash { M_SIREN_BLUE } else { M_SIREN_RED }, 0.01));

            // Dizzy spinning cartoon stars after bonking!
            if bonk_u > 0.0 {
                for s in 0..3 {
                    let a = f as f32 * 0.38 + s as f32 * TAU / 3.0;
                    let sc = v(dx + a.cos() * 0.42, dz + 0.42 + a.sin() * 0.14);
                    out.push(primitives::make_star(
                        Vec3::new(sc.x, 0.0, sc.y),
                        0.11,
                        0.05,
                        5,
                        a,
                        DrawingPlane::FrontXZ,
                        0.014,
                        M_HOLO_GOLD,
                    ));
                }
            }
        }
    }

    // ---- ACT 5 (f961..=1200): Cyber-Ducky Arcade Sign, Giant Friendly Mech High-Five & Sunset Bridge! ----
    if (961..=1065).contains(&f) {
        let u = (f - 961) as f32 / 104.0;
        // Giant Neon Cyber-Ducky Arcade Hologram passing on left!
        let dx = 3.2 - u * 8.2;
        let dz = 1.45;
        out.push(ellipse(dx, dz, 0.55, 0.38, 14, M_HOLO_GOLD, 0.022));
        out.push(ellipse(dx + 0.36, dz + 0.38, 0.28, 0.28, 12, M_HOLO_GOLD, 0.020));
        out.push(poly(&[v(dx + 0.58, dz + 0.42), v(dx + 0.86, dz + 0.36), v(dx + 0.58, dz + 0.28)], M_NEON_ORANGE, 0.024, true));
        out.push(poly(&[v(dx + 0.26, dz + 0.44), v(dx + 0.56, dz + 0.44)], M_NEON_CYAN, 0.044, false)); // cool cyber shades!

        // Towering Friendly Neon City Mech kneeling beside the road to HIGH-FIVE the biker!
        let mx = 5.4 - u * 10.6;
        let mz = 0.05;
        // Mech torso & glowing heart core
        out.push(rect_fill(mx - 0.85, mz - 0.85, mx + 0.85, mz + 1.05, M_MECH_BODY, 0.028));
        out.push(ellipse(mx, mz + 0.15, 0.32, 0.32, 14, M_HOLO_CYAN, 0.022));
        // Friendly Mech head with happy glowing cyan visor!
        out.push(rect_fill(mx - 0.48, mz + 1.08, mx + 0.48, mz + 1.72, M_MECH_BODY, 0.024));
        out.push(poly(&[v(mx - 0.32, mz + 1.42), v(mx + 0.32, mz + 1.42)], M_NEON_CYAN, 0.065, false));
        // Mech extended giant arm & glowing palm down near biker height for the High-Five!
        let palm = v(mx - 1.32, -0.18 + st.high_five * 0.14);
        out.push(poly(&[v(mx - 0.75, mz + 0.55), palm], M_INK, 0.26, false));
        out.push(poly(&[v(mx - 0.75, mz + 0.55), palm], M_MECH_LINE, 0.22, false));
        out.push(ellipse(palm.x, palm.y, 0.28, 0.28, 12, M_HOLO_GOLD, 0.022));
        if st.high_five > 0.65 {
            // Comic high-five shockwave burst!
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0 + f as f32 * 0.2;
                out.push(poly(&[palm + v(a.cos() * 0.25, a.sin() * 0.25), palm + v(a.cos() * 0.85, a.sin() * 0.85)], M_SPARK_GOLD, 0.028, false));
            }
        }
    } else if st.on_bridge {
        // Sweeping Synthwave Suspension Bridge Cables & Neon Towers over Cyber-Harbor!
        let span = 12.0f32;
        let scroll = (st.dist * 0.65) % span;
        for k in 0..3 {
            let mut tx = -6.0 + k as f32 * 6.0 - scroll;
            if tx < -7.5 {
                tx += span * 1.5;
            }
            out.push(rect_fill(tx - 0.18, -1.45, tx + 0.18, 2.35, M_CITY_MID, 0.024));
            out.push(poly(&[v(tx, -1.45), v(tx, 2.35)], M_NEON_MAGENTA, 0.026, false));
            // Parabolic suspension cables glowing electric cyan!
            out.push(smooth_poly(
                &[v(tx - 3.0, -0.35), v(tx - 1.5, 0.75), v(tx, 2.25), v(tx + 1.5, 0.75), v(tx + 3.0, -0.35)],
                M_NEON_CYAN,
                0.022,
                false,
                5,
            ));
        }
    }

    out
}

// ============================================================================
// LAYER 4: WET NEON CYBERPUNK HIGHWAY / HARBOR BRIDGE / ROOFTOP OVERLOOK
// ============================================================================

fn build_road_surface(f: i32, st: &RideState) -> Vec<Stroke> {
    let mut out = Vec::new();
    let off = st.shake;

    if st.on_bridge {
        // Shimmering cyber-harbor water below bridge deck
        out.push(rect_fill(-9.0, -3.8, 9.0, -1.55, M_WATER_DARK, 0.01));
        for k in 0..5 {
            let wy = -1.85 - k as f32 * 0.34;
            let w_shift = (f as f32 * 0.25 + k as f32).sin() * 0.45;
            out.push(poly(&[v(0.6 + w_shift, wy), v(3.6 - w_shift, wy)], M_NEON_MAGENTA, 0.022, false));
        }
    }

    // Main asphalt road / rooftop terrace deck
    out.push(rect_fill(-9.0 + off.x, -3.6 + off.y, 9.0 + off.x, -1.26 + off.y, M_ROAD_DARK, 0.028));
    // Glowing neon curb rail along top of highway
    out.push(poly(&[v(-9.0 + off.x, -1.26 + off.y), v(9.0 + off.x, -1.26 + off.y)], M_NEON_CYAN, 0.032, false));

    // Wet street neon puddle reflections scrolling past!
    let span = 14.0f32;
    let scroll = (st.dist * 1.05) % span;
    for k in 0..6 {
        let mut px = -6.5 + k as f32 * 2.4 - scroll;
        if px < -7.5 {
            px += span;
        }
        let mat = if k % 2 == 0 { M_ROAD_REFLECT_PINK } else { M_ROAD_REFLECT_CYAN };
        out.push(ellipse(px + off.x, -1.88 - (k % 2) as f32 * 0.42 + off.y, 0.85, 0.14, 10, mat, 0.01));
    }

    // Scrolling glowing center highway lane dashes!
    if !st.on_rooftop {
        let d_span = 12.0f32;
        let d_scroll = (st.dist * 1.25) % d_span;
        for k in 0..8 {
            let mut dx = -6.0 + k as f32 * 1.6 - d_scroll;
            if dx < -6.8 {
                dx += d_span;
            }
            out.push(rect_fill(dx + off.x, -1.78 + off.y, dx + 0.72 + off.x, -1.68 + off.y, M_ROAD_STRIPE, 0.01));
        }
    } else {
        // Rooftop neon helipad trim lines!
        out.push(poly(&[v(-4.2 + off.x, -1.55 + off.y), v(4.2 + off.x, -1.55 + off.y)], M_NEON_MAGENTA, 0.024, false));
    }

    out
}

// ============================================================================
// LAYER 5: HERO AKIRA-STYLE CYBERPUNK MOTORCYCLE & RIDER!
// ============================================================================

fn build_biker_and_moto(f: i32, st: &RideState) -> Vec<Stroke> {
    let mut out = Vec::new();
    let origin = v(st.bike_x, st.bike_z) + st.shake;
    let pitch = st.bike_pitch;
    let tx = |lx: f32, lz: f32| origin + rot(v(lx, lz), pitch);

    // 1. Iconic AKIRA-style Neon Tail-Light Ribbons & Blue Turbo Flame!
    if st.turbo > 0.08 && st.speed > 0.04 {
        let tail_len = (1.1 + st.turbo * 1.85).min(3.8);
        let tail_start = tx(-0.92, 0.42);
        let wobble = (f as f32 * 0.9).sin() * 0.06;
        out.push(poly(
            &[tail_start, tail_start + v(-tail_len * 0.5, wobble), tail_start + v(-tail_len, -wobble)],
            M_TRAIL_RED,
            0.055 * (0.7 + st.turbo * 0.35),
            false,
        ));
        let wheel_trail = tx(-0.68, 0.16);
        out.push(poly(
            &[wheel_trail, wheel_trail + v(-tail_len * 0.78, 0.0)],
            M_TRAIL_CYAN,
            0.036,
            false,
        ));
        // Roaring cyan-white plasma exhaust jet
        let fl = 0.45 + st.turbo * 0.65 + (f as f32 * 2.1).sin().abs() * 0.25;
        out.push(smooth_poly(
            &[tx(-0.90, 0.28), tx(-0.90 - fl, 0.22), tx(-0.90, 0.14)],
            M_TURBO_CORE,
            0.01,
            true,
            3,
        ));
    }

    // 2. Ground Shadow under motorcycle
    let h_above = (st.bike_z - (-1.26)).max(0.0);
    let sh_sc = (1.0 - h_above * 0.28).clamp(0.25, 1.0);
    out.push(ellipse(st.bike_x, -1.32, 1.08 * sh_sc, 0.13 * sh_sc, 14, M_ROAD_REFLECT_CYAN, 0.01));

    // 3. Spinning Neon-Rimmed Cyber Wheels (Rear & Front)
    for &wx in &[-0.68f32, 0.76f32] {
        let wc = tx(wx, 0.28);
        out.push(ellipse(wc.x, wc.y, 0.32, 0.32, 16, M_TIRE, 0.024));
        // Glowing electric cyan light-cycle wheel rim!
        out.push(ellipse(wc.x, wc.y, 0.21, 0.21, 14, M_NEON_CYAN, 0.026));
        // Spinning spoke bar so wheel rotation reads unmistakably!
        for k in 0..3 {
            let a = st.wheel_rot + k as f32 * PI / 3.0;
            let p0 = wc + v(a.cos() * 0.18, a.sin() * 0.18);
            let p1 = wc - v(a.cos() * 0.18, a.sin() * 0.18);
            out.push(poly(&[p0, p1], M_CHROME_LINE, 0.020, false));
        }
        out.push(ellipse(wc.x, wc.y, 0.07, 0.07, 8, M_BIKE_CHROME, 0.014));
    }

    // 4. Sleek Akira-Red Low-Slung Cyberpunk Chassis + Chrome Forks + Headlight Beam!
    // Front headlight cone cutting through cyber-rain!
    let hl = tx(1.06, 0.56);
    out.push(poly(&[hl, tx(3.2, 0.92), tx(3.2, 0.12)], M_HOLO_CYAN, 0.01, true));

    // Lower dark mechanical engine block & exhaust
    out.push(poly(
        &[tx(-0.62, 0.22), tx(0.55, 0.22), tx(0.38, 0.52), tx(-0.46, 0.54)],
        M_BIKE_DARK,
        0.020,
        true,
    ));
    // Chrome front suspension forks
    out.push(poly(&[tx(0.76, 0.28), tx(0.42, 0.84)], M_INK, 0.058, false));
    out.push(poly(&[tx(0.76, 0.28), tx(0.42, 0.84)], M_CHROME_LINE, 0.038, false));

    // Iconic red aerodynamic fairing & rear cowling
    let fairing = [
        tx(-0.98, 0.44),
        tx(-0.48, 0.62),
        tx(0.05, 0.56),
        tx(0.46, 0.88),
        tx(1.12, 0.60),
        tx(0.92, 0.36),
        tx(0.28, 0.38),
        tx(-0.78, 0.30),
    ];
    out.push(smooth_poly(&fairing, M_BIKE_RED, 0.024, true, 4));
    // Glowing neon accent trim stripe along bike hull + glowing cyan windshield
    out.push(poly(&[tx(-0.82, 0.46), tx(0.98, 0.56)], M_NEON_YELLOW, 0.020, false));
    out.push(smooth_poly(&[tx(0.42, 0.86), tx(0.68, 1.02), tx(0.96, 0.72), tx(0.60, 0.74)], M_VISOR_CYAN, 0.018, true, 3));

    // 5. Stylish Cyberpunk Rider (Neon Helmet, Flowing Electric-Magenta Scarf, Dynamic Arms!)
    // Rider legs gripping bike
    out.push(poly(&[tx(-0.22, 0.62), tx(0.18, 0.56), tx(0.05, 0.26)], M_RIDER_SUIT, 0.105, false));
    // Flowing neon cyber-jacket scarf streaming behind in the wind!
    let sc_wave = (f as f32 * 0.75).sin() * 0.14;
    let sc_len = if st.speed > 0.05 { 0.85 + st.turbo * 0.35 } else { 0.32 };
    out.push(smooth_poly(
        &[
            tx(-0.14, 1.04),
            tx(-0.14 - sc_len * 0.5, 1.08 + sc_wave),
            tx(-0.14 - sc_len, 0.96 - sc_wave),
            tx(-0.14 - sc_len * 0.45, 0.92 + sc_wave * 0.5),
        ],
        M_JACKET_PINK,
        0.018,
        true,
        4,
    ));

    // Rider crouched torso leaning forward (sits upright in Act 6 victory!)
    let lean = if st.victory > 0.0 { 1.0 - st.victory * 0.85 } else { 1.0 };
    let shoulder = tx(-0.18 + 0.26 * lean, 1.04 + 0.10 * (1.0 - lean));
    let hip = tx(-0.24, 0.66);
    out.push(poly(&[hip, shoulder], M_INK, 0.20, false));
    out.push(poly(&[hip, shoulder], M_JACKET_LINE, 0.165, false));

    // Rider arm: holding handlebars normally, OR holding steaming ramen, OR high-fiving Mech, OR victory fist!
    let hand = if st.victory > 0.3 {
        shoulder + rot(v(0.18, 0.52 + (f as f32 * 0.45).sin() * 0.06), pitch)
    } else if st.high_five > 0.2 {
        shoulder + rot(v(0.28, 0.56 * st.high_five), pitch)
    } else if st.holding_ramen {
        shoulder + rot(v(0.32, 0.14), pitch)
    } else {
        tx(0.46, 0.88)
    };
    out.push(poly(&[shoulder, hand], M_INK, 0.098, false));
    out.push(poly(&[shoulder, hand], M_JACKET_LINE, 0.074, false));

    // Steaming Cyber-Ramen cup in hand during Act 2!
    if st.holding_ramen {
        out.push(poly(
            &[hand + v(-0.12, 0.06), hand + v(0.12, 0.06), hand + v(0.08, -0.14), hand + v(-0.08, -0.14)],
            M_RAMEN_BOWL,
            0.014,
            true,
        ));
        out.push(poly(&[hand + v(-0.04, 0.10), hand + v(-0.06, 0.26)], M_NEON_YELLOW, 0.014, false));
        out.push(poly(&[hand + v(0.05, 0.10), hand + v(0.07, 0.24)], M_NEON_YELLOW, 0.014, false));
    }

    // Iconic Glowing Cyberpunk Helmet + Electric Cyan Visor + Neon Cat-Ear Headphone Fins!
    let head = shoulder + rot(v(0.08, 0.24), pitch);
    out.push(ellipse(head.x, head.y, 0.22, 0.21, 14, M_BIKE_RED, 0.022));
    out.push(poly(&[head + rot(v(-0.10, 0.16), pitch), head + rot(v(-0.18, 0.34), pitch), head + rot(v(0.02, 0.20), pitch)], M_NEON_CYAN, 0.018, true));
    out.push(ellipse(head.x + 0.08, head.y + 0.02, 0.14, 0.09, 10, M_VISOR_CYAN, 0.014));

    // 6. Akira Power-Slide Shower of Sparks!
    if st.akira_slide > 0.1 {
        let rear = tx(-0.72, 0.04);
        for k in 0..7 {
            let a = PI - 0.15 - (k as f32 * 0.16) + (f as f32 * 0.7).sin() * 0.08;
            let len = (0.35 + (k % 3) as f32 * 0.28) * st.akira_slide;
            out.push(poly(&[rear, rear + v(a.cos() * len, a.sin() * len)], M_SPARK_GOLD, 0.024, false));
        }
    }

    out
}

// ============================================================================
// LAYER 6: CYBER-RAIN, SPEED LINES, ACT HUD BADGES & FIREWORKS FINALE!
// ============================================================================

fn build_vfx_layer(f: i32, st: &RideState) -> Vec<Stroke> {
    let mut out = Vec::new();

    // 1. Slanted Cyberpunk Neon Rain (Acts 1-4!)
    if f <= 960 {
        for k in 0..16 {
            let seed = k as f32 * 2.41;
            let rx = -5.2 + (((seed * 9.7 - f as f32 * 0.36) % 10.6 + 10.6) % 10.6);
            let rz = 3.2 - (((seed * 7.3 + f as f32 * 0.44) % 5.6 + 5.6) % 5.6);
            out.push(poly(&[v(rx, rz), v(rx - 0.18, rz - 0.46)], M_RAIN, 0.013, false));
        }
    }

    // 2. High-Speed Horizontal Neon Speed Lines during Turbo Boost!
    if st.turbo > 0.9 {
        for k in 0..7 {
            let sy = -0.9 + k as f32 * 0.58;
            let sx = 5.4 - (((f as f32 * 0.95 + k as f32 * 1.9) % 11.2));
            let mat = if k % 2 == 0 { M_TRAIL_CYAN } else { M_NEON_MAGENTA };
            out.push(poly(&[v(sx, sy), v(sx - 1.35, sy)], mat, 0.018, false));
        }
    }

    // 3. Fun Pop-Up Cyberpunk District Title Banners (cleanly sized!)
    let banner: Option<(&str, f32)> = if (15..=115).contains(&f) {
        Some(("NEO-CITY 2099", smoothstep(((f - 15) as f32 / 12.0).min(1.0))))
    } else if (255..=345).contains(&f) {
        Some(("RAMEN ALLEY!", smoothstep(((f - 255) as f32 / 12.0).min(1.0))))
    } else if (575..=655).contains(&f) {
        Some(("360 BACKFLIP!", smoothstep(((f - 575) as f32 / 10.0).min(1.0))))
    } else if (740..=845).contains(&f) {
        Some(("TURBO CHASE!", smoothstep(((f - 740) as f32 / 12.0).min(1.0))))
    } else if (1000..=1065).contains(&f) {
        Some(("MECH HIGH-FIVE!", smoothstep(((f - 1000) as f32 / 10.0).min(1.0))))
    } else if f >= 1315 {
        Some(("CYBER LEGEND!", smoothstep(((f - 1315) as f32 / 14.0).min(1.0))))
    } else {
        None
    };

    if let Some((label, pop)) = banner {
        let th = 0.34 * pop;
        let approx_w = label.len() as f32 * th * 0.80;
        let bc = v(0.0, 2.15);
        out.push(rect_fill(
            bc.x - approx_w * 0.54 - 0.24,
            bc.y - 0.30 * pop,
            bc.x + approx_w * 0.54 + 0.24,
            bc.y + 0.30 * pop,
            M_HUD_BOX,
            0.024,
        ));
        out.extend(primitives::make_vector_text(
            label,
            Vec3::new(bc.x - approx_w * 0.50, 0.0, bc.y - th * 0.5),
            th,
            DrawingPlane::FrontXZ,
            0.028,
            M_NEON_YELLOW,
        ));
    }

    // 4. Act 6 Rooftop Victory Cyberpunk Fireworks Finale!
    if f >= 1295 {
        let mut dots = Vec::new();
        for b in 0..4 {
            let cycle = ((f - 1295 + b * 11) % 36) as f32 / 36.0;
            let fc = v(-2.8 + b as f32 * 1.95, 0.75 + (b % 2) as f32 * 0.65);
            let r_max = 0.95;
            let r = smoothstep(cycle) * r_max;
            let ray_mat = match b % 4 {
                0 => M_NEON_MAGENTA,
                1 => M_NEON_CYAN,
                2 => M_NEON_YELLOW,
                _ => M_NEON_GREEN,
            };
            if cycle < 0.85 {
                for k in 0..10 {
                    let a = k as f32 * TAU / 10.0 + b as f32 * 0.3;
                    let p0 = fc + v(a.cos() * r * 0.45, a.sin() * r * 0.45);
                    let p1 = fc + v(a.cos() * r, a.sin() * r);
                    out.push(poly(&[p0, p1], ray_mat, 0.022 * (1.0 - cycle * 0.6), false));
                    dots.push(StrokePoint::new(p1.x, 0.0, p1.y, 0.048 * (1.0 - cycle * 0.5)));
                }
            }
        }
        if !dots.is_empty() {
            let mut s = Stroke::new(dots, M_FIREWORK_DOT);
            s.hardness = 0.75;
            out.push(s);
        }
    }

    out
}

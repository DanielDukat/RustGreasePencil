// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! 2D Grease Pencil Animation: T-10 Rocket Launch to the Moon!
//!
//! 504 frames (42s @ 12 fps) across 5 acts:
//! - Act 1 (f1..=132):   Launchpad T-10 countdown, gantry retract, engine ignition, and LIFTOFF!
//! - Act 2 (f133..=216): Ascent through the atmosphere passing hot-air balloon, birds, airliner & caped superhero!
//! - Act 3 (f217..=348): Deep space tour passing satellite, waving Alien UFO, ringed planet, rainbow comet, space-helmet ducky & asteroids!
//! - Act 4 (f349..=420): Lunar approach with Earthrise, rocket flip, landing legs deploy & dusty touchdown!
//! - Act 5 (f421..=504): Low-gravity astronaut moonwalk, planting the waving flag, and celebratory jump!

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

// Material indices (custom start at 6)
const M_SKY_START: usize = 6; // 12 dynamic sky/space background color slots (6..18)
const SKY_SLOTS: usize = 12;

const M_CLOUD: usize = M_SKY_START + SKY_SLOTS; // 18
const M_GRASS: usize = 19;
const M_GRASS_DARK: usize = 20;
const M_PAD_CONCRETE: usize = 21;
const M_STEEL: usize = 22;
const M_ROCKET_WHITE: usize = 23;
const M_ROCKET_SHADE: usize = 24;
const M_ROCKET_RED: usize = 25;
const M_ROCKET_DARKRED: usize = 26;
const M_WINDOW_GLASS: usize = 27;
const M_FLAME_OUTER: usize = 28;
const M_FLAME_MID: usize = 29;
const M_FLAME_CORE: usize = 30;
const M_SMOKE: usize = 31;
const M_SMOKE_WARM: usize = 32;
const M_STAR_DOT: usize = 33;
const M_NEBULA_PURPLE: usize = 34;
const M_NEBULA_TEAL: usize = 35;
const M_EARTH_OCEAN: usize = 36;
const M_EARTH_LAND: usize = 37;
const M_MOON_BASE: usize = 38;
const M_MOON_CRATER: usize = 39;
const M_MOON_HIGHLIGHT: usize = 40;
const M_GOLD_VISOR: usize = 41;
const M_ALIEN_GREEN: usize = 42;
const M_UFO_METAL: usize = 43;
const M_UFO_DOME: usize = 44;
const M_UFO_BEAM: usize = 45;
const M_BALLOON_YELLOW: usize = 46;
const M_BALLOON_BLUE: usize = 47;
const M_SATURN_GOLD: usize = 48;
const M_SATURN_RING: usize = 49;
const M_ASTEROID: usize = 50;
const M_FLAG_BLUE: usize = 51;
const M_FLAG_GOLD: usize = 52;
const M_HUD_PANEL: usize = 53;
const M_HUD_TEXT: usize = 54;
const M_SPEED_LINE: usize = 55;
const M_DUCK_ORANGE: usize = 56;
const M_CAPE_RED: usize = 57;
const M_PIZZA_CRUST: usize = 58;
const M_INK: usize = 59;
const M_SUIT_WHITE_LINE: usize = 60;
const M_DARK_SOLID: usize = 61;

const TOTAL_FRAMES: i32 = 504; // 42s @ 12 fps

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    println!("Building T-10 Rocket to the Moon Grease Pencil animation ({TOTAL_FRAMES} frames @ 12 fps)...");

    let mut project = GpProject::default();
    project.timeline.frame_start = 1;
    project.timeline.frame_end = TOTAL_FRAMES;
    project.timeline.current_frame = 1;
    project.timeline.fps = 12.0;

    let gp = &mut project.grease_pencil;
    *gp = GreasePencil::new_default("RocketToTheMoon");
    gp.background_color = [0.04, 0.05, 0.11, 1.0];
    gp.onion_skinning.enabled = false;

    setup_materials(gp);
    gp.root_group.children.clear();
    gp.drawings.clear();

    let layers = [
        ("SkySpace", 2.8f32),
        ("BgScenery", 1.5),
        ("FunStuff", 0.55),
        ("Rocket", 0.05),
        ("AstronautFlag", -0.05),
        ("VfxHud", -0.18),
    ];
    for (name, y) in layers {
        gp.add_layer(name, None);
        if let Ok(l) = gp.layer_mut(name) {
            l.translation = [0.0, y, 0.0];
        }
    }
    gp.active_layer = "Rocket".to_string();

    for f in 1..=TOTAL_FRAMES {
        let shake = compute_shake(f);

        put_drawing(gp, "SkySpace", f, build_sky_space(f));
        put_drawing(gp, "BgScenery", f, build_bg_scenery(f, shake));
        put_drawing(gp, "FunStuff", f, build_fun_stuff(f, shake));
        put_drawing(gp, "Rocket", f, build_rocket_layer(f, shake));
        put_drawing(gp, "AstronautFlag", f, build_astronaut_and_flag(f, shake));
        put_drawing(gp, "VfxHud", f, build_vfx_and_hud(f, shake));
    }

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir)?;

    let json_path = out_dir.join("rocket_to_moon.gpencil.json");
    std::fs::write(&json_path, serde_json::to_string(&project)?)?;
    println!(
        "Saved {} ({:.2} MB) in {:.2}s",
        json_path.display(),
        std::fs::metadata(&json_path)?.len() as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f32()
    );

    let mut cam = ViewportCamera::front();
    cam.distance = 8.4;
    let mp4_path = out_dir.join("rocket_to_moon.mp4");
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

    // 8-panel storyboard covering every major beat
    let picks = [16i32, 122, 154, 184, 268, 316, 396, 484];
    let tw = 400u32;
    let th = 225u32;
    let mut sheet = vec![12u8; (tw * 4 * th * 2 * 4) as usize];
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
    std::fs::write(out_dir.join("rocket_to_moon_storyboard.png"), encode_png(&sheet, tw * 4, th * 2)?)?;

    // 4 high-res hero stills for close visual QA
    for &hf in &[24i32, 124, 270, 486] {
        let rgba = render_scene_rgba(&project, &cam, hf, 960, 540, false);
        std::fs::write(
            out_dir.join(format!("rocket_hero_f{hf:03}.png")),
            encode_png(&rgba, 960, 540)?,
        )?;
    }

    println!("Done in {:.2}s total.", t0.elapsed().as_secs_f32());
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

    // 12 altitude-palette sky/space fills (daytime sky -> stratosphere -> deep space)
    let sky_colors: [[f32; 4]; SKY_SLOTS] = [
        [0.42, 0.75, 0.98, 1.0], // 0: bright launchpad lower sky
        [0.24, 0.56, 0.92, 1.0], // 1: mid sky blue
        [0.14, 0.36, 0.78, 1.0], // 2: upper sky blue
        [0.10, 0.22, 0.56, 1.0], // 3: stratosphere cobalt
        [0.08, 0.12, 0.36, 1.0], // 4: mesosphere indigo
        [0.05, 0.06, 0.20, 1.0], // 5: edge of space
        [0.03, 0.04, 0.11, 1.0], // 6: deep space dark blue
        [0.02, 0.02, 0.07, 1.0], // 7: deep space midnight
        [0.98, 0.72, 0.38, 0.55], // 8: horizon warm sun glow
        [0.22, 0.85, 0.65, 0.24], // 9: upper atmosphere aurora green
        [0.62, 0.30, 0.88, 0.22], // 10: aurora violet
        [0.01, 0.02, 0.05, 1.0], // 11: lunar sky deep black-blue
    ];
    for (i, c) in sky_colors.iter().enumerate() {
        assert_eq!(add(gp, &format!("SkySlot{i}"), false, true, [0.0; 4], *c), M_SKY_START + i);
    }

    assert_eq!(add(gp, "Cloud", false, true, [0.0; 4], [0.97, 0.98, 1.0, 0.92]), M_CLOUD);
    assert_eq!(add(gp, "Grass", true, true, [0.10, 0.28, 0.12, 1.0], [0.26, 0.62, 0.28, 1.0]), M_GRASS);
    assert_eq!(add(gp, "GrassDark", false, true, [0.0; 4], [0.17, 0.44, 0.20, 1.0]), M_GRASS_DARK);
    assert_eq!(add(gp, "PadConcrete", true, true, [0.18, 0.19, 0.22, 1.0], [0.56, 0.58, 0.62, 1.0]), M_PAD_CONCRETE);
    assert_eq!(add(gp, "Steel", true, true, [0.14, 0.15, 0.18, 1.0], [0.76, 0.28, 0.20, 1.0]), M_STEEL);
    assert_eq!(add(gp, "RocketWhite", true, true, [0.12, 0.14, 0.18, 1.0], [0.95, 0.96, 0.98, 1.0]), M_ROCKET_WHITE);
    assert_eq!(add(gp, "RocketShade", false, true, [0.0; 4], [0.74, 0.78, 0.85, 0.68]), M_ROCKET_SHADE);
    assert_eq!(add(gp, "RocketRed", true, true, [0.18, 0.05, 0.06, 1.0], [0.88, 0.20, 0.18, 1.0]), M_ROCKET_RED);
    assert_eq!(add(gp, "RocketDarkRed", false, true, [0.0; 4], [0.58, 0.10, 0.10, 0.65]), M_ROCKET_DARKRED);
    assert_eq!(add(gp, "WindowGlass", true, true, [0.22, 0.26, 0.34, 1.0], [0.30, 0.78, 0.96, 1.0]), M_WINDOW_GLASS);
    assert_eq!(add(gp, "FlameOuter", false, true, [0.0; 4], [1.0, 0.36, 0.08, 0.92]), M_FLAME_OUTER);
    assert_eq!(add(gp, "FlameMid", false, true, [0.0; 4], [1.0, 0.76, 0.14, 0.96]), M_FLAME_MID);
    assert_eq!(add(gp, "FlameCore", false, true, [0.0; 4], [1.0, 0.98, 0.82, 0.98]), M_FLAME_CORE);
    assert_eq!(add(gp, "Smoke", false, true, [0.0; 4], [0.92, 0.93, 0.96, 0.72]), M_SMOKE);
    assert_eq!(add(gp, "SmokeWarm", false, true, [0.0; 4], [1.0, 0.78, 0.52, 0.48]), M_SMOKE_WARM);

    let mut star = GpMaterial::solid_stroke("StarDot", [0.98, 0.97, 0.90, 0.95]);
    star.mode = StrokeRenderMode::Dot;
    assert_eq!(gp.add_material(star), M_STAR_DOT);

    assert_eq!(add(gp, "NebulaPurple", false, true, [0.0; 4], [0.55, 0.18, 0.78, 0.16]), M_NEBULA_PURPLE);
    assert_eq!(add(gp, "NebulaTeal", false, true, [0.0; 4], [0.14, 0.72, 0.82, 0.14]), M_NEBULA_TEAL);
    assert_eq!(add(gp, "EarthOcean", true, true, [0.24, 0.66, 1.0, 0.85], [0.14, 0.44, 0.88, 1.0]), M_EARTH_OCEAN);
    assert_eq!(add(gp, "EarthLand", false, true, [0.0; 4], [0.26, 0.72, 0.36, 0.95]), M_EARTH_LAND);
    assert_eq!(add(gp, "MoonBase", true, true, [0.30, 0.32, 0.38, 1.0], [0.76, 0.77, 0.80, 1.0]), M_MOON_BASE);
    assert_eq!(add(gp, "MoonCrater", true, true, [0.42, 0.44, 0.50, 0.8], [0.56, 0.58, 0.63, 0.92]), M_MOON_CRATER);
    assert_eq!(add(gp, "MoonHighlight", false, true, [0.0; 4], [0.92, 0.93, 0.96, 0.65]), M_MOON_HIGHLIGHT);
    assert_eq!(add(gp, "GoldVisor", true, true, [0.20, 0.16, 0.08, 1.0], [0.98, 0.76, 0.18, 1.0]), M_GOLD_VISOR);
    assert_eq!(add(gp, "AlienGreen", true, true, [0.08, 0.24, 0.08, 1.0], [0.42, 0.92, 0.30, 1.0]), M_ALIEN_GREEN);
    assert_eq!(add(gp, "UfoMetal", true, true, [0.16, 0.18, 0.24, 1.0], [0.66, 0.70, 0.78, 1.0]), M_UFO_METAL);
    assert_eq!(add(gp, "UfoDome", true, true, [0.45, 0.92, 1.0, 0.9], [0.55, 0.92, 0.98, 0.42]), M_UFO_DOME);
    assert_eq!(add(gp, "UfoBeam", false, true, [0.0; 4], [0.35, 1.0, 0.68, 0.28]), M_UFO_BEAM);
    assert_eq!(add(gp, "BalloonYellow", true, true, [0.20, 0.15, 0.05, 1.0], [0.98, 0.80, 0.18, 1.0]), M_BALLOON_YELLOW);
    assert_eq!(add(gp, "BalloonBlue", true, true, [0.10, 0.16, 0.28, 1.0], [0.22, 0.60, 0.96, 1.0]), M_BALLOON_BLUE);
    assert_eq!(add(gp, "SaturnGold", true, true, [0.35, 0.24, 0.12, 1.0], [0.92, 0.76, 0.46, 1.0]), M_SATURN_GOLD);
    assert_eq!(add(gp, "SaturnRing", true, false, [0.95, 0.86, 0.62, 0.88], [0.0; 4]), M_SATURN_RING);
    assert_eq!(add(gp, "Asteroid", true, true, [0.16, 0.14, 0.13, 1.0], [0.46, 0.42, 0.39, 1.0]), M_ASTEROID);
    assert_eq!(add(gp, "FlagBlue", true, true, [0.08, 0.14, 0.32, 1.0], [0.14, 0.36, 0.82, 1.0]), M_FLAG_BLUE);
    assert_eq!(add(gp, "FlagGold", true, true, [0.30, 0.20, 0.04, 1.0], [1.0, 0.84, 0.20, 1.0]), M_FLAG_GOLD);
    assert_eq!(add(gp, "HudPanel", true, true, [0.95, 0.42, 0.18, 0.95], [0.08, 0.10, 0.16, 0.88]), M_HUD_PANEL);
    assert_eq!(add(gp, "HudText", true, false, [1.0, 0.86, 0.28, 1.0], [0.0; 4]), M_HUD_TEXT);
    assert_eq!(add(gp, "SpeedLine", true, false, [0.85, 0.94, 1.0, 0.55], [0.0; 4]), M_SPEED_LINE);
    assert_eq!(add(gp, "DuckOrange", true, true, [0.22, 0.10, 0.04, 1.0], [0.98, 0.54, 0.14, 1.0]), M_DUCK_ORANGE);
    assert_eq!(add(gp, "CapeRed", true, true, [0.22, 0.04, 0.04, 1.0], [0.92, 0.16, 0.18, 1.0]), M_CAPE_RED);
    assert_eq!(add(gp, "PizzaCrust", true, true, [0.26, 0.16, 0.06, 1.0], [0.88, 0.62, 0.28, 1.0]), M_PIZZA_CRUST);
    assert_eq!(add(gp, "Ink", true, false, [0.10, 0.11, 0.15, 0.95], [0.0; 4]), M_INK);
    assert_eq!(add(gp, "SuitWhiteLine", true, false, [0.95, 0.96, 0.99, 1.0], [0.0; 4]), M_SUIT_WHITE_LINE);
    assert_eq!(add(gp, "DarkSolid", true, true, [0.06, 0.07, 0.10, 1.0], [0.06, 0.07, 0.10, 1.0]), M_DARK_SOLID);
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

fn rot_ellipse(cx: f32, cz: f32, rx: f32, rz: f32, ang: f32, segs: usize, mat: usize, r: f32) -> Stroke {
    let pts: Vec<Vec2> = (0..segs)
        .map(|i| {
            let a = TAU * i as f32 / segs as f32;
            let p = rot(Vec2::new(rx * a.cos(), rz * a.sin()), ang);
            Vec2::new(cx + p.x, cz + p.y)
        })
        .collect();
    poly(&pts, mat, r, true)
}

fn put_drawing(gp: &mut GreasePencil, layer: &str, frame: i32, strokes: Vec<Stroke>) {
    let idx = gp.insert_frame(layer, frame, KeyframeType::Keyframe).expect("insert_frame");
    gp.drawings[idx] = Drawing { strokes };
}

fn compute_shake(f: i32) -> Vec2 {
    if (80..=138).contains(&f) {
        // Ignition rumble building into massive liftoff shake!
        let intensity = if f < 118 {
            ((f - 80) as f32 / 38.0) * 0.045
        } else {
            (1.0 - (f - 118) as f32 / 22.0).max(0.15) * 0.11
        };
        v((f as f32 * 4.3).sin() * intensity, (f as f32 * 5.7).cos() * intensity * 0.75)
    } else if (408..=420).contains(&f) {
        // Soft lunar landing thump
        let u = 1.0 - (f - 408) as f32 / 12.0;
        v(0.0, (f as f32 * 3.8).sin() * 0.055 * u)
    } else {
        Vec2::ZERO
    }
}

// ============================================================================
// LAYER 1: SKY -> STRATOSPHERE -> DEEP SPACE -> EARTHRISE
// ============================================================================

fn build_sky_space(f: i32) -> Vec<Stroke> {
    let mut out = Vec::new();
    let rect = |y0: f32, y1: f32, mat: usize| {
        poly(&[v(-9.5, y0), v(9.5, y0), v(9.5, y1), v(-9.5, y1)], mat, 0.01, true)
    };

    if f <= 132 {
        // Sunny bright launchpad sky with warm horizon glow
        out.push(rect(-4.5, 4.5, M_SKY_START + 2));
        out.push(rect(-4.5, 1.4, M_SKY_START + 1));
        out.push(rect(-4.5, 0.1, M_SKY_START));
        out.push(rect(-1.8, -0.5, M_SKY_START + 8));
    } else if f <= 216 {
        // Smooth ascent through sky -> stratosphere -> edge of space!
        let u = (f - 133) as f32 / 83.0;
        if u < 0.35 {
            out.push(rect(-4.5, 4.5, M_SKY_START + 3));
            out.push(rect(-4.5, 1.8 - u * 5.0, M_SKY_START + 2));
            out.push(rect(-4.5, 0.2 - u * 5.0, M_SKY_START + 1));
        } else if u < 0.72 {
            let v_shift = (u - 0.35) / 0.37;
            out.push(rect(-4.5, 4.5, M_SKY_START + 5));
            out.push(rect(-4.5, 2.0 - v_shift * 5.2, M_SKY_START + 4));
            out.push(rect(-4.5, 0.0 - v_shift * 5.2, M_SKY_START + 3));
        } else {
            out.push(rect(-4.5, 4.5, M_SKY_START + 6));
            out.push(rect(-4.5, -0.2 - (u - 0.72) * 8.0, M_SKY_START + 5));
        }
        // Shimmering upper-atmosphere aurora ribbons!
        if u > 0.55 {
            let au = ((u - 0.55) / 0.45 * PI).sin();
            let ay = 2.4 - (u - 0.55) * 4.5;
            out.push(smooth_poly(
                &[
                    v(-6.0, ay),
                    v(-2.2, ay + 0.55 * au),
                    v(1.6, ay - 0.30 * au),
                    v(6.0, ay + 0.45 * au),
                    v(6.0, ay - 0.55),
                    v(-6.0, ay - 0.65),
                ],
                M_SKY_START + 9,
                0.01,
                true,
                4,
            ));
            out.push(smooth_poly(
                &[
                    v(-6.0, ay + 0.3),
                    v(-1.5, ay + 0.85 * au),
                    v(2.8, ay + 0.15 * au),
                    v(6.0, ay + 0.75 * au),
                    v(6.0, ay),
                    v(-6.0, ay - 0.1),
                ],
                M_SKY_START + 10,
                0.01,
                true,
                4,
            ));
        }
    } else if f <= 348 {
        // Deep starry space with drifting colorful nebula clouds!
        out.push(rect(-4.5, 4.5, M_SKY_START + 7));
        let u = (f - 217) as f32 / 131.0;
        let drift = u * 3.8;
        out.push(ellipse(-2.6 + drift * 0.4, 1.5 - drift * 0.5, 2.8, 1.1, 16, M_NEBULA_PURPLE, 0.01));
        out.push(ellipse(2.4 - drift * 0.3, -0.6 + drift * 0.25, 2.5, 1.0, 16, M_NEBULA_TEAL, 0.01));
        out.push(ellipse(0.4, 2.2 - drift * 0.6, 2.1, 0.85, 14, M_NEBULA_PURPLE, 0.01));
    } else {
        // Lunar orbit & Moon surface black-indigo sky + glowing Earthrise!
        out.push(rect(-4.5, 4.5, M_SKY_START + 11));
        out.push(ellipse(-3.2, 1.8, 2.4, 1.0, 14, M_NEBULA_TEAL, 0.01));
    }

    // Twinkling starfield (fades in above frame 175!)
    if f >= 175 {
        let mut star_pts = Vec::new();
        let speed = if f <= 348 { (f - 175) as f32 * 0.095 } else { 16.5 };
        for i in 0..55 {
            let seed = i as f32 * 2.173;
            let sx = -5.8 + ((seed * 13.7 + (i % 7) as f32 * 1.1) % 11.6);
            let sy_raw = ((seed * 8.9 - speed * (0.45 + (i % 4) as f32 * 0.22)) % 6.8 + 6.8) % 6.8 - 3.4;
            let twinkle = 0.016 + ((f as f32 * 0.22 + seed * 4.0).sin().abs()) * 0.022;
            star_pts.push(StrokePoint::new(sx, 0.0, sy_raw, twinkle));
        }
        let mut stars = Stroke::new(star_pts, M_STAR_DOT);
        stars.hardness = 0.72;
        out.push(stars);
    }

    // Earth shrinking behind us in Act 3, then rising majestically as Earthrise in Acts 4-5!
    if (217..=348).contains(&f) {
        let u = (f - 217) as f32 / 131.0;
        let er = (1.35 - u * 0.95).max(0.32);
        let ex = -3.8 - u * 0.4;
        let ez = -1.6 - u * 0.5;
        draw_earth(&mut out, v(ex, ez), er);

        // Growing Moon ahead in upper-right corner!
        let mr = 0.28 + u * 1.05;
        let mx = 3.9 - u * 0.4;
        let mz = 2.0 - u * 0.35;
        draw_mini_moon(&mut out, v(mx, mz), mr);
    } else if f >= 349 {
        // Iconic Earthrise hanging in upper-left lunar sky!
        let u = ((f - 349) as f32 / 70.0).min(1.0);
        let ez = 0.8 + smoothstep(u) * 0.95;
        draw_earth(&mut out, v(-3.55, ez), 0.72);
    }

    out
}

fn draw_earth(out: &mut Vec<Stroke>, c: Vec2, r: f32) {
    out.push(ellipse(c.x, c.y, r, r, 24, M_EARTH_OCEAN, 0.022));
    // Stylized continents
    out.push(smooth_poly(
        &[
            c + v(-r * 0.52, r * 0.42),
            c + v(-r * 0.12, r * 0.55),
            c + v(r * 0.08, r * 0.18),
            c + v(-r * 0.28, -r * 0.08),
            c + v(-r * 0.58, r * 0.12),
        ],
        M_EARTH_LAND,
        0.01,
        true,
        4,
    ));
    out.push(smooth_poly(
        &[
            c + v(r * 0.16, r * 0.10),
            c + v(r * 0.58, r * 0.24),
            c + v(r * 0.62, -r * 0.28),
            c + v(r * 0.24, -r * 0.48),
            c + v(r * 0.06, -r * 0.15),
        ],
        M_EARTH_LAND,
        0.01,
        true,
        4,
    ));
    // Cloud wisps over Earth
    out.push(ellipse(c.x - r * 0.10, c.y + r * 0.28, r * 0.44, r * 0.12, 12, M_CLOUD, 0.01));
    out.push(ellipse(c.x + r * 0.20, c.y - r * 0.24, r * 0.36, r * 0.10, 12, M_CLOUD, 0.01));
}

fn draw_mini_moon(out: &mut Vec<Stroke>, c: Vec2, r: f32) {
    out.push(ellipse(c.x, c.y, r, r, 24, M_MOON_BASE, 0.018));
    out.push(ellipse(c.x - r * 0.30, c.y + r * 0.24, r * 0.22, r * 0.19, 12, M_MOON_CRATER, 0.012));
    out.push(ellipse(c.x + r * 0.26, c.y - r * 0.18, r * 0.28, r * 0.24, 12, M_MOON_CRATER, 0.012));
    out.push(ellipse(c.x + r * 0.08, c.y + r * 0.38, r * 0.14, r * 0.12, 10, M_MOON_CRATER, 0.010));
}

// ============================================================================
// LAYER 2: LAUNCHPAD LANDSCAPE (ACT 1-2) & CRATERED LUNAR SURFACE (ACT 4-5)
// ============================================================================

fn build_bg_scenery(f: i32, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();

    if f <= 165 {
        // Launchpad rolling hills, concrete blast pad, fluffy clouds — drops away smoothly after liftoff!
        let drop = if f <= 122 {
            0.0
        } else {
            smoothstep((f - 122) as f32 / 38.0) * 5.8
        };
        let off = v(shake.x, shake.y - drop);

        // Rolling green hills
        out.push(smooth_poly(
            &[
                off + v(-7.0, -3.5),
                off + v(-5.0, -0.85),
                off + v(-2.4, -1.25),
                off + v(0.2, -1.35),
                off + v(3.0, -1.10),
                off + v(5.5, -0.78),
                off + v(7.0, -3.5),
            ],
            M_GRASS_DARK,
            0.01,
            true,
            5,
        ));
        out.push(poly(
            &[
                off + v(-7.0, -3.8),
                off + v(7.0, -3.8),
                off + v(7.0, -1.52),
                off + v(-7.0, -1.52),
            ],
            M_GRASS,
            0.022,
            true,
        ));
        // Concrete launch apron & flame trench
        out.push(poly(
            &[
                off + v(-2.2, -1.55),
                off + v(2.2, -1.55),
                off + v(2.5, -2.05),
                off + v(-2.5, -2.05),
            ],
            M_PAD_CONCRETE,
            0.024,
            true,
        ));

        // Fluffy sky clouds drifting gently
        let cd = f as f32 * 0.012;
        for &(cx, cz, sc) in &[
            (-3.4 + cd, 1.55, 0.95f32),
            (2.8 + cd * 0.8, 1.85, 0.85),
            (-1.4 + cd * 0.6, 2.25, 0.70),
            (4.1 + cd * 0.5, 0.80, 0.65),
        ] {
            let c = off + v(cx, cz);
            out.push(ellipse(c.x, c.y, 0.72 * sc, 0.28 * sc, 14, M_CLOUD, 0.01));
            out.push(ellipse(c.x - 0.36 * sc, c.y - 0.06 * sc, 0.45 * sc, 0.22 * sc, 12, M_CLOUD, 0.01));
            out.push(ellipse(c.x + 0.38 * sc, c.y - 0.05 * sc, 0.46 * sc, 0.21 * sc, 12, M_CLOUD, 0.01));
            out.push(ellipse(c.x + 0.04 * sc, c.y + 0.16 * sc, 0.42 * sc, 0.24 * sc, 12, M_CLOUD, 0.01));
        }
    } else if f <= 205 {
        // High-altitude clouds whipping downward past the climbing rocket!
        let u = (f - 166) as f32 / 39.0;
        for k in 0..5 {
            let cx = -3.8 + k as f32 * 1.9 + ((k as f32 * 2.3).sin() * 0.4);
            let cz = 3.2 - ((u * 2.2 + k as f32 * 0.37) % 1.0) * 6.8;
            out.push(ellipse(cx, cz, 1.05, 0.28, 12, M_CLOUD, 0.01));
            out.push(ellipse(cx + 0.42, cz + 0.10, 0.62, 0.22, 10, M_CLOUD, 0.01));
        }
    } else if f >= 349 {
        // Cratered Lunar Horizon rising cleanly into place for touchdown & Moonwalk!
        let rise = smoothstep(((f - 349) as f32 / 52.0).min(1.0));
        let off = v(shake.x, shake.y - (1.0 - rise) * 3.4);

        // Curved lunar dome horizon
        out.push(smooth_poly(
            &[
                off + v(-7.5, -4.5),
                off + v(-6.0, -1.60),
                off + v(-3.0, -1.16),
                off + v(0.0, -1.04),
                off + v(3.0, -1.16),
                off + v(6.0, -1.60),
                off + v(7.5, -4.5),
            ],
            M_MOON_BASE,
            0.028,
            true,
            6,
        ));
        // Soft sunlit lunar rim along top curve
        out.push(smooth_poly(
            &[
                off + v(-5.2, -1.52),
                off + v(-2.6, -1.14),
                off + v(0.0, -1.04),
                off + v(2.6, -1.14),
                off + v(5.2, -1.52),
                off + v(2.6, -1.30),
                off + v(0.0, -1.22),
                off + v(-2.6, -1.30),
            ],
            M_MOON_HIGHLIGHT,
            0.01,
            true,
            5,
        ));
        // Sculpted lunar craters!
        for &(cx, cz, rx, rz) in &[
            (-3.4, -1.78, 0.78f32, 0.26f32),
            (-1.2, -2.18, 0.56, 0.18),
            (2.2, -1.62, 0.64, 0.22),
            (3.9, -2.02, 0.82, 0.25),
            (0.4, -1.88, 0.42, 0.14),
        ] {
            out.push(ellipse(off.x + cx, off.y + cz, rx, rz, 16, M_MOON_CRATER, 0.018));
        }
    }

    out
}

// ============================================================================
// LAYER 3: GANTRY TOWER + ALL THE FUN STUFF PASSED ON THE WAY TO THE MOON!
// ============================================================================

fn build_fun_stuff(f: i32, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();

    // 1. Launchpad Gantry Tower + Retracting Arm + Cheering Crew (f1..=158)
    if f <= 158 {
        let drop = if f <= 122 {
            0.0
        } else {
            smoothstep((f - 122) as f32 / 36.0) * 5.8
        };
        let off = v(shake.x, shake.y - drop);

        // Red lattice gantry tower on left of rocket
        let gx = -1.65;
        out.push(poly(&[off + v(gx - 0.28, -1.60), off + v(gx - 0.28, 1.38)], M_STEEL, 0.045, false));
        out.push(poly(&[off + v(gx + 0.28, -1.60), off + v(gx + 0.28, 1.38)], M_STEEL, 0.045, false));
        for k in 0..7 {
            let y0 = -1.50 + k as f32 * 0.46;
            let y1 = y0 + 0.46;
            out.push(poly(&[off + v(gx - 0.28, y0), off + v(gx + 0.28, y1)], M_STEEL, 0.022, false));
            out.push(poly(&[off + v(gx + 0.28, y0), off + v(gx - 0.28, y1)], M_STEEL, 0.022, false));
            out.push(poly(&[off + v(gx - 0.32, y0), off + v(gx + 0.32, y0)], M_STEEL, 0.024, false));
        }
        // Umbilical swing arm retracts smoothly between T-4 (f72) and T-1 (f108)!
        let arm_u = smoothstep(((f - 72) as f32 / 36.0).clamp(0.0, 1.0));
        let arm_ang = arm_u * 1.15;
        let pivot = off + v(gx + 0.28, 0.62);
        let tip = pivot + rot(v(1.12, 0.0), arm_ang);
        out.push(poly(&[pivot, tip], M_STEEL, 0.055, false));

        // Tiny cheering launch crew waving arms on the right hill!
        for &(px, phase) in &[(2.55f32, 0.0f32), (2.95, 1.4), (3.32, 2.7)] {
            let p = off + v(px, -1.55);
            let wave = ((f as f32 * 0.55 + phase).sin()) * 0.14;
            out.push(ellipse(p.x, p.y + 0.36, 0.08, 0.08, 10, M_ROCKET_WHITE, 0.016));
            out.push(poly(&[p + v(0.0, 0.28), p + v(0.0, 0.08)], M_FLAG_BLUE, 0.036, false));
            out.push(poly(&[p + v(0.0, 0.08), p + v(-0.07, -0.06)], M_INK, 0.022, false));
            out.push(poly(&[p + v(0.0, 0.08), p + v(0.07, -0.06)], M_INK, 0.022, false));
            out.push(poly(&[p + v(0.0, 0.22), p + v(-0.14, 0.34 + wave)], M_INK, 0.020, false));
            out.push(poly(&[p + v(0.0, 0.22), p + v(0.14, 0.34 - wave)], M_INK, 0.020, false));
        }
    }

    // 2. ACT 2 FUN STUFF: Colorful Hot-Air Balloon + Startled Birds (f136..=178)
    if (136..=178).contains(&f) {
        let u = (f - 136) as f32 / 42.0;
        let bc = v(-2.65 + (u * 3.0).sin() * 0.18, 3.3 - u * 6.5);
        // Striped hot-air balloon!
        out.push(ellipse(bc.x, bc.y, 0.72, 0.84, 20, M_BALLOON_YELLOW, 0.022));
        out.push(ellipse(bc.x, bc.y, 0.38, 0.82, 16, M_ROCKET_RED, 0.018));
        out.push(ellipse(bc.x, bc.y, 0.14, 0.80, 12, M_BALLOON_BLUE, 0.016));
        out.push(poly(&[bc + v(-0.22, -0.78), bc + v(-0.14, -1.14)], M_INK, 0.015, false));
        out.push(poly(&[bc + v(0.22, -0.78), bc + v(0.14, -1.14)], M_INK, 0.015, false));
        out.push(poly(
            &[bc + v(-0.20, -1.14), bc + v(0.20, -1.14), bc + v(0.16, -1.42), bc + v(-0.16, -1.42)],
            M_PIZZA_CRUST,
            0.020,
            true,
        ));
        // Tiny passenger waving from basket!
        out.push(ellipse(bc.x, bc.y - 1.04, 0.08, 0.08, 8, M_GOLD_VISOR, 0.014));

        // Flock of 4 startled seagulls flapping off to the right!
        for k in 0..4 {
            let bx = 1.6 + k as f32 * 0.65 + u * 2.2;
            let bz = 2.6 - u * 5.8 + (k as f32 * 0.45);
            let flap = (f as f32 * 0.9 + k as f32 * 1.3).sin() * 0.18;
            out.push(poly(
                &[v(bx - 0.24, bz + flap), v(bx, bz - 0.05), v(bx + 0.24, bz + flap)],
                M_ROCKET_WHITE,
                0.026,
                false,
            ));
        }
    }

    // 3. ACT 2 FUN STUFF: Jumbo Jet Airliner + Flying Caped Superhero! (f168..=214)
    if (168..=214).contains(&f) {
        let u = (f - 168) as f32 / 46.0;
        // Passenger jet flying left-to-right across the stratosphere
        let jc = v(-5.4 + u * 10.8, 1.9 - u * 3.4);
        out.push(poly(&[jc + v(-2.8, 0.0), jc + v(-0.8, 0.0)], M_CLOUD, 0.045, false)); // contrail
        out.push(ellipse(jc.x, jc.y, 0.85, 0.19, 16, M_ROCKET_WHITE, 0.018));
        out.push(poly(&[jc + v(-0.72, 0.08), jc + v(-0.98, 0.46), jc + v(-0.48, 0.12)], M_BALLOON_BLUE, 0.016, true));
        out.push(poly(&[jc + v(-0.18, -0.02), jc + v(-0.56, -0.34), jc + v(0.24, -0.06)], M_ROCKET_SHADE, 0.016, true));
        for w in 0..5 {
            out.push(ellipse(jc.x - 0.32 + w as f32 * 0.18, jc.y + 0.03, 0.04, 0.04, 6, M_WINDOW_GLASS, 0.01));
        }

        // Cheerful Caped Superhero flying upward right alongside the rocket waving!
        let sc = v(2.55 + (u * 4.0).sin() * 0.22, 3.2 - u * 6.4);
        let cape_wave = (f as f32 * 0.8).sin() * 0.16;
        // Fluttering red cape
        out.push(smooth_poly(
            &[
                sc + v(-0.08, 0.18),
                sc + v(0.56, 0.04 + cape_wave),
                sc + v(0.68, -0.42 - cape_wave),
                sc + v(0.08, -0.18),
            ],
            M_CAPE_RED,
            0.018,
            true,
            4,
        ));
        // Blue hero suit, head, raised flying fist!
        out.push(rot_ellipse(sc.x, sc.y, 0.16, 0.34, 0.28, 12, M_BALLOON_BLUE, 0.018));
        out.push(ellipse(sc.x - 0.12, sc.y + 0.36, 0.14, 0.14, 10, M_GOLD_VISOR, 0.016));
        out.push(poly(&[sc + v(-0.14, 0.22), sc + v(-0.34, 0.64)], M_BALLOON_BLUE, 0.055, false));
        out.push(ellipse(sc.x - 0.35, sc.y + 0.66, 0.07, 0.07, 8, M_CAPE_RED, 0.014));
        // Yellow emblem on chest
        out.push(ellipse(sc.x - 0.02, sc.y + 0.10, 0.08, 0.07, 6, M_FLAG_GOLD, 0.01));
    }

    // 4. ACT 3 FUN STUFF: Solar-Winged Space Station / Satellite (f217..=258)
    if (217..=258).contains(&f) {
        let u = (f - 217) as f32 / 41.0;
        let sc = v(-3.1 + u * 1.4, 3.1 - u * 6.2);
        let ang = -0.22 + u * 0.25;
        let stx = |lx: f32, lz: f32| sc + rot(v(lx, lz), ang);
        // Solar panels
        out.push(poly(&[stx(-1.45, 0.24), stx(-0.42, 0.24), stx(-0.42, -0.24), stx(-1.45, -0.24)], M_FLAG_BLUE, 0.020, true));
        out.push(poly(&[stx(0.42, 0.24), stx(1.45, 0.24), stx(1.45, -0.24), stx(0.42, -0.24)], M_FLAG_BLUE, 0.020, true));
        out.push(poly(&[stx(-1.45, 0.0), stx(1.45, 0.0)], M_STEEL, 0.024, false));
        // Central silver core & satellite dish
        out.push(poly(&[stx(-0.36, 0.22), stx(0.36, 0.22), stx(0.36, -0.22), stx(-0.36, -0.22)], M_UFO_METAL, 0.022, true));
        out.push(poly(&[stx(0.0, 0.22), stx(0.0, 0.50)], M_STEEL, 0.020, false));
        let blink = if (f / 4) % 2 == 0 { M_FLAME_OUTER } else { M_FLAG_GOLD };
        out.push(ellipse(stx(0.0, 0.54).x, stx(0.0, 0.54).y, 0.08, 0.08, 8, blink, 0.01));
    }

    // 5. ACT 3 FUN STUFF: Cheeky Lime-Green Alien in a Glowing UFO Saucer! (f250..=300)
    if (250..=300).contains(&f) {
        let u = (f - 250) as f32 / 50.0;
        let uc = v(5.2 - u * 10.4, 1.35 + (u * 3.0 * PI).sin() * 0.45);
        // Pulsing emerald tractor beam underneath
        let bp = 0.85 + (f as f32 * 0.6).sin() * 0.15;
        out.push(poly(
            &[uc + v(-0.35, -0.18), uc + v(0.35, -0.18), uc + v(0.85 * bp, -1.45), uc + v(-0.85 * bp, -1.45)],
            M_UFO_BEAM,
            0.01,
            true,
        ));
        // Glass dome & cute waving alien inside!
        out.push(ellipse(uc.x, uc.y + 0.16, 0.44, 0.36, 16, M_UFO_DOME, 0.018));
        // Alien head, big glossy black eyes, two antennae!
        out.push(ellipse(uc.x, uc.y + 0.20, 0.19, 0.22, 12, M_ALIEN_GREEN, 0.016));
        out.push(ellipse(uc.x - 0.07, uc.y + 0.23, 0.055, 0.075, 8, M_DARK_SOLID, 0.01));
        out.push(ellipse(uc.x + 0.07, uc.y + 0.23, 0.055, 0.075, 8, M_DARK_SOLID, 0.01));
        out.push(ellipse(uc.x - 0.08, uc.y + 0.26, 0.018, 0.020, 6, M_FLAME_CORE, 0.01));
        out.push(ellipse(uc.x + 0.06, uc.y + 0.26, 0.018, 0.020, 6, M_FLAME_CORE, 0.01));
        out.push(poly(&[uc + v(-0.08, 0.40), uc + v(-0.18, 0.56)], M_ALIEN_GREEN, 0.018, false));
        out.push(poly(&[uc + v(0.08, 0.40), uc + v(0.18, 0.56)], M_ALIEN_GREEN, 0.018, false));
        out.push(ellipse(uc.x - 0.18, uc.y + 0.58, 0.045, 0.045, 8, M_FLAG_GOLD, 0.01));
        out.push(ellipse(uc.x + 0.18, uc.y + 0.58, 0.045, 0.045, 8, M_FLAG_GOLD, 0.01));
        // Metallic saucer hull with blinking rainbow lights!
        out.push(ellipse(uc.x, uc.y, 0.92, 0.24, 22, M_UFO_METAL, 0.022));
        for k in -2..=2 {
            let lx = uc.x + k as f32 * 0.30;
            let mat = match (k + 2 + (f / 3)) % 3 {
                0 => M_FLAME_OUTER,
                1 => M_FLAG_GOLD,
                _ => M_ALIEN_GREEN,
            };
            out.push(ellipse(lx, uc.y - 0.02, 0.065, 0.055, 8, mat, 0.01));
        }
    }

    // 6. ACT 3 FUN STUFF: Ringed Mini-Saturn, Space-Helmet Ducky, Floating Pizza & Comet + Asteroids! (f288..=348)
    if (288..=348).contains(&f) {
        let u = (f - 288) as f32 / 60.0;

        // Ringed golden planet passing on left
        let sc = v(-3.25, 3.0 - u * 5.8);
        out.push(ellipse(sc.x, sc.y, 0.62, 0.62, 20, M_SATURN_GOLD, 0.020));
        out.push(rot_ellipse(sc.x, sc.y, 1.28, 0.28, -0.30, 24, M_SATURN_RING, 0.042));

        // Space-Helmet Rubber Ducky floating cheerfully on the right! (Easter egg!)
        let dc = v(2.65 + (u * 3.0).sin() * 0.28, 3.4 - u * 6.4);
        let dang = (u * 2.5).sin() * 0.35;
        let dtx = |lx: f32, lz: f32| dc + rot(v(lx, lz), dang);
        out.push(ellipse(dtx(0.0, 0.0).x, dtx(0.0, 0.0).y, 0.34, 0.24, 14, M_BALLOON_YELLOW, 0.018));
        out.push(ellipse(dtx(-0.22, 0.24).x, dtx(-0.22, 0.24).y, 0.18, 0.18, 12, M_BALLOON_YELLOW, 0.016));
        out.push(poly(&[dtx(-0.36, 0.25), dtx(-0.54, 0.21), dtx(-0.36, 0.15)], M_DUCK_ORANGE, 0.014, true));
        out.push(ellipse(dtx(-0.26, 0.28).x, dtx(-0.26, 0.28).y, 0.035, 0.035, 6, M_INK, 0.01));
        // Clear glass bubble space helmet around the duck's head!
        out.push(ellipse(dtx(-0.24, 0.24).x, dtx(-0.24, 0.24).y, 0.30, 0.28, 16, M_UFO_DOME, 0.018));

        // Spinning floating space pizza slice!
        let pc = v(-1.65 + u * 2.2, 2.8 - u * 5.2);
        let pang = f as f32 * 0.12;
        let ptx = |lx: f32, lz: f32| pc + rot(v(lx, lz), pang);
        out.push(poly(&[ptx(-0.26, 0.26), ptx(0.26, 0.26), ptx(0.0, -0.34)], M_BALLOON_YELLOW, 0.018, true));
        out.push(poly(&[ptx(-0.28, 0.28), ptx(0.28, 0.28)], M_PIZZA_CRUST, 0.060, false));
        out.push(ellipse(ptx(-0.07, 0.10).x, ptx(-0.07, 0.10).y, 0.05, 0.05, 8, M_ROCKET_RED, 0.01));
        out.push(ellipse(ptx(0.07, 0.04).x, ptx(0.07, 0.04).y, 0.05, 0.05, 8, M_ROCKET_RED, 0.01));
        out.push(ellipse(ptx(0.0, -0.10).x, ptx(0.0, -0.10).y, 0.045, 0.045, 8, M_ROCKET_RED, 0.01));

        // Blazing comet streaking across the background + tumbling asteroids
        let cc = v(4.8 - u * 9.8, 2.2 - u * 2.6);
        out.push(poly(&[cc, cc + v(1.5, 0.45), cc + v(1.3, 0.15)], M_UFO_DOME, 0.025, true));
        out.push(ellipse(cc.x, cc.y, 0.16, 0.16, 12, M_FLAME_CORE, 0.014));

        for &(ax0, az0, ar, spd) in &[
            (1.65f32, 3.2f32, 0.24f32, 1.0f32),
            (-2.10, 4.0, 0.30, 1.15),
            (3.40, 2.4, 0.22, 0.90),
        ] {
            let ac = v(ax0, az0 - u * 6.5 * spd);
            let a_rot = f as f32 * 0.09 * spd;
            let pts: Vec<Vec2> = (0..7)
                .map(|i| {
                    let a = TAU * i as f32 / 7.0 + a_rot;
                    let rr = ar * (0.78 + (i as f32 * 2.3).sin().abs() * 0.32);
                    ac + v(rr * a.cos(), rr * a.sin())
                })
                .collect();
            out.push(poly(&pts, M_ASTEROID, 0.018, true));
        }
    }

    out
}

// ============================================================================
// LAYER 4: HERO ROCKET WITH PORTHOLE ASTRONAUT, LANDING LEGS & PLASMA EXHAUST
// ============================================================================

struct RocketState {
    pos: Vec2,
    angle: f32,      // 0 = upright pointing +Z
    scale: f32,
    flame: f32,      // 0..1.4
    legs_deploy: f32,// 0..1
    smoke_pad: f32,  // 0..1 launchpad steam/exhaust clouds
    moon_dust: f32,  // 0..1 lunar retro-thruster dust
}

fn evaluate_rocket(f: i32, shake: Vec2) -> RocketState {
    if f <= 120 {
        // Sitting on launchpad T-10 down to T-0!
        let ignite = smoothstep(((f - 82) as f32 / 36.0).clamp(0.0, 1.0));
        RocketState {
            pos: v(0.0, -0.52) + shake * 0.7,
            angle: 0.0,
            scale: 1.0,
            flame: ignite * 0.85,
            legs_deploy: 0.0,
            smoke_pad: smoothstep(((f - 62) as f32 / 55.0).clamp(0.0, 1.0)),
            moon_dust: 0.0,
        }
    } else if f <= 152 {
        // LIFTOFF! Rocket rises from pad into hero flight position
        let u = smoothstep((f - 120) as f32 / 32.0);
        RocketState {
            pos: v(0.0, -0.52 + u * 0.72) + shake,
            angle: -u * 0.08,
            scale: 1.0,
            flame: 1.35,
            legs_deploy: 0.0,
            smoke_pad: (1.0 - u).max(0.0),
            moon_dust: 0.0,
        }
    } else if f <= 216 {
        // Act 2: Climbing dynamically through clouds, birds, jet & superhero!
        let u = (f - 153) as f32 / 63.0;
        let sway = (u * 2.5 * PI).sin() * 0.42;
        let tilt = -(u * 2.5 * PI).cos() * 0.14;
        RocketState {
            pos: v(sway, 0.20 + (u * PI).sin() * 0.25),
            angle: tilt,
            scale: 0.96,
            flame: 1.25,
            legs_deploy: 0.0,
            smoke_pad: 0.0,
            moon_dust: 0.0,
        }
    } else if f <= 348 {
        // Act 3: Deep space dodging asteroids & cruising past Alien UFO & Space Duck!
        let u = (f - 217) as f32 / 131.0;
        let dodge = (u * 4.0 * PI).sin() * 0.65;
        let tilt = -(u * 4.0 * PI).cos() * 0.24;
        RocketState {
            pos: v(dodge, 0.15 + (u * 2.0 * PI).sin() * 0.22),
            angle: tilt,
            scale: 0.92,
            flame: 1.05,
            legs_deploy: 0.0,
            smoke_pad: 0.0,
            moon_dust: 0.0,
        }
    } else if f <= 416 {
        // Act 4: Lunar descent! Upright retro-burn, deploy landing legs, touch down on Moon!
        let u = (f - 349) as f32 / 67.0;
        let desc = smoothstep(u);
        let rx = -1.65 * desc; // lands cleanly on left-center so right side has room for Moonwalk + Flag!
        let rz = 2.05 - desc * 2.38; // lands at z = -0.33 (feet touch lunar surface at z ≈ -1.16!)
        let legs = smoothstep(((u - 0.35) / 0.35).clamp(0.0, 1.0));
        let dust = if u > 0.62 { ((u - 0.62) / 0.38 * PI).sin() } else { 0.0 };
        let flame = if u < 0.95 { 0.95 * (1.0 - (u - 0.78).max(0.0) / 0.22) } else { 0.0 };
        RocketState {
            pos: v(rx, rz) + shake,
            angle: (1.0 - desc) * 0.18,
            scale: 0.92,
            flame: flame.max(0.0),
            legs_deploy: legs,
            smoke_pad: 0.0,
            moon_dust: dust,
        }
    } else {
        // Act 5: Landed proudly on the Moon! Subtle shock-absorber settle right after f416
        let settle = if f <= 424 {
            ((f - 416) as f32 / 8.0 * PI).sin() * -0.05
        } else {
            0.0
        };
        RocketState {
            pos: v(-1.65, -0.33 + settle) + shake,
            angle: 0.0,
            scale: 0.92,
            flame: 0.0,
            legs_deploy: 1.0,
            smoke_pad: 0.0,
            moon_dust: 0.0,
        }
    }
}

fn build_rocket_layer(f: i32, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();
    let rs = evaluate_rocket(f, shake);
    let tx = |lx: f32, lz: f32| rs.pos + rot(v(lx * rs.scale, lz * rs.scale), rs.angle);

    // 1. Launchpad billowing exhaust & steam clouds
    if rs.smoke_pad > 0.01 {
        let s = rs.smoke_pad;
        let base_y = -1.55 + shake.y - if f > 122 { smoothstep((f - 122) as f32 / 36.0) * 5.8 } else { 0.0 };
        for k in 0..8 {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let spread = (0.35 + (k / 2) as f32 * 0.62) * s + ((f as f32 * 0.25 + k as f32).sin().abs()) * 0.25 * s;
            let rad = (0.28 + (k / 2) as f32 * 0.16) * s;
            let sx = side * spread;
            let sz = base_y + 0.15 + (k as f32 * 0.09) * s;
            out.push(ellipse(sx, sz, rad * 1.35, rad * 0.85, 12, M_SMOKE, 0.01));
            if f >= 95 && k < 4 {
                out.push(ellipse(sx * 0.6, sz, rad * 0.95, rad * 0.65, 10, M_SMOKE_WARM, 0.01));
            }
        }
    }

    // 2. Lunar retro-thruster silver dust puffs during touchdown
    if rs.moon_dust > 0.01 {
        for k in 0..6 {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let ox = side * (0.45 + (k / 2) as f32 * 0.42) * rs.moon_dust;
            let oz = -1.10 + (k as f32 * 0.06) * rs.moon_dust;
            out.push(ellipse(rs.pos.x + ox, oz, 0.34 * rs.moon_dust, 0.15 * rs.moon_dust, 10, M_SMOKE, 0.01));
        }
    }

    // 3. Roaring 3-layer plasma rocket flame!
    if rs.flame > 0.04 {
        let fl = rs.flame * (1.0 + (f as f32 * 1.9).sin() * 0.18);
        let fw = 0.34 * (0.85 + rs.flame * 0.20);
        out.push(smooth_poly(
            &[tx(-fw, -0.84), tx(0.0, -0.84 - 1.45 * fl), tx(fw, -0.84), tx(0.0, -0.74)],
            M_FLAME_OUTER,
            0.01,
            true,
            4,
        ));
        out.push(smooth_poly(
            &[tx(-fw * 0.68, -0.84), tx(0.0, -0.84 - 1.05 * fl), tx(fw * 0.68, -0.84), tx(0.0, -0.76)],
            M_FLAME_MID,
            0.01,
            true,
            4,
        ));
        out.push(smooth_poly(
            &[tx(-fw * 0.36, -0.84), tx(0.0, -0.84 - 0.62 * fl), tx(fw * 0.36, -0.84), tx(0.0, -0.78)],
            M_FLAME_CORE,
            0.01,
            true,
            4,
        ));
    }

    // 4. Deployable Lunar Landing Legs (extend smoothly in Act 4 & stay deployed in Act 5!)
    if rs.legs_deploy > 0.02 {
        let d = rs.legs_deploy;
        for &side in &[-1.0f32, 1.0f32] {
            let hip = tx(side * 0.42, -0.45);
            let foot = tx(side * (0.42 + 0.56 * d), -0.58 - 0.34 * d);
            let brace = tx(side * 0.36, -0.76);
            out.push(poly(&[hip, foot], M_UFO_METAL, 0.040, false));
            out.push(poly(&[brace, hip.lerp(foot, 0.62)], M_STEEL, 0.026, false));
            out.push(poly(&[foot + v(-0.14, 0.0), foot + v(0.14, 0.0)], M_PAD_CONCRETE, 0.042, false));
        }
    }

    // 5. Rear Red Tail Fins
    out.push(smooth_poly(
        &[tx(-0.42, -0.18), tx(-0.92, -0.72), tx(-0.84, -1.04), tx(-0.36, -0.72)],
        M_ROCKET_RED,
        0.022,
        true,
        4,
    ));
    out.push(smooth_poly(
        &[tx(0.42, -0.18), tx(0.92, -0.72), tx(0.84, -1.04), tx(0.36, -0.72)],
        M_ROCKET_RED,
        0.022,
        true,
        4,
    ));
    // Metallic rocket engine nozzle bell
    out.push(poly(
        &[tx(-0.24, -0.74), tx(0.24, -0.74), tx(0.34, -0.94), tx(-0.34, -0.94)],
        M_PAD_CONCRETE,
        0.020,
        true,
    ));

    // 6. Sleek Retro-Modern Rocket Fuselage
    let body = [
        tx(0.0, 1.38),
        tx(0.24, 0.96),
        tx(0.44, 0.36),
        tx(0.46, -0.34),
        tx(0.34, -0.78),
        tx(-0.34, -0.78),
        tx(-0.46, -0.34),
        tx(-0.44, 0.36),
        tx(-0.24, 0.96),
    ];
    out.push(smooth_poly(&body, M_ROCKET_WHITE, 0.024, true, 5));

    // Right-side cylindrical shading for crisp 3D volume
    let shade = [
        tx(0.06, 1.24),
        tx(0.24, 0.92),
        tx(0.43, 0.34),
        tx(0.44, -0.34),
        tx(0.33, -0.76),
        tx(0.12, -0.76),
        tx(0.20, -0.28),
        tx(0.18, 0.38),
    ];
    out.push(smooth_poly(&shade, M_ROCKET_SHADE, 0.01, true, 4));

    // Red nose cone + red mid-hull stripe
    out.push(smooth_poly(
        &[tx(0.0, 1.38), tx(0.25, 0.94), tx(0.34, 0.72), tx(-0.34, 0.72), tx(-0.25, 0.94)],
        M_ROCKET_RED,
        0.022,
        true,
        4,
    ));
    out.push(poly(&[tx(-0.44, -0.44), tx(0.44, -0.44), tx(0.40, -0.60), tx(-0.40, -0.60)], M_ROCKET_RED, 0.016, true));
    // Center front dorsal fin
    out.push(poly(&[tx(0.0, -0.25), tx(0.06, -0.96), tx(-0.06, -0.96)], M_ROCKET_RED, 0.018, true));

    // Glowing Circular Porthole Window + Astronaut Helmet peeking out (before moonwalk!)
    let wc = tx(0.0, 0.24);
    out.push(ellipse(wc.x, wc.y, 0.25 * rs.scale, 0.25 * rs.scale, 18, M_PAD_CONCRETE, 0.020));
    out.push(ellipse(wc.x, wc.y, 0.19 * rs.scale, 0.19 * rs.scale, 16, M_WINDOW_GLASS, 0.014));
    if f < 424 {
        // Cute astronaut helmet inside porthole!
        out.push(ellipse(wc.x, wc.y - 0.02, 0.12 * rs.scale, 0.12 * rs.scale, 12, M_ROCKET_WHITE, 0.012));
        out.push(ellipse(wc.x + 0.02, wc.y - 0.01, 0.08 * rs.scale, 0.06 * rs.scale, 10, M_GOLD_VISOR, 0.01));
    }

    out
}

// ============================================================================
// LAYER 5: ACT 5 — ASTRONAUT MOONWALK & PLANTING THE WAVING FLAG!
// ============================================================================

fn build_astronaut_and_flag(f: i32, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();
    if f < 424 {
        return out;
    }

    let u = (f - 424) as f32 / 80.0; // 0..1 across f424..504
    let walk_u = (u / 0.45).min(1.0); // bounds from x = -0.85 to x = +1.35 during f424..460!
    let plant_u = ((u - 0.45) / 0.16).clamp(0.0, 1.0); // plants flag firmly during f460..473!
    let celeb_u = ((u - 0.62) / 0.38).clamp(0.0, 1.0); // celebratory low-G jump & salute f474..504!

    // Low-gravity bunny hops across the lunar surface!
    let hop = if walk_u < 1.0 {
        (walk_u * 3.0 * PI).sin().abs() * 0.42
    } else if celeb_u > 0.0 {
        (celeb_u * 2.0 * PI).sin().abs() * 0.52
    } else {
        0.0
    };

    let ax = -0.85 + smoothstep(walk_u) * 2.15 + shake.x;
    let ground_z = -1.14 + shake.y;
    let az = ground_z + hop;

    // Lunar footprints trail behind the astronaut!
    let steps = (walk_u * 6.0) as i32;
    for k in 0..steps {
        let fx = -0.70 + k as f32 * 0.34;
        out.push(ellipse(fx, ground_z - 0.04, 0.09, 0.032, 8, M_MOON_CRATER, 0.01));
    }

    // Astronaut shadow on Moon surface
    out.push(ellipse(ax, ground_z - 0.03, 0.32 * (1.0 - hop * 0.45), 0.075, 12, M_MOON_CRATER, 0.01));

    // ---- FLAGPOLE & WAVING BANNER ----
    let flag_base = if walk_u < 1.0 {
        // Carried at an enthusiastic forward angle by astronaut!
        v(ax + 0.34, az + 0.30)
    } else {
        // Planted firmly into the Moon's crust at x = +1.85!
        let plunge = (1.0 - plant_u) * 0.36;
        v(1.85 + shake.x, ground_z - 0.04 + plunge)
    };
    let pole_ang = if walk_u < 1.0 { -0.28 } else { 0.0 };
    let pole_top = flag_base + rot(v(0.0, 1.65), pole_ang);

    // Dust puff right when flagpole slams into the lunar soil!
    if plant_u > 0.35 && plant_u < 0.95 {
        let ds = ((plant_u - 0.35) / 0.60 * PI).sin();
        out.push(ellipse(flag_base.x - 0.22 * ds, ground_z + 0.05, 0.22 * ds, 0.11 * ds, 10, M_SMOKE, 0.01));
        out.push(ellipse(flag_base.x + 0.22 * ds, ground_z + 0.05, 0.22 * ds, 0.11 * ds, 10, M_SMOKE, 0.01));
    }

    // Metallic flagpole + golden finial sphere
    out.push(poly(&[flag_base, pole_top], M_UFO_METAL, 0.032, false));
    out.push(ellipse(pole_top.x, pole_top.y + 0.04, 0.065, 0.065, 10, M_FLAG_GOLD, 0.014));

    // Unfurling & waving lunar flag!
    let unfurl = if walk_u < 1.0 { 0.45 } else { 0.45 + smoothstep(plant_u) * 0.55 };
    let fw = 1.15 * unfurl;
    let fh = 0.66;
    let wave1 = (f as f32 * 0.42).sin() * 0.08 * unfurl;
    let wave2 = (f as f32 * 0.42 - 1.4).sin() * 0.11 * unfurl;
    let ft = |lx: f32, lz: f32| pole_top + rot(v(lx, lz), pole_ang);

    let flag_poly = [
        ft(0.02, -0.04),
        ft(fw * 0.5, -0.04 + wave1),
        ft(fw, -0.04 + wave2),
        ft(fw, -0.04 - fh + wave2),
        ft(fw * 0.5, -0.04 - fh + wave1),
        ft(0.02, -0.04 - fh),
    ];
    out.push(smooth_poly(&flag_poly, M_FLAG_BLUE, 0.018, true, 4));

    // Red stripe + bright golden star emblem right on the waving flag!
    out.push(smooth_poly(
        &[
            ft(0.02, -0.44),
            ft(fw * 0.5, -0.44 + wave1),
            ft(fw, -0.44 + wave2),
            ft(fw, -0.58 + wave2),
            ft(fw * 0.5, -0.58 + wave1),
            ft(0.02, -0.58),
        ],
        M_ROCKET_RED,
        0.01,
        true,
        4,
    ));
    if unfurl > 0.65 {
        let star_c = ft(fw * 0.48, -0.25 + wave1 * 0.8);
        out.push(primitives::make_star(
            Vec3::new(star_c.x, 0.0, star_c.y),
            0.16 * unfurl,
            0.07 * unfurl,
            5,
            std::f32::consts::FRAC_PI_2,
            DrawingPlane::FrontXZ,
            0.014,
            M_FLAG_GOLD,
        ));
    }

    // ---- CUTE DETAILED WHITE-SUITED ASTRONAUT ----
    let stride = if walk_u < 1.0 { (walk_u * 3.0 * PI).cos() * 0.18 } else { 0.0 };
    // Life-support backpack (PLSS)
    out.push(poly(
        &[v(ax - 0.34, az + 0.38), v(ax - 0.10, az + 0.38), v(ax - 0.10, az + 0.86), v(ax - 0.34, az + 0.86)],
        M_ROCKET_SHADE,
        0.020,
        true,
    ));
    // Boots & puffy white spacesuit legs (dark outline + bright white inner sleeve!)
    out.push(poly(&[v(ax - 0.10, az + 0.36), v(ax - 0.14 - stride, az + 0.06)], M_INK, 0.112, false));
    out.push(poly(&[v(ax - 0.10, az + 0.36), v(ax - 0.14 - stride, az + 0.06)], M_SUIT_WHITE_LINE, 0.088, false));
    out.push(poly(&[v(ax + 0.10, az + 0.36), v(ax + 0.14 + stride, az + 0.06)], M_INK, 0.112, false));
    out.push(poly(&[v(ax + 0.10, az + 0.36), v(ax + 0.14 + stride, az + 0.06)], M_SUIT_WHITE_LINE, 0.088, false));
    out.push(ellipse(ax - 0.12 - stride, az + 0.03, 0.11, 0.055, 8, M_PAD_CONCRETE, 0.014));
    out.push(ellipse(ax + 0.16 + stride, az + 0.03, 0.11, 0.055, 8, M_PAD_CONCRETE, 0.014));
    // Spacesuit torso + red NASA chest patch
    out.push(ellipse(ax, az + 0.56, 0.24, 0.28, 16, M_ROCKET_WHITE, 0.022));
    out.push(poly(&[v(ax - 0.17, az + 0.60), v(ax + 0.17, az + 0.60), v(ax + 0.17, az + 0.52), v(ax - 0.17, az + 0.52)], M_ROCKET_RED, 0.012, true));
    // Arms (holding pole during walk/plant, then BOTH raised cheering in celebration!)
    let cheer = if celeb_u > 0.0 { 1.0 } else { 0.0 };
    let l_hand = if cheer > 0.5 {
        v(ax - 0.38, az + 1.06 + (f as f32 * 0.5).sin() * 0.08)
    } else {
        v(ax - 0.26, az + 0.42)
    };
    let r_hand = if cheer > 0.5 {
        v(ax + 0.40, az + 1.08 - (f as f32 * 0.5).sin() * 0.08)
    } else if walk_u < 1.0 {
        v(ax + 0.36, az + 0.58)
    } else {
        v(1.78 + shake.x, az + 0.62)
    };
    out.push(poly(&[v(ax - 0.18, az + 0.68), l_hand], M_INK, 0.094, false));
    out.push(poly(&[v(ax - 0.18, az + 0.68), l_hand], M_SUIT_WHITE_LINE, 0.072, false));
    out.push(poly(&[v(ax + 0.18, az + 0.68), r_hand], M_INK, 0.094, false));
    out.push(poly(&[v(ax + 0.18, az + 0.68), r_hand], M_SUIT_WHITE_LINE, 0.072, false));
    out.push(ellipse(l_hand.x, l_hand.y, 0.06, 0.06, 8, M_ROCKET_RED, 0.012));
    out.push(ellipse(r_hand.x, r_hand.y, 0.06, 0.06, 8, M_ROCKET_RED, 0.012));

    // Rounded helmet + shiny reflective golden visor!
    out.push(ellipse(ax, az + 1.02, 0.25, 0.24, 18, M_ROCKET_WHITE, 0.022));
    out.push(ellipse(ax + 0.06, az + 1.03, 0.16, 0.13, 14, M_GOLD_VISOR, 0.016));
    out.push(ellipse(ax + 0.10, az + 1.07, 0.05, 0.03, 8, M_FLAME_CORE, 0.01));

    out
}

// ============================================================================
// LAYER 6: T-10 COUNTDOWN HUD, SPEED LINES, AND TOUCHDOWN CELEBRATION!
// ============================================================================

fn build_vfx_and_hud(f: i32, shake: Vec2) -> Vec<Stroke> {
    let mut out = Vec::new();

    // 1. Big crisp Launchpad Countdown Display (T-10 -> T-1 -> LIFTOFF!)
    if f <= 136 {
        let label = if f <= 120 {
            let sec = 10 - ((f - 1) / 12); // f1..12 = T-10, f13..24 = T-9, ..., f109..120 = T-1
            format!("T-{sec}")
        } else {
            "LIFTOFF!".to_string()
        };
        let panel_c = v(2.55, 1.48) + shake * 0.4;
        let pw = if f <= 120 { 1.45 } else { 2.05 };
        out.push(poly(
            &[
                panel_c + v(-pw, -0.45),
                panel_c + v(pw, -0.45),
                panel_c + v(pw, 0.45),
                panel_c + v(-pw, 0.45),
            ],
            M_HUD_PANEL,
            0.032,
            true,
        ));
        let text_h = if f <= 120 { 0.52 } else { 0.40 };
        let approx_w = label.len() as f32 * text_h * 0.62;
        out.extend(primitives::make_vector_text(
            &label,
            Vec3::new(panel_c.x - approx_w * 0.5, 0.0, panel_c.y - text_h * 0.5),
            text_h,
            DrawingPlane::FrontXZ,
            0.036,
            M_HUD_TEXT,
        ));
    }

    // 2. Dynamic vertical speed lines rushing past during high-speed ascent & space flight!
    if (134..=342).contains(&f) {
        for k in 0..9 {
            let seed = k as f32 * 3.17;
            let lx = -4.6 + (k as f32 * 1.15) + (seed.sin() * 0.25);
            if lx.abs() < 0.85 {
                continue;
            }
            let y_top = 3.6 - (((f as f32 * 0.34 + seed * 2.1) % 7.2));
            out.push(poly(&[v(lx, y_top), v(lx, y_top - 0.85)], M_SPEED_LINE, 0.016, false));
        }
    }

    // 3. Celebratory "MOON LANDING!" banner & twinkling celebration stars after flag is planted!
    if f >= 468 {
        let pop = smoothstep(((f - 468) as f32 / 14.0).min(1.0));
        let label = "MOON LANDING!";
        let text_h = 0.40 * pop;
        let approx_w = label.len() as f32 * text_h * 0.80;
        let bc = v(0.95, 1.92);
        out.push(poly(
            &[
                bc + v(-approx_w * 0.54 - 0.24, -0.36 * pop),
                bc + v(approx_w * 0.54 + 0.24, -0.36 * pop),
                bc + v(approx_w * 0.54 + 0.24, 0.36 * pop),
                bc + v(-approx_w * 0.54 - 0.24, 0.36 * pop),
            ],
            M_HUD_PANEL,
            0.028,
            true,
        ));
        out.extend(primitives::make_vector_text(
            label,
            Vec3::new(bc.x - approx_w * 0.50, 0.0, bc.y - text_h * 0.5),
            text_h,
            DrawingPlane::FrontXZ,
            0.032,
            M_HUD_TEXT,
        ));

        // Sparkling victory stars around the flag!
        for k in 0..5 {
            let a = (k as f32 / 5.0) * TAU + f as f32 * 0.08;
            let sc = v(2.25 + a.cos() * 1.15, 0.65 + a.sin() * 0.62);
            let sr = (0.09 + (f as f32 * 0.35 + k as f32).sin().abs() * 0.07) * pop;
            out.push(primitives::make_star(
                Vec3::new(sc.x, 0.0, sc.y),
                sr,
                sr * 0.42,
                4,
                a,
                DrawingPlane::FrontXZ,
                0.012,
                M_FLAG_GOLD,
            ));
        }
    }

    out
}

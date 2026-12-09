// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Rich Grease Pencil v3 MCP tool schemas and execution handlers.

use std::path::PathBuf;

use base64::Engine as _;
use glam::{EulerRot, Mat4, Quat, Vec3};
use gp_core::{
    io, primitives, BuildMode, BuildTransition, CurveType, DrawingPlane, GpMaterial, GpModifier,
    GpModifierKind, GpProject, KeyframeType, LayerBlendMode, LayerTransformKey, ModifierInfluence,
    OnionSkinningMode, Stroke, StrokeCapType, StrokePoint, StrokeRenderMode,
    TransformInterpolation,
};
use gp_render::{
    export_gif, export_png_sequence, export_sprite_sheet, export_video, render_scene_png,
    AnimationExportOptions, ViewportCamera,
};
use serde_json::{json, Value};

use crate::state::{SharedStudioState, StudioState};

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "get_scene_info",
            "description": "Inspect the current Grease Pencil scene: timeline, active layer, all layers & keyframes, materials, modifier stack, onion skinning, and camera.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "new_scene",
            "description": "Reset the studio to a fresh Grease Pencil project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Grease Pencil object name" },
                    "background_color": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "frame_start": { "type": "integer" },
                    "frame_end": { "type": "integer" },
                    "fps": { "type": "number" }
                }
            }
        },
        {
            "name": "set_background_color",
            "description": "Set the viewport/canvas RGBA background color (values 0.0 to 1.0).",
            "inputSchema": {
                "type": "object",
                "required": ["rgba"],
                "properties": {
                    "rgba": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 }
                }
            }
        },
        {
            "name": "create_layer",
            "description": "Create a new Grease Pencil layer (optionally inside a layer group) and initialize a keyframe.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "parent_group": { "type": "string" },
                    "opacity": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "blend_mode": { "type": "string", "enum": ["regular", "hard_light", "add", "subtract", "multiply", "divide"] },
                    "set_active": { "type": "boolean" },
                    "insert_initial_frame": { "type": "boolean", "description": "Insert blank keyframe at frame 1 (default true)" }
                }
            }
        },
        {
            "name": "create_layer_group",
            "description": "Create a hierarchical GPv3 layer group.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "parent_group": { "type": "string" }
                }
            }
        },
        {
            "name": "update_layer",
            "description": "Modify a layer's visibility, lock, opacity, blend mode, onion skinning, 3D transform (translation/rotation/scale), or make it active.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "visible": { "type": "boolean" },
                    "locked": { "type": "boolean" },
                    "opacity": { "type": "number" },
                    "use_onion_skinning": { "type": "boolean" },
                    "blend_mode": { "type": "string", "enum": ["regular", "hard_light", "add", "subtract", "multiply", "divide"] },
                    "translation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "set_active": { "type": "boolean" }
                }
            }
        },
        {
            "name": "key_layer_transform",
            "description": "Insert, update, or delete an interpolated Layer Transform keyframe (translation, rotation in radians, scale) at a given frame.",
            "inputSchema": {
                "type": "object",
                "required": ["layer"],
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer", "description": "Timeline frame (defaults to current frame)" },
                    "translation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "interpolation": { "type": "string", "enum": ["smooth", "linear", "step"] },
                    "delete": { "type": "boolean", "description": "If true, remove the transform keyframe at this frame" }
                }
            }
        },
        {
            "name": "delete_layer",
            "description": "Delete a layer by name.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": { "name": { "type": "string" } }
            }
        },
        {
            "name": "set_frame",
            "description": "Set the current timeline frame and optionally update frame_start, frame_end, or fps.",
            "inputSchema": {
                "type": "object",
                "required": ["frame"],
                "properties": {
                    "frame": { "type": "integer" },
                    "frame_start": { "type": "integer" },
                    "frame_end": { "type": "integer" },
                    "fps": { "type": "number" }
                }
            }
        },
        {
            "name": "insert_keyframe",
            "description": "Insert a new blank keyframe (or an explicit end-hold frame if is_end=true) on a layer.",
            "inputSchema": {
                "type": "object",
                "required": ["frame"],
                "properties": {
                    "layer": { "type": "string", "description": "Layer name (defaults to active layer)" },
                    "frame": { "type": "integer" },
                    "keyframe_type": { "type": "string", "enum": ["keyframe", "breakdown", "moving_hold", "extreme", "jitter"] },
                    "is_end": { "type": "boolean", "description": "Insert GPv3 end frame (clears held drawing from this frame onward)" }
                }
            }
        },
        {
            "name": "duplicate_keyframe",
            "description": "Duplicate a drawing from src_frame to dst_frame on a layer (or share it as a GPv3 drawing instance).",
            "inputSchema": {
                "type": "object",
                "required": ["src_frame", "dst_frame"],
                "properties": {
                    "layer": { "type": "string" },
                    "src_frame": { "type": "integer" },
                    "dst_frame": { "type": "integer" },
                    "instance": { "type": "boolean", "description": "Share drawing data between both frames (default false)" }
                }
            }
        },
        {
            "name": "delete_keyframe",
            "description": "Remove a keyframe at a given frame number from a layer.",
            "inputSchema": {
                "type": "object",
                "required": ["frame"],
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" }
                }
            }
        },
        {
            "name": "configure_onion_skinning",
            "description": "Configure Grease Pencil onion skinning ghost frames.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "enabled": { "type": "boolean" },
                    "mode": { "type": "string", "enum": ["relative", "absolute", "selected"] },
                    "num_frames_before": { "type": "integer", "minimum": 0, "maximum": 12 },
                    "num_frames_after": { "type": "integer", "minimum": 0, "maximum": 12 },
                    "opacity": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "use_fade": { "type": "boolean" },
                    "use_custom_colors": { "type": "boolean" },
                    "color_before": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "color_after": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }
                }
            }
        },
        {
            "name": "draw_stroke",
            "description": "Draw a 3D/2D Grease Pencil stroke with full per-point control. Coordinate space: X=right, Y=depth (into screen), Z=up (FrontXZ is Y=0).",
            "inputSchema": {
                "type": "object",
                "required": ["points"],
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "material_index": { "type": "integer", "minimum": 0 },
                    "points": {
                        "type": "array",
                        "minItems": 1,
                        "description": "Array of [x, y, z] or objects {position:[x,y,z], radius?, opacity?, vertex_color?:[r,g,b,a]}",
                        "items": {}
                    },
                    "radius": { "type": "number", "description": "Default world-space stroke radius (e.g. 0.03)" },
                    "opacity": { "type": "number" },
                    "hardness": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "cyclic": { "type": "boolean" },
                    "curve_type": { "type": "string", "enum": ["poly", "catmull_rom", "bezier"] },
                    "resolution": { "type": "integer", "minimum": 2, "maximum": 32 },
                    "start_cap": { "type": "string", "enum": ["round", "flat"] },
                    "end_cap": { "type": "string", "enum": ["round", "flat"] },
                    "vertex_color": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "fill_color": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "fill_opacity": { "type": "number" }
                }
            }
        },
        {
            "name": "draw_strokes_batch",
            "description": "Atomically draw multiple strokes in one call (ideal for complex illustrations or animation frames). Each item uses the same schema as `draw_stroke`.",
            "inputSchema": {
                "type": "object",
                "required": ["strokes"],
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "strokes": { "type": "array", "items": { "type": "object" } }
                }
            }
        },
        {
            "name": "draw_primitive",
            "description": "Draw a geometric or vector-text Grease Pencil primitive on a 3D plane (default FrontXZ: X right, Z up, Y depth).",
            "inputSchema": {
                "type": "object",
                "required": ["primitive"],
                "properties": {
                    "primitive": {
                        "type": "string",
                        "enum": ["line", "circle", "ellipse", "arc", "rectangle", "polygon", "star", "bezier", "spiral", "arrow", "text"]
                    },
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "material_index": { "type": "integer" },
                    "plane": { "type": "string", "enum": ["front_xz", "top_xy", "side_yz"] },
                    "center": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "start": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "end": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "c1": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "c2": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rx": { "type": "number" },
                    "ry": { "type": "number" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "outer_radius": { "type": "number" },
                    "inner_radius": { "type": "number" },
                    "sides": { "type": "integer" },
                    "segments": { "type": "integer" },
                    "turns": { "type": "number" },
                    "start_angle_deg": { "type": "number" },
                    "end_angle_deg": { "type": "number" },
                    "rotation_deg": { "type": "number" },
                    "text": { "type": "string" },
                    "stroke_radius": { "type": "number" },
                    "hardness": { "type": "number" },
                    "vertex_color": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "fill_color": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 }
                }
            }
        },
        {
            "name": "list_strokes",
            "description": "List strokes on a layer and frame with their indices, point counts, material indices, and 3D bounds.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" }
                }
            }
        },
        {
            "name": "transform_strokes",
            "description": "Transform (translate, rotate, scale) or restyle strokes on a layer/frame.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "stroke_indices": { "type": "array", "items": { "type": "integer" }, "description": "Omit to transform all strokes in the frame" },
                    "translation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation_deg": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "material_index": { "type": "integer" },
                    "radius_scale": { "type": "number" }
                }
            }
        },
        {
            "name": "erase_area",
            "description": "Erase stroke points within a 3D sphere on a layer/frame (splits strokes across the cut).",
            "inputSchema": {
                "type": "object",
                "required": ["center", "radius"],
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "center": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "radius": { "type": "number" }
                }
            }
        },
        {
            "name": "delete_stroke",
            "description": "Delete a single stroke by index, or set clear_all=true to clear the entire frame drawing.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "layer": { "type": "string" },
                    "frame": { "type": "integer" },
                    "stroke_index": { "type": "integer" },
                    "clear_all": { "type": "boolean" }
                }
            }
        },
        {
            "name": "add_material",
            "description": "Add a Grease Pencil material with stroke and/or fill color and rendering mode (line, dot, square).",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "show_stroke": { "type": "boolean" },
                    "show_fill": { "type": "boolean" },
                    "stroke_rgba": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "fill_rgba": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "mode": { "type": "string", "enum": ["line", "dot", "square"] },
                    "set_active": { "type": "boolean" }
                }
            }
        },
        {
            "name": "update_material",
            "description": "Update an existing Grease Pencil material by index.",
            "inputSchema": {
                "type": "object",
                "required": ["index"],
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "name": { "type": "string" },
                    "show_stroke": { "type": "boolean" },
                    "show_fill": { "type": "boolean" },
                    "stroke_rgba": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "fill_rgba": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 },
                    "mode": { "type": "string", "enum": ["line", "dot", "square"] },
                    "hide": { "type": "boolean" }
                }
            }
        },
        {
            "name": "add_modifier",
            "description": "Add a non-destructive Blender GPv3 modifier to the stack (noise, smooth, subdivide, thickness, opacity, tint, color, offset, mirror, array, build, simplify, dash, outline, time_offset).",
            "inputSchema": {
                "type": "object",
                "required": ["type"],
                "properties": {
                    "name": { "type": "string" },
                    "type": {
                        "type": "string",
                        "enum": ["noise", "smooth", "subdivide", "thickness", "opacity", "tint", "color", "offset", "mirror", "array", "build", "simplify", "dash", "outline", "time_offset"]
                    },
                    "layer_filter": { "type": "string" },
                    "material_filter": { "type": "integer" },
                    "params": { "type": "object", "description": "Modifier-specific parameters" }
                }
            }
        },
        {
            "name": "manage_modifier",
            "description": "Enable, disable, or remove a modifier by index.",
            "inputSchema": {
                "type": "object",
                "required": ["index", "action"],
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "action": { "type": "string", "enum": ["enable", "disable", "remove"] }
                }
            }
        },
        {
            "name": "set_camera",
            "description": "Position the 3D/2D viewport camera using a preset (front, top, right, perspective_3d, frame_all) or explicit orbit parameters.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": { "type": "string", "enum": ["front", "top", "right", "perspective_3d", "frame_all"] },
                    "target": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "yaw_deg": { "type": "number" },
                    "pitch_deg": { "type": "number" },
                    "distance": { "type": "number" },
                    "orthographic": { "type": "boolean" },
                    "show_grid": { "type": "boolean" }
                }
            }
        },
        {
            "name": "render_viewport",
            "description": "Render the Grease Pencil scene at the current (or specified) frame to a PNG image and return it directly as MCP image content so you can inspect your artwork visually.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "frame": { "type": "integer" },
                    "width": { "type": "integer", "minimum": 64, "maximum": 2048 },
                    "height": { "type": "integer", "minimum": 64, "maximum": 2048 },
                    "camera_preset": { "type": "string", "enum": ["current", "front", "top", "right", "perspective_3d"] },
                    "show_grid": { "type": "boolean" },
                    "output_path": { "type": "string", "description": "Optional file path to also write the PNG on disk" }
                }
            }
        },
        {
            "name": "undo_redo",
            "description": "Undo or redo the last studio operation.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["undo", "redo"] }
                }
            }
        },
        {
            "name": "save_or_export",
            "description": "Save/load `.gpencil.json`, export single-frame `.svg`, export Blender 4.3+ GPv3 `.py`, or export full timeline animations as Animated `.gif`, `.mp4`/`.webm` video, PNG image sequence, or Sprite Sheet (`.png` + `.atlas.json`).",
            "inputSchema": {
                "type": "object",
                "required": ["action", "path"],
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "save_json",
                            "load_json",
                            "export_svg",
                            "export_blender_py",
                            "export_gif",
                            "export_video",
                            "export_png_sequence",
                            "export_sprite_sheet"
                        ]
                    },
                    "path": { "type": "string", "description": "Output file path (or directory path for export_png_sequence)" },
                    "frame": { "type": "integer" },
                    "frame_start": { "type": "integer" },
                    "frame_end": { "type": "integer" },
                    "fps": { "type": "number" },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "columns": { "type": "integer", "description": "Grid column count for export_sprite_sheet" },
                    "show_grid": { "type": "boolean" },
                    "transparent_bg": { "type": "boolean" }
                }
            }
        }
    ])
}

pub fn build_scene_summary(state: &StudioState) -> Value {
    let gp = &state.project.grease_pencil;
    let tl = &state.project.timeline;
    let mut layers = Vec::new();
    gp.root_group.collect_layers(true, true, &mut layers);

    let layers_json: Vec<Value> = layers
        .iter()
        .map(|(l, vis, _)| {
            let stroke_count_current = l
                .drawing_index_at(tl.current_frame)
                .and_then(|idx| gp.drawings.get(idx))
                .map(|d| d.strokes.len())
                .unwrap_or(0);
            json!({
                "name": l.name,
                "visible": vis,
                "locked": l.locked,
                "opacity": l.opacity,
                "blend_mode": l.blend_mode,
                "use_onion_skinning": l.use_onion_skinning,
                "translation": l.translation,
                "keyframes": l.keyframe_numbers(),
                "transform_keyframes": l.transform_keyframe_numbers(),
                "strokes_at_current_frame": stroke_count_current
            })
        })
        .collect();

    let materials_json: Vec<Value> = gp
        .materials
        .iter()
        .enumerate()
        .map(|(i, m)| {
            json!({
                "index": i,
                "name": m.name,
                "show_stroke": m.show_stroke,
                "show_fill": m.show_fill,
                "stroke_rgba": m.stroke_rgba,
                "fill_rgba": m.fill_rgba,
                "mode": m.mode,
                "hide": m.hide
            })
        })
        .collect();

    let modifiers_json: Vec<Value> = gp
        .modifiers
        .iter()
        .enumerate()
        .map(|(i, m)| {
            json!({
                "index": i,
                "name": m.name,
                "kind": m.kind_label(),
                "enabled": m.enabled,
                "influence": m.influence
            })
        })
        .collect();

    json!({
        "name": gp.name,
        "timeline": tl,
        "active_layer": gp.active_layer,
        "active_material": gp.active_material,
        "drawing_plane": gp.drawing_plane,
        "background_color": gp.background_color,
        "onion_skinning": gp.onion_skinning,
        "camera": {
            "target": state.camera.target.to_array(),
            "yaw_deg": state.camera.yaw.to_degrees(),
            "pitch_deg": state.camera.pitch.to_degrees(),
            "distance": state.camera.distance,
            "orthographic": state.camera.orthographic
        },
        "layers": layers_json,
        "materials": materials_json,
        "modifiers": modifiers_json,
        "total_drawings_in_pool": gp.drawings.len(),
        "undo_available": state.history.undo_len(),
        "redo_available": state.history.redo_len()
    })
}

pub fn call_tool(name: &str, args: Value, state: &SharedStudioState) -> Result<Value, String> {
    match name {
        "get_scene_info" => {
            let guard = state.read().map_err(|_| "State lock poisoned")?;
            let summary = build_scene_summary(&guard);
            Ok(text_result(
                serde_json::to_string_pretty(&summary).unwrap_or_default(),
            ))
        }
        "new_scene" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo("MCP new_scene");
            let obj_name = args.get("name").and_then(|v| v.as_str()).unwrap_or("Stroke");
            let mut project = GpProject::default();
            project.grease_pencil = gp_core::GreasePencil::new_default(obj_name);
            if let Some(bg) = parse_f32_4(args.get("background_color")) {
                project.grease_pencil.background_color = bg;
            }
            if let Some(fs) = args.get("frame_start").and_then(|v| v.as_i64()) {
                project.timeline.frame_start = fs as i32;
                project.timeline.current_frame = fs as i32;
            }
            if let Some(fe) = args.get("frame_end").and_then(|v| v.as_i64()) {
                project.timeline.frame_end = fe as i32;
            }
            if let Some(fps) = args.get("fps").and_then(|v| v.as_f64()) {
                project.timeline.fps = (fps as f32).clamp(1.0, 120.0);
            }
            guard.project = project;
            guard.notify_changed(Some(format!("new_scene({obj_name})")));
            Ok(text_result(format!("Created fresh Grease Pencil scene '{obj_name}'.")))
        }
        "set_background_color" => {
            let rgba = parse_f32_4(args.get("rgba")).ok_or("Missing rgba [r,g,b,a]")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo("MCP set_background_color");
            guard.project.grease_pencil.background_color = rgba;
            guard.notify_changed(Some("set_background_color".into()));
            Ok(text_result(format!("Background color set to {rgba:?}")))
        }
        "create_layer" => {
            let layer_name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing layer name")?;
            let parent = args.get("parent_group").and_then(|v| v.as_str());
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP create_layer {layer_name}"));
            let actual = guard.project.grease_pencil.add_layer(layer_name, parent);
            if let Ok(layer) = guard.project.grease_pencil.layer_mut(&actual) {
                if let Some(op) = args.get("opacity").and_then(|v| v.as_f64()) {
                    layer.opacity = (op as f32).clamp(0.0, 1.0);
                }
                if let Some(bm) = args.get("blend_mode").and_then(|v| v.as_str()) {
                    layer.blend_mode = parse_blend_mode(bm);
                }
            }
            if args
                .get("insert_initial_frame")
                .and_then(|v| v.as_bool())
                .unwrap_or(true)
            {
                let start = guard.project.timeline.frame_start;
                guard
                    .project
                    .grease_pencil
                    .insert_frame(&actual, start, KeyframeType::Keyframe)
                    .map_err(|e| e.to_string())?;
            }
            if args
                .get("set_active")
                .and_then(|v| v.as_bool())
                .unwrap_or(true)
            {
                guard.project.grease_pencil.active_layer = actual.clone();
            }
            guard.notify_changed(Some(format!("create_layer({actual})")));
            Ok(text_result(format!("Created layer '{actual}'.")))
        }
        "create_layer_group" => {
            let group_name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing group name")?;
            let parent = args.get("parent_group").and_then(|v| v.as_str());
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP create_layer_group {group_name}"));
            let actual = guard
                .project
                .grease_pencil
                .add_layer_group(group_name, parent);
            guard.notify_changed(Some(format!("create_layer_group({actual})")));
            Ok(text_result(format!("Created layer group '{actual}'.")))
        }
        "update_layer" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing layer name")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP update_layer {name}"));
            {
                let layer = guard
                    .project
                    .grease_pencil
                    .layer_mut(name)
                    .map_err(|e| e.to_string())?;
                if let Some(v) = args.get("visible").and_then(|v| v.as_bool()) {
                    layer.visible = v;
                }
                if let Some(v) = args.get("locked").and_then(|v| v.as_bool()) {
                    layer.locked = v;
                }
                if let Some(v) = args.get("opacity").and_then(|v| v.as_f64()) {
                    layer.opacity = (v as f32).clamp(0.0, 1.0);
                }
                if let Some(v) = args.get("use_onion_skinning").and_then(|v| v.as_bool()) {
                    layer.use_onion_skinning = v;
                }
                if let Some(bm) = args.get("blend_mode").and_then(|v| v.as_str()) {
                    layer.blend_mode = parse_blend_mode(bm);
                }
                if let Some(t) = parse_f32_3(args.get("translation")) {
                    layer.translation = t;
                }
                if let Some(r) = parse_f32_3(args.get("rotation")) {
                    layer.rotation = r;
                }
                if let Some(s) = parse_f32_3(args.get("scale")) {
                    layer.scale = s;
                }
            }
            if args.get("set_active").and_then(|v| v.as_bool()).unwrap_or(false) {
                guard.project.grease_pencil.active_layer = name.to_string();
            }
            guard.notify_changed(Some(format!("update_layer({name})")));
            Ok(text_result(format!("Updated layer '{name}'.")))
        }
        "key_layer_transform" => {
            let layer_name = args
                .get("layer")
                .and_then(|v| v.as_str())
                .ok_or("Missing layer name")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let frame = args
                .get("frame")
                .and_then(|v| v.as_i64())
                .map(|v| v as i32)
                .unwrap_or(guard.project.timeline.current_frame);
            if args.get("delete").and_then(|v| v.as_bool()).unwrap_or(false) {
                guard.push_undo(format!("MCP delete transform key {layer_name}@{frame}"));
                let removed = guard
                    .project
                    .grease_pencil
                    .remove_layer_transform_key(layer_name, frame)
                    .map_err(|e| e.to_string())?;
                guard.notify_changed(Some(format!("key_layer_transform(del {layer_name}@{frame})")));
                return Ok(text_result(if removed {
                    format!("Removed transform keyframe on '{layer_name}' at frame {frame}.")
                } else {
                    format!("No transform keyframe existed on '{layer_name}' at frame {frame}.")
                }));
            }
            let (cur_t, cur_r, cur_s) = guard
                .project
                .grease_pencil
                .layer(layer_name)
                .map_err(|e| e.to_string())?
                .transform_at(frame);
            let interp = match args.get("interpolation").and_then(|v| v.as_str()) {
                Some("linear") => TransformInterpolation::Linear,
                Some("step") => TransformInterpolation::Step,
                _ => TransformInterpolation::Smooth,
            };
            let key = LayerTransformKey {
                translation: parse_f32_3(args.get("translation")).unwrap_or(cur_t),
                rotation: parse_f32_3(args.get("rotation")).unwrap_or(cur_r),
                scale: parse_f32_3(args.get("scale")).unwrap_or(cur_s),
                interpolation: interp,
            };
            guard.push_undo(format!("MCP key_layer_transform {layer_name}@{frame}"));
            guard
                .project
                .grease_pencil
                .insert_layer_transform_key(layer_name, frame, key)
                .map_err(|e| e.to_string())?;
            guard.notify_changed(Some(format!("key_layer_transform({layer_name}@{frame})")));
            Ok(text_result(format!(
                "Keyed transform on '{layer_name}' at frame {frame} ({interp:?})."
            )))
        }
        "delete_layer" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing layer name")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP delete_layer {name}"));
            guard
                .project
                .grease_pencil
                .remove_layer(name)
                .map_err(|e| e.to_string())?;
            guard.notify_changed(Some(format!("delete_layer({name})")));
            Ok(text_result(format!("Deleted layer '{name}'.")))
        }
        "set_frame" => {
            let frame = args
                .get("frame")
                .and_then(|v| v.as_i64())
                .ok_or("Missing frame")? as i32;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.project.timeline.current_frame = frame;
            if let Some(fs) = args.get("frame_start").and_then(|v| v.as_i64()) {
                guard.project.timeline.frame_start = fs as i32;
            }
            if let Some(fe) = args.get("frame_end").and_then(|v| v.as_i64()) {
                guard.project.timeline.frame_end = fe as i32;
            }
            if let Some(fps) = args.get("fps").and_then(|v| v.as_f64()) {
                guard.project.timeline.fps = (fps as f32).clamp(1.0, 120.0);
            }
            guard.notify_changed(Some(format!("set_frame({frame})")));
            Ok(text_result(format!("Current frame set to {frame}.")))
        }
        "insert_keyframe" => {
            let frame = args
                .get("frame")
                .and_then(|v| v.as_i64())
                .ok_or("Missing frame")? as i32;
            let is_end = args.get("is_end").and_then(|v| v.as_bool()).unwrap_or(false);
            let ktype = parse_keyframe_type(
                args.get("keyframe_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("keyframe"),
            );
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            guard.push_undo(format!("MCP insert_keyframe {layer}@{frame}"));
            if is_end {
                guard
                    .project
                    .grease_pencil
                    .insert_end_frame(&layer, frame)
                    .map_err(|e| e.to_string())?;
            } else {
                guard
                    .project
                    .grease_pencil
                    .insert_frame(&layer, frame, ktype)
                    .map_err(|e| e.to_string())?;
            }
            guard.notify_changed(Some(format!("insert_keyframe({layer}@{frame})")));
            Ok(text_result(format!(
                "Inserted {} at frame {frame} on layer '{layer}'.",
                if is_end { "end frame" } else { "keyframe" }
            )))
        }
        "duplicate_keyframe" => {
            let src = args
                .get("src_frame")
                .and_then(|v| v.as_i64())
                .ok_or("Missing src_frame")? as i32;
            let dst = args
                .get("dst_frame")
                .and_then(|v| v.as_i64())
                .ok_or("Missing dst_frame")? as i32;
            let instance = args.get("instance").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            guard.push_undo(format!("MCP duplicate_keyframe {src}->{dst}"));
            guard
                .project
                .grease_pencil
                .duplicate_frame(&layer, src, dst, instance)
                .map_err(|e| e.to_string())?;
            guard.notify_changed(Some(format!("duplicate_keyframe({src}->{dst})")));
            Ok(text_result(format!(
                "Duplicated frame {src} to {dst} on layer '{layer}' (instance={instance})."
            )))
        }
        "delete_keyframe" => {
            let frame = args
                .get("frame")
                .and_then(|v| v.as_i64())
                .ok_or("Missing frame")? as i32;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            guard.push_undo(format!("MCP delete_keyframe {layer}@{frame}"));
            guard
                .project
                .grease_pencil
                .remove_frame(&layer, frame)
                .map_err(|e| e.to_string())?;
            guard.notify_changed(Some(format!("delete_keyframe({layer}@{frame})")));
            Ok(text_result(format!("Deleted keyframe {frame} on layer '{layer}'.")))
        }
        "configure_onion_skinning" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let os = &mut guard.project.grease_pencil.onion_skinning;
            if let Some(v) = args.get("enabled").and_then(|v| v.as_bool()) {
                os.enabled = v;
            }
            if let Some(m) = args.get("mode").and_then(|v| v.as_str()) {
                os.mode = match m {
                    "absolute" => OnionSkinningMode::Absolute,
                    "selected" => OnionSkinningMode::Selected,
                    _ => OnionSkinningMode::Relative,
                };
            }
            if let Some(v) = args.get("num_frames_before").and_then(|v| v.as_i64()) {
                os.num_frames_before = (v as i32).clamp(0, 12);
            }
            if let Some(v) = args.get("num_frames_after").and_then(|v| v.as_i64()) {
                os.num_frames_after = (v as i32).clamp(0, 12);
            }
            if let Some(v) = args.get("opacity").and_then(|v| v.as_f64()) {
                os.opacity = (v as f32).clamp(0.0, 1.0);
            }
            if let Some(v) = args.get("use_fade").and_then(|v| v.as_bool()) {
                os.use_fade = v;
            }
            if let Some(v) = args.get("use_custom_colors").and_then(|v| v.as_bool()) {
                os.use_custom_colors = v;
            }
            if let Some(c) = parse_f32_3(args.get("color_before")) {
                os.color_before = c;
            }
            if let Some(c) = parse_f32_3(args.get("color_after")) {
                os.color_after = c;
            }
            guard.notify_changed(Some("configure_onion_skinning".into()));
            Ok(text_result("Updated onion skinning settings.".into()))
        }
        "draw_stroke" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            let default_mat = guard.project.grease_pencil.active_material;
            let stroke = parse_stroke_from_args(&args, default_mat)?;
            let pt_count = stroke.points.len();
            guard.push_undo("MCP draw_stroke");
            let idx = guard
                .project
                .grease_pencil
                .add_stroke(&layer, frame, stroke)
                .map_err(|e| e.to_string())?;
            guard.notify_changed(Some(format!("draw_stroke({layer}@{frame}, {pt_count} pts)")));
            Ok(text_result(
                json!({
                    "layer": layer,
                    "frame": frame,
                    "stroke_index": idx,
                    "points": pt_count
                })
                .to_string(),
            ))
        }
        "draw_strokes_batch" => {
            let items = args
                .get("strokes")
                .and_then(|v| v.as_array())
                .ok_or("Missing strokes array")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let default_layer = resolve_layer(&guard, &args);
            let default_frame = resolve_frame(&guard, &args);
            let default_mat = guard.project.grease_pencil.active_material;

            guard.push_undo(format!("MCP draw_strokes_batch ({})", items.len()));
            let mut added = Vec::with_capacity(items.len());
            for item in items {
                let layer = item
                    .get("layer")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| default_layer.clone());
                let frame = item
                    .get("frame")
                    .and_then(|v| v.as_i64())
                    .map(|f| f as i32)
                    .unwrap_or(default_frame);
                let stroke = parse_stroke_from_args(item, default_mat)?;
                let idx = guard
                    .project
                    .grease_pencil
                    .add_stroke(&layer, frame, stroke)
                    .map_err(|e| e.to_string())?;
                added.push(idx);
            }
            guard.notify_changed(Some(format!("draw_strokes_batch({} strokes)", added.len())));
            Ok(text_result(
                json!({ "added_count": added.len(), "stroke_indices": added }).to_string(),
            ))
        }
        "draw_primitive" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            let default_mat = guard.project.grease_pencil.active_material;
            let mat_idx = args
                .get("material_index")
                .and_then(|v| v.as_u64())
                .map(|m| m as usize)
                .unwrap_or(default_mat);
            let plane = parse_plane(
                args.get("plane")
                    .and_then(|v| v.as_str())
                    .unwrap_or("front_xz"),
            );
            let prim = args
                .get("primitive")
                .and_then(|v| v.as_str())
                .ok_or("Missing primitive")?;
            let stroke_radius = args
                .get("stroke_radius")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.03) as f32;
            let center = parse_vec3(args.get("center")).unwrap_or(Vec3::ZERO);

            let mut strokes: Vec<Stroke> = match prim {
                "line" => {
                    let start = parse_vec3(args.get("start")).unwrap_or(Vec3::new(-1.0, 0.0, 0.0));
                    let end = parse_vec3(args.get("end")).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
                    let segs = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(8) as usize;
                    vec![primitives::make_line(start, end, segs, stroke_radius, mat_idx)]
                }
                "circle" => {
                    let r = args
                        .get("rx")
                        .or_else(|| args.get("outer_radius"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0) as f32;
                    let segs = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(36) as usize;
                    vec![primitives::make_ellipse(center, r, r, segs, plane, stroke_radius, mat_idx)]
                }
                "ellipse" => {
                    let rx = args.get("rx").and_then(|v| v.as_f64()).unwrap_or(1.2) as f32;
                    let ry = args.get("ry").and_then(|v| v.as_f64()).unwrap_or(0.8) as f32;
                    let segs = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(36) as usize;
                    vec![primitives::make_ellipse(center, rx, ry, segs, plane, stroke_radius, mat_idx)]
                }
                "arc" => {
                    let rx = args.get("rx").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    let ry = args.get("ry").and_then(|v| v.as_f64()).unwrap_or(rx as f64) as f32;
                    let a0 = (args.get("start_angle_deg").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32).to_radians();
                    let a1 = (args.get("end_angle_deg").and_then(|v| v.as_f64()).unwrap_or(180.0) as f32).to_radians();
                    let segs = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(24) as usize;
                    vec![primitives::make_arc(center, rx, ry, a0, a1, segs, plane, stroke_radius, mat_idx)]
                }
                "rectangle" => {
                    let w = args.get("width").and_then(|v| v.as_f64()).unwrap_or(2.0) as f32;
                    let h = args.get("height").and_then(|v| v.as_f64()).unwrap_or(1.2) as f32;
                    vec![primitives::make_rectangle(center, w, h, plane, stroke_radius, mat_idx)]
                }
                "polygon" => {
                    let r = args.get("outer_radius").or_else(|| args.get("rx")).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    let sides = args.get("sides").and_then(|v| v.as_u64()).unwrap_or(6) as usize;
                    let rot = (args.get("rotation_deg").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32).to_radians();
                    vec![primitives::make_regular_polygon(center, r, sides, rot, plane, stroke_radius, mat_idx)]
                }
                "star" => {
                    let outer = args.get("outer_radius").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    let inner = args.get("inner_radius").and_then(|v| v.as_f64()).unwrap_or(outer as f64 * 0.45) as f32;
                    let tips = args.get("sides").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
                    let rot = (args.get("rotation_deg").and_then(|v| v.as_f64()).unwrap_or(90.0) as f32).to_radians();
                    vec![primitives::make_star(center, outer, inner, tips, rot, plane, stroke_radius, mat_idx)]
                }
                "bezier" => {
                    let p0 = parse_vec3(args.get("start")).unwrap_or(Vec3::new(-1.5, 0.0, 0.0));
                    let c1 = parse_vec3(args.get("c1")).unwrap_or(Vec3::new(-0.5, 0.0, 1.5));
                    let c2 = parse_vec3(args.get("c2")).unwrap_or(Vec3::new(0.5, 0.0, -1.5));
                    let p3 = parse_vec3(args.get("end")).unwrap_or(Vec3::new(1.5, 0.0, 0.0));
                    let res = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(16) as u32;
                    vec![primitives::make_bezier(p0, c1, c2, p3, res, stroke_radius, mat_idx)]
                }
                "spiral" => {
                    let r0 = args.get("inner_radius").and_then(|v| v.as_f64()).unwrap_or(0.1) as f32;
                    let r1 = args.get("outer_radius").and_then(|v| v.as_f64()).unwrap_or(1.5) as f32;
                    let turns = args.get("turns").and_then(|v| v.as_f64()).unwrap_or(3.0) as f32;
                    let segs = args.get("segments").and_then(|v| v.as_u64()).unwrap_or(96) as usize;
                    vec![primitives::make_spiral(center, r0, r1, turns, segs, plane, stroke_radius, mat_idx)]
                }
                "arrow" => {
                    let start = parse_vec3(args.get("start")).unwrap_or(Vec3::new(-1.0, 0.0, 0.0));
                    let end = parse_vec3(args.get("end")).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
                    let head = args.get("width").and_then(|v| v.as_f64()).unwrap_or(0.3) as f32;
                    primitives::make_arrow(start, end, head, plane, stroke_radius, mat_idx)
                }
                "text" => {
                    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("GPv3");
                    let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(0.6) as f32;
                    primitives::make_vector_text(text, center, height, plane, stroke_radius, mat_idx)
                }
                other => return Err(format!("Unknown primitive: {other}")),
            };

            let hardness = args.get("hardness").and_then(|v| v.as_f64()).map(|v| v as f32);
            let vc = parse_f32_4(args.get("vertex_color"));
            let fc = parse_f32_4(args.get("fill_color"));
            for s in &mut strokes {
                if let Some(h) = hardness {
                    s.hardness = h.clamp(0.0, 1.0);
                }
                if let Some(c) = vc {
                    for p in &mut s.points {
                        p.vertex_color = c;
                    }
                }
                if let Some(c) = fc {
                    s.fill_color = c;
                }
            }

            guard.push_undo(format!("MCP draw_primitive {prim}"));
            let mut indices = Vec::with_capacity(strokes.len());
            for s in strokes {
                let idx = guard
                    .project
                    .grease_pencil
                    .add_stroke(&layer, frame, s)
                    .map_err(|e| e.to_string())?;
                indices.push(idx);
            }
            guard.notify_changed(Some(format!("draw_primitive({prim})")));
            Ok(text_result(
                json!({ "primitive": prim, "layer": layer, "frame": frame, "stroke_indices": indices }).to_string(),
            ))
        }
        "list_strokes" => {
            let guard = state.read().map_err(|_| "State lock poisoned")?;
            let layer_name = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            let layer = guard
                .project
                .grease_pencil
                .layer(&layer_name)
                .map_err(|e| e.to_string())?;
            let list: Vec<Value> = if let Some(d_idx) = layer.drawing_index_at(frame) {
                guard.project.grease_pencil.drawings[d_idx]
                    .strokes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let bounds = s.bounds().map(|(mn, mx)| json!({"min": mn.to_array(), "max": mx.to_array()}));
                        json!({
                            "index": i,
                            "points": s.points.len(),
                            "material_index": s.material_index,
                            "cyclic": s.cyclic,
                            "curve_type": s.curve_type,
                            "bounds": bounds
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            Ok(text_result(
                serde_json::to_string_pretty(&json!({
                    "layer": layer_name,
                    "frame": frame,
                    "strokes": list
                }))
                .unwrap_or_default(),
            ))
        }
        "transform_strokes" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            let t = parse_vec3(args.get("translation")).unwrap_or(Vec3::ZERO);
            let r_deg = parse_vec3(args.get("rotation_deg")).unwrap_or(Vec3::ZERO);
            let s = parse_vec3(args.get("scale")).unwrap_or(Vec3::ONE);
            let mat = Mat4::from_scale_rotation_translation(
                s,
                Quat::from_euler(
                    EulerRot::XYZ,
                    r_deg.x.to_radians(),
                    r_deg.y.to_radians(),
                    r_deg.z.to_radians(),
                ),
                t,
            );
            let new_mat = args.get("material_index").and_then(|v| v.as_u64()).map(|m| m as usize);
            let r_scale = args.get("radius_scale").and_then(|v| v.as_f64()).map(|v| v as f32);
            let filter: Option<Vec<usize>> = args.get("stroke_indices").and_then(|v| v.as_array()).map(|arr| {
                arr.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()
            });

            guard.push_undo("MCP transform_strokes");
            let drawing = guard
                .project
                .grease_pencil
                .drawing_for_edit(&layer, frame, false)
                .map_err(|e| e.to_string())?;
            let mut count = 0usize;
            for (idx, stroke) in drawing.strokes.iter_mut().enumerate() {
                if let Some(ref flt) = filter {
                    if !flt.contains(&idx) {
                        continue;
                    }
                }
                stroke.transform(mat);
                if let Some(m) = new_mat {
                    stroke.material_index = m;
                }
                if let Some(rs) = r_scale {
                    for pt in &mut stroke.points {
                        pt.radius = (pt.radius * rs).max(0.0005);
                    }
                }
                count += 1;
            }
            guard.notify_changed(Some(format!("transform_strokes({count})")));
            Ok(text_result(format!("Transformed {count} stroke(s) on '{layer}'@{frame}.")))
        }
        "erase_area" => {
            let center = parse_vec3(args.get("center")).ok_or("Missing center [x,y,z]")?;
            let radius = args.get("radius").and_then(|v| v.as_f64()).ok_or("Missing radius")? as f32;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            guard.push_undo("MCP erase_area");
            let drawing = guard
                .project
                .grease_pencil
                .drawing_for_edit(&layer, frame, false)
                .map_err(|e| e.to_string())?;
            let removed = drawing.erase_sphere(center, radius);
            guard.notify_changed(Some(format!("erase_area({removed} pts)")));
            Ok(text_result(format!("Erased {removed} point(s) within radius {radius}.")))
        }
        "delete_stroke" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let layer = resolve_layer(&guard, &args);
            let frame = resolve_frame(&guard, &args);
            let clear_all = args.get("clear_all").and_then(|v| v.as_bool()).unwrap_or(false);
            guard.push_undo("MCP delete_stroke");
            let drawing = guard
                .project
                .grease_pencil
                .drawing_for_edit(&layer, frame, false)
                .map_err(|e| e.to_string())?;
            if clear_all {
                let n = drawing.strokes.len();
                drawing.strokes.clear();
                guard.notify_changed(Some(format!("clear_frame({n} strokes)")));
                Ok(text_result(format!("Cleared {n} stroke(s) on '{layer}'@{frame}.")))
            } else {
                let idx = args
                    .get("stroke_index")
                    .and_then(|v| v.as_u64())
                    .ok_or("Provide stroke_index or clear_all=true")? as usize;
                drawing
                    .remove_stroke(idx)
                    .ok_or_else(|| format!("Stroke index {idx} out of range"))?;
                guard.notify_changed(Some(format!("delete_stroke({idx})")));
                Ok(text_result(format!("Deleted stroke {idx} on '{layer}'@{frame}.")))
            }
        }
        "add_material" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing material name")?;
            let mut mat = GpMaterial::solid_stroke(name, [0.08, 0.08, 0.1, 1.0]);
            if let Some(v) = args.get("show_stroke").and_then(|v| v.as_bool()) {
                mat.show_stroke = v;
            }
            if let Some(v) = args.get("show_fill").and_then(|v| v.as_bool()) {
                mat.show_fill = v;
            }
            if let Some(c) = parse_f32_4(args.get("stroke_rgba")) {
                mat.stroke_rgba = c;
            }
            if let Some(c) = parse_f32_4(args.get("fill_rgba")) {
                mat.fill_rgba = c;
            }
            if let Some(m) = args.get("mode").and_then(|v| v.as_str()) {
                mat.mode = parse_stroke_mode(m);
            }
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP add_material {name}"));
            let idx = guard.project.grease_pencil.add_material(mat);
            if args.get("set_active").and_then(|v| v.as_bool()).unwrap_or(false) {
                guard.project.grease_pencil.active_material = idx;
            }
            guard.notify_changed(Some(format!("add_material({name} -> #{idx})")));
            Ok(text_result(
                json!({ "material_index": idx, "name": name }).to_string(),
            ))
        }
        "update_material" => {
            let idx = args
                .get("index")
                .and_then(|v| v.as_u64())
                .ok_or("Missing material index")? as usize;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP update_material #{idx}"));
            let mat = guard
                .project
                .grease_pencil
                .materials
                .get_mut(idx)
                .ok_or_else(|| format!("Material index {idx} out of range"))?;
            if let Some(n) = args.get("name").and_then(|v| v.as_str()) {
                mat.name = n.to_string();
            }
            if let Some(v) = args.get("show_stroke").and_then(|v| v.as_bool()) {
                mat.show_stroke = v;
            }
            if let Some(v) = args.get("show_fill").and_then(|v| v.as_bool()) {
                mat.show_fill = v;
            }
            if let Some(c) = parse_f32_4(args.get("stroke_rgba")) {
                mat.stroke_rgba = c;
            }
            if let Some(c) = parse_f32_4(args.get("fill_rgba")) {
                mat.fill_rgba = c;
            }
            if let Some(m) = args.get("mode").and_then(|v| v.as_str()) {
                mat.mode = parse_stroke_mode(m);
            }
            if let Some(h) = args.get("hide").and_then(|v| v.as_bool()) {
                mat.hide = h;
            }
            guard.notify_changed(Some(format!("update_material(#{idx})")));
            Ok(text_result(format!("Updated material #{idx}.")))
        }
        "add_modifier" => {
            let mtype = args
                .get("type")
                .and_then(|v| v.as_str())
                .ok_or("Missing modifier type")?;
            let p = args.get("params").cloned().unwrap_or_else(|| json!({}));
            let kind = parse_modifier_kind(mtype, &p)?;
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(mtype)
                .to_string();
            let mut modifier = GpModifier::new(name.clone(), kind);
            modifier.influence = ModifierInfluence {
                layer_name: args
                    .get("layer_filter")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                invert_layer: false,
                material_index: args
                    .get("material_filter")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize),
                invert_material: false,
            };
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            guard.push_undo(format!("MCP add_modifier {name}"));
            let idx = guard.project.grease_pencil.modifiers.len();
            guard.project.grease_pencil.modifiers.push(modifier);
            guard.notify_changed(Some(format!("add_modifier({name})")));
            Ok(text_result(
                json!({ "modifier_index": idx, "name": name, "type": mtype }).to_string(),
            ))
        }
        "manage_modifier" => {
            let idx = args
                .get("index")
                .and_then(|v| v.as_u64())
                .ok_or("Missing index")? as usize;
            let action = args
                .get("action")
                .and_then(|v| v.as_str())
                .ok_or("Missing action")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            if idx >= guard.project.grease_pencil.modifiers.len() {
                return Err(format!("Modifier index {idx} out of range"));
            }
            guard.push_undo(format!("MCP manage_modifier {action} #{idx}"));
            match action {
                "enable" => guard.project.grease_pencil.modifiers[idx].enabled = true,
                "disable" => guard.project.grease_pencil.modifiers[idx].enabled = false,
                "remove" => {
                    guard.project.grease_pencil.modifiers.remove(idx);
                }
                other => return Err(format!("Unknown action: {other}")),
            }
            guard.notify_changed(Some(format!("manage_modifier({action} #{idx})")));
            Ok(text_result(format!("Applied '{action}' to modifier #{idx}.")))
        }
        "set_camera" => {
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            if let Some(preset) = args.get("preset").and_then(|v| v.as_str()) {
                match preset {
                    "front" => guard.camera = ViewportCamera::front(),
                    "top" => guard.camera = ViewportCamera::top(),
                    "right" => guard.camera = ViewportCamera::right(),
                    "perspective_3d" => guard.camera = ViewportCamera::perspective_3d(),
                    "frame_all" => {
                        let f = guard.project.timeline.current_frame;
                        if let Some((mn, mx)) = guard.project.grease_pencil.bounds_at(f) {
                            guard.camera.frame_bounds(mn, mx);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = parse_vec3(args.get("target")) {
                guard.camera.target = t;
            }
            if let Some(y) = args.get("yaw_deg").and_then(|v| v.as_f64()) {
                guard.camera.yaw = (y as f32).to_radians();
            }
            if let Some(p) = args.get("pitch_deg").and_then(|v| v.as_f64()) {
                guard.camera.pitch = (p as f32).to_radians().clamp(-1.56, 1.56);
            }
            if let Some(d) = args.get("distance").and_then(|v| v.as_f64()) {
                guard.camera.distance = (d as f32).clamp(0.4, 120.0);
            }
            if let Some(o) = args.get("orthographic").and_then(|v| v.as_bool()) {
                guard.camera.orthographic = o;
            }
            if let Some(g) = args.get("show_grid").and_then(|v| v.as_bool()) {
                guard.show_grid = g;
            }
            guard.notify_changed(Some("set_camera".into()));
            Ok(text_result("Updated viewport camera.".into()))
        }
        "render_viewport" => {
            let (project, mut cam, default_grid, default_frame) = {
                let guard = state.read().map_err(|_| "State lock poisoned")?;
                (
                    guard.project.clone(),
                    guard.camera.clone(),
                    guard.show_grid,
                    guard.project.timeline.current_frame,
                )
            };
            let frame = args
                .get("frame")
                .and_then(|v| v.as_i64())
                .map(|f| f as i32)
                .unwrap_or(default_frame);
            let width = args
                .get("width")
                .and_then(|v| v.as_u64())
                .unwrap_or(640)
                .clamp(64, 2048) as u32;
            let height = args
                .get("height")
                .and_then(|v| v.as_u64())
                .unwrap_or(480)
                .clamp(64, 2048) as u32;
            let show_grid = args
                .get("show_grid")
                .and_then(|v| v.as_bool())
                .unwrap_or(default_grid);
            if let Some(preset) = args.get("camera_preset").and_then(|v| v.as_str()) {
                match preset {
                    "front" => cam = ViewportCamera::front(),
                    "top" => cam = ViewportCamera::top(),
                    "right" => cam = ViewportCamera::right(),
                    "perspective_3d" => cam = ViewportCamera::perspective_3d(),
                    _ => {}
                }
            }

            let png_bytes = render_scene_png(&project, &cam, frame, width, height, show_grid)
                .map_err(|e| format!("PNG render failed: {e}"))?;

            if let Some(out_path) = args.get("output_path").and_then(|v| v.as_str()) {
                std::fs::write(out_path, &png_bytes)
                    .map_err(|e| format!("Failed writing PNG to {out_path}: {e}"))?;
            }

            let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
            Ok(json!({
                "content": [
                    {
                        "type": "image",
                        "data": b64,
                        "mimeType": "image/png"
                    },
                    {
                        "type": "text",
                        "text": format!("Rendered frame {frame} ({width}x{height}, {} bytes PNG).", png_bytes.len())
                    }
                ]
            }))
        }
        "undo_redo" => {
            let action = args
                .get("action")
                .and_then(|v| v.as_str())
                .ok_or("Missing action")?;
            let mut guard = state.write().map_err(|_| "State lock poisoned")?;
            let res = match action {
                "undo" => {
                    let mut proj = guard.project.clone();
                    let label = guard.history.undo(&mut proj);
                    if label.is_some() {
                        guard.project = proj;
                    }
                    label
                }
                "redo" => {
                    let mut proj = guard.project.clone();
                    let label = guard.history.redo(&mut proj);
                    if label.is_some() {
                        guard.project = proj;
                    }
                    label
                }
                other => return Err(format!("Unknown action: {other}")),
            };
            guard.notify_changed(Some(format!("undo_redo({action})")));
            match res {
                Some(label) => Ok(text_result(format!("Performed {action}: {label}"))),
                None => Ok(text_result(format!("Nothing to {action}."))),
            }
        }
        "save_or_export" => {
            let action = args
                .get("action")
                .and_then(|v| v.as_str())
                .ok_or("Missing action")?;
            let path_str = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path")?;
            let path = PathBuf::from(path_str);
            match action {
                "save_json" => {
                    let guard = state.read().map_err(|_| "State lock poisoned")?;
                    io::save_project_json(&guard.project, &path).map_err(|e| e.to_string())?;
                    Ok(text_result(format!("Saved project to {}", path.display())))
                }
                "load_json" => {
                    let loaded = io::load_project_json(&path).map_err(|e| e.to_string())?;
                    let mut guard = state.write().map_err(|_| "State lock poisoned")?;
                    guard.push_undo("MCP load_json");
                    guard.project = loaded;
                    guard.notify_changed(Some(format!("load_json({})", path.display())));
                    Ok(text_result(format!("Loaded project from {}", path.display())))
                }
                "export_svg" => {
                    let guard = state.read().map_err(|_| "State lock poisoned")?;
                    let frame = args
                        .get("frame")
                        .and_then(|v| v.as_i64())
                        .map(|f| f as i32)
                        .unwrap_or(guard.project.timeline.current_frame);
                    let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1024) as u32;
                    let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(768) as u32;
                    let svg = io::export_svg(&guard.project, frame, w, h);
                    std::fs::write(&path, svg).map_err(|e| e.to_string())?;
                    Ok(text_result(format!("Exported SVG to {}", path.display())))
                }
                "export_blender_py" => {
                    let guard = state.read().map_err(|_| "State lock poisoned")?;
                    let py = io::export_blender_python(&guard.project);
                    std::fs::write(&path, py).map_err(|e| e.to_string())?;
                    Ok(text_result(format!(
                        "Exported Blender 4.3+ GPv3 Python script to {}",
                        path.display()
                    )))
                }
                "export_gif" | "export_video" | "export_png_sequence" | "export_sprite_sheet" => {
                    let (project, cam, default_grid) = {
                        let guard = state.read().map_err(|_| "State lock poisoned")?;
                        (guard.project.clone(), guard.camera.clone(), guard.show_grid)
                    };
                    let default_w = if action == "export_sprite_sheet" { 256 } else { 960 };
                    let default_h = if action == "export_sprite_sheet" { 256 } else { 540 };
                    let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(default_w) as u32;
                    let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(default_h) as u32;
                    let show_grid = args
                        .get("show_grid")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false && default_grid);
                    let mut opts = AnimationExportOptions::from_project(&project, w, h, show_grid);
                    if let Some(fs) = args.get("frame_start").and_then(|v| v.as_i64()) {
                        opts.frame_start = fs as i32;
                    }
                    if let Some(fe) = args.get("frame_end").and_then(|v| v.as_i64()) {
                        opts.frame_end = fe as i32;
                    }
                    if let Some(fps) = args.get("fps").and_then(|v| v.as_f64()) {
                        opts.fps = (fps as f32).clamp(1.0, 60.0);
                    }
                    if let Some(tb) = args.get("transparent_bg").and_then(|v| v.as_bool()) {
                        opts.transparent_bg = tb;
                    }

                    match action {
                        "export_gif" => {
                            let n = export_gif(&project, &cam, &path, &opts)?;
                            Ok(text_result(format!(
                                "Exported {n}-frame Animated GIF ({}x{} @ {:.1} fps) to {}",
                                opts.width,
                                opts.height,
                                opts.fps,
                                path.display()
                            )))
                        }
                        "export_video" => {
                            let n = export_video(&project, &cam, &path, &opts)?;
                            Ok(text_result(format!(
                                "Exported {n}-frame Video ({}x{} @ {:.1} fps) to {}",
                                opts.width,
                                opts.height,
                                opts.fps,
                                path.display()
                            )))
                        }
                        "export_png_sequence" => {
                            let n = export_png_sequence(&project, &cam, &path, &opts)?;
                            Ok(text_result(format!(
                                "Exported {n} PNG frames ({}x{}) to {}",
                                opts.width,
                                opts.height,
                                path.display()
                            )))
                        }
                        "export_sprite_sheet" => {
                            let cols = args.get("columns").and_then(|v| v.as_u64()).map(|c| c as u32);
                            let (n, atlas) = export_sprite_sheet(&project, &cam, &path, &opts, cols)?;
                            Ok(text_result(format!(
                                "Exported {n}-frame Sprite Sheet to {} and atlas metadata to {}",
                                path.display(),
                                atlas.display()
                            )))
                        }
                        _ => unreachable!(),
                    }
                }
                other => Err(format!("Unknown action: {other}")),
            }
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

fn text_result(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}

fn resolve_layer(state: &StudioState, args: &Value) -> String {
    args.get("layer")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| state.project.grease_pencil.active_layer.clone())
}

fn resolve_frame(state: &StudioState, args: &Value) -> i32 {
    args.get("frame")
        .and_then(|v| v.as_i64())
        .map(|f| f as i32)
        .unwrap_or(state.project.timeline.current_frame)
}

fn parse_stroke_from_args(args: &Value, default_mat: usize) -> Result<Stroke, String> {
    let raw_pts = args
        .get("points")
        .and_then(|v| v.as_array())
        .ok_or("Missing points array")?;
    if raw_pts.is_empty() {
        return Err("points array cannot be empty".into());
    }
    let default_radius = args
        .get("radius")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.03) as f32;
    let default_opacity = args
        .get("opacity")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as f32;
    let default_vc = parse_f32_4(args.get("vertex_color")).unwrap_or([0.0, 0.0, 0.0, 0.0]);

    let mut points = Vec::with_capacity(raw_pts.len());
    for item in raw_pts {
        if let Some(arr) = item.as_array() {
            let x = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let z = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            points.push(
                StrokePoint::new(x, y, z, default_radius)
                    .with_opacity(default_opacity)
                    .with_color(default_vc),
            );
        } else if let Some(obj) = item.as_object() {
            let pos = parse_f32_3(obj.get("position")).ok_or("Point object missing position [x,y,z]")?;
            let r = obj
                .get("radius")
                .and_then(|v| v.as_f64())
                .map(|v| v as f32)
                .unwrap_or(default_radius);
            let op = obj
                .get("opacity")
                .and_then(|v| v.as_f64())
                .map(|v| v as f32)
                .unwrap_or(default_opacity);
            let vc = parse_f32_4(obj.get("vertex_color")).unwrap_or(default_vc);
            points.push(
                StrokePoint::new(pos[0], pos[1], pos[2], r)
                    .with_opacity(op)
                    .with_color(vc),
            );
        } else {
            return Err("Invalid point entry; expected [x,y,z] or {position:[x,y,z], ...}".into());
        }
    }

    let mat_idx = args
        .get("material_index")
        .and_then(|v| v.as_u64())
        .map(|m| m as usize)
        .unwrap_or(default_mat);

    let mut stroke = Stroke::new(points, mat_idx);
    if let Some(c) = args.get("cyclic").and_then(|v| v.as_bool()) {
        stroke.cyclic = c;
    }
    if let Some(h) = args.get("hardness").and_then(|v| v.as_f64()) {
        stroke.hardness = (h as f32).clamp(0.0, 1.0);
    }
    if let Some(ct) = args.get("curve_type").and_then(|v| v.as_str()) {
        stroke.curve_type = match ct {
            "catmull_rom" => CurveType::CatmullRom,
            "bezier" => CurveType::Bezier,
            _ => CurveType::Poly,
        };
    }
    if let Some(res) = args.get("resolution").and_then(|v| v.as_u64()) {
        stroke.resolution = (res as u32).clamp(2, 32);
    }
    if let Some(cap) = args.get("start_cap").and_then(|v| v.as_str()) {
        stroke.start_cap = if cap == "flat" { StrokeCapType::Flat } else { StrokeCapType::Round };
    }
    if let Some(cap) = args.get("end_cap").and_then(|v| v.as_str()) {
        stroke.end_cap = if cap == "flat" { StrokeCapType::Flat } else { StrokeCapType::Round };
    }
    if let Some(fc) = parse_f32_4(args.get("fill_color")) {
        stroke.fill_color = fc;
    }
    if let Some(fo) = args.get("fill_opacity").and_then(|v| v.as_f64()) {
        stroke.fill_opacity = (fo as f32).clamp(0.0, 1.0);
    }
    Ok(stroke)
}

fn parse_modifier_kind(mtype: &str, p: &Value) -> Result<GpModifierKind, String> {
    let f = |k: &str, def: f32| p.get(k).and_then(|v| v.as_f64()).map(|x| x as f32).unwrap_or(def);
    let b = |k: &str, def: bool| p.get(k).and_then(|v| v.as_bool()).unwrap_or(def);
    let i = |k: &str, def: i32| p.get(k).and_then(|v| v.as_i64()).map(|x| x as i32).unwrap_or(def);
    let u = |k: &str, def: u32| p.get(k).and_then(|v| v.as_u64()).map(|x| x as u32).unwrap_or(def);

    Ok(match mtype {
        "noise" => GpModifierKind::Noise {
            position: f("position", 0.5),
            thickness: f("thickness", 0.0),
            strength: f("strength", 0.0),
            noise_scale: f("noise_scale", 1.0),
            seed: i("seed", 1),
            randomize_per_frame: b("randomize_per_frame", true),
            step: i("step", 4),
        },
        "smooth" => GpModifierKind::Smooth {
            factor: f("factor", 0.5),
            iterations: u("iterations", 2),
            smooth_position: b("smooth_position", true),
            smooth_thickness: b("smooth_thickness", false),
            smooth_opacity: b("smooth_opacity", false),
        },
        "subdivide" => GpModifierKind::Subdivide {
            level: u("level", 1),
            simple: b("simple", false),
        },
        "thickness" => GpModifierKind::Thickness {
            factor: f("factor", 1.5),
            normalize: b("normalize", false),
            normalized_radius: f("normalized_radius", 0.03),
        },
        "opacity" => GpModifierKind::Opacity {
            factor: f("factor", 0.75),
            replace: b("replace", false),
        },
        "tint" => GpModifierKind::Tint {
            color: parse_f32_3(p.get("color")).unwrap_or([0.9, 0.3, 0.2]),
            factor: f("factor", 0.5),
            affect_stroke: b("affect_stroke", true),
            affect_fill: b("affect_fill", true),
        },
        "color" => GpModifierKind::Color {
            hue: f("hue", 0.0),
            saturation: f("saturation", 1.0),
            value: f("value", 1.0),
        },
        "offset" => GpModifierKind::Offset {
            location: parse_f32_3(p.get("location")).unwrap_or([0.0, 0.0, 0.0]),
            rotation: parse_f32_3(p.get("rotation")).unwrap_or([0.0, 0.0, 0.0]),
            scale: parse_f32_3(p.get("scale")).unwrap_or([1.0, 1.0, 1.0]),
            random_offset: parse_f32_3(p.get("random_offset")).unwrap_or([0.0, 0.0, 0.0]),
            seed: i("seed", 1),
        },
        "mirror" => GpModifierKind::Mirror {
            x: b("x", true),
            y: b("y", false),
            z: b("z", false),
            pivot: parse_f32_3(p.get("pivot")).unwrap_or([0.0, 0.0, 0.0]),
        },
        "array" => GpModifierKind::Array {
            count: u("count", 3),
            constant_offset: parse_f32_3(p.get("constant_offset")).unwrap_or([1.0, 0.0, 0.0]),
            relative_offset: parse_f32_3(p.get("relative_offset")).unwrap_or([0.0, 0.0, 0.0]),
            rotation: parse_f32_3(p.get("rotation")).unwrap_or([0.0, 0.0, 0.0]),
            scale: parse_f32_3(p.get("scale")).unwrap_or([1.0, 1.0, 1.0]),
        },
        "build" => GpModifierKind::Build {
            mode: if p.get("mode").and_then(|v| v.as_str()) == Some("concurrent") {
                BuildMode::Concurrent
            } else {
                BuildMode::Sequential
            },
            transition: match p.get("transition").and_then(|v| v.as_str()) {
                Some("shrink") => BuildTransition::Shrink,
                Some("vanish") => BuildTransition::Vanish,
                _ => BuildTransition::Grow,
            },
            start_delay: f("start_delay", 0.0),
            length: f("length", 30.0),
            use_percentage: b("use_percentage", false),
            percentage: f("percentage", 1.0),
        },
        "simplify" => GpModifierKind::Simplify {
            epsilon: f("epsilon", 0.02),
        },
        "dash" => GpModifierKind::Dash {
            dash_length: u("dash_length", 4) as usize,
            gap_length: u("gap_length", 2) as usize,
            offset: u("offset", 0) as usize,
        },
        "outline" => GpModifierKind::Outline {
            thickness_offset: f("thickness_offset", 0.02),
            material_index: p.get("material_index").and_then(|v| v.as_u64()).map(|n| n as usize),
        },
        "time_offset" => GpModifierKind::TimeOffset {
            offset: i("offset", 0),
            scale: f("scale", 1.0),
            loop_frames: b("loop_frames", true),
            frame_start: i("frame_start", 1),
            frame_end: i("frame_end", 60),
            reverse: b("reverse", false),
        },
        other => return Err(format!("Unknown modifier type: {other}")),
    })
}

fn parse_blend_mode(s: &str) -> LayerBlendMode {
    match s {
        "hard_light" => LayerBlendMode::HardLight,
        "add" => LayerBlendMode::Add,
        "subtract" => LayerBlendMode::Subtract,
        "multiply" => LayerBlendMode::Multiply,
        "divide" => LayerBlendMode::Divide,
        _ => LayerBlendMode::Regular,
    }
}

fn parse_keyframe_type(s: &str) -> KeyframeType {
    match s {
        "breakdown" => KeyframeType::Breakdown,
        "moving_hold" => KeyframeType::MovingHold,
        "extreme" => KeyframeType::Extreme,
        "jitter" => KeyframeType::Jitter,
        _ => KeyframeType::Keyframe,
    }
}

fn parse_stroke_mode(s: &str) -> StrokeRenderMode {
    match s {
        "dot" => StrokeRenderMode::Dot,
        "square" => StrokeRenderMode::Square,
        _ => StrokeRenderMode::Line,
    }
}

fn parse_plane(s: &str) -> DrawingPlane {
    match s {
        "top_xy" => DrawingPlane::TopXY,
        "side_yz" => DrawingPlane::SideYZ,
        _ => DrawingPlane::FrontXZ,
    }
}

fn parse_f32_3(val: Option<&Value>) -> Option<[f32; 3]> {
    let arr = val?.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    Some([
        arr[0].as_f64()? as f32,
        arr[1].as_f64()? as f32,
        arr[2].as_f64()? as f32,
    ])
}

fn parse_f32_4(val: Option<&Value>) -> Option<[f32; 4]> {
    let arr = val?.as_array()?;
    if arr.len() != 4 {
        return None;
    }
    Some([
        arr[0].as_f64()? as f32,
        arr[1].as_f64()? as f32,
        arr[2].as_f64()? as f32,
        arr[3].as_f64()? as f32,
    ])
}

fn parse_vec3(val: Option<&Value>) -> Option<Vec3> {
    parse_f32_3(val).map(Vec3::from_array)
}

// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Model Context Protocol (MCP 2025-03-26) JSON-RPC 2.0 wire types and dispatcher.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::state::SharedStudioState;
use crate::tools;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "rust-grease-pencil";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl JsonRpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// Handle a single MCP JSON-RPC request. Returns `None` for notifications (no `id`).
pub fn handle_jsonrpc_request(
    req: JsonRpcRequest,
    state: &SharedStudioState,
) -> Option<JsonRpcResponse> {
    // Notifications have no `id` and expect no JSON-RPC response body.
    let id = req.id?;

    let resp = match req.method.as_str() {
        "initialize" => JsonRpcResponse::ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": {
                    "name": SERVER_NAME,
                    "version": SERVER_VERSION
                },
                "instructions": "Standalone Rust Grease Pencil v3 studio. Use `get_scene_info` to inspect layers/frames/materials, `draw_stroke` / `draw_primitive` / `draw_strokes_batch` to draw in 3D/2D space, `insert_keyframe` / `duplicate_keyframe` / `set_frame` to animate, `add_modifier` for non-destructive GPv3 modifiers, and `render_viewport` to visually inspect your artwork as a PNG image."
            }),
        ),
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tools::tool_definitions() })),
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match tools::call_tool(name, args, state) {
                Ok(tool_result) => JsonRpcResponse::ok(id, tool_result),
                Err(msg) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": format!("Error: {msg}") }],
                        "isError": true
                    }),
                ),
            }
        }
        "resources/list" => JsonRpcResponse::ok(
            id,
            json!({
                "resources": [
                    {
                        "uri": "greasepencil://scene/summary",
                        "name": "Grease Pencil Scene Summary",
                        "description": "Current Grease Pencil layers, keyframes, materials, modifiers, and camera state",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "greasepencil://scene/json",
                        "name": "Full Grease Pencil Project JSON",
                        "description": "Complete serialized .gpencil.json project state",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "greasepencil://frame/current/svg",
                        "name": "Current Frame SVG",
                        "description": "SVG export of the currently active frame",
                        "mimeType": "image/svg+xml"
                    }
                ]
            }),
        ),
        "resources/read" => {
            let uri = req
                .params
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match read_resource(uri, state) {
                Ok((mime, text)) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": mime,
                            "text": text
                        }]
                    }),
                ),
                Err(e) => JsonRpcResponse::err(id, -32602, e),
            }
        }
        "prompts/list" => JsonRpcResponse::ok(
            id,
            json!({
                "prompts": [
                    {
                        "name": "animate_bouncing_ball",
                        "description": "Guide the LLM to create a 12-frame squash-and-stretch bouncing ball Grease Pencil animation with onion skinning",
                        "arguments": []
                    },
                    {
                        "name": "draw_3d_diorama",
                        "description": "Guide the LLM to sketch a multi-plane 3D Grease Pencil illustration across layered depths",
                        "arguments": [
                            { "name": "subject", "description": "Subject to illustrate in 3D", "required": false }
                        ]
                    }
                ]
            }),
        ),
        "prompts/get" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let subject = req
                .params
                .get("arguments")
                .and_then(|a| a.get("subject"))
                .and_then(|s| s.as_str())
                .unwrap_or("a cozy campfire under stars");
            let text = match name {
                "animate_bouncing_ball" => {
                    "Create a 12-frame 2D Grease Pencil bouncing ball animation:\n\
                     1. Call `set_frame` with frame_start=1, frame_end=12, fps=12.\n\
                     2. Ensure 'Fills' and 'Lines' layers exist, enable onion skinning via `configure_onion_skinning`.\n\
                     3. Draw a ground line on a 'Background' layer at frame 1.\n\
                     4. Across frames 1..=12 on 'Lines', insert keyframes and draw an ellipse whose vertical position follows a parabolic arc with squash at contact (frame 6-7) and stretch during descent/ascent.\n\
                     5. Call `render_viewport` at frames 1, 6, and 10 to inspect the animation."
                        .to_string()
                }
                "draw_3d_diorama" => {
                    format!(
                        "Create a multi-depth 3D Grease Pencil diorama of {subject}:\n\
                         1. Create separate layers for Background (Y=+1.5), Midground (Y=0.0), and Foreground (Y=-1.2) using `create_layer` and `update_layer` translation.\n\
                         2. Create custom stroke & fill materials with `add_material`.\n\
                         3. Draw rich strokes and primitives on each layer.\n\
                         4. Orbit the camera to `perspective_3d` with `set_camera` and call `render_viewport` to verify depth separation."
                    )
                }
                _ => return Some(JsonRpcResponse::err(id, -32602, format!("Unknown prompt: {name}"))),
            };
            JsonRpcResponse::ok(
                id,
                json!({
                    "messages": [{
                        "role": "user",
                        "content": { "type": "text", "text": text }
                    }]
                }),
            )
        }
        other => JsonRpcResponse::err(id, -32601, format!("Method not found: {other}")),
    };

    Some(resp)
}

fn read_resource(uri: &str, state: &SharedStudioState) -> Result<(&'static str, String), String> {
    let guard = state.read().map_err(|_| "State lock poisoned".to_string())?;
    match uri {
        "greasepencil://scene/summary" => {
            let summary = tools::build_scene_summary(&guard);
            Ok((
                "application/json",
                serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?,
            ))
        }
        "greasepencil://scene/json" => Ok((
            "application/json",
            serde_json::to_string_pretty(&guard.project).map_err(|e| e.to_string())?,
        )),
        "greasepencil://frame/current/svg" => {
            let svg = gp_core::io::export_svg(
                &guard.project,
                guard.project.timeline.current_frame,
                1024,
                768,
            );
            Ok(("image/svg+xml", svg))
        }
        _ => Err(format!("Unknown resource URI: {uri}")),
    }
}

// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

#![recursion_limit = "256"]
//! `gp-mcp`: Model Context Protocol server (Streamable HTTP + Stdio) for RustGreasePencil.

pub mod http;
pub mod protocol;
pub mod state;
pub mod stdio;
pub mod tools;

pub use http::{build_mcp_router, serve_http};
pub use protocol::{handle_jsonrpc_request, JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION};
pub use state::{SharedStudioState, StudioState};
pub use stdio::run_stdio_server;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};
    use serde_json::json;
    use super::*;

    fn rpc(method: &str, params: serde_json::Value) -> JsonRpcRequest {
        JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: method.to_string(),
            params,
        }
    }

    #[test]
    fn test_mcp_initialize_draw_and_render_viewport() {
        let state: SharedStudioState = Arc::new(RwLock::new(StudioState::new()));

        let init = handle_jsonrpc_request(rpc("initialize", json!({})), &state).unwrap();
        assert!(init.error.is_none());
        assert_eq!(
            init.result.as_ref().unwrap()["serverInfo"]["name"],
            "rust-grease-pencil"
        );

        let list = handle_jsonrpc_request(rpc("tools/list", json!({})), &state).unwrap();
        let tools = list.result.as_ref().unwrap()["tools"].as_array().unwrap();
        assert!(tools.len() >= 25);

        let draw = handle_jsonrpc_request(
            rpc(
                "tools/call",
                json!({
                    "name": "draw_primitive",
                    "arguments": {
                        "primitive": "star",
                        "center": [0.0, 0.0, 0.0],
                        "outer_radius": 1.6,
                        "inner_radius": 0.7,
                        "sides": 5,
                        "material_index": 4
                    }
                }),
            ),
            &state,
        )
        .unwrap();
        assert!(draw.error.is_none());

        let render = handle_jsonrpc_request(
            rpc(
                "tools/call",
                json!({
                    "name": "render_viewport",
                    "arguments": { "width": 256, "height": 192 }
                }),
            ),
            &state,
        )
        .unwrap();
        let content = render.result.as_ref().unwrap()["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], "image/png");
        assert!(content[0]["data"].as_str().unwrap().len() > 200);
    }

    #[tokio::test]
    async fn test_streamable_http_mcp_endpoint_end_to_end() {
        use axum::body::{to_bytes, Body};
        use axum::http::{Method, Request, StatusCode};

        let state: SharedStudioState = Arc::new(RwLock::new(StudioState::new()));
        let mut app = build_mcp_router(Arc::clone(&state));

        let body = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 42,
            "method": "tools/call",
            "params": {
                "name": "draw_primitive",
                "arguments": {
                    "primitive": "circle",
                    "center": [0.0, 0.0, 0.0],
                    "rx": 1.2,
                    "material_index": 4
                }
            }
        }))
        .unwrap();

        let req = Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap();

        // Invoke Axum router directly via tower_service::Service (works offline & in sandboxes)
        std::future::poll_fn(|cx| {
            <axum::Router as tower_service::Service<Request<Body>>>::poll_ready(&mut app, cx)
        })
        .await
        .unwrap();

        let response = <axum::Router as tower_service::Service<Request<Body>>>::call(&mut app, req)
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().contains_key("mcp-session-id"));

        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(text.contains("\"id\":42"));
        assert!(text.contains("stroke_indices"));

        // Verify live studio state was mutated immediately
        let guard = state.read().unwrap();
        assert_eq!(guard.mcp_call_count, 1);
        assert_eq!(
            guard.project.grease_pencil.evaluate(1).layers.last().unwrap().drawing.strokes.len(),
            1
        );
    }
}

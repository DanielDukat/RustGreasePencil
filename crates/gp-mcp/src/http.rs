// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Streamable HTTP MCP transport (MCP 2025-03-26) hosted locally alongside the desktop GUI
//! so LLMs can draw, animate, and inspect Grease Pencil scenes live in real time.

use std::net::SocketAddr;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

use crate::protocol::{handle_jsonrpc_request, JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION};
use crate::state::SharedStudioState;

#[derive(Clone)]
struct HttpAppState {
    studio: SharedStudioState,
}

/// Build the Axum router implementing MCP Streamable HTTP at `/mcp` plus `/health`.
pub fn build_mcp_router(studio: SharedStudioState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers(Any);

    Router::new()
        .route("/health", get(health_handler))
        .route("/mcp", post(mcp_post_handler).get(mcp_get_handler).delete(mcp_delete_handler))
        .layer(cors)
        .with_state(HttpAppState { studio })
}

/// Start the Streamable HTTP MCP server on `addr` (e.g. `127.0.0.1:3847`).
pub async fn serve_http(studio: SharedStudioState, addr: SocketAddr) -> std::io::Result<()> {
    let router = build_mcp_router(studio);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("MCP Streamable HTTP server listening on http://{addr}/mcp");
    axum::serve(listener, router).await
}

async fn health_handler(State(app): State<HttpAppState>) -> Json<Value> {
    let (rev, calls, last) = match app.studio.read() {
        Ok(g) => (g.revision, g.mcp_call_count, g.last_mcp_activity.clone()),
        Err(_) => (0, 0, None),
    };
    Json(json!({
        "status": "ok",
        "server": SERVER_NAME,
        "version": SERVER_VERSION,
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "revision": rev,
        "mcpCalls": calls,
        "lastActivity": last
    }))
}

async fn mcp_post_handler(
    State(app): State<HttpAppState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let session_id = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let parsed: Result<Value, _> = serde_json::from_str(&body);
    let Ok(val) = parsed else {
        let err = JsonRpcResponse::err(Value::Null, -32700, "Invalid JSON payload");
        return json_with_session(StatusCode::BAD_REQUEST, &session_id, json!(err));
    };

    // Support both single JSON-RPC object and JSON-RPC batch arrays
    if let Some(batch) = val.as_array() {
        let mut responses = Vec::new();
        for item in batch {
            match serde_json::from_value::<JsonRpcRequest>(item.clone()) {
                Ok(req) => {
                    if let Some(resp) = handle_jsonrpc_request(req, &app.studio) {
                        responses.push(serde_json::to_value(resp).unwrap_or(Value::Null));
                    }
                }
                Err(e) => {
                    let err = JsonRpcResponse::err(Value::Null, -32600, format!("Invalid request: {e}"));
                    responses.push(serde_json::to_value(err).unwrap_or(Value::Null));
                }
            }
        }
        if responses.is_empty() {
            return empty_with_session(StatusCode::ACCEPTED, &session_id);
        }
        return json_with_session(StatusCode::OK, &session_id, Value::Array(responses));
    }

    match serde_json::from_value::<JsonRpcRequest>(val) {
        Ok(req) => match handle_jsonrpc_request(req, &app.studio) {
            Some(resp) => json_with_session(
                StatusCode::OK,
                &session_id,
                serde_json::to_value(resp).unwrap_or(Value::Null),
            ),
            None => empty_with_session(StatusCode::ACCEPTED, &session_id),
        },
        Err(e) => {
            let err = JsonRpcResponse::err(Value::Null, -32600, format!("Invalid request: {e}"));
            json_with_session(StatusCode::BAD_REQUEST, &session_id, json!(err))
        }
    }
}

async fn mcp_get_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "server": SERVER_NAME,
            "version": SERVER_VERSION,
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "transport": "streamable-http",
            "endpoint": "/mcp"
        })),
    )
}

async fn mcp_delete_handler() -> StatusCode {
    StatusCode::NO_CONTENT
}

fn json_with_session(status: StatusCode, session_id: &str, payload: Value) -> Response {
    let mut resp = (status, Json(payload)).into_response();
    if let Ok(hv) = HeaderValue::from_str(session_id) {
        resp.headers_mut().insert("mcp-session-id", hv);
    }
    resp
}

fn empty_with_session(status: StatusCode, session_id: &str) -> Response {
    let mut resp = status.into_response();
    if let Ok(hv) = HeaderValue::from_str(session_id) {
        resp.headers_mut().insert("mcp-session-id", hv);
    }
    resp
}

// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Stdio JSON-RPC 2.0 transport for MCP clients (Claude Desktop, Antigravity, Cursor, CLI).

use std::io::{self, BufRead, Write};

use crate::protocol::{handle_jsonrpc_request, JsonRpcRequest, JsonRpcResponse};
use crate::state::SharedStudioState;

/// Run a synchronous newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout.
/// All logging MUST go to stderr so stdout carries pure JSON-RPC frames.
pub fn run_stdio_server(state: SharedStudioState) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response_opt = match serde_json::from_str::<JsonRpcRequest>(trimmed) {
            Ok(req) => handle_jsonrpc_request(req, &state),
            Err(e) => Some(JsonRpcResponse::err(
                serde_json::Value::Null,
                -32700,
                format!("Parse error: {e}"),
            )),
        };

        if let Some(resp) = response_opt {
            let serialized = serde_json::to_string(&resp).unwrap_or_default();
            writeln!(out, "{serialized}")?;
            out.flush()?;
        }
    }

    Ok(())
}

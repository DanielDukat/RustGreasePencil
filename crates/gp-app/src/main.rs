// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Standalone Rust Grease Pencil v3 Studio + Integrated MCP Server.
//!
//! Run modes:
//!   rust-grease-pencil                 -> Launches native wgpu/egui desktop GUI + live HTTP MCP on 127.0.0.1:3847
//!   rust-grease-pencil --mcp           -> Runs headless stdio JSON-RPC 2.0 MCP server (for Claude Desktop / Antigravity / Cursor)
//!   rust-grease-pencil --port 4000     -> Custom Streamable HTTP MCP port
//!   rust-grease-pencil --open file.json

mod ui;
mod viewport;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use clap::Parser;
use gp_mcp::{run_stdio_server, serve_http, SharedStudioState, StudioState};

use crate::ui::GreasePencilApp;

#[derive(Debug, Parser)]
#[command(
    name = "rust-grease-pencil",
    version,
    about = "Standalone Rust Grease Pencil v3 Studio extracted from Blender with an MCP server for LLMs",
    after_help = "License: GNU GPL v3.0 or later (source files GPL-2.0-or-later), matching Blender. See LICENSE and COPYING."
)]
struct Cli {
    /// Run as a headless stdio MCP server (JSON-RPC 2.0 over stdin/stdout)
    #[arg(long)]
    mcp: bool,

    /// Host address for the live Streamable HTTP MCP server in GUI mode
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Port for the live Streamable HTTP MCP server in GUI mode
    #[arg(long, default_value_t = 3847)]
    port: u16,

    /// Disable the embedded HTTP MCP server in GUI mode
    #[arg(long)]
    no_http: bool,

    /// Open a `.gpencil.json` project on startup
    #[arg(long)]
    open: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Always direct logs to stderr so stdout stays 100% clean for `--mcp` stdio mode.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let mut initial = StudioState::new();
    if let Some(ref path) = cli.open {
        match gp_core::io::load_project_json(path) {
            Ok(proj) => {
                tracing::info!("Loaded project from {}", path.display());
                initial.project = proj;
            }
            Err(e) => {
                tracing::error!("Failed to open {}: {e}", path.display());
            }
        }
    }
    let studio: SharedStudioState = Arc::new(RwLock::new(initial));

    // Mode 1: Headless Stdio MCP server
    if cli.mcp {
        tracing::info!("Starting RustGreasePencil in headless stdio MCP mode");
        run_stdio_server(studio)?;
        return Ok(());
    }

    // Mode 2: Native Desktop GUI + live Streamable HTTP MCP server
    let mcp_url = if !cli.no_http {
        let addr: SocketAddr = format!("{}:{}", cli.host, cli.port).parse()?;
        let url = format!("http://{addr}/mcp");
        let studio_bg = Arc::clone(&studio);
        std::thread::Builder::new()
            .name("gp-mcp-http".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("Failed to start Tokio runtime for MCP HTTP server");
                if let Err(e) = rt.block_on(serve_http(studio_bg, addr)) {
                    tracing::error!("MCP HTTP server failed on {addr}: {e}");
                }
            })?;
        Some(url)
    } else {
        None
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustGreasePencil — Standalone GPv3 Studio + MCP")
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([900.0, 600.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "RustGreasePencil",
        native_options,
        Box::new(move |cc| Ok(Box::new(GreasePencilApp::new(cc, studio, mcp_url)))),
    )
    .map_err(|e| format!("GUI startup failed: {e}"))?;

    Ok(())
}

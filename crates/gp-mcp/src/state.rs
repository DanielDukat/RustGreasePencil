// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Shared state bridge between the native GUI and the embedded MCP server.

use std::sync::{Arc, RwLock};

use gp_core::{GpProject, UndoHistory};
use gp_render::ViewportCamera;

/// Thread-safe studio state shared between the GUI thread and the MCP server (HTTP or stdio).
pub struct StudioState {
    pub project: GpProject,
    pub camera: ViewportCamera,
    pub history: UndoHistory,
    pub show_grid: bool,
    pub revision: u64,
    pub last_mcp_activity: Option<String>,
    pub mcp_call_count: u64,
    repaint_cb: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for StudioState {
    fn default() -> Self {
        Self::new()
    }
}

impl StudioState {
    pub fn new() -> Self {
        Self {
            project: GpProject::default(),
            camera: ViewportCamera::front(),
            history: UndoHistory::default(),
            show_grid: true,
            revision: 0,
            last_mcp_activity: None,
            mcp_call_count: 0,
            repaint_cb: None,
        }
    }

    /// Attach a callback invoked whenever MCP mutates the scene so `eframe` repaints live.
    pub fn set_repaint_callback(&mut self, cb: Arc<dyn Fn() + Send + Sync>) {
        self.repaint_cb = Some(cb);
    }

    pub fn push_undo(&mut self, label: impl Into<String>) {
        self.history.push(label, self.project.clone());
    }

    pub fn notify_changed(&mut self, mcp_note: Option<String>) {
        self.revision = self.revision.wrapping_add(1);
        if let Some(note) = mcp_note {
            self.mcp_call_count += 1;
            self.last_mcp_activity = Some(note);
        }
        if let Some(cb) = &self.repaint_cb {
            cb();
        }
    }
}

pub type SharedStudioState = Arc<RwLock<StudioState>>;

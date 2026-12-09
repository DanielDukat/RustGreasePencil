// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Blender-inspired Grease Pencil Studio UI: Top Header, Tool Shelf, Properties Inspector
//! (Layers, Materials, Modifiers, Onion Skin, MCP), and Bottom Dope Sheet Timeline.

use std::time::Instant;

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use glam::Vec3;
use gp_core::{
    io, primitives, BuildMode, BuildTransition, CurveType, DrawingPlane, GpMaterial, GpModifier,
    GpModifierKind, KeyframeType, LayerBlendMode, LayerTransformKey, OnionSkinningMode,
    StrokeRenderMode, TransformInterpolation,
};
use gp_mcp::SharedStudioState;
use gp_render::{
    export_gif, export_png_sequence, export_sprite_sheet, export_video, render_scene_png,
    AnimationExportOptions, ViewportCamera,
};

use crate::viewport::{
    selected_strokes_centroid, show_viewport, ActiveTool, SelectTarget, SelectTransformMode,
    ViewportInteraction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Layers,
    Materials,
    Modifiers,
    OnionSkin,
    Mcp,
}

#[derive(Debug, Clone)]
pub struct CopiedKey {
    pub layer_name: String,
    pub frame_offset: i32,
    pub drawing: Option<(gp_core::Drawing, KeyframeType)>,
    pub is_end_frame: bool,
    pub transform_key: Option<LayerTransformKey>,
}

/// Top-level `eframe::App` for RustGreasePencil Studio.
pub struct GreasePencilApp {
    pub studio: SharedStudioState,
    pub interaction: ViewportInteraction,
    pub inspector_tab: InspectorTab,
    pub mcp_endpoint_url: Option<String>,
    pub playing: bool,
    pub last_tick: Instant,
    pub frame_accum: f32,
    pub new_layer_name: String,
    pub new_material_name: String,
    pub status_message: String,
    pub current_file_path: Option<std::path::PathBuf>,
    pub show_export_dialog: bool,
    pub export_width: u32,
    pub export_height: u32,
    pub export_show_grid: bool,
    pub export_transparent_bg: bool,
    pub export_sheet_columns: u32,
    pub material_filter: String,
    pub rename_layer_buf: String,
    pub rename_layer_target: String,
    pub selected_keys: Vec<(String, i32)>,
    pub copied_keys: Vec<CopiedKey>,
    pub dragging_keys_last_frame: Option<i32>,
    pub show_credits_dialog: bool,
    pub show_about_dialog: bool,
}

impl GreasePencilApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        studio: SharedStudioState,
        mcp_endpoint_url: Option<String>,
    ) -> Self {
        // Initialize our custom wgpu Grease Pencil renderer in egui_wgpu CallbackResources
        if let Some(render_state) = &cc.wgpu_render_state {
            let renderer =
                gp_render::GpWgpuRenderer::new(&render_state.device, render_state.target_format);
            render_state
                .renderer
                .write()
                .callback_resources
                .insert(renderer);
        }

        // Wire live repaint callback so MCP calls immediately refresh the GUI viewport
        let ctx = cc.egui_ctx.clone();
        if let Ok(mut g) = studio.write() {
            g.set_repaint_callback(std::sync::Arc::new(move || {
                ctx.request_repaint();
            }));
        }

        // Apply clean Blender-inspired dark studio theme
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(36, 38, 43);
        visuals.window_fill = Color32::from_rgb(42, 44, 50);
        visuals.extreme_bg_color = Color32::from_rgb(26, 28, 32);
        visuals.selection.bg_fill = Color32::from_rgb(66, 114, 184);
        cc.egui_ctx.set_visuals(visuals);

        Self {
            studio,
            interaction: ViewportInteraction::default(),
            inspector_tab: InspectorTab::Layers,
            mcp_endpoint_url,
            playing: false,
            last_tick: Instant::now(),
            frame_accum: 0.0,
            new_layer_name: "Sketch".to_string(),
            new_material_name: "Custom Ink".to_string(),
            status_message: "Ready — Draw with Left Mouse, Orbit with Middle/Alt+Left, Pan with Right Drag".to_string(),
            current_file_path: None,
            show_export_dialog: false,
            export_width: 960,
            export_height: 540,
            export_show_grid: false,
            export_transparent_bg: false,
            export_sheet_columns: 8,
            material_filter: String::new(),
            rename_layer_buf: String::new(),
            rename_layer_target: String::new(),
            selected_keys: Vec::new(),
            copied_keys: Vec::new(),
            dragging_keys_last_frame: None,
            show_credits_dialog: false,
            show_about_dialog: false,
        }
    }

    fn copy_timeline_keys(&mut self) {
        let g = self.studio.read().unwrap();
        let gp = &g.project.grease_pencil;
        let cur_frame = g.project.timeline.current_frame;
        let active_layer = gp.active_layer.clone();

        // Copy selected Dope Sheet keys if any; otherwise copy whatever key(s) sit at current_frame on active_layer.
        let targets: Vec<(String, i32)> = if !self.selected_keys.is_empty() {
            self.selected_keys.clone()
        } else {
            vec![(active_layer, cur_frame)]
        };

        let min_frame = targets.iter().map(|(_, f)| *f).min().unwrap_or(cur_frame);
        let mut copied = Vec::new();
        for (lname, f) in targets {
            let Ok(layer) = gp.layer(&lname) else {
                continue;
            };
            let (drawing, is_end) = match layer.frames.get(&f) {
                Some(fr) if fr.is_end() => (None, true),
                Some(fr) => {
                    let d = usize::try_from(fr.drawing_index)
                        .ok()
                        .and_then(|di| gp.drawings.get(di))
                        .cloned();
                    (d.map(|dr| (dr, fr.keyframe_type)), false)
                }
                None => (None, false),
            };
            let xform = layer.transform_keys.get(&f).copied();
            if drawing.is_some() || is_end || xform.is_some() {
                copied.push(CopiedKey {
                    layer_name: lname,
                    frame_offset: f - min_frame,
                    drawing,
                    is_end_frame: is_end,
                    transform_key: xform,
                });
            }
        }

        if copied.is_empty() {
            self.status_message = format!("No keyframe at frame {cur_frame} to copy (click a key diamond or move playhead onto a key)");
        } else {
            let n = copied.len();
            self.copied_keys = copied;
            self.status_message = format!("Copied {n} keyframe(s) — scrub to target frame and press Ctrl+V to paste");
        }
    }

    fn paste_timeline_keys(&mut self) {
        if self.copied_keys.is_empty() {
            self.status_message = "Clipboard empty — press Ctrl+C on a keyframe first".into();
            return;
        }
        // If all copied keys come from one layer, paste onto the currently active layer (super intuitive!).
        // If copied across multiple layers, paste each back onto its own layer.
        let first_layer = self.copied_keys[0].layer_name.clone();
        let single_layer = self.copied_keys.iter().all(|k| k.layer_name == first_layer);

        if let Ok(mut g) = self.studio.write() {
            let cur_frame = g.project.timeline.current_frame;
            let active_layer = g.project.grease_pencil.active_layer.clone();
            g.push_undo(format!("Paste {} keyframe(s)", self.copied_keys.len()));

            let mut pasted_keys = Vec::new();
            let mut pasted_count = 0usize;
            for item in &self.copied_keys {
                let target_layer = if single_layer {
                    active_layer.clone()
                } else {
                    item.layer_name.clone()
                };
                let dst_frame = cur_frame + item.frame_offset;
                if g.project.grease_pencil.layer(&target_layer).map(|l| l.locked).unwrap_or(true) {
                    continue;
                }
                if item.is_end_frame {
                    let _ = g.project.grease_pencil.insert_end_frame(&target_layer, dst_frame);
                } else if let Some((ref drawing, ktype)) = item.drawing {
                    if let Ok(d_idx) = g.project.grease_pencil.insert_frame(&target_layer, dst_frame, ktype) {
                        g.project.grease_pencil.drawings[d_idx] = drawing.clone();
                    }
                }
                if let Some(xf) = item.transform_key {
                    let _ = g.project.grease_pencil.insert_layer_transform_key(&target_layer, dst_frame, xf);
                }
                if dst_frame > g.project.timeline.frame_end {
                    g.project.timeline.frame_end = dst_frame;
                }
                pasted_keys.push((target_layer, dst_frame));
                pasted_count += 1;
            }
            self.selected_keys = pasted_keys;
            self.status_message = format!("Pasted {pasted_count} keyframe(s) at frame {cur_frame}");
            g.notify_changed(None);
        }
    }

    fn delete_timeline_keys(&mut self) -> usize {
        let mut deleted = 0usize;
        if let Ok(mut g) = self.studio.write() {
            let cur = g.project.timeline.current_frame;
            let active = g.project.grease_pencil.active_layer.clone();
            let targets: Vec<(String, i32)> = if !self.selected_keys.is_empty() {
                self.selected_keys.clone()
            } else {
                vec![(active, cur)]
            };
            g.push_undo("Delete timeline keyframe(s)");
            for (lname, f) in &targets {
                let rem_draw = g.project.grease_pencil.remove_frame(lname, *f).is_ok();
                let rem_xf = g
                    .project
                    .grease_pencil
                    .remove_layer_transform_key(lname, *f)
                    .unwrap_or(false);
                if rem_draw || rem_xf {
                    deleted += 1;
                }
            }
            if deleted > 0 {
                self.selected_keys.clear();
                self.status_message = format!("Deleted {deleted} keyframe(s)");
                g.notify_changed(None);
            }
        }
        deleted
    }

    fn shift_selected_keys(&mut self, delta: i32) {
        if delta == 0 || self.selected_keys.is_empty() {
            return;
        }
        if let Ok(mut g) = self.studio.write() {
            // Group selected frames per layer and move them atomically so overlapping moves don't clobber each other
            let mut per_layer: std::collections::HashMap<String, Vec<i32>> = std::collections::HashMap::new();
            for (lname, f) in &self.selected_keys {
                per_layer.entry(lname.clone()).or_default().push(*f);
            }
            let mut new_selected = Vec::new();
            for (lname, mut frames) in per_layer {
                frames.sort_unstable();
                frames.dedup();
                if let Ok(layer) = g.project.grease_pencil.layer_mut(&lname) {
                    if layer.locked {
                        for f in frames {
                            new_selected.push((lname.clone(), f));
                        }
                        continue;
                    }
                    let mut moved_draw = Vec::new();
                    let mut moved_xf = Vec::new();
                    for &f in &frames {
                        if let Some(fr) = layer.frames.remove(&f) {
                            moved_draw.push((f + delta, fr));
                        }
                        if let Some(xf) = layer.transform_keys.remove(&f) {
                            moved_xf.push((f + delta, xf));
                        }
                        new_selected.push((lname.clone(), f + delta));
                    }
                    for (nf, fr) in moved_draw {
                        layer.frames.insert(nf, fr);
                    }
                    for (nf, xf) in moved_xf {
                        layer.transform_keys.insert(nf, xf);
                    }
                }
            }
            self.selected_keys = new_selected;
            g.notify_changed(None);
        }
    }

    fn advance_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.25);
        self.last_tick = now;

        if self.playing {
            if let Ok(mut g) = self.studio.write() {
                let fps = g.project.timeline.fps.max(1.0);
                self.frame_accum += dt * fps;
                let step = self.frame_accum.floor() as i32;
                if step >= 1 {
                    self.frame_accum -= step as f32;
                    let tl = &mut g.project.timeline;
                    tl.current_frame += step;
                    if tl.current_frame > tl.frame_end {
                        tl.current_frame = tl.frame_start;
                    }
                }
            }
            ctx.request_repaint();
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        // IMPORTANT: Read input flags ONLY inside `ctx.input(...)` and run mutations AFTER it returns,
        // because `studio.notify_changed()` calls `ctx.request_repaint()` which would re-enter egui's RwLock!
        let (
            space,
            undo,
            redo,
            right,
            left,
            num1,
            num3,
            num7,
            num5,
            key_i,
            key_g,
            key_r,
            key_s,
            key_p,
            sel_all,
            esc,
            dup,
            copy_k,
            paste_k,
            cut_k,
            del,
        ) = ctx.input(|i| {
            let no_mod = !i.modifiers.ctrl && !i.modifiers.alt;
            (
                i.key_pressed(egui::Key::Space),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Z),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Y),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::Num1),
                i.key_pressed(egui::Key::Num3),
                i.key_pressed(egui::Key::Num7),
                i.key_pressed(egui::Key::Num5),
                no_mod && i.key_pressed(egui::Key::I),
                no_mod && i.key_pressed(egui::Key::G),
                no_mod && i.key_pressed(egui::Key::R),
                no_mod && i.key_pressed(egui::Key::S),
                no_mod && i.key_pressed(egui::Key::P),
                i.modifiers.ctrl && i.key_pressed(egui::Key::A),
                i.key_pressed(egui::Key::Escape),
                i.modifiers.ctrl && i.key_pressed(egui::Key::D),
                i.modifiers.ctrl && i.key_pressed(egui::Key::C),
                i.modifiers.ctrl && i.key_pressed(egui::Key::V),
                i.modifiers.ctrl && i.key_pressed(egui::Key::X),
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
            )
        });

        if space {
            self.playing = !self.playing;
            self.last_tick = Instant::now();
        }
        if undo {
            if let Ok(mut g) = self.studio.write() {
                let mut proj = g.project.clone();
                if let Some(lbl) = g.history.undo(&mut proj) {
                    g.project = proj;
                    self.status_message = format!("Undo: {lbl}");
                    g.notify_changed(None);
                }
            }
        }
        if redo {
            if let Ok(mut g) = self.studio.write() {
                let mut proj = g.project.clone();
                if let Some(lbl) = g.history.redo(&mut proj) {
                    g.project = proj;
                    self.status_message = format!("Redo: {lbl}");
                    g.notify_changed(None);
                }
            }
        }
        if right {
            if let Ok(mut g) = self.studio.write() {
                let end = g.project.timeline.frame_end;
                g.project.timeline.current_frame = (g.project.timeline.current_frame + 1).min(end);
            }
        }
        if left {
            if let Ok(mut g) = self.studio.write() {
                let start = g.project.timeline.frame_start;
                g.project.timeline.current_frame = (g.project.timeline.current_frame - 1).max(start);
            }
        }
        if num1 {
            if let Ok(mut g) = self.studio.write() {
                g.camera = ViewportCamera::front();
            }
        }
        if num3 {
            if let Ok(mut g) = self.studio.write() {
                g.camera = ViewportCamera::right();
            }
        }
        if num7 {
            if let Ok(mut g) = self.studio.write() {
                g.camera = ViewportCamera::top();
            }
        }
        if num5 {
            if let Ok(mut g) = self.studio.write() {
                g.camera.orthographic = !g.camera.orthographic;
            }
        }
        if key_i {
            if let Ok(mut g) = self.studio.write() {
                let layer_name = g.project.grease_pencil.active_layer.clone();
                let frame = g.project.timeline.current_frame;
                let f_start = g.project.timeline.frame_start;
                if let Ok(l) = g.project.grease_pencil.layer(&layer_name) {
                    let (t, r, s) = l.transform_at(frame);
                    let interp = l
                        .transform_keys
                        .get(&frame)
                        .map(|k| k.interpolation)
                        .unwrap_or(TransformInterpolation::Smooth);
                    let key = LayerTransformKey {
                        translation: t,
                        rotation: r,
                        scale: s,
                        interpolation: interp,
                    };
                    g.push_undo(format!("Key transform {layer_name}@{frame}"));
                    let _ = g.project.grease_pencil.insert_layer_transform_key_with_baseline(
                        &layer_name,
                        frame,
                        f_start,
                        LayerTransformKey::default(),
                        key,
                    );
                    self.status_message = format!("Keyed transform on '{layer_name}' at frame {frame} (I)");
                    g.notify_changed(None);
                }
            }
        }
        if key_g {
            self.interaction.tool = ActiveTool::Select;
            self.interaction.select_mode = SelectTransformMode::Move;
            self.status_message = "Select Mode: Move (G)".into();
        }
        if key_r {
            self.interaction.tool = ActiveTool::Select;
            self.interaction.select_mode = SelectTransformMode::Rotate;
            self.status_message = "Select Mode: Rotate (R)".into();
        }
        if key_s {
            self.interaction.tool = ActiveTool::Select;
            self.interaction.select_mode = SelectTransformMode::Scale;
            self.status_message = "Select Mode: Scale (S) — drag in/out from pivot".into();
        }
        if key_p {
            self.interaction.tool = ActiveTool::Select;
            self.interaction.select_target = SelectTarget::Layer;
            self.interaction.select_mode = SelectTransformMode::Pivot;
            self.status_message = "Pivot Mode (P) — click or drag anywhere to set rotation center".into();
        }
        if sel_all {
            if let Ok(mut g) = self.studio.write() {
                let layer = g.project.grease_pencil.active_layer.clone();
                let frame = g.project.timeline.current_frame;
                if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                    for s in &mut drawing.strokes {
                        s.selected = true;
                    }
                    self.status_message = format!("Selected {} stroke(s) on '{layer}'", drawing.strokes.len());
                    g.notify_changed(None);
                }
            }
        }
        if esc {
            self.selected_keys.clear();
            if let Ok(mut g) = self.studio.write() {
                let layer = g.project.grease_pencil.active_layer.clone();
                let frame = g.project.timeline.current_frame;
                if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                    for s in &mut drawing.strokes {
                        s.selected = false;
                    }
                    g.notify_changed(None);
                }
            }
        }
        if copy_k {
            self.copy_timeline_keys();
        }
        if paste_k {
            self.paste_timeline_keys();
        }
        if cut_k {
            self.copy_timeline_keys();
            if !self.copied_keys.is_empty() {
                self.delete_timeline_keys();
            }
        }
        if dup {
            if let Ok(mut g) = self.studio.write() {
                let layer = g.project.grease_pencil.active_layer.clone();
                let frame = g.project.timeline.current_frame;
                let has_sel = g
                    .project
                    .grease_pencil
                    .layer(&layer)
                    .ok()
                    .and_then(|l| l.drawing_index_at(frame))
                    .and_then(|di| g.project.grease_pencil.drawings.get(di))
                    .map(|d| d.strokes.iter().any(|s| s.selected))
                    .unwrap_or(false);
                if has_sel {
                    g.push_undo("Duplicate selected strokes");
                    if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                        let mut dupes = Vec::new();
                        let offset = glam::Mat4::from_translation(Vec3::new(0.18, 0.0, 0.18));
                        for s in &mut drawing.strokes {
                            if s.selected {
                                s.selected = false;
                                let mut copy = s.clone();
                                copy.selected = true;
                                copy.transform(offset);
                                dupes.push(copy);
                            }
                        }
                        let n = dupes.len();
                        drawing.strokes.extend(dupes);
                        self.status_message = format!("Duplicated {n} stroke(s)");
                    }
                    g.notify_changed(None);
                }
            }
        }
        if del {
            if !self.selected_keys.is_empty() {
                self.delete_timeline_keys();
            } else if let Ok(mut g) = self.studio.write() {
                let layer = g.project.grease_pencil.active_layer.clone();
                let frame = g.project.timeline.current_frame;
                let sel_cnt = g
                    .project
                    .grease_pencil
                    .layer(&layer)
                    .ok()
                    .and_then(|l| l.drawing_index_at(frame))
                    .and_then(|di| g.project.grease_pencil.drawings.get(di))
                    .map(|d| d.strokes.iter().filter(|s| s.selected).count())
                    .unwrap_or(0);
                if sel_cnt > 0 {
                    g.push_undo("Delete selected strokes");
                    if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                        drawing.strokes.retain(|s| !s.selected);
                        self.status_message = format!("Deleted {sel_cnt} selected stroke(s)");
                    }
                    g.notify_changed(None);
                }
            }
        }
    }

    fn show_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("RustGreasePencil").strong().color(Color32::from_rgb(245, 165, 65)));
                ui.separator();

                ui.menu_button("File", |ui| {
                    if ui.button("New Project").clicked() {
                        if let Ok(mut g) = self.studio.write() {
                            g.push_undo("New project");
                            g.project = gp_core::GpProject::default();
                            g.camera = ViewportCamera::front();
                            self.current_file_path = None;
                            self.status_message = "Created new project".into();
                        }
                        ui.close_menu();
                    }
                    if ui.button("Load Demo 3D Scene").clicked() {
                        self.load_demo_scene();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Open (.gpencil.json)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Grease Pencil JSON", &["json"])
                            .pick_file()
                        {
                            match io::load_project_json(&path) {
                                Ok(proj) => {
                                    if let Ok(mut g) = self.studio.write() {
                                        g.push_undo("Open project");
                                        g.project = proj;
                                    }
                                    self.status_message = format!("Opened {}", path.display());
                                    self.current_file_path = Some(path);
                                }
                                Err(e) => self.status_message = format!("Open error: {e}"),
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Save (.gpencil.json)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("drawing.gpencil.json")
                            .add_filter("Grease Pencil JSON", &["json"])
                            .save_file()
                        {
                            let guard = self.studio.read().unwrap();
                            match io::save_project_json(&guard.project, &path) {
                                Ok(()) => {
                                    self.status_message = format!("Saved {}", path.display());
                                    self.current_file_path = Some(path);
                                }
                                Err(e) => self.status_message = format!("Save error: {e}"),
                            }
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Export Animation (GIF / MP4 / WebM / Sequence / Sprite Sheet)...").clicked() {
                        self.show_export_dialog = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Quick Export Animated GIF (.gif)...").clicked() {
                        self.run_export_gif();
                        ui.close_menu();
                    }
                    if ui.button("Quick Export Video (.mp4 / .webm)...").clicked() {
                        self.run_export_video();
                        ui.close_menu();
                    }
                    if ui.button("Quick Export PNG Sequence (Folder)...").clicked() {
                        self.run_export_png_sequence();
                        ui.close_menu();
                    }
                    if ui.button("Quick Export Sprite Sheet (.png + .atlas.json)...").clicked() {
                        self.run_export_sprite_sheet();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Export Single Frame SVG...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("frame.svg")
                            .add_filter("SVG", &["svg"])
                            .save_file()
                        {
                            let g = self.studio.read().unwrap();
                            let svg = io::export_svg(&g.project, g.project.timeline.current_frame, 1280, 720);
                            match std::fs::write(&path, svg) {
                                Ok(()) => self.status_message = format!("Exported SVG to {}", path.display()),
                                Err(e) => self.status_message = format!("SVG export error: {e}"),
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Export PNG...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("frame.png")
                            .add_filter("PNG", &["png"])
                            .save_file()
                        {
                            let g = self.studio.read().unwrap();
                            match render_scene_png(
                                &g.project,
                                &g.camera,
                                g.project.timeline.current_frame,
                                1280,
                                720,
                                false,
                            ) {
                                Ok(bytes) => match std::fs::write(&path, bytes) {
                                    Ok(()) => self.status_message = format!("Exported PNG to {}", path.display()),
                                    Err(e) => self.status_message = format!("PNG write error: {e}"),
                                },
                                Err(e) => self.status_message = format!("PNG render error: {e}"),
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Export Blender 4.3+ GPv3 (.py)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("import_gpv3.py")
                            .add_filter("Python", &["py"])
                            .save_file()
                        {
                            let g = self.studio.read().unwrap();
                            let py = io::export_blender_python(&g.project);
                            match std::fs::write(&path, py) {
                                Ok(()) => self.status_message = format!("Exported Blender GPv3 script to {}", path.display()),
                                Err(e) => self.status_message = format!("Export error: {e}"),
                            }
                        }
                        ui.close_menu();
                    }
                });

                ui.menu_button("View", |ui| {
                    if ui.button("Front (X-Z) [1]").clicked() {
                        self.studio.write().unwrap().camera = ViewportCamera::front();
                        ui.close_menu();
                    }
                    if ui.button("Right (Y-Z) [3]").clicked() {
                        self.studio.write().unwrap().camera = ViewportCamera::right();
                        ui.close_menu();
                    }
                    if ui.button("Top (X-Y) [7]").clicked() {
                        self.studio.write().unwrap().camera = ViewportCamera::top();
                        ui.close_menu();
                    }
                    if ui.button("3D Perspective").clicked() {
                        self.studio.write().unwrap().camera = ViewportCamera::perspective_3d();
                        ui.close_menu();
                    }
                    if ui.button("Frame All").clicked() {
                        let mut g = self.studio.write().unwrap();
                        let f = g.project.timeline.current_frame;
                        if let Some((mn, mx)) = g.project.grease_pencil.bounds_at(f) {
                            g.camera.frame_bounds(mn, mx);
                        }
                        ui.close_menu();
                    }
                });

                ui.menu_button("Credits", |ui| {
                    if ui.button("Blender & Grease Pencil Credits...").clicked() {
                        self.show_credits_dialog = true;
                        ui.close_menu();
                    }
                    if ui.button("License (GNU GPL)...").clicked() {
                        self.show_about_dialog = true;
                        ui.close_menu();
                    }
                });

                ui.separator();

                // Quick toggles: Grid, Onion Skin, Auto Keyframe, Drawing Plane
                if let Ok(mut g) = self.studio.write() {
                    ui.checkbox(&mut g.show_grid, "Grid");
                    ui.checkbox(&mut g.project.grease_pencil.onion_skinning.enabled, "Onion");
                    let auto_on = g.project.grease_pencil.auto_keyframe;
                    let auto_btn = egui::Button::new(
                        RichText::new(if auto_on { "● AutoKey" } else { "○ AutoKey" })
                            .color(if auto_on {
                                Color32::from_rgb(255, 110, 95)
                            } else {
                                Color32::from_rgb(165, 170, 180)
                            }),
                    );
                    if ui
                        .add(auto_btn)
                        .on_hover_text("Toggle Auto-Keyframing (ON = automatically keys drawings & transforms; OFF = press I to key)")
                        .clicked()
                    {
                        g.project.grease_pencil.auto_keyframe = !auto_on;
                        self.status_message = if g.project.grease_pencil.auto_keyframe {
                            "AutoKey ON".into()
                        } else {
                            "AutoKey OFF (press I to key transforms manually)".into()
                        };
                        g.notify_changed(None);
                    }
                    ui.checkbox(&mut g.camera.orthographic, "Ortho");
                    ui.separator();
                    egui::ComboBox::from_id_salt("plane_combo")
                        .selected_text(format!("Plane: {:?}", g.project.grease_pencil.drawing_plane))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut g.project.grease_pencil.drawing_plane, DrawingPlane::FrontXZ, "Front (X-Z)");
                            ui.selectable_value(&mut g.project.grease_pencil.drawing_plane, DrawingPlane::TopXY, "Top (X-Y)");
                            ui.selectable_value(&mut g.project.grease_pencil.drawing_plane, DrawingPlane::SideYZ, "Side (Y-Z)");
                            ui.selectable_value(&mut g.project.grease_pencil.drawing_plane, DrawingPlane::View, "View Plane");
                        });

                    // Undo / Redo buttons
                    ui.separator();
                    if ui.add_enabled(g.history.can_undo(), egui::Button::new("Undo")).clicked() {
                        let mut proj = g.project.clone();
                        if let Some(lbl) = g.history.undo(&mut proj) {
                            g.project = proj;
                            self.status_message = format!("Undo: {lbl}");
                        }
                    }
                    if ui.add_enabled(g.history.can_redo(), egui::Button::new("Redo")).clicked() {
                        let mut proj = g.project.clone();
                        if let Some(lbl) = g.history.redo(&mut proj) {
                            g.project = proj;
                            self.status_message = format!("Redo: {lbl}");
                        }
                    }
                }

                // Live MCP badge on the right
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (calls, last) = {
                        let g = self.studio.read().unwrap();
                        (g.mcp_call_count, g.last_mcp_activity.clone())
                    };
                    if let Some(ref url) = self.mcp_endpoint_url {
                        let label = format!("MCP Live ({calls})");
                        if ui
                            .button(RichText::new(label).color(Color32::from_rgb(100, 230, 145)))
                            .on_hover_text(format!(
                                "Streamable HTTP MCP: {url}\nLast call: {}",
                                last.as_deref().unwrap_or("none yet")
                            ))
                            .clicked()
                        {
                            self.inspector_tab = InspectorTab::Mcp;
                        }
                    }
                });
            });
        });
    }

    fn show_left_tool_shelf(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tool_shelf")
            .resizable(false)
            .exact_width(142.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("Tools").strong());
                ui.separator();

                let tools = [
                    ActiveTool::Draw,
                    ActiveTool::Ink,
                    ActiveTool::Airbrush,
                    ActiveTool::Eraser,
                    ActiveTool::Line,
                    ActiveTool::Circle,
                    ActiveTool::Rectangle,
                    ActiveTool::Star,
                    ActiveTool::Select,
                ];

                for t in tools {
                    let selected = self.interaction.tool == t;
                    if ui
                        .add_sized([124.0, 24.0], egui::SelectableLabel::new(selected, t.label()))
                        .clicked()
                    {
                        self.interaction.select_tool(t);
                    }
                }

                ui.add_space(8.0);
                ui.label(RichText::new("Brush").strong());
                ui.separator();

                if self.interaction.tool == ActiveTool::Eraser {
                    ui.label("Eraser Radius");
                    ui.add(egui::Slider::new(&mut self.interaction.eraser_radius, 0.03..=0.6));
                } else if self.interaction.tool == ActiveTool::Select {
                    ui.label(RichText::new("Transform Target").small().strong());
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.interaction.select_target, SelectTarget::Layer, "Layer (Tweens)")
                            .on_hover_text("Move/Rotate/Scale the entire active layer — AutoKey smoothly interpolates across frames!");
                        ui.selectable_value(&mut self.interaction.select_target, SelectTarget::Strokes, "Strokes")
                            .on_hover_text("Select & edit individual strokes (use Tween Keys to interpolate between keyframes)");
                    });
                    ui.label(RichText::new("Transform Mode").small().strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.interaction.select_mode, SelectTransformMode::Move, "Move (G)");
                        ui.selectable_value(&mut self.interaction.select_mode, SelectTransformMode::Rotate, "Rot (R)");
                        ui.selectable_value(&mut self.interaction.select_mode, SelectTransformMode::Scale, "Scale (S)");
                        if self.interaction.select_target == SelectTarget::Layer {
                            ui.selectable_value(&mut self.interaction.select_mode, SelectTransformMode::Pivot, "Pivot (P)")
                                .on_hover_text("Click or drag in viewport to place the layer's center of rotation");
                        }
                    });
                    if self.interaction.select_target == SelectTarget::Layer {
                        if ui
                            .small_button("Center Pivot to Art")
                            .on_hover_text("Move rotation pivot to the visual center of this layer's drawing")
                            .clicked()
                        {
                            if let Ok(mut g) = self.studio.write() {
                                let act = g.project.grease_pencil.active_layer.clone();
                                let f = g.project.timeline.current_frame;
                                g.push_undo(format!("Center pivot on {act}"));
                                if g.project.grease_pencil.center_layer_pivot(&act, f).is_ok() {
                                    self.status_message = format!("Centered rotation pivot on '{act}'");
                                    g.notify_changed(None);
                                }
                            }
                        }
                        ui.weak("Orange ⊕ = rotation pivot.\nPress P (or click Pivot) to move it anywhere!");
                    } else {
                        ui.weak("Click: select stroke/fill\nDrag: Move / Rotate / Scale\nDrag empty: box select");
                    }
                    ui.add_space(4.0);
                    let (sel_count, active_layer, layer_names, active_mat_name) = {
                        let g = self.studio.read().unwrap();
                        let gp = &g.project.grease_pencil;
                        let f = g.project.timeline.current_frame;
                        let cnt = gp
                            .layer(&gp.active_layer)
                            .ok()
                            .and_then(|l| l.drawing_index_at(f))
                            .and_then(|di| gp.drawings.get(di))
                            .map(|d| d.strokes.iter().filter(|s| s.selected).count())
                            .unwrap_or(0);
                        let mname = gp
                            .materials
                            .get(gp.active_material)
                            .map(|m| m.name.clone())
                            .unwrap_or_else(|| "None".into());
                        (cnt, gp.active_layer.clone(), gp.layer_names(), mname)
                    };
                    ui.label(RichText::new(format!("Selected: {sel_count}")).strong());
                    ui.horizontal(|ui| {
                        if ui.small_button("All").clicked() {
                            if let Ok(mut g) = self.studio.write() {
                                let f = g.project.timeline.current_frame;
                                if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, false) {
                                    for s in &mut d.strokes {
                                        s.selected = true;
                                    }
                                }
                                g.notify_changed(None);
                            }
                        }
                        if ui.small_button("None").clicked() {
                            if let Ok(mut g) = self.studio.write() {
                                let f = g.project.timeline.current_frame;
                                if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, false) {
                                    for s in &mut d.strokes {
                                        s.selected = false;
                                    }
                                }
                                g.notify_changed(None);
                            }
                        }
                    });
                    if sel_count > 0 {
                        // Quick precision Rotate / Scale / Flip steps on selected strokes (respecting AutoKey)
                        let mut quick_xf: Option<(&str, glam::Mat4)> = None;
                        ui.horizontal(|ui| {
                            if ui.small_button("-15°").clicked() {
                                quick_xf = Some(("Rotate -15°", glam::Mat4::from_rotation_y(-15.0_f32.to_radians())));
                            }
                            if ui.small_button("+15°").clicked() {
                                quick_xf = Some(("Rotate +15°", glam::Mat4::from_rotation_y(15.0_f32.to_radians())));
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("90%").clicked() {
                                quick_xf = Some(("Scale 90%", glam::Mat4::from_scale(Vec3::splat(0.9))));
                            }
                            if ui.small_button("110%").clicked() {
                                quick_xf = Some(("Scale 110%", glam::Mat4::from_scale(Vec3::splat(1.1))));
                            }
                            if ui.small_button("FlipH").clicked() {
                                quick_xf = Some(("Flip Horizontal", glam::Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0))));
                            }
                        });
                        if let Some((lbl, local_xf)) = quick_xf {
                            if let Ok(mut g) = self.studio.write() {
                                let f = g.project.timeline.current_frame;
                                let auto_k = g.project.grease_pencil.auto_keyframe;
                                if let Some(pivot) = selected_strokes_centroid(&g.project.grease_pencil, &active_layer, f) {
                                    g.push_undo(lbl);
                                    let mat = glam::Mat4::from_translation(pivot)
                                        * local_xf
                                        * glam::Mat4::from_translation(-pivot);
                                    if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, auto_k) {
                                        for s in &mut d.strokes {
                                            if s.selected {
                                                s.transform(mat);
                                            }
                                        }
                                    }
                                    self.status_message = format!("{lbl} on {sel_count} stroke(s)");
                                    g.notify_changed(None);
                                }
                            }
                        }
                        if ui
                            .button(format!("Assign '{}'", active_mat_name))
                            .on_hover_text("Assign the active material to all selected strokes")
                            .clicked()
                        {
                            if let Ok(mut g) = self.studio.write() {
                                let mat_idx = g.project.grease_pencil.active_material;
                                let f = g.project.timeline.current_frame;
                                g.push_undo("Assign material to selection");
                                if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, false) {
                                    for s in &mut d.strokes {
                                        if s.selected {
                                            s.material_index = mat_idx;
                                        }
                                    }
                                }
                                self.status_message = format!("Assigned '{active_mat_name}' to {sel_count} stroke(s)");
                                g.notify_changed(None);
                            }
                        }
                        ui.menu_button("Move to Layer...", |ui| {
                            for lname in &layer_names {
                                if lname == &active_layer {
                                    continue;
                                }
                                if ui.button(lname).clicked() {
                                    if let Ok(mut g) = self.studio.write() {
                                        let f = g.project.timeline.current_frame;
                                        g.push_undo(format!("Move selection to {lname}"));
                                        match g.project.grease_pencil.move_selected_strokes(&active_layer, lname, f) {
                                            Ok(n) => {
                                                self.status_message = format!("Moved {n} stroke(s) to '{lname}'");
                                                g.notify_changed(None);
                                            }
                                            Err(e) => {
                                                self.status_message = format!("Move failed: {e}");
                                            }
                                        }
                                    }
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("Duplicate").clicked() {
                                if let Ok(mut g) = self.studio.write() {
                                    let f = g.project.timeline.current_frame;
                                    g.push_undo("Duplicate selected strokes");
                                    if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, false) {
                                        let offset = glam::Mat4::from_translation(Vec3::new(0.18, 0.0, 0.18));
                                        let mut dupes = Vec::new();
                                        for s in &mut d.strokes {
                                            if s.selected {
                                                s.selected = false;
                                                let mut c = s.clone();
                                                c.selected = true;
                                                c.transform(offset);
                                                dupes.push(c);
                                            }
                                        }
                                        d.strokes.extend(dupes);
                                    }
                                    g.notify_changed(None);
                                }
                            }
                            if ui.small_button("Delete").clicked() {
                                if let Ok(mut g) = self.studio.write() {
                                    let f = g.project.timeline.current_frame;
                                    g.push_undo("Delete selected strokes");
                                    if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_layer, f, false) {
                                        d.strokes.retain(|s| !s.selected);
                                    }
                                    self.status_message = format!("Deleted {sel_count} stroke(s)");
                                    g.notify_changed(None);
                                }
                            }
                        });
                    }
                } else {
                    ui.label("Radius");
                    ui.add(egui::Slider::new(&mut self.interaction.brush_radius, 0.005..=0.25));
                    ui.label("Opacity");
                    ui.add(egui::Slider::new(&mut self.interaction.brush_opacity, 0.05..=1.0));
                    ui.label("Hardness");
                    ui.add(egui::Slider::new(&mut self.interaction.brush_hardness, 0.05..=1.0));
                    ui.label("Curve");
                    egui::ComboBox::from_id_salt("curve_type_cb")
                        .selected_text(format!("{:?}", self.interaction.curve_type))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.interaction.curve_type, CurveType::Poly, "Poly");
                            ui.selectable_value(&mut self.interaction.curve_type, CurveType::CatmullRom, "Catmull-Rom");
                        });
                }

                // Quick Active Material swatch card right in left shelf
                ui.add_space(8.0);
                ui.label(RichText::new("Active Material").strong());
                ui.separator();
                {
                    let (mname, s_col, f_col, show_s, show_f) = {
                        let g = self.studio.read().unwrap();
                        let gp = &g.project.grease_pencil;
                        if let Some(m) = gp.materials.get(gp.active_material) {
                            (m.name.clone(), m.stroke_rgba, m.fill_rgba, m.show_stroke, m.show_fill)
                        } else {
                            ("None".into(), [0.0; 4], [0.0; 4], false, false)
                        }
                    };
                    ui.horizontal(|ui| {
                        draw_material_swatch(ui, s_col, f_col, show_s, show_f, false, 18.0);
                        if ui
                            .selectable_label(false, mname)
                            .on_hover_text("Click to open Materials panel")
                            .clicked()
                        {
                            self.inspector_tab = InspectorTab::Materials;
                        }
                    });
                }

                ui.add_space(10.0);
                ui.label(RichText::new("Canvas BG").strong());
                ui.separator();
                if let Ok(mut g) = self.studio.write() {
                    let mut rgb = [
                        g.project.grease_pencil.background_color[0],
                        g.project.grease_pencil.background_color[1],
                        g.project.grease_pencil.background_color[2],
                    ];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        g.project.grease_pencil.background_color = [rgb[0], rgb[1], rgb[2], 1.0];
                    }
                }
            });
    }

    fn show_right_inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(290.0)
            .min_width(240.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.inspector_tab, InspectorTab::Layers, "Layers");
                    ui.selectable_value(&mut self.inspector_tab, InspectorTab::Materials, "Mats");
                    ui.selectable_value(&mut self.inspector_tab, InspectorTab::Modifiers, "Mods");
                    ui.selectable_value(&mut self.inspector_tab, InspectorTab::OnionSkin, "Onion");
                    ui.selectable_value(&mut self.inspector_tab, InspectorTab::Mcp, "MCP");
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| match self.inspector_tab {
                    InspectorTab::Layers => self.show_layers_panel(ui),
                    InspectorTab::Materials => self.show_materials_panel(ui),
                    InspectorTab::Modifiers => self.show_modifiers_panel(ui),
                    InspectorTab::OnionSkin => self.show_onion_panel(ui),
                    InspectorTab::Mcp => self.show_mcp_panel(ui),
                });
            });
    }

    fn show_layers_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_layer_name).desired_width(140.0));
            if ui.button("+ Layer").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Add layer");
                    let name = if self.new_layer_name.trim().is_empty() {
                        "Layer"
                    } else {
                        self.new_layer_name.trim()
                    };
                    let actual = g.project.grease_pencil.add_layer(name, None);
                    let cur_frame = g.project.timeline.current_frame;
                    let _ = g.project.grease_pencil.insert_frame(&actual, cur_frame, KeyframeType::Keyframe);
                    g.project.grease_pencil.active_layer = actual.clone();
                    self.status_message = format!("Added layer '{actual}'");
                    g.notify_changed(None);
                }
            }
        });

        let (layer_names, active_name, current_frame) = {
            let g = self.studio.read().unwrap();
            (
                g.project.grease_pencil.layer_names(),
                g.project.grease_pencil.active_layer.clone(),
                g.project.timeline.current_frame,
            )
        };

        ui.horizontal(|ui| {
            if ui.small_button("Solo Active").on_hover_text("Hide all layers except active").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Solo active layer");
                    let act = g.project.grease_pencil.active_layer.clone();
                    for n in &layer_names {
                        if let Ok(l) = g.project.grease_pencil.layer_mut(n) {
                            l.visible = *n == act;
                        }
                    }
                    g.notify_changed(None);
                }
            }
            if ui.small_button("Show All").on_hover_text("Make all layers visible").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Show all layers");
                    for n in &layer_names {
                        if let Ok(l) = g.project.grease_pencil.layer_mut(n) {
                            l.visible = true;
                        }
                    }
                    g.notify_changed(None);
                }
            }
            if ui.small_button("Unlock All").on_hover_text("Unlock all layers").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Unlock all layers");
                    for n in &layer_names {
                        if let Ok(l) = g.project.grease_pencil.layer_mut(n) {
                            l.locked = false;
                        }
                    }
                    g.notify_changed(None);
                }
            }
        });
        ui.separator();

        let mut layer_to_remove: Option<String> = None;
        let mut layer_to_duplicate: Option<String> = None;
        let mut layer_to_move: Option<(String, isize)> = None;

        // Bounded scrollable layer stack (top-to-bottom paint order, matching Blender Outliner)
        egui::ScrollArea::vertical()
            .id_salt("layers_list_scroll")
            .max_height(250.0)
            .show(ui, |ui| {
                for name in layer_names.iter().rev() {
                    let mut g = self.studio.write().unwrap();
                    let is_active = g.project.grease_pencil.active_layer == *name;
                    let (mut visible, mut locked, stroke_cnt) = {
                        let Ok(l) = g.project.grease_pencil.layer(name) else {
                            continue;
                        };
                        let sc = l
                            .drawing_index_at(current_frame)
                            .and_then(|di| g.project.grease_pencil.drawings.get(di))
                            .map(|d| d.strokes.len())
                            .unwrap_or(0);
                        (l.visible, l.locked, sc)
                    };

                    let prev_vis = visible;
                    let prev_lock = locked;

                    egui::Frame::group(ui.style())
                        .fill(if is_active {
                            Color32::from_rgb(52, 74, 106)
                        } else {
                            Color32::from_rgb(40, 42, 48)
                        })
                        .inner_margin(egui::Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let vis_btn = egui::Button::new(
                                    RichText::new(if visible { "Vis" } else { "Hid" })
                                        .small()
                                        .color(if visible {
                                            Color32::from_rgb(130, 220, 145)
                                        } else {
                                            Color32::from_rgb(120, 122, 130)
                                        }),
                                );
                                if ui.add(vis_btn).on_hover_text("Toggle layer visibility").clicked() {
                                    visible = !visible;
                                }

                                let lock_btn = egui::Button::new(
                                    RichText::new(if locked { "Lock" } else { "Edit" })
                                        .small()
                                        .color(if locked {
                                            Color32::from_rgb(245, 165, 65)
                                        } else {
                                            Color32::from_rgb(155, 160, 170)
                                        }),
                                );
                                if ui.add(lock_btn).on_hover_text("Lock / unlock layer").clicked() {
                                    locked = !locked;
                                }

                                let label_text = format!("{name} ({stroke_cnt})");
                                if ui
                                    .selectable_label(
                                        is_active,
                                        RichText::new(label_text).strong(),
                                    )
                                    .clicked()
                                {
                                    g.project.grease_pencil.active_layer = name.clone();
                                    self.interaction.hud_notice = None;
                                    g.notify_changed(None);
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if layer_names.len() > 1
                                        && ui.small_button("X").on_hover_text("Delete layer").clicked()
                                    {
                                        layer_to_remove = Some(name.clone());
                                    }
                                    if ui.small_button("v").on_hover_text("Move layer down (behind)").clicked() {
                                        layer_to_move = Some((name.clone(), -1));
                                    }
                                    if ui.small_button("^").on_hover_text("Move layer up (in front)").clicked() {
                                        layer_to_move = Some((name.clone(), 1));
                                    }
                                });
                            });
                        });

                    if visible != prev_vis || locked != prev_lock {
                        if let Ok(l) = g.project.grease_pencil.layer_mut(name) {
                            l.visible = visible;
                            l.locked = locked;
                        }
                        self.interaction.hud_notice = None;
                        g.notify_changed(None);
                    }
                }
            });

        if let Some(rem) = layer_to_remove {
            if let Ok(mut g) = self.studio.write() {
                g.push_undo(format!("Delete layer {rem}"));
                let _ = g.project.grease_pencil.remove_layer(&rem);
                self.status_message = format!("Deleted layer '{rem}'");
                g.notify_changed(None);
            }
        }
        if let Some((mv, delta)) = layer_to_move {
            if let Ok(mut g) = self.studio.write() {
                g.push_undo(format!("Reorder layer {mv}"));
                g.project.grease_pencil.root_group.move_layer(&mv, delta);
                g.notify_changed(None);
            }
        }

        // Pinned Active Layer Inspector (ALWAYS visible below layer list!)
        ui.separator();
        let active_now = {
            let g = self.studio.read().unwrap();
            g.project.grease_pencil.active_layer.clone()
        };
        if self.rename_layer_target != active_now {
            self.rename_layer_target = active_now.clone();
            self.rename_layer_buf = active_now.clone();
        }

        let mut g = self.studio.write().unwrap();
        let mut changed = false;
        let mut do_rename = false;

        if g.project.grease_pencil.layer(&active_now).is_ok() {
            ui.label(RichText::new(format!("Active Layer: {active_now}")).strong());
            ui.horizontal(|ui| {
                ui.label("Name");
                let resp = ui.add(egui::TextEdit::singleline(&mut self.rename_layer_buf).desired_width(135.0));
                if (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || ui.small_button("Rename").clicked()
                {
                    do_rename = true;
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button("Duplicate Layer").clicked() {
                    layer_to_duplicate = Some(active_now.clone());
                }
                if ui.small_button("Clear Frame").on_hover_text("Delete all strokes on active layer at current frame").clicked() {
                    let f = g.project.timeline.current_frame;
                    g.push_undo(format!("Clear frame {f} on {active_now}"));
                    if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&active_now, f, false) {
                        d.strokes.clear();
                        changed = true;
                    }
                }
            });

            let cur_f = g.project.timeline.current_frame;
            let f_start = g.project.timeline.frame_start;
            let auto_key = g.project.grease_pencil.auto_keyframe;
            if let Ok(l) = g.project.grease_pencil.layer_mut(&active_now) {
                let key_count = l.keyframe_numbers().len();
                let xform_key_count = l.transform_keys.len();
                let has_key_here = l.transform_keys.contains_key(&cur_f);
                let (orig_loc, orig_rot, orig_scl) = l.transform_at(cur_f);
                let (mut loc, mut rot, mut scl) = (orig_loc, orig_rot, orig_scl);
                let mut interp = l
                    .transform_keys
                    .get(&cur_f)
                    .map(|k| k.interpolation)
                    .or_else(|| l.transform_keys.range(..=cur_f).next_back().map(|(_, k)| k.interpolation))
                    .unwrap_or(TransformInterpolation::Smooth);

                ui.horizontal(|ui| {
                    ui.label("Opacity");
                    if ui.add(egui::Slider::new(&mut l.opacity, 0.0..=1.0)).changed() {
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut l.use_onion_skinning, "Onion Skin").changed() {
                        changed = true;
                    }
                    ui.weak(format!("{key_count} draw / {xform_key_count} xform keys"));
                });
                ui.horizontal(|ui| {
                    ui.label("Blend");
                    let prev_bm = l.blend_mode;
                    egui::ComboBox::from_id_salt(format!("bm_{active_now}"))
                        .selected_text(format!("{:?}", l.blend_mode))
                        .show_ui(ui, |ui| {
                            for bm in [
                                LayerBlendMode::Regular,
                                LayerBlendMode::Multiply,
                                LayerBlendMode::Add,
                            ] {
                                ui.selectable_value(&mut l.blend_mode, bm, format!("{bm:?}"));
                            }
                        });
                    if l.blend_mode != prev_bm {
                        changed = true;
                    }
                });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Layer Transform").strong());
                    let key_btn = egui::Button::new(
                        RichText::new(if has_key_here { "◆ Keyed (I)" } else { "◇ Key (I)" })
                            .small()
                            .color(if has_key_here {
                                Color32::from_rgb(70, 235, 255)
                            } else {
                                Color32::from_rgb(230, 234, 240)
                            }),
                    );
                    if ui.add(key_btn).on_hover_text("Insert or update Layer Transform keyframe at current frame (Shortcut: I)").clicked() {
                        l.translation = loc;
                        l.rotation = rot;
                        l.scale = scl;
                        l.unkeyed_transform = None;
                        l.transform_keys.insert(
                            cur_f,
                            LayerTransformKey {
                                translation: loc,
                                rotation: rot,
                                scale: scl,
                                interpolation: interp,
                            },
                        );
                        self.status_message = format!("Keyed transform on '{active_now}' at frame {cur_f}");
                        changed = true;
                    }
                    if has_key_here && ui.small_button("Del").on_hover_text("Delete transform keyframe at current frame").clicked() {
                        l.transform_keys.remove(&cur_f);
                        self.status_message = format!("Removed transform key on '{active_now}' at frame {cur_f}");
                        changed = true;
                    }
                });

                let mut xform_edited = false;
                ui.horizontal(|ui| {
                    ui.label("Loc");
                    if ui.add(egui::DragValue::new(&mut loc[0]).speed(0.05).prefix("X:")).changed() {
                        xform_edited = true;
                    }
                    if ui.add(egui::DragValue::new(&mut loc[1]).speed(0.05).prefix("Y:")).changed() {
                        xform_edited = true;
                    }
                    if ui.add(egui::DragValue::new(&mut loc[2]).speed(0.05).prefix("Z:")).changed() {
                        xform_edited = true;
                    }
                });
                let mut rot_y_deg = rot[1].to_degrees();
                ui.horizontal(|ui| {
                    ui.label("Rot");
                    if ui.add(egui::DragValue::new(&mut rot_y_deg).speed(1.0).suffix("°")).changed() {
                        rot[1] = rot_y_deg.to_radians();
                        xform_edited = true;
                    }
                    ui.label("Scale");
                    if ui.add(egui::DragValue::new(&mut scl[0]).speed(0.02).prefix("X:")).changed() {
                        xform_edited = true;
                    }
                    if ui.add(egui::DragValue::new(&mut scl[2]).speed(0.02).prefix("Z:")).changed() {
                        xform_edited = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Tween");
                    let prev_interp = interp;
                    egui::ComboBox::from_id_salt(format!("interp_{active_now}"))
                        .selected_text(format!("{interp:?}"))
                        .width(72.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut interp, TransformInterpolation::Smooth, "Smooth");
                            ui.selectable_value(&mut interp, TransformInterpolation::Linear, "Linear");
                            ui.selectable_value(&mut interp, TransformInterpolation::Step, "Step");
                        });
                    if interp != prev_interp {
                        if let Some(k) = l.transform_keys.get_mut(&cur_f) {
                            k.interpolation = interp;
                            changed = true;
                        } else if let Some((_, k)) = l.transform_keys.range_mut(..=cur_f).next_back() {
                            k.interpolation = interp;
                            changed = true;
                        }
                    }
                    if ui.small_button("Reset").clicked() {
                        loc = [0.0, 0.0, 0.0];
                        rot = [0.0, 0.0, 0.0];
                        scl = [1.0, 1.0, 1.0];
                        xform_edited = true;
                    }
                });

                let mut pivot_edited = false;
                let mut piv = l.pivot;
                ui.horizontal(|ui| {
                    ui.label("Pivot");
                    if ui.add(egui::DragValue::new(&mut piv[0]).speed(0.05).prefix("X:")).changed() {
                        pivot_edited = true;
                    }
                    if ui.add(egui::DragValue::new(&mut piv[2]).speed(0.05).prefix("Z:")).changed() {
                        pivot_edited = true;
                    }
                    if ui.small_button("Pick (P)").on_hover_text("Click in viewport to place pivot").clicked() {
                        self.interaction.tool = ActiveTool::Select;
                        self.interaction.select_target = SelectTarget::Layer;
                        self.interaction.select_mode = SelectTransformMode::Pivot;
                    }
                });
                if pivot_edited {
                    l.pivot = piv;
                    changed = true;
                }

                if xform_edited {
                    if auto_key {
                        let had_keys = !l.transform_keys.is_empty();
                        l.translation = loc;
                        l.rotation = rot;
                        l.scale = scl;
                        l.unkeyed_transform = None;
                        // If this is the very first keyframe and we're past frame_start,
                        // automatically seed frame_start with the original resting pose so it interpolates immediately!
                        if !had_keys && cur_f != f_start {
                            l.transform_keys.insert(
                                f_start,
                                LayerTransformKey {
                                    translation: orig_loc,
                                    rotation: orig_rot,
                                    scale: orig_scl,
                                    interpolation: interp,
                                },
                            );
                        }
                        l.transform_keys.insert(
                            cur_f,
                            LayerTransformKey {
                                translation: loc,
                                rotation: rot,
                                scale: scl,
                                interpolation: interp,
                            },
                        );
                    } else if l.transform_keys.is_empty() {
                        l.translation = loc;
                        l.rotation = rot;
                        l.scale = scl;
                    } else {
                        // AutoKey OFF on a keyed layer: stage pose on this frame until user presses `I`!
                        l.unkeyed_transform = Some((cur_f, loc, rot, scl));
                    }
                    changed = true;
                }
            }
        }

        if do_rename && self.rename_layer_buf.trim() != active_now {
            g.push_undo(format!("Rename layer {active_now}"));
            if let Ok(new_actual) = g
                .project
                .grease_pencil
                .rename_layer(&active_now, &self.rename_layer_buf)
            {
                self.rename_layer_target = new_actual.clone();
                self.rename_layer_buf = new_actual.clone();
                self.status_message = format!("Renamed layer to '{new_actual}'");
                changed = true;
            }
        }
        if let Some(dup) = layer_to_duplicate {
            g.push_undo(format!("Duplicate layer {dup}"));
            if let Ok(new_name) = g.project.grease_pencil.duplicate_layer(&dup) {
                self.status_message = format!("Duplicated layer as '{new_name}'");
                changed = true;
            }
        }
        if changed {
            g.notify_changed(None);
        }
        let _ = active_name;
    }

    fn show_materials_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_material_name).desired_width(140.0));
            if ui.button("+ Material").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Add material");
                    let name = if self.new_material_name.trim().is_empty() {
                        "Material".to_string()
                    } else {
                        self.new_material_name.trim().to_string()
                    };
                    let idx = g.project.grease_pencil.add_material(GpMaterial::stroke_and_fill(
                        name,
                        [0.1, 0.1, 0.15, 1.0],
                        [0.35, 0.7, 0.95, 0.90],
                    ));
                    g.project.grease_pencil.active_material = idx;
                    g.notify_changed(None);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.add(
                egui::TextEdit::singleline(&mut self.material_filter)
                    .hint_text("search materials...")
                    .desired_width(155.0),
            );
            if !self.material_filter.is_empty() && ui.small_button("X").clicked() {
                self.material_filter.clear();
            }
        });
        ui.separator();

        let mut g = self.studio.write().unwrap();
        let active_idx = g.project.grease_pencil.active_material;
        let filter_lc = self.material_filter.trim().to_lowercase();
        let mut selected_mat: Option<usize> = None;
        let mut toggle_hide: Option<usize> = None;
        let mut changed = false;

        // Bounded scrollable material list so Active Material controls NEVER scroll off-screen!
        egui::ScrollArea::vertical()
            .id_salt("materials_list_scroll")
            .max_height(215.0)
            .show(ui, |ui| {
                for (i, mat) in g.project.grease_pencil.materials.iter().enumerate() {
                    if !filter_lc.is_empty() && !mat.name.to_lowercase().contains(&filter_lc) {
                        continue;
                    }
                    let is_sel = i == active_idx;
                    ui.horizontal(|ui| {
                        draw_material_swatch(
                            ui,
                            mat.stroke_rgba,
                            mat.fill_rgba,
                            mat.show_stroke,
                            mat.show_fill,
                            mat.hide,
                            18.0,
                        );
                        let badge = match (mat.show_stroke, mat.show_fill) {
                            (true, true) => "[S+F]",
                            (true, false) => "[S]",
                            (false, true) => "[F]",
                            (false, false) => "[Off]",
                        };
                        let label = format!("#{i} {} {badge}", mat.name);
                        if ui.selectable_label(is_sel, label).clicked() {
                            selected_mat = Some(i);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let eye = if mat.hide { "Hid" } else { "Vis" };
                            if ui.small_button(eye).on_hover_text("Toggle material visibility").clicked() {
                                toggle_hide = Some(i);
                            }
                        });
                    });
                }
            });

        if let Some(i) = selected_mat {
            g.project.grease_pencil.active_material = i;
            changed = true;
        }
        if let Some(i) = toggle_hide {
            if let Some(m) = g.project.grease_pencil.materials.get_mut(i) {
                m.hide = !m.hide;
                changed = true;
            }
        }

        // Permanently Pinned Active Material Editor
        ui.separator();
        let active = g.project.grease_pencil.active_material;
        let mat_count = g.project.grease_pencil.materials.len();
        let mut do_duplicate = false;
        let mut do_delete = false;
        let mut do_assign = false;

        if let Some(mat) = g.project.grease_pencil.materials.get_mut(active) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Material #{active}")).strong());
                if ui.small_button("Assign to Selected").on_hover_text("Apply this material to all selected strokes on active layer").clicked() {
                    do_assign = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Name");
                if ui.add(egui::TextEdit::singleline(&mut mat.name).desired_width(180.0)).changed() {
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                let prev_s = mat.show_stroke;
                if ui.checkbox(&mut mat.show_stroke, "Stroke").changed() {
                    // Auto-restore opaque alpha if user enables Stroke on a fill-only material!
                    if !prev_s && mat.show_stroke && mat.stroke_rgba[3] < 0.05 {
                        mat.stroke_rgba[3] = 1.0;
                    }
                    changed = true;
                }
                if ui.color_edit_button_rgba_unmultiplied(&mut mat.stroke_rgba).changed() {
                    if !mat.show_stroke && mat.stroke_rgba[3] > 0.05 {
                        mat.show_stroke = true;
                    }
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                let prev_f = mat.show_fill;
                if ui.checkbox(&mut mat.show_fill, "Fill").changed() {
                    // Auto-restore visible fill color if user enables Fill on a stroke-only material!
                    if !prev_f && mat.show_fill && mat.fill_rgba[3] < 0.05 {
                        if mat.fill_rgba[0] == 0.0 && mat.fill_rgba[1] == 0.0 && mat.fill_rgba[2] == 0.0 {
                            mat.fill_rgba = [0.55, 0.65, 0.80, 1.0];
                        } else {
                            mat.fill_rgba[3] = 1.0;
                        }
                    }
                    changed = true;
                }
                if ui.color_edit_button_rgba_unmultiplied(&mut mat.fill_rgba).changed() {
                    if !mat.show_fill && mat.fill_rgba[3] > 0.05 {
                        mat.show_fill = true;
                    }
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Mode");
                let prev_mode = mat.mode;
                egui::ComboBox::from_id_salt("mat_mode")
                    .selected_text(format!("{:?}", mat.mode))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Line, "Line");
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Dot, "Dots");
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Square, "Squares");
                    });
                if mat.mode != prev_mode {
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                if ui.checkbox(&mut mat.hide, "Hide").changed() {
                    changed = true;
                }
                if ui.small_button("Duplicate").clicked() {
                    do_duplicate = true;
                }
                if mat_count > 1 && ui.small_button("Delete").clicked() {
                    do_delete = true;
                }
            });
        }

        if do_assign {
            let layer = g.project.grease_pencil.active_layer.clone();
            let frame = g.project.timeline.current_frame;
            g.push_undo("Assign material to selection");
            let mut count = 0usize;
            if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                for s in &mut d.strokes {
                    if s.selected {
                        s.material_index = active;
                        count += 1;
                    }
                }
            }
            self.status_message = if count > 0 {
                format!("Assigned material #{active} to {count} selected stroke(s)")
            } else {
                "No strokes selected — use the Select tool to pick strokes first".into()
            };
            changed = true;
        }
        if do_duplicate {
            g.push_undo("Duplicate material");
            if let Some(new_i) = g.project.grease_pencil.duplicate_material(active) {
                self.status_message = format!("Duplicated material as #{new_i}");
                changed = true;
            }
        }
        if do_delete {
            g.push_undo("Delete material");
            if g.project.grease_pencil.remove_material(active) {
                self.status_message = format!("Deleted material #{active}");
                changed = true;
            }
        }
        if changed {
            g.notify_changed(None);
        }
    }

    fn show_modifiers_panel(&mut self, ui: &mut Ui) {
        ui.menu_button("+ Add GPv3 Modifier", |ui| {
            let add = |name: &str, kind: GpModifierKind| {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo(format!("Add modifier {name}"));
                    g.project.grease_pencil.modifiers.push(GpModifier::new(name, kind));
                }
            };
            if ui.button("Noise").clicked() {
                add("Noise", GpModifierKind::Noise { position: 0.4, thickness: 0.0, strength: 0.0, noise_scale: 1.0, seed: 1, randomize_per_frame: true, step: 4 });
                ui.close_menu();
            }
            if ui.button("Smooth").clicked() {
                add("Smooth", GpModifierKind::Smooth { factor: 0.5, iterations: 2, smooth_position: true, smooth_thickness: false, smooth_opacity: false });
                ui.close_menu();
            }
            if ui.button("Subdivide").clicked() {
                add("Subdivide", GpModifierKind::Subdivide { level: 1, simple: false });
                ui.close_menu();
            }
            if ui.button("Mirror").clicked() {
                add("Mirror", GpModifierKind::Mirror { x: true, y: false, z: false, pivot: [0.0, 0.0, 0.0] });
                ui.close_menu();
            }
            if ui.button("Array").clicked() {
                add("Array", GpModifierKind::Array { count: 3, constant_offset: [1.0, 0.0, 0.0], relative_offset: [0.0, 0.0, 0.0], rotation: [0.0, 0.0, 0.0], scale: [1.0, 1.0, 1.0] });
                ui.close_menu();
            }
            if ui.button("Build (Animate Reveal)").clicked() {
                add("Build", GpModifierKind::Build { mode: BuildMode::Sequential, transition: BuildTransition::Grow, start_delay: 0.0, length: 30.0, use_percentage: false, percentage: 1.0 });
                ui.close_menu();
            }
            if ui.button("Thickness").clicked() {
                add("Thickness", GpModifierKind::Thickness { factor: 1.5, normalize: false, normalized_radius: 0.03 });
                ui.close_menu();
            }
            if ui.button("Dot Dash").clicked() {
                add("Dot Dash", GpModifierKind::Dash { dash_length: 4, gap_length: 3, offset: 0 });
                ui.close_menu();
            }
            if ui.button("Outline").clicked() {
                add("Outline", GpModifierKind::Outline { thickness_offset: 0.025, material_index: Some(0) });
                ui.close_menu();
            }
            if ui.button("Simplify").clicked() {
                add("Simplify", GpModifierKind::Simplify { epsilon: 0.03 });
                ui.close_menu();
            }
            if ui.button("Tint").clicked() {
                add("Tint", GpModifierKind::Tint { color: [0.95, 0.4, 0.2], factor: 0.5, affect_stroke: true, affect_fill: true });
                ui.close_menu();
            }
        });
        ui.separator();

        let mut remove_idx: Option<usize> = None;
        let mut g = self.studio.write().unwrap();
        if g.project.grease_pencil.modifiers.is_empty() {
            ui.weak("No modifiers in stack. Add non-destructive GPv3 modifiers above or via MCP `add_modifier`.");
        }
        for (idx, m) in g.project.grease_pencil.modifiers.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut m.enabled, "");
                    ui.label(RichText::new(format!("{} ({})", m.name, m.kind_label())).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("X").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                });
                match &mut m.kind {
                    GpModifierKind::Noise { position, thickness, noise_scale, randomize_per_frame, step, .. } => {
                        ui.add(egui::Slider::new(position, 0.0..=3.0).text("Position"));
                        ui.add(egui::Slider::new(thickness, 0.0..=2.0).text("Thickness"));
                        ui.add(egui::Slider::new(noise_scale, 0.1..=5.0).text("Scale"));
                        ui.checkbox(randomize_per_frame, "Randomize per frame");
                        ui.add(egui::Slider::new(step, 1..=12).text("Step"));
                    }
                    GpModifierKind::Smooth { factor, iterations, .. } => {
                        ui.add(egui::Slider::new(factor, 0.0..=1.0).text("Factor"));
                        ui.add(egui::Slider::new(iterations, 1..=12).text("Iterations"));
                    }
                    GpModifierKind::Subdivide { level, simple } => {
                        ui.add(egui::Slider::new(level, 1..=3).text("Level"));
                        ui.checkbox(simple, "Simple");
                    }
                    GpModifierKind::Mirror { x, y, z, .. } => {
                        ui.horizontal(|ui| {
                            ui.checkbox(x, "X");
                            ui.checkbox(y, "Y");
                            ui.checkbox(z, "Z");
                        });
                    }
                    GpModifierKind::Array { count, constant_offset, .. } => {
                        ui.add(egui::Slider::new(count, 1..=16).text("Count"));
                        ui.horizontal(|ui| {
                            ui.label("Offset");
                            ui.add(egui::DragValue::new(&mut constant_offset[0]).speed(0.05));
                            ui.add(egui::DragValue::new(&mut constant_offset[1]).speed(0.05));
                            ui.add(egui::DragValue::new(&mut constant_offset[2]).speed(0.05));
                        });
                    }
                    GpModifierKind::Build { length, use_percentage, percentage, .. } => {
                        ui.add(egui::Slider::new(length, 1.0..=120.0).text("Frames"));
                        ui.checkbox(use_percentage, "Manual Percentage");
                        if *use_percentage {
                            ui.add(egui::Slider::new(percentage, 0.0..=1.0).text("%"));
                        }
                    }
                    GpModifierKind::Thickness { factor, .. } => {
                        ui.add(egui::Slider::new(factor, 0.1..=4.0).text("Factor"));
                    }
                    GpModifierKind::Opacity { factor, .. } => {
                        ui.add(egui::Slider::new(factor, 0.0..=1.0).text("Opacity"));
                    }
                    GpModifierKind::Tint { color, factor, .. } => {
                        ui.color_edit_button_rgb(color);
                        ui.add(egui::Slider::new(factor, 0.0..=1.0).text("Factor"));
                    }
                    GpModifierKind::Dash { dash_length, gap_length, .. } => {
                        ui.add(egui::Slider::new(dash_length, 1..=24).text("Dash"));
                        ui.add(egui::Slider::new(gap_length, 1..=24).text("Gap"));
                    }
                    GpModifierKind::Simplify { epsilon } => {
                        ui.add(egui::Slider::new(epsilon, 0.002..=0.25).text("Epsilon"));
                    }
                    GpModifierKind::Outline { thickness_offset, .. } => {
                        ui.add(egui::Slider::new(thickness_offset, 0.005..=0.2).text("Thickness"));
                    }
                    _ => {}
                }
            });
        }
        if let Some(idx) = remove_idx {
            g.project.grease_pencil.modifiers.remove(idx);
        }
    }

    fn show_onion_panel(&mut self, ui: &mut Ui) {
        let mut g = self.studio.write().unwrap();
        let os = &mut g.project.grease_pencil.onion_skinning;
        ui.checkbox(&mut os.enabled, "Enable Onion Skinning");
        ui.horizontal(|ui| {
            ui.label("Mode");
            egui::ComboBox::from_id_salt("os_mode")
                .selected_text(format!("{:?}", os.mode))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut os.mode, OnionSkinningMode::Relative, "Keyframes (Relative)");
                    ui.selectable_value(&mut os.mode, OnionSkinningMode::Absolute, "Frames (Absolute)");
                });
        });
        ui.add(egui::Slider::new(&mut os.opacity, 0.05..=1.0).text("Ghost Opacity"));
        ui.add(egui::Slider::new(&mut os.num_frames_before, 0..=8).text("Before"));
        ui.add(egui::Slider::new(&mut os.num_frames_after, 0..=8).text("After"));
        ui.checkbox(&mut os.use_fade, "Fade Distance");
        ui.checkbox(&mut os.use_custom_colors, "Custom Tint Colors");
        if os.use_custom_colors {
            ui.horizontal(|ui| {
                ui.label("Before");
                ui.color_edit_button_rgb(&mut os.color_before);
                ui.label("After");
                ui.color_edit_button_rgb(&mut os.color_after);
            });
        }
    }

    fn show_mcp_panel(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("LLM MCP Interface").strong());
        ui.separator();

        let (calls, last) = {
            let g = self.studio.read().unwrap();
            (g.mcp_call_count, g.last_mcp_activity.clone())
        };

        if let Some(ref url) = self.mcp_endpoint_url {
            ui.label(RichText::new("Streamable HTTP (Live GUI Sync)").strong().color(Color32::from_rgb(100, 230, 145)));
            ui.monospace(url);
            ui.label(format!("Total MCP calls this session: {calls}"));
            if let Some(act) = last {
                ui.label(format!("Last tool call: {act}"));
            }
        } else {
            ui.weak("HTTP MCP server disabled (--no-http).");
        }

        ui.add_space(8.0);
        ui.label(RichText::new("Stdio Mode (Headless MCP Client)").strong());
        ui.monospace("rust-grease-pencil --mcp");

        ui.add_space(8.0);
        ui.label("MCP Tools exposed (27 tools):");
        ui.small(
            "• Scene: get_scene_info, new_scene, set_background_color\n\
             • Layers: create_layer, create_layer_group, update_layer, delete_layer\n\
             • Timeline: set_frame, insert_keyframe, duplicate_keyframe, delete_keyframe, configure_onion_skinning\n\
             • Drawing: draw_stroke, draw_strokes_batch, draw_primitive, list_strokes, transform_strokes, erase_area, delete_stroke\n\
             • Materials: add_material, update_material\n\
             • Modifiers: add_modifier, manage_modifier\n\
             • Vision & Export: set_camera, render_viewport (returns PNG!), undo_redo, save_or_export (.json/.svg/.py)",
        );

        ui.add_space(8.0);
        if ui.button("Load Sample 3D Animation Scene").clicked() {
            self.load_demo_scene();
        }
    }

    fn show_timeline_dopesheet(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .resizable(true)
            .default_height(145.0)
            .min_height(110.0)
            .show(ctx, |ui| {
                // Playback & Keyframe toolbar (wrapped so buttons never clip on narrow windows)
                let mut want_copy_keys = false;
                let mut want_paste_keys = false;
                let mut want_del_keys = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button(if self.playing { "|| Pause" } else { "> Play" }).clicked() {
                        self.playing = !self.playing;
                        self.last_tick = Instant::now();
                    }
                    let mut g = self.studio.write().unwrap();
                    if ui.button("|<").on_hover_text("First Frame").clicked() {
                        g.project.timeline.current_frame = g.project.timeline.frame_start;
                    }
                    if ui.button("<").on_hover_text("Previous Frame").clicked() {
                        g.project.timeline.current_frame =
                            (g.project.timeline.current_frame - 1).max(g.project.timeline.frame_start);
                    }
                    ui.add(
                        egui::DragValue::new(&mut g.project.timeline.current_frame)
                            .prefix("Frame: "),
                    );
                    if ui.button(">").on_hover_text("Next Frame").clicked() {
                        g.project.timeline.current_frame =
                            (g.project.timeline.current_frame + 1).min(g.project.timeline.frame_end);
                    }
                    ui.separator();
                    ui.add(egui::DragValue::new(&mut g.project.timeline.frame_start).prefix("Start: "));
                    ui.add(egui::DragValue::new(&mut g.project.timeline.frame_end).prefix("End: "));
                    ui.add(egui::DragValue::new(&mut g.project.timeline.fps).range(1.0..=60.0).prefix("FPS: "));

                    ui.separator();
                    let active = g.project.grease_pencil.active_layer.clone();
                    let cur = g.project.timeline.current_frame;
                    if ui.button("+ Blank Key").clicked() {
                        g.push_undo("Insert keyframe");
                        let _ = g.project.grease_pencil.insert_frame(&active, cur, KeyframeType::Keyframe);
                    }
                    if ui.button("Dup Key").clicked() {
                        g.push_undo("Duplicate keyframe");
                        let _ = g.project.grease_pencil.duplicate_frame(&active, cur - 1, cur, false);
                    }
                    if ui.button("Copy (Ctrl+C)").on_hover_text("Copy selected timeline keyframe(s), or key at playhead").clicked() {
                        want_copy_keys = true;
                    }
                    let paste_label = if self.copied_keys.is_empty() {
                        "Paste (Ctrl+V)".to_string()
                    } else {
                        format!("Paste ({})", self.copied_keys.len())
                    };
                    if ui
                        .add_enabled(!self.copied_keys.is_empty(), egui::Button::new(paste_label))
                        .on_hover_text("Paste copied keyframe(s) at current playhead frame")
                        .clicked()
                    {
                        want_paste_keys = true;
                    }
                    if ui.button("End Hold").clicked() {
                        g.push_undo("Insert end frame");
                        let _ = g.project.grease_pencil.insert_end_frame(&active, cur);
                    }
                    if ui.button("Del Key").clicked() {
                        want_del_keys = true;
                    }
                    if ui.button("◆ Key Xform (I)").on_hover_text("Insert interpolated Layer Transform keyframe at current frame").clicked() {
                        let f_start = g.project.timeline.frame_start;
                        if let Ok(l) = g.project.grease_pencil.layer(&active) {
                            let (t, r, s) = l.transform_at(cur);
                            let interp = l
                                .transform_keys
                                .get(&cur)
                                .map(|k| k.interpolation)
                                .unwrap_or(TransformInterpolation::Smooth);
                            g.push_undo(format!("Key transform {active}@{cur}"));
                            let _ = g.project.grease_pencil.insert_layer_transform_key_with_baseline(
                                &active,
                                cur,
                                f_start,
                                LayerTransformKey::default(),
                                LayerTransformKey {
                                    translation: t,
                                    rotation: r,
                                    scale: s,
                                    interpolation: interp,
                                },
                            );
                            self.status_message = format!("Keyed transform on '{active}' at frame {cur}");
                            g.notify_changed(None);
                        }
                    }
                    if ui.button("Tween Keys").on_hover_text("Interpolate strokes smoothly between surrounding drawing keyframes on active layer").clicked() {
                        g.push_undo(format!("Tween strokes on {active}"));
                        match g.project.grease_pencil.interpolate_drawing_sequence(&active, cur, true) {
                            Ok(n) if n > 0 => {
                                self.status_message = format!("Interpolated {n} breakdown frame(s) on '{active}'");
                                g.notify_changed(None);
                            }
                            Ok(_) => {
                                self.status_message = "Need 2 drawing keyframes separated by at least 1 frame to tween".into();
                            }
                            Err(e) => {
                                self.status_message = format!("Tween error: {e}");
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.small(&self.status_message);
                    });
                });
                if want_copy_keys {
                    self.copy_timeline_keys();
                }
                if want_paste_keys {
                    self.paste_timeline_keys();
                }
                if want_del_keys {
                    self.delete_timeline_keys();
                }
                ui.separator();

                // Visual Grease Pencil Dope Sheet (drawing keys = orange/gold, transform keys = cyan)
                let (frame_start, frame_end, mut current_frame, rows) = {
                    let g = self.studio.read().unwrap();
                    let tl = &g.project.timeline;
                    let mut collected = Vec::new();
                    g.project.grease_pencil.root_group.collect_layers(true, true, &mut collected);
                    let rows: Vec<(String, Vec<(i32, KeyframeType, bool)>, Vec<i32>)> = collected
                        .into_iter()
                        .rev()
                        .map(|(l, _, _)| {
                            let keys = l
                                .frames
                                .iter()
                                .map(|(&k, f)| (k, f.keyframe_type, f.is_end()))
                                .collect();
                            let xform_keys = l.transform_keyframe_numbers();
                            (l.name.clone(), keys, xform_keys)
                        })
                        .collect();
                    (tl.frame_start, tl.frame_end.max(tl.frame_start + 1), tl.current_frame, rows)
                };

                let desired = Vec2::new(ui.available_width(), ui.available_height().max(70.0));
                let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, Color32::from_rgb(28, 30, 35));

                let label_w = 110.0;
                let track_left = rect.min.x + label_w;
                let track_w = (rect.width() - label_w).max(50.0);
                let frame_span = (frame_end - frame_start).max(1) as f32;

                let frame_to_x = |f: i32| -> f32 {
                    track_left + ((f - frame_start) as f32 / frame_span) * (track_w - 16.0) + 8.0
                };
                let x_to_frame = |x: f32| -> i32 {
                    let t = ((x - track_left - 8.0) / (track_w - 16.0)).clamp(0.0, 1.0);
                    frame_start + (t * frame_span).round() as i32
                };

                let header_h = 18.0;
                let row_h = 20.0;
                let shift_down = ui.input(|i| i.modifiers.shift);

                // Helper to hit-test a keyframe diamond at pointer `pos`
                let hit_key_at = |pos: Pos2| -> Option<(String, i32)> {
                    if pos.x < track_left || pos.y < rect.min.y + header_h {
                        return None;
                    }
                    let r_idx = ((pos.y - (rect.min.y + header_h)) / row_h).floor() as usize;
                    let (lname, keys, xform_keys) = rows.get(r_idx)?;
                    let mut best: Option<(i32, f32)> = None;
                    for &(kf, _, _) in keys {
                        let d = (frame_to_x(kf) - pos.x).abs();
                        if d <= 9.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                            best = Some((kf, d));
                        }
                    }
                    for &xf_kf in xform_keys {
                        let d = (frame_to_x(xf_kf) - pos.x).abs();
                        if d <= 9.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                            best = Some((xf_kf, d));
                        }
                    }
                    best.map(|(kf, _)| (lname.clone(), kf))
                };

                // Interactive Dope Sheet: Click key diamond to select, drag key to retime, or click/drag track to scrub!
                if response.clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some((lname, kf)) = hit_key_at(pos) {
                            if shift_down {
                                if let Some(idx) = self.selected_keys.iter().position(|k| k == &(lname.clone(), kf)) {
                                    self.selected_keys.remove(idx);
                                } else {
                                    self.selected_keys.push((lname.clone(), kf));
                                }
                            } else {
                                self.selected_keys = vec![(lname.clone(), kf)];
                            }
                            current_frame = kf;
                            if let Ok(mut g) = self.studio.write() {
                                g.project.timeline.current_frame = kf;
                                g.project.grease_pencil.active_layer = lname.clone();
                            }
                            self.status_message = format!(
                                "Selected {} keyframe(s) — Ctrl+C to copy, drag to retime, Del to remove",
                                self.selected_keys.len()
                            );
                        } else if pos.x >= track_left {
                            if !shift_down {
                                self.selected_keys.clear();
                            }
                            current_frame = x_to_frame(pos.x);
                            if let Ok(mut g) = self.studio.write() {
                                g.project.timeline.current_frame = current_frame;
                            }
                        }
                    }
                } else if response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some((lname, kf)) = hit_key_at(pos) {
                            if !self.selected_keys.contains(&(lname.clone(), kf)) {
                                if !shift_down {
                                    self.selected_keys.clear();
                                }
                                self.selected_keys.push((lname.clone(), kf));
                            }
                            if let Ok(mut g) = self.studio.write() {
                                g.push_undo("Move timeline keyframe(s)");
                            }
                            self.dragging_keys_last_frame = Some(kf);
                        } else {
                            self.dragging_keys_last_frame = None;
                        }
                    }
                } else if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(last_f) = self.dragging_keys_last_frame {
                            let new_f = x_to_frame(pos.x);
                            let delta = new_f - last_f;
                            if delta != 0 {
                                self.shift_selected_keys(delta);
                                self.dragging_keys_last_frame = Some(new_f);
                                current_frame = new_f;
                                if let Ok(mut g) = self.studio.write() {
                                    g.project.timeline.current_frame = current_frame;
                                }
                            }
                        } else if pos.x >= track_left {
                            current_frame = x_to_frame(pos.x);
                            if let Ok(mut g) = self.studio.write() {
                                g.project.timeline.current_frame = current_frame;
                            }
                        }
                    }
                } else if response.drag_stopped() {
                    self.dragging_keys_last_frame = None;
                }

                // Frame ticks header
                let step = if frame_span > 80.0 { 10 } else if frame_span > 30.0 { 5 } else { 1 };
                let mut f = frame_start;
                while f <= frame_end {
                    let x = frame_to_x(f);
                    painter.line_segment(
                        [Pos2::new(x, rect.min.y + header_h), Pos2::new(x, rect.max.y)],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 95, 105, 45)),
                    );
                    painter.text(
                        Pos2::new(x, rect.min.y + 2.0),
                        egui::Align2::CENTER_TOP,
                        format!("{f}"),
                        egui::FontId::monospace(10.0),
                        Color32::from_rgb(160, 165, 175),
                    );
                    f += step;
                }

                // Layer rows & keyframe diamonds (drawing keys + cyan transform keys + selection highlight)
                for (r_idx, (layer_name, keys, xform_keys)) in rows.iter().enumerate() {
                    let y0 = rect.min.y + header_h + r_idx as f32 * row_h;
                    if y0 > rect.max.y {
                        break;
                    }
                    let row_rect = Rect::from_min_max(
                        Pos2::new(rect.min.x, y0),
                        Pos2::new(rect.max.x, (y0 + row_h).min(rect.max.y)),
                    );
                    if r_idx % 2 == 1 {
                        painter.rect_filled(row_rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 8));
                    }
                    painter.text(
                        Pos2::new(rect.min.x + 8.0, y0 + row_h * 0.5),
                        egui::Align2::LEFT_CENTER,
                        layer_name,
                        egui::FontId::proportional(11.5),
                        Color32::from_rgb(210, 214, 222),
                    );

                    for &(kf, ktype, is_end) in keys {
                        if kf < frame_start || kf > frame_end {
                            continue;
                        }
                        let x = frame_to_x(kf);
                        let cy = y0 + row_h * 0.5;
                        let r = 4.5;
                        let diamond = vec![
                            Pos2::new(x, cy - r),
                            Pos2::new(x + r, cy),
                            Pos2::new(x, cy + r),
                            Pos2::new(x - r, cy),
                        ];
                        if is_end {
                            painter.add(egui::Shape::closed_line(
                                diamond,
                                Stroke::new(1.5_f32, Color32::from_rgb(180, 90, 90)),
                            ));
                        } else {
                            let rgb = ktype.ui_color_rgb();
                            painter.add(egui::Shape::convex_polygon(
                                diamond,
                                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                Stroke::new(1.0_f32, Color32::from_rgb(20, 22, 26)),
                            ));
                        }
                    }

                    // Cyan transform keyframe diamonds
                    for &xf_kf in xform_keys {
                        if xf_kf < frame_start || xf_kf > frame_end {
                            continue;
                        }
                        let x = frame_to_x(xf_kf);
                        let cy = y0 + row_h * 0.5;
                        let r = 3.8;
                        let diamond = vec![
                            Pos2::new(x, cy - r),
                            Pos2::new(x + r, cy),
                            Pos2::new(x, cy + r),
                            Pos2::new(x - r, cy),
                        ];
                        painter.add(egui::Shape::convex_polygon(
                            diamond,
                            Color32::from_rgb(56, 224, 255),
                            Stroke::new(1.0_f32, Color32::from_rgb(16, 28, 36)),
                        ));
                    }

                    // Bright white-gold highlight ring around selected Dope Sheet keyframes!
                    for (sel_l, sel_f) in &self.selected_keys {
                        if sel_l != layer_name || *sel_f < frame_start || *sel_f > frame_end {
                            continue;
                        }
                        let x = frame_to_x(*sel_f);
                        let cy = y0 + row_h * 0.5;
                        let r = 6.5;
                        let halo = vec![
                            Pos2::new(x, cy - r),
                            Pos2::new(x + r, cy),
                            Pos2::new(x, cy + r),
                            Pos2::new(x - r, cy),
                        ];
                        painter.add(egui::Shape::closed_line(
                            halo,
                            Stroke::new(1.8_f32, Color32::from_rgb(255, 240, 140)),
                        ));
                    }
                }

                // Blue Blender playhead line
                let px = frame_to_x(current_frame);
                painter.line_segment(
                    [Pos2::new(px, rect.min.y), Pos2::new(px, rect.max.y)],
                    Stroke::new(2.0_f32, Color32::from_rgb(76, 148, 255)),
                );
            });
    }

    fn build_export_opts(&self, project: &gp_core::GpProject) -> AnimationExportOptions {
        let mut opts = AnimationExportOptions::from_project(
            project,
            self.export_width,
            self.export_height,
            self.export_show_grid,
        );
        opts.transparent_bg = self.export_transparent_bg;
        opts
    }

    fn run_export_gif(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("animation.gif")
            .add_filter("Animated GIF", &["gif"])
            .save_file()
        {
            let (project, cam) = {
                let g = self.studio.read().unwrap();
                (g.project.clone(), g.camera.clone())
            };
            let opts = self.build_export_opts(&project);
            match export_gif(&project, &cam, &path, &opts) {
                Ok(n) => self.status_message = format!("Exported {n}-frame GIF to {}", path.display()),
                Err(e) => self.status_message = format!("GIF export error: {e}"),
            }
        }
    }

    fn run_export_video(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("animation.mp4")
            .add_filter("MP4 Video (H.264)", &["mp4"])
            .add_filter("WebM Video (VP9)", &["webm"])
            .save_file()
        {
            let (project, cam) = {
                let g = self.studio.read().unwrap();
                (g.project.clone(), g.camera.clone())
            };
            let opts = self.build_export_opts(&project);
            match export_video(&project, &cam, &path, &opts) {
                Ok(n) => self.status_message = format!("Exported {n}-frame video to {}", path.display()),
                Err(e) => self.status_message = format!("Video export error: {e}"),
            }
        }
    }

    fn run_export_png_sequence(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            let (project, cam) = {
                let g = self.studio.read().unwrap();
                (g.project.clone(), g.camera.clone())
            };
            let opts = self.build_export_opts(&project);
            match export_png_sequence(&project, &cam, &dir, &opts) {
                Ok(n) => self.status_message = format!("Exported {n} PNG frames to {}", dir.display()),
                Err(e) => self.status_message = format!("PNG sequence error: {e}"),
            }
        }
    }

    fn run_export_sprite_sheet(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("spritesheet.png")
            .add_filter("Sprite Sheet PNG", &["png"])
            .save_file()
        {
            let (project, cam) = {
                let g = self.studio.read().unwrap();
                (g.project.clone(), g.camera.clone())
            };
            let opts = self.build_export_opts(&project);
            let cols = if self.export_sheet_columns > 0 {
                Some(self.export_sheet_columns)
            } else {
                None
            };
            match export_sprite_sheet(&project, &cam, &path, &opts, cols) {
                Ok((n, atlas)) => {
                    self.status_message = format!(
                        "Exported {n}-frame sprite sheet to {} (+ {})",
                        path.display(),
                        atlas.file_name().and_then(|s| s.to_str()).unwrap_or("atlas.json")
                    );
                }
                Err(e) => self.status_message = format!("Sprite sheet error: {e}"),
            }
        }
    }

    fn show_export_window(&mut self, ctx: &egui::Context) {
        if !self.show_export_dialog {
            return;
        }
        let mut open = true;
        let (fs, fe, fps) = {
            let g = self.studio.read().unwrap();
            (
                g.project.timeline.frame_start,
                g.project.timeline.frame_end,
                g.project.timeline.fps,
            )
        };
        let frame_count = (fe - fs + 1).max(1);

        egui::Window::new("Export Animation")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Timeline: frames {fs}..={fe} ({frame_count} frames @ {fps:.1} fps)"
                ));
                ui.separator();

                ui.horizontal(|ui| {
                    ui.label("Preset:");
                    if ui.button("480p").clicked() {
                        self.export_width = 640;
                        self.export_height = 360;
                    }
                    if ui.button("540p").clicked() {
                        self.export_width = 960;
                        self.export_height = 540;
                    }
                    if ui.button("720p").clicked() {
                        self.export_width = 1280;
                        self.export_height = 720;
                    }
                    if ui.button("1080p").clicked() {
                        self.export_width = 1920;
                        self.export_height = 1080;
                    }
                    if ui.button("256px Sprite").clicked() {
                        self.export_width = 256;
                        self.export_height = 256;
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Resolution:");
                    ui.add(egui::DragValue::new(&mut self.export_width).range(64..=3840).prefix("W: "));
                    ui.add(egui::DragValue::new(&mut self.export_height).range(64..=2160).prefix("H: "));
                });

                ui.checkbox(&mut self.export_show_grid, "Include 3D Grid & Axes");
                ui.checkbox(
                    &mut self.export_transparent_bg,
                    "Transparent Background (PNG Seq / Sprite Sheet / WebM)",
                );
                ui.horizontal(|ui| {
                    ui.label("Sprite Sheet Columns (0 = auto):");
                    ui.add(egui::DragValue::new(&mut self.export_sheet_columns).range(0..=32));
                });

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Export Animated GIF (.gif)").clicked() {
                        self.run_export_gif();
                    }
                    if ui.button("Export Video (.mp4 / .webm)").clicked() {
                        self.run_export_video();
                    }
                    if ui.button("Export PNG Sequence").clicked() {
                        self.run_export_png_sequence();
                    }
                    if ui.button("Export Sprite Sheet").clicked() {
                        self.run_export_sprite_sheet();
                    }
                });
            });

        if !open {
            self.show_export_dialog = false;
        }
    }

    /// Populate a fun multi-layer animated 3D Grease Pencil showcase scene.
    fn load_demo_scene(&mut self) {
        let mut g = self.studio.write().unwrap();
        g.push_undo("Load demo scene");
        let mut project = gp_core::GpProject::default();
        project.timeline.frame_start = 1;
        project.timeline.frame_end = 24;
        project.timeline.current_frame = 1;
        project.timeline.fps = 12.0;

        let gp = &mut project.grease_pencil;
        gp.background_color = [0.95, 0.94, 0.91, 1.0];
        gp.add_layer("Stage", None);
        gp.insert_frame("Stage", 1, KeyframeType::Keyframe).ok();
        // Ground horizon & vector title on Stage layer
        gp.add_stroke(
            "Stage",
            1,
            primitives::make_line(Vec3::new(-3.2, 0.2, -1.2), Vec3::new(3.2, 0.2, -1.2), 16, 0.025, 0),
        )
        .ok();
        for s in primitives::make_vector_text(
            "GP3 RUST",
            Vec3::new(-1.85, 0.6, 1.6),
            0.55,
            DrawingPlane::FrontXZ,
            0.03,
            2,
        ) {
            gp.add_stroke("Stage", 1, s).ok();
        }

        // Bouncing squash-and-stretch ball on Lines layer across 12 keyframes (24 frames)
        for step in 0..12 {
            let f = step * 2 + 1;
            let t = step as f32 / 12.0;
            let phase = (t * std::f32::consts::PI).sin(); // 0 -> 1 -> 0
            let z = -0.78 + phase * 1.9;
            let squash = if phase < 0.15 { 1.28 } else { 0.88 + 0.12 * phase };
            let rx = 0.42 * squash;
            let rz = 0.42 / squash;
            gp.insert_frame("Lines", f, KeyframeType::Keyframe).ok();
            let ball = primitives::make_ellipse(
                Vec3::new(0.0, 0.0, z),
                rx,
                rz,
                32,
                DrawingPlane::FrontXZ,
                0.035,
                4,
            );
            gp.add_stroke("Lines", f, ball).ok();
        }
        gp.active_layer = "Lines".to_string();
        gp.onion_skinning.enabled = true;

        g.project = project;
        g.camera = ViewportCamera::perspective_3d();
        g.notify_changed(None);
        self.status_message = "Loaded 3D bouncing-ball demo — press Space to play or drag Middle Mouse to orbit!".into();
    }

    fn show_credits_window(&mut self, ctx: &egui::Context) {
        if !self.show_credits_dialog {
            return;
        }
        let mut open = self.show_credits_dialog;
        egui::Window::new("Credits & Attribution — Blender Grease Pencil")
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_width(500.0)
            .default_height(460.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading(
                        RichText::new("Built on Blender's Grease Pencil v3 Architecture")
                            .color(Color32::from_rgb(245, 165, 65)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        "RustGreasePencil is a standalone Rust adaptation of Blender's Grease Pencil v3 \
                         data model, modifiers, timeline semantics, and GPU stroke rendering. Full credit \
                         belongs to Blender, the Blender Foundation, and the Grease Pencil creators & contributors.",
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.hyperlink_to("Blender Website (blender.org)", "https://www.blender.org");
                        ui.label("•");
                        ui.hyperlink_to("Blender License", "https://www.blender.org/about/license");
                        ui.label("•");
                        ui.hyperlink_to(
                            "Blender AUTHORS",
                            "https://projects.blender.org/blender/blender/src/branch/main/AUTHORS",
                        );
                    });

                    ui.separator();
                    ui.label(RichText::new("Blender Foundation & Leadership").strong());
                    ui.label("• Blender Foundation & Blender Institute — Ton Roosendaal (Founder & Chairman)");
                    ui.label("• All Blender Authors & open-source contributors worldwide");

                    ui.add_space(6.0);
                    ui.label(RichText::new("Grease Pencil Creators & Module Team").strong());
                    let gp_credits = [
                        ("Joshua Leung (Aligorith)", "Original creator of Blender Grease Pencil"),
                        ("Antonio Vazquez", "Lead Grease Pencil developer (GPv2 & GPv3)"),
                        ("Falk David", "Grease Pencil v3 Module Lead & core architecture"),
                        ("Lukas Tönne", "Grease Pencil v3 core, modifiers & geometry systems"),
                        ("Clément Foucault", "Draw Manager, EEVEE & GPv3 GPU stroke shaders"),
                        ("Jacques Lucke & Hans Goudey", "CurvesGeometry & attribute systems powering GPv3"),
                        ("Casey Bianco-Davis", "Grease Pencil v3 tools & development"),
                        ("Yiming Wu", "Grease Pencil Line Art & rendering features"),
                        ("Matias Mendiola & Daniel Martinez Lara", "Grease Pencil design, brushes & artistic direction"),
                        ("Pratik Borhade, Sietse Brouwer & Campbell Barton", "Grease Pencil & Blender core contributions"),
                    ];
                    for (name, role) in gp_credits {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("• {name}")).strong());
                            ui.label(format!("— {role}"));
                        });
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("Open-Source Ecosystem").strong());
                    ui.label("• wgpu, egui / eframe / egui-wgpu, glam, earcutr, tokio, axum, serde, png, gif, clap, rfd");
                    ui.label("• Model Context Protocol (MCP 2025-03-26)");

                    ui.add_space(8.0);
                    ui.weak(
                        "Licensed under GNU GPL v3.0 or later (individual source files GPL-2.0-or-later), \
                         matching Blender. See CREDITS.md, LICENSE, LICENSE-GPL-2.0, and COPYING.",
                    );
                });
            });
        self.show_credits_dialog = open;
    }

    fn show_about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about_dialog {
            return;
        }
        let mut open = self.show_about_dialog;
        egui::Window::new("About RustGreasePencil — License")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.heading("RustGreasePencil");
                ui.label("Standalone Grease Pencil v3 Studio + MCP Server");
                ui.separator();
                ui.label(
                    "Licensed under the same GNU General Public License as Blender:\n\
                     • Combined program: GNU GPL v3.0 or later (GPL-3.0-or-later)\n\
                     • Individual source files: GNU GPL v2.0 or later (GPL-2.0-or-later)",
                );
                ui.add_space(6.0);
                ui.label(
                    "Grease Pencil v3 data model, rendering architecture, and modifiers are \
                     adapted from Blender (copyright Blender Authors & Blender Foundation).",
                );
                ui.add_space(6.0);
                ui.weak("This program comes with ABSOLUTELY NO WARRANTY. See LICENSE, LICENSE-GPL-2.0, and COPYING for details.");
            });
        self.show_about_dialog = open;
    }
}

impl eframe::App for GreasePencilApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.advance_playback(ctx);
        self.handle_global_shortcuts(ctx);

        self.show_top_bar(ctx);
        // Show bottom timeline BEFORE left/right side panels so the Dope Sheet spans the full window width!
        self.show_timeline_dopesheet(ctx);
        self.show_left_tool_shelf(ctx);
        self.show_right_inspector(ctx);
        self.show_export_window(ctx);
        self.show_credits_window(ctx);
        self.show_about_window(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                show_viewport(ui, &self.studio, &mut self.interaction);
            });
    }
}

/// Draw a dual-preview Grease Pencil material swatch (fill interior + stroke border + hidden slash).
fn draw_material_swatch(
    ui: &mut Ui,
    stroke_rgba: [f32; 4],
    fill_rgba: [f32; 4],
    show_stroke: bool,
    show_fill: bool,
    hidden: bool,
    size: f32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();

    // Neutral dark backdrop so translucent colors remain clearly visible
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(32, 34, 40));

    if show_fill {
        let f = gp_core::types::rgba_f32_to_u8(fill_rgba);
        painter.rect_filled(
            rect.shrink(2.0),
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(f[0], f[1], f[2], f[3].max(40)),
        );
    }
    if show_stroke {
        let s = gp_core::types::rgba_f32_to_u8(stroke_rgba);
        let col = Color32::from_rgba_unmultiplied(s[0], s[1], s[2], s[3].max(60));
        if show_fill {
            painter.rect_stroke(
                rect.shrink(1.0),
                CornerRadius::same(3),
                Stroke::new(2.2_f32, col),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(rect.shrink(1.5), CornerRadius::same(3), col);
        }
    } else if !show_fill {
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(3),
            Stroke::new(1.0_f32, Color32::from_rgb(95, 98, 108)),
            egui::StrokeKind::Inside,
        );
    }

    if hidden {
        painter.line_segment(
            [rect.left_bottom(), rect.right_top()],
            Stroke::new(1.6_f32, Color32::from_rgb(225, 85, 85)),
        );
    }
}

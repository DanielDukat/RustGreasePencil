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
    GpModifierKind, KeyframeType, LayerBlendMode, OnionSkinningMode, StrokeRenderMode,
};
use gp_mcp::SharedStudioState;
use gp_render::{
    export_gif, export_png_sequence, export_sprite_sheet, export_video, render_scene_png,
    AnimationExportOptions, ViewportCamera,
};

use crate::viewport::{show_viewport, ActiveTool, ViewportInteraction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Layers,
    Materials,
    Modifiers,
    OnionSkin,
    Mcp,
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
            show_credits_dialog: false,
            show_about_dialog: false,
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
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Space) {
                self.playing = !self.playing;
                self.last_tick = Instant::now();
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                if let Ok(mut g) = self.studio.write() {
                    let mut proj = g.project.clone();
                    if let Some(lbl) = g.history.undo(&mut proj) {
                        g.project = proj;
                        self.status_message = format!("Undo: {lbl}");
                    }
                }
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) {
                if let Ok(mut g) = self.studio.write() {
                    let mut proj = g.project.clone();
                    if let Some(lbl) = g.history.redo(&mut proj) {
                        g.project = proj;
                        self.status_message = format!("Redo: {lbl}");
                    }
                }
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                if let Ok(mut g) = self.studio.write() {
                    let end = g.project.timeline.frame_end;
                    g.project.timeline.current_frame = (g.project.timeline.current_frame + 1).min(end);
                }
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                if let Ok(mut g) = self.studio.write() {
                    let start = g.project.timeline.frame_start;
                    g.project.timeline.current_frame = (g.project.timeline.current_frame - 1).max(start);
                }
            }
            if i.key_pressed(egui::Key::Num1) {
                if let Ok(mut g) = self.studio.write() {
                    g.camera = ViewportCamera::front();
                }
            }
            if i.key_pressed(egui::Key::Num3) {
                if let Ok(mut g) = self.studio.write() {
                    g.camera = ViewportCamera::right();
                }
            }
            if i.key_pressed(egui::Key::Num7) {
                if let Ok(mut g) = self.studio.write() {
                    g.camera = ViewportCamera::top();
                }
            }
            if i.key_pressed(egui::Key::Num5) {
                if let Ok(mut g) = self.studio.write() {
                    g.camera.orthographic = !g.camera.orthographic;
                }
            }
            if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                if let Ok(mut g) = self.studio.write() {
                    let layer = g.project.grease_pencil.active_layer.clone();
                    let frame = g.project.timeline.current_frame;
                    if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&layer, frame, false) {
                        let before = drawing.strokes.len();
                        drawing.strokes.retain(|s| !s.selected);
                        if drawing.strokes.len() != before {
                            self.status_message = format!("Deleted {} selected stroke(s)", before - drawing.strokes.len());
                        }
                    }
                }
            }
        });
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
                    ui.checkbox(&mut g.project.grease_pencil.auto_keyframe, "AutoKey");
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
                    let start = g.project.timeline.frame_start;
                    let _ = g.project.grease_pencil.insert_frame(&actual, start, KeyframeType::Keyframe);
                    g.project.grease_pencil.active_layer = actual;
                }
            }
        });
        ui.separator();

        let layer_names: Vec<String> = {
            let g = self.studio.read().unwrap();
            g.project.grease_pencil.layer_names()
        };

        let mut layer_to_remove: Option<String> = None;
        let mut layer_to_move: Option<(String, isize)> = None;

        // Render top-to-bottom (reverse of bottom-to-top paint order, matching Blender Outliner)
        for name in layer_names.iter().rev() {
            let mut g = self.studio.write().unwrap();
            let is_active = g.project.grease_pencil.active_layer == *name;
            let (mut visible, mut locked, mut onion, mut opacity, key_count) = {
                let Ok(l) = g.project.grease_pencil.layer(name) else {
                    continue;
                };
                (l.visible, l.locked, l.use_onion_skinning, l.opacity, l.keyframe_numbers().len())
            };

            egui::Frame::group(ui.style())
                .fill(if is_active {
                    Color32::from_rgb(52, 68, 92)
                } else {
                    Color32::from_rgb(42, 44, 50)
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(is_active, RichText::new(name).strong()).clicked() {
                            g.project.grease_pencil.active_layer = name.clone();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if layer_names.len() > 1 && ui.small_button("X").clicked() {
                                layer_to_remove = Some(name.clone());
                            }
                            if ui.small_button("v").clicked() {
                                layer_to_move = Some((name.clone(), -1));
                            }
                            if ui.small_button("^").clicked() {
                                layer_to_move = Some((name.clone(), 1));
                            }
                            ui.checkbox(&mut locked, "L").on_hover_text("Lock layer");
                            ui.checkbox(&mut visible, "V").on_hover_text("Visible");
                        });
                    });
                    if is_active {
                        ui.horizontal(|ui| {
                            ui.label("Opacity");
                            ui.add(egui::Slider::new(&mut opacity, 0.0..=1.0));
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut onion, "Onion Skin");
                            ui.label(format!("{key_count} keyframe(s)"));
                        });
                        if let Ok(l) = g.project.grease_pencil.layer_mut(name) {
                            ui.horizontal(|ui| {
                                ui.label("Blend");
                                egui::ComboBox::from_id_salt(format!("bm_{name}"))
                                    .selected_text(format!("{:?}", l.blend_mode))
                                    .show_ui(ui, |ui| {
                                        for bm in [
                                            LayerBlendMode::Regular,
                                            LayerBlendMode::Multiply,
                                            LayerBlendMode::Add,
                                            LayerBlendMode::Subtract,
                                            LayerBlendMode::HardLight,
                                            LayerBlendMode::Divide,
                                        ] {
                                            ui.selectable_value(&mut l.blend_mode, bm, format!("{bm:?}"));
                                        }
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label("Depth Y");
                                ui.add(egui::DragValue::new(&mut l.translation[1]).speed(0.05));
                            });
                        }
                    }
                    if let Ok(l) = g.project.grease_pencil.layer_mut(name) {
                        l.visible = visible;
                        l.locked = locked;
                        l.use_onion_skinning = onion;
                        l.opacity = opacity;
                    }
                });
        }

        if let Some(rem) = layer_to_remove {
            if let Ok(mut g) = self.studio.write() {
                g.push_undo(format!("Delete layer {rem}"));
                let _ = g.project.grease_pencil.remove_layer(&rem);
            }
        }
        if let Some((mv, delta)) = layer_to_move {
            if let Ok(mut g) = self.studio.write() {
                g.project.grease_pencil.root_group.move_layer(&mv, delta);
            }
        }
    }

    fn show_materials_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_material_name).desired_width(140.0));
            if ui.button("+ Material").clicked() {
                if let Ok(mut g) = self.studio.write() {
                    g.push_undo("Add material");
                    let idx = g.project.grease_pencil.add_material(GpMaterial::stroke_and_fill(
                        self.new_material_name.clone(),
                        [0.1, 0.1, 0.15, 1.0],
                        [0.35, 0.7, 0.95, 0.85],
                    ));
                    g.project.grease_pencil.active_material = idx;
                }
            }
        });
        ui.separator();

        let mut g = self.studio.write().unwrap();
        let active_idx = g.project.grease_pencil.active_material;
        let mut selected_mat: Option<usize> = None;
        for (i, mat) in g.project.grease_pencil.materials.iter().enumerate() {
            let is_sel = i == active_idx;
            ui.horizontal(|ui| {
                let s_u8 = gp_core::types::rgba_f32_to_u8(mat.stroke_rgba);
                let f_u8 = gp_core::types::rgba_f32_to_u8(mat.fill_rgba);
                let swatch = if mat.show_fill && !mat.show_stroke {
                    Color32::from_rgb(f_u8[0], f_u8[1], f_u8[2])
                } else {
                    Color32::from_rgb(s_u8[0], s_u8[1], s_u8[2])
                };
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(3), swatch);
                if ui.selectable_label(is_sel, format!("#{i} {}", mat.name)).clicked() {
                    selected_mat = Some(i);
                }
            });
        }
        if let Some(i) = selected_mat {
            g.project.grease_pencil.active_material = i;
        }

        ui.separator();
        let active = g.project.grease_pencil.active_material;
        if let Some(mat) = g.project.grease_pencil.materials.get_mut(active) {
            ui.label(RichText::new(format!("Active: {}", mat.name)).strong());
            ui.horizontal(|ui| {
                ui.checkbox(&mut mat.show_stroke, "Stroke");
                ui.color_edit_button_rgba_unmultiplied(&mut mat.stroke_rgba);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut mat.show_fill, "Fill");
                ui.color_edit_button_rgba_unmultiplied(&mut mat.fill_rgba);
            });
            ui.horizontal(|ui| {
                ui.label("Mode");
                egui::ComboBox::from_id_salt("mat_mode")
                    .selected_text(format!("{:?}", mat.mode))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Line, "Line");
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Dot, "Dots");
                        ui.selectable_value(&mut mat.mode, StrokeRenderMode::Square, "Squares");
                    });
            });
            ui.checkbox(&mut mat.hide, "Hide Material");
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
                // Playback & Keyframe toolbar
                ui.horizontal(|ui| {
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
                    if ui.button("End Hold").clicked() {
                        g.push_undo("Insert end frame");
                        let _ = g.project.grease_pencil.insert_end_frame(&active, cur);
                    }
                    if ui.button("Del Key").clicked() {
                        g.push_undo("Delete keyframe");
                        let _ = g.project.grease_pencil.remove_frame(&active, cur);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.small(&self.status_message);
                    });
                });
                ui.separator();

                // Visual Grease Pencil Dope Sheet
                let (frame_start, frame_end, mut current_frame, rows) = {
                    let g = self.studio.read().unwrap();
                    let tl = &g.project.timeline;
                    let mut collected = Vec::new();
                    g.project.grease_pencil.root_group.collect_layers(true, true, &mut collected);
                    let rows: Vec<(String, Vec<(i32, KeyframeType, bool)>)> = collected
                        .into_iter()
                        .rev()
                        .map(|(l, _, _)| {
                            let keys = l
                                .frames
                                .iter()
                                .map(|(&k, f)| (k, f.keyframe_type, f.is_end()))
                                .collect();
                            (l.name.clone(), keys)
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

                // Scrub timeline playhead when clicking/dragging track area
                if response.clicked() || response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.x >= track_left {
                            let t = ((pos.x - track_left - 8.0) / (track_w - 16.0)).clamp(0.0, 1.0);
                            current_frame = frame_start + (t * frame_span).round() as i32;
                            if let Ok(mut g) = self.studio.write() {
                                g.project.timeline.current_frame = current_frame;
                            }
                        }
                    }
                }

                // Frame ticks header
                let header_h = 18.0;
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

                // Layer rows & keyframe diamonds
                let row_h = 20.0;
                for (r_idx, (layer_name, keys)) in rows.iter().enumerate() {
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
        self.show_left_tool_shelf(ctx);
        self.show_right_inspector(ctx);
        self.show_timeline_dopesheet(ctx);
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

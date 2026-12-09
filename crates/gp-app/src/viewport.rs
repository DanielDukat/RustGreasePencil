// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Interactive 3D/2D Grease Pencil `wgpu` viewport integrated via `egui_wgpu::Callback`.

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Response, Sense, Stroke as EguiStroke, Ui};
use glam::Vec3;
use gp_core::{primitives, CurveType, DrawingPlane, Stroke, StrokePoint};
use gp_mcp::SharedStudioState;
use gp_render::{build_render_scene, GpWgpuRenderer, RenderSceneData, ViewportCamera};

/// Active interactive drawing/editing tool in the left shelf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Draw,
    Ink,
    Airbrush,
    Eraser,
    Line,
    Circle,
    Rectangle,
    Star,
    Select,
}

impl ActiveTool {
    pub fn label(self) -> &'static str {
        match self {
            ActiveTool::Draw => "Pencil",
            ActiveTool::Ink => "Ink Pen",
            ActiveTool::Airbrush => "Airbrush",
            ActiveTool::Eraser => "Eraser",
            ActiveTool::Line => "Line",
            ActiveTool::Circle => "Circle",
            ActiveTool::Rectangle => "Box",
            ActiveTool::Star => "Star",
            ActiveTool::Select => "Select",
        }
    }
}

/// Interactive brush & in-progress gesture state (GUI-thread only).
pub struct ViewportInteraction {
    pub tool: ActiveTool,
    pub brush_radius: f32,
    pub brush_opacity: f32,
    pub brush_hardness: f32,
    pub curve_type: CurveType,
    pub eraser_radius: f32,
    pub active_stroke: Option<Stroke>,
    pub drag_start_world: Option<Vec3>,
    pub drag_curr_world: Option<Vec3>,
}

impl Default for ViewportInteraction {
    fn default() -> Self {
        Self {
            tool: ActiveTool::Draw,
            brush_radius: 0.035,
            brush_opacity: 1.0,
            brush_hardness: 0.98,
            curve_type: CurveType::CatmullRom,
            eraser_radius: 0.16,
            active_stroke: None,
            drag_start_world: None,
            drag_curr_world: None,
        }
    }
}

impl ViewportInteraction {
    pub fn select_tool(&mut self, tool: ActiveTool) {
        self.tool = tool;
        match tool {
            ActiveTool::Draw => {
                self.brush_radius = 0.032;
                self.brush_opacity = 0.92;
                self.brush_hardness = 0.85;
            }
            ActiveTool::Ink => {
                self.brush_radius = 0.042;
                self.brush_opacity = 1.0;
                self.brush_hardness = 1.0;
            }
            ActiveTool::Airbrush => {
                self.brush_radius = 0.12;
                self.brush_opacity = 0.45;
                self.brush_hardness = 0.2;
            }
            _ => {}
        }
    }
}

/// `egui_wgpu::CallbackTrait` payload that renders the evaluated Grease Pencil scene on the GPU.
struct GpViewportPaintCallback {
    camera: ViewportCamera,
    scene: Arc<RenderSceneData>,
    width: f32,
    height: f32,
}

impl egui_wgpu::CallbackTrait for GpViewportPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = callback_resources.get_mut::<GpWgpuRenderer>() {
            renderer.prepare(device, queue, &self.camera, self.width, self.height, &self.scene);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(renderer) = callback_resources.get::<GpWgpuRenderer>() {
            renderer.paint(render_pass);
        }
    }
}

/// Draw the interactive 3D/2D `wgpu` Grease Pencil viewport inside `ui`.
pub fn show_viewport(
    ui: &mut Ui,
    studio: &SharedStudioState,
    interaction: &mut ViewportInteraction,
) -> Response {
    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());

    // Handle keyboard camera & undo shortcuts when viewport or window has focus
    handle_viewport_input(ui, &response, rect, studio, interaction);

    // Snapshot evaluated scene + live preview stroke
    let (bg_color, camera, mut scene_data) = {
        let guard = studio.read().unwrap();
        let gp = &guard.project.grease_pencil;
        let frame = guard.project.timeline.current_frame;
        let mut eval = gp.evaluate(frame);

        // Append live in-progress stroke or primitive preview directly into the evaluated scene
        if let Some(preview_stroke) = build_preview_stroke(&guard.project.grease_pencil, interaction)
        {
            if let Some(target_layer) = eval
                .layers
                .iter_mut()
                .rev()
                .find(|l| !l.is_onion_ghost && l.layer_name == gp.active_layer)
            {
                target_layer.drawing.strokes.push(preview_stroke);
            } else {
                eval.layers.push(gp_core::EvaluatedLayer {
                    layer_name: gp.active_layer.clone(),
                    opacity: 1.0,
                    blend_mode: gp_core::LayerBlendMode::Regular,
                    transform: glam::Mat4::IDENTITY,
                    drawing: gp_core::Drawing {
                        strokes: vec![preview_stroke],
                    },
                    onion_tint: None,
                    is_onion_ghost: false,
                });
            }
        }

        let scene = build_render_scene(gp, &eval, guard.show_grid);
        (gp.background_color, guard.camera.clone(), scene)
    };

    // Paint canvas background color
    let bg_u8 = gp_core::types::rgba_f32_to_u8(bg_color);
    ui.painter().rect_filled(
        rect,
        0.0,
        Color32::from_rgba_unmultiplied(bg_u8[0], bg_u8[1], bg_u8[2], 255),
    );

    // Issue wgpu GPU paint callback
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    let _ = &mut scene_data;
    let cb = egui_wgpu::Callback::new_paint_callback(
        rect,
        GpViewportPaintCallback {
            camera: camera.clone(),
            scene: Arc::new(scene_data),
            width,
            height,
        },
    );
    ui.painter().add(cb);

    // Draw subtle HUD overlay (axis orientation / active plane / brush cursor)
    draw_viewport_hud(ui, rect, &response, &camera, studio, interaction);

    response
}

fn build_preview_stroke(
    gp: &gp_core::GreasePencil,
    interaction: &ViewportInteraction,
) -> Option<Stroke> {
    if let Some(ref s) = interaction.active_stroke {
        return Some(s.clone());
    }
    let (Some(a), Some(b)) = (interaction.drag_start_world, interaction.drag_curr_world) else {
        return None;
    };
    let mat = gp.active_material;
    let r = interaction.brush_radius;
    let plane = gp.drawing_plane;
    match interaction.tool {
        ActiveTool::Line => Some(primitives::make_line(a, b, 12, r, mat)),
        ActiveTool::Circle => {
            let rad = a.distance(b).max(0.05);
            Some(primitives::make_ellipse(a, rad, rad, 40, plane, r, mat))
        }
        ActiveTool::Rectangle => {
            let center = (a + b) * 0.5;
            let (w, h) = plane_extents(plane, a, b);
            Some(primitives::make_rectangle(center, w.max(0.05), h.max(0.05), plane, r, mat))
        }
        ActiveTool::Star => {
            let rad = a.distance(b).max(0.05);
            Some(primitives::make_star(a, rad, rad * 0.45, 5, std::f32::consts::FRAC_PI_2, plane, r, mat))
        }
        _ => None,
    }
}

fn plane_extents(plane: DrawingPlane, a: Vec3, b: Vec3) -> (f32, f32) {
    let d = (b - a).abs();
    match plane {
        DrawingPlane::FrontXZ | DrawingPlane::View => (d.x, d.z),
        DrawingPlane::TopXY => (d.x, d.y),
        DrawingPlane::SideYZ => (d.y, d.z),
    }
}

fn handle_viewport_input(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    studio: &SharedStudioState,
    interaction: &mut ViewportInteraction,
) {
    let modifiers = ui.input(|i| i.modifiers);
    let pointer_pos = response.interact_pointer_pos();
    let drag_delta = response.drag_delta();

    // 1. Scroll zoom when hovering viewport
    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            if let Ok(mut g) = studio.write() {
                g.camera.zoom(scroll * 0.02);
            }
        }
    }

    // 2. Camera orbit (Middle drag or Alt+Left drag) & Pan (Shift+Middle drag or Right drag)
    let is_middle = ui.input(|i| i.pointer.middle_down());
    let is_right = ui.input(|i| i.pointer.secondary_down());
    let is_left = ui.input(|i| i.pointer.primary_down());

    if response.dragged() {
        if (is_middle && modifiers.shift) || is_right {
            if let Ok(mut g) = studio.write() {
                g.camera.pan(drag_delta.x, drag_delta.y, rect.height());
            }
            return;
        } else if is_middle || (is_left && modifiers.alt) {
            if let Ok(mut g) = studio.write() {
                g.camera.orbit(-drag_delta.x * 0.008, drag_delta.y * 0.008);
            }
            return;
        }
    }

    // 3. Interactive drawing / erasing / primitive placement on Left mouse
    let Some(pos) = pointer_pos else {
        // Commit if drag released outside
        if interaction.active_stroke.is_some() && !is_left {
            commit_active_stroke(studio, interaction);
        }
        return;
    };

    let local_x = pos.x - rect.min.x;
    let local_y = pos.y - rect.min.y;
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);

    let (camera, plane, active_layer, active_mat, frame) = {
        let g = studio.read().unwrap();
        (
            g.camera.clone(),
            g.project.grease_pencil.drawing_plane,
            g.project.grease_pencil.active_layer.clone(),
            g.project.grease_pencil.active_material,
            g.project.timeline.current_frame,
        )
    };

    let world_pt = camera.unproject_to_plane(local_x, local_y, w, h, plane, Vec3::ZERO);

    match interaction.tool {
        ActiveTool::Draw | ActiveTool::Ink | ActiveTool::Airbrush => {
            if response.drag_started_by(egui::PointerButton::Primary) && !modifiers.alt {
                if let Some(wp) = world_pt {
                    let mut s = Stroke::new(
                        vec![StrokePoint::new(wp.x, wp.y, wp.z, interaction.brush_radius)
                            .with_opacity(interaction.brush_opacity)],
                        active_mat,
                    );
                    s.hardness = interaction.brush_hardness;
                    s.curve_type = interaction.curve_type;
                    interaction.active_stroke = Some(s);
                }
            } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                if let (Some(wp), Some(ref mut s)) = (world_pt, &mut interaction.active_stroke) {
                    let should_add = s
                        .points
                        .last()
                        .map(|last| last.pos_vec3().distance(wp) > 0.02)
                        .unwrap_or(true);
                    if should_add {
                        s.points.push(
                            StrokePoint::new(wp.x, wp.y, wp.z, interaction.brush_radius)
                                .with_opacity(interaction.brush_opacity),
                        );
                    }
                }
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                commit_active_stroke(studio, interaction);
            } else if response.clicked_by(egui::PointerButton::Primary) && !modifiers.alt {
                if let Some(wp) = world_pt {
                    let mut s = Stroke::new(
                        vec![StrokePoint::new(wp.x, wp.y, wp.z, interaction.brush_radius)
                            .with_opacity(interaction.brush_opacity)],
                        active_mat,
                    );
                    s.hardness = interaction.brush_hardness;
                    if let Ok(mut g) = studio.write() {
                        g.push_undo("Draw dot");
                        let _ = g.project.grease_pencil.add_stroke(&active_layer, frame, s);
                        g.notify_changed(None);
                    }
                }
            }
        }
        ActiveTool::Eraser => {
            if (response.dragged_by(egui::PointerButton::Primary)
                || response.clicked_by(egui::PointerButton::Primary))
                && !modifiers.alt
            {
                if let Some(wp) = world_pt {
                    if let Ok(mut g) = studio.write() {
                        if response.drag_started_by(egui::PointerButton::Primary)
                            || response.clicked_by(egui::PointerButton::Primary)
                        {
                            g.push_undo("Erase stroke");
                        }
                        if let Ok(drawing) = g
                            .project
                            .grease_pencil
                            .drawing_for_edit(&active_layer, frame, false)
                        {
                            let removed = drawing.erase_sphere(wp, interaction.eraser_radius);
                            if removed > 0 {
                                g.notify_changed(None);
                            }
                        }
                    }
                }
            }
        }
        ActiveTool::Line | ActiveTool::Circle | ActiveTool::Rectangle | ActiveTool::Star => {
            if response.drag_started_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.drag_start_world = world_pt;
                interaction.drag_curr_world = world_pt;
            } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.drag_curr_world = world_pt;
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Ok(mut g) = studio.write() {
                    if let Some(s) = build_preview_stroke(&g.project.grease_pencil, interaction) {
                        g.push_undo(format!("Draw {}", interaction.tool.label()));
                        let _ = g.project.grease_pencil.add_stroke(&active_layer, frame, s);
                        g.notify_changed(None);
                    }
                }
                interaction.drag_start_world = None;
                interaction.drag_curr_world = None;
            }
        }
        ActiveTool::Select => {
            if response.clicked_by(egui::PointerButton::Primary) && !modifiers.alt {
                if let Some(wp) = world_pt {
                    if let Ok(mut g) = studio.write() {
                        if let Ok(drawing) = g
                            .project
                            .grease_pencil
                            .drawing_for_edit(&active_layer, frame, false)
                        {
                            let mut best: Option<(usize, f32)> = None;
                            for (i, s) in drawing.strokes.iter().enumerate() {
                                let d = s.distance_to_point(wp);
                                if d < 0.25 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                                    best = Some((i, d));
                                }
                            }
                            if !modifiers.shift {
                                for s in &mut drawing.strokes {
                                    s.selected = false;
                                }
                            }
                            if let Some((idx, _)) = best {
                                drawing.strokes[idx].selected = !drawing.strokes[idx].selected;
                            }
                            g.notify_changed(None);
                        }
                    }
                }
            }
        }
    }
}

fn commit_active_stroke(studio: &SharedStudioState, interaction: &mut ViewportInteraction) {
    let Some(stroke) = interaction.active_stroke.take() else {
        return;
    };
    if stroke.points.is_empty() {
        return;
    }
    if let Ok(mut g) = studio.write() {
        let layer = g.project.grease_pencil.active_layer.clone();
        let frame = g.project.timeline.current_frame;
        g.push_undo("Draw stroke");
        let _ = g.project.grease_pencil.add_stroke(&layer, frame, stroke);
        g.notify_changed(None);
    }
}

fn draw_viewport_hud(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    camera: &ViewportCamera,
    studio: &SharedStudioState,
    interaction: &ViewportInteraction,
) {
    let painter = ui.painter_at(rect);

    // Top-left viewport info badge (Blender-style)
    let (layer_name, frame, plane, ortho) = {
        let g = studio.read().unwrap();
        (
            g.project.grease_pencil.active_layer.clone(),
            g.project.timeline.current_frame,
            g.project.grease_pencil.drawing_plane,
            g.camera.orthographic,
        )
    };
    let hud_text = format!(
        "({}) {} | Frame {} | Plane: {:?} | Tool: {}",
        if ortho { "Ortho" } else { "Persp" },
        layer_name,
        frame,
        plane,
        interaction.tool.label()
    );
    painter.text(
        Pos2::new(rect.min.x + 12.0, rect.min.y + 10.0),
        egui::Align2::LEFT_TOP,
        hud_text,
        egui::FontId::monospace(12.0),
        Color32::from_rgba_unmultiplied(30, 32, 38, 210),
    );

    // Draw brush/eraser ring cursor when hovering
    if response.hovered() {
        if let Some(pos) = response.hover_pos() {
            let world_r = if interaction.tool == ActiveTool::Eraser {
                interaction.eraser_radius
            } else {
                interaction.brush_radius
            };
            let px_r = camera
                .world_radius_to_pixels(camera.target, world_r, rect.width(), rect.height())
                .clamp(4.0, 120.0);
            let ring_col = if interaction.tool == ActiveTool::Eraser {
                Color32::from_rgba_unmultiplied(220, 70, 70, 200)
            } else {
                Color32::from_rgba_unmultiplied(40, 45, 55, 160)
            };
            painter.circle_stroke(pos, px_r, EguiStroke::new(1.25_f32, ring_col));
        }
    }
}

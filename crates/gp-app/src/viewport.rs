// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Interactive 3D/2D Grease Pencil `wgpu` viewport integrated via `egui_wgpu::Callback`.

use std::sync::Arc;

use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke as EguiStroke, Ui};
use glam::{Mat4, Quat, Vec2, Vec3};
use gp_core::{
    primitives, CurveType, DrawingPlane, GreasePencil, LayerTransformKey, Stroke, StrokePoint,
    TransformInterpolation,
};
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

/// Transform sub-mode for the Select tool (Move `G`, Rotate `R`, Scale `S`, Pivot `P`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectTransformMode {
    #[default]
    Move,
    Rotate,
    Scale,
    Pivot,
}

impl SelectTransformMode {
    pub fn label(self) -> &'static str {
        match self {
            SelectTransformMode::Move => "Move (G)",
            SelectTransformMode::Rotate => "Rotate (R)",
            SelectTransformMode::Scale => "Scale (S)",
            SelectTransformMode::Pivot => "Pivot (P)",
        }
    }
}

/// Whether Select transforms individual Strokes (frame-by-frame) or the Active Layer (auto-interpolated!).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectTarget {
    #[default]
    Layer,
    Strokes,
}

/// Interactive brush, primitive, and selection gesture state (GUI-thread only).
pub struct ViewportInteraction {
    pub tool: ActiveTool,
    pub select_mode: SelectTransformMode,
    pub select_target: SelectTarget,
    pub brush_radius: f32,
    pub brush_opacity: f32,
    pub brush_hardness: f32,
    pub curve_type: CurveType,
    pub eraser_radius: f32,
    pub active_stroke: Option<Stroke>,
    pub drag_start_world: Option<Vec3>,
    pub drag_curr_world: Option<Vec3>,
    /// Select tool: moving/rotating/scaling selected strokes or active layer.
    pub select_transforming: bool,
    pub select_last_world: Option<Vec3>,
    pub select_layer_baseline: Option<LayerTransformKey>,
    pub select_pivot_local: Vec3,
    pub select_pivot_screen: Option<Pos2>,
    pub select_last_angle: f32,
    pub select_last_dist: f32,
    pub select_accum_label: Option<String>,
    /// Select tool: marquee box selection in viewport-local pixel coordinates.
    pub select_box_start: Option<Pos2>,
    pub select_box_curr: Option<Pos2>,
    /// Optional transient HUD warning (e.g. trying to draw on a locked/hidden layer).
    pub hud_notice: Option<String>,
}

impl Default for ViewportInteraction {
    fn default() -> Self {
        Self {
            tool: ActiveTool::Draw,
            select_mode: SelectTransformMode::Move,
            select_target: SelectTarget::Layer,
            brush_radius: 0.035,
            brush_opacity: 1.0,
            brush_hardness: 0.98,
            curve_type: CurveType::CatmullRom,
            eraser_radius: 0.16,
            active_stroke: None,
            drag_start_world: None,
            drag_curr_world: None,
            select_transforming: false,
            select_last_world: None,
            select_layer_baseline: None,
            select_pivot_local: Vec3::ZERO,
            select_pivot_screen: None,
            select_last_angle: 0.0,
            select_last_dist: 1.0,
            select_accum_label: None,
            select_box_start: None,
            select_box_curr: None,
            hud_notice: None,
        }
    }
}

impl ViewportInteraction {
    pub fn select_tool(&mut self, tool: ActiveTool) {
        self.tool = tool;
        self.active_stroke = None;
        self.drag_start_world = None;
        self.drag_curr_world = None;
        self.cancel_select_gesture();
        self.hud_notice = None;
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

    pub fn cancel_select_gesture(&mut self) {
        self.select_transforming = false;
        self.select_last_world = None;
        self.select_layer_baseline = None;
        self.select_pivot_screen = None;
        self.select_accum_label = None;
        self.select_box_start = None;
        self.select_box_curr = None;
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

    // Handle camera & active tool interaction
    handle_viewport_input(ui, &response, rect, studio, interaction);

    // Snapshot evaluated scene + live preview stroke
    let (bg_color, camera, scene_data) = {
        let guard = studio.read().unwrap();
        let gp = &guard.project.grease_pencil;
        let frame = guard.project.timeline.current_frame;
        let mut eval = gp.evaluate(frame);

        // Append live in-progress stroke or primitive preview onto the active layer (respecting evaluated transform)
        if let Some(preview_stroke) = build_preview_stroke(gp, interaction) {
            if let Some(target_layer) = eval
                .layers
                .iter_mut()
                .rev()
                .find(|l| !l.is_onion_ghost && l.layer_name == gp.active_layer)
            {
                target_layer.drawing.strokes.push(preview_stroke);
            } else {
                let transform = gp
                    .layer(&gp.active_layer)
                    .map(|l| l.local_transform_at(frame))
                    .unwrap_or(Mat4::IDENTITY);
                eval.layers.push(gp_core::EvaluatedLayer {
                    layer_name: gp.active_layer.clone(),
                    opacity: gp.layer(&gp.active_layer).map(|l| l.opacity).unwrap_or(1.0),
                    blend_mode: gp
                        .layer(&gp.active_layer)
                        .map(|l| l.blend_mode)
                        .unwrap_or(gp_core::LayerBlendMode::Regular),
                    transform,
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

    // Draw HUD overlay (selection bounding box, control points, pivot, marquee rect, brush cursor, notices)
    draw_viewport_hud(ui, rect, &response, &camera, studio, interaction);

    response
}

fn build_preview_stroke(gp: &GreasePencil, interaction: &ViewportInteraction) -> Option<Stroke> {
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
            Some(primitives::make_rectangle(
                center,
                w.max(0.05),
                h.max(0.05),
                plane,
                r,
                mat,
            ))
        }
        ActiveTool::Star => {
            let rad = a.distance(b).max(0.05);
            Some(primitives::make_star(
                a,
                rad,
                rad * 0.45,
                5,
                std::f32::consts::FRAC_PI_2,
                plane,
                r,
                mat,
            ))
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

/// Active layer evaluated transform & editability info at `frame`.
struct LayerEditContext {
    name: String,
    origin: Vec3,
    transform: Mat4,
    inv_transform: Mat4,
    locked: bool,
    visible: bool,
}

fn active_layer_context(gp: &GreasePencil, frame: i32) -> LayerEditContext {
    if let Ok(layer) = gp.layer(&gp.active_layer) {
        let (tr, _, _) = layer.transform_at(frame);
        let xf = layer.local_transform_at(frame);
        LayerEditContext {
            name: layer.name.clone(),
            origin: Vec3::from_array(tr),
            transform: xf,
            inv_transform: xf.inverse(),
            locked: layer.locked,
            visible: layer.visible,
        }
    } else {
        LayerEditContext {
            name: gp.active_layer.clone(),
            origin: Vec3::ZERO,
            transform: Mat4::IDENTITY,
            inv_transform: Mat4::IDENTITY,
            locked: false,
            visible: true,
        }
    }
}

/// Compute local-space centroid of all selected strokes on `layer_name` at `frame`.
pub fn selected_strokes_centroid(gp: &GreasePencil, layer_name: &str, frame: i32) -> Option<Vec3> {
    let layer = gp.layer(layer_name).ok()?;
    let d_idx = layer.drawing_index_at(frame)?;
    let drawing = gp.drawings.get(d_idx)?;
    let mut min_v = Vec3::splat(f32::INFINITY);
    let mut max_v = Vec3::splat(f32::NEG_INFINITY);
    let mut any = false;
    for s in &drawing.strokes {
        if !s.selected {
            continue;
        }
        if let Some((a, b)) = s.bounds() {
            min_v = min_v.min(a);
            max_v = max_v.max(b);
            any = true;
        }
    }
    if any {
        Some((min_v + max_v) * 0.5)
    } else {
        None
    }
}

/// Screen-space distance from point `p` to line segment `a..b`.
fn dist_point_to_seg_2d(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = (p - a).dot(ab) / len_sq;
    p.distance(a + ab * t.clamp(0.0, 1.0))
}

/// Even-odd 2D point-in-polygon check for clicking inside filled Grease Pencil shapes.
fn point_in_polygon_2d(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        let crosses = (pi.y > p.y) != (pj.y > p.y);
        if crosses {
            let x_int = pj.x + (p.y - pj.y) * (pi.x - pj.x) / (pi.y - pj.y);
            if p.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Hit-test visible unlocked layers in top-to-bottom paint order in screen space.
/// Returns `(layer_name, stroke_index)`.
fn hit_test_screen(
    gp: &GreasePencil,
    camera: &ViewportCamera,
    frame: i32,
    sx: f32,
    sy: f32,
    w: f32,
    h: f32,
) -> Option<(String, usize)> {
    let mut layers = Vec::new();
    gp.root_group.collect_layers(true, true, &mut layers);
    let click = Vec2::new(sx, sy);

    let mut best_outline: Option<(String, usize, f32)> = None;
    let mut best_fill: Option<(String, usize)> = None;

    for (layer, visible, _) in layers.into_iter().rev() {
        if !visible || layer.locked || layer.opacity <= 0.001 {
            continue;
        }
        let Some(d_idx) = layer.drawing_index_at(frame) else {
            continue;
        };
        let Some(drawing) = gp.drawings.get(d_idx) else {
            continue;
        };
        let xf = layer.local_transform_at(frame);

        for (si, stroke) in drawing.strokes.iter().enumerate().rev() {
            let mat = gp.materials.get(stroke.material_index);
            if let Some(m) = mat {
                if m.hide {
                    continue;
                }
            }
            let eval_pts = stroke.evaluated_points();
            if eval_pts.is_empty() {
                continue;
            }
            let mut screen_pts = Vec::with_capacity(eval_pts.len());
            let mut max_px_r = 2.0f32;
            for pt in &eval_pts {
                let wp = xf.transform_point3(pt.pos_vec3());
                if let Some((sp, _, _)) = camera.project_point(wp, w, h) {
                    screen_pts.push(sp);
                    let pr = camera.world_radius_to_pixels(wp, pt.radius, w, h);
                    if pr > max_px_r {
                        max_px_r = pr;
                    }
                }
            }
            if screen_pts.is_empty() {
                continue;
            }

            let tol = (max_px_r + 6.0).clamp(10.0, 28.0);
            let mut min_d = f32::INFINITY;
            if screen_pts.len() == 1 {
                min_d = click.distance(screen_pts[0]);
            } else {
                let seg_count = if stroke.cyclic && screen_pts.len() > 2 {
                    screen_pts.len()
                } else {
                    screen_pts.len() - 1
                };
                for k in 0..seg_count {
                    let a = screen_pts[k];
                    let b = screen_pts[(k + 1) % screen_pts.len()];
                    let d = dist_point_to_seg_2d(click, a, b);
                    if d < min_d {
                        min_d = d;
                    }
                }
            }
            if min_d <= tol {
                let is_better = match &best_outline {
                    None => true,
                    Some((bl, _, bd)) => bl == &layer.name && min_d < *bd,
                };
                if is_better {
                    best_outline = Some((layer.name.clone(), si, min_d));
                }
            }

            let has_fill = mat.map(|m| m.show_fill).unwrap_or(false) || stroke.cyclic;
            if best_fill.is_none() && has_fill && screen_pts.len() >= 3 {
                if point_in_polygon_2d(click, &screen_pts) {
                    best_fill = Some((layer.name.clone(), si));
                }
            }
        }
        if let Some((lname, si, _)) = best_outline {
            return Some((lname, si));
        }
        if let Some(hit) = best_fill {
            return Some(hit);
        }
    }

    None
}

fn plane_rotation_axis(plane: DrawingPlane, camera: &ViewportCamera) -> Vec3 {
    match plane {
        DrawingPlane::FrontXZ => Vec3::Y,
        DrawingPlane::TopXY => Vec3::Z,
        DrawingPlane::SideYZ => Vec3::X,
        DrawingPlane::View => -camera.forward(),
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

    // 3. Interactive drawing / erasing / primitive placement / selection on Left mouse
    let Some(pos) = pointer_pos else {
        if interaction.active_stroke.is_some() && !is_left {
            commit_active_stroke(studio, interaction);
        }
        if (interaction.select_transforming || interaction.select_box_start.is_some()) && !is_left {
            interaction.cancel_select_gesture();
        }
        return;
    };

    let local_x = pos.x - rect.min.x;
    let local_y = pos.y - rect.min.y;
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);

    let (camera, plane, layer_ctx, active_mat, frame, auto_key) = {
        let g = studio.read().unwrap();
        let gp = &g.project.grease_pencil;
        let f = g.project.timeline.current_frame;
        (
            g.camera.clone(),
            gp.drawing_plane,
            active_layer_context(gp, f),
            gp.active_material,
            f,
            gp.auto_keyframe,
        )
    };

    let world_pt = camera.unproject_to_plane(local_x, local_y, w, h, plane, layer_ctx.origin);
    let local_pt = world_pt.map(|wp| layer_ctx.inv_transform.transform_point3(wp));

    // Guard edit tools when active layer is locked or hidden
    let is_edit_tool = interaction.tool != ActiveTool::Select;
    if is_edit_tool && (layer_ctx.locked || !layer_ctx.visible) {
        if response.clicked_by(egui::PointerButton::Primary)
            || response.drag_started_by(egui::PointerButton::Primary)
        {
            interaction.hud_notice = Some(if layer_ctx.locked {
                format!("Layer '{}' is LOCKED — unlock it in the Layers panel to edit", layer_ctx.name)
            } else {
                format!("Layer '{}' is HIDDEN — toggle visibility in Layers panel to edit", layer_ctx.name)
            });
        }
        return;
    }

    match interaction.tool {
        ActiveTool::Draw | ActiveTool::Ink | ActiveTool::Airbrush => {
            if response.drag_started_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.hud_notice = None;
                if let Some(lp) = local_pt {
                    let mut s = Stroke::new(
                        vec![StrokePoint::new(lp.x, lp.y, lp.z, interaction.brush_radius)
                            .with_opacity(interaction.brush_opacity)],
                        active_mat,
                    );
                    s.hardness = interaction.brush_hardness;
                    s.curve_type = interaction.curve_type;
                    interaction.active_stroke = Some(s);
                }
            } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                if let (Some(lp), Some(ref mut s)) = (local_pt, &mut interaction.active_stroke) {
                    let should_add = s
                        .points
                        .last()
                        .map(|last| last.pos_vec3().distance(lp) > 0.015)
                        .unwrap_or(true);
                    if should_add {
                        s.points.push(
                            StrokePoint::new(lp.x, lp.y, lp.z, interaction.brush_radius)
                                .with_opacity(interaction.brush_opacity),
                        );
                    }
                }
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                commit_active_stroke(studio, interaction);
            } else if response.clicked_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.hud_notice = None;
                if let Some(lp) = local_pt {
                    let mut s = Stroke::new(
                        vec![StrokePoint::new(lp.x, lp.y, lp.z, interaction.brush_radius)
                            .with_opacity(interaction.brush_opacity)],
                        active_mat,
                    );
                    s.hardness = interaction.brush_hardness;
                    if let Ok(mut g) = studio.write() {
                        g.push_undo("Draw dot");
                        let _ = g.project.grease_pencil.add_stroke(&layer_ctx.name, frame, s);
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
                interaction.hud_notice = None;
                if let Some(lp) = local_pt {
                    if let Ok(mut g) = studio.write() {
                        if response.drag_started_by(egui::PointerButton::Primary)
                            || response.clicked_by(egui::PointerButton::Primary)
                        {
                            g.push_undo("Erase stroke");
                        }
                        if let Ok(drawing) = g
                            .project
                            .grease_pencil
                            .drawing_for_edit(&layer_ctx.name, frame, auto_key)
                        {
                            let removed = drawing.erase_sphere(lp, interaction.eraser_radius);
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
                interaction.hud_notice = None;
                interaction.drag_start_world = local_pt;
                interaction.drag_curr_world = local_pt;
            } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.drag_curr_world = local_pt;
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Ok(mut g) = studio.write() {
                    if let Some(s) = build_preview_stroke(&g.project.grease_pencil, interaction) {
                        g.push_undo(format!("Draw {}", interaction.tool.label()));
                        let _ = g.project.grease_pencil.add_stroke(&layer_ctx.name, frame, s);
                        g.notify_changed(None);
                    }
                }
                interaction.drag_start_world = None;
                interaction.drag_curr_world = None;
            }
        }
        ActiveTool::Select => {
            // ---- MODE A: LAYER TRANSFORM (Directly moves/rotates/scales active layer or moves its Pivot!) ----
            if interaction.select_target == SelectTarget::Layer {
                // Pivot placement mode (P): click or drag anywhere to relocate rotation/scale center without moving art!
                if interaction.select_mode == SelectTransformMode::Pivot {
                    if (response.clicked_by(egui::PointerButton::Primary)
                        || response.drag_started_by(egui::PointerButton::Primary)
                        || response.dragged_by(egui::PointerButton::Primary))
                        && !modifiers.alt
                    {
                        if let Some(lp) = local_pt {
                            if let Ok(mut g) = studio.write() {
                                let active_l = g.project.grease_pencil.active_layer.clone();
                                if response.clicked_by(egui::PointerButton::Primary)
                                    || response.drag_started_by(egui::PointerButton::Primary)
                                {
                                    g.push_undo(format!("Move pivot of '{}'", active_l));
                                }
                                let _ = g.project.grease_pencil.set_layer_pivot(&active_l, frame, lp.to_array());
                                g.notify_changed(None);
                            }
                        }
                    }
                    return;
                }

                if response.clicked_by(egui::PointerButton::Primary) && !modifiers.alt {
                    // Clicking a stroke on another visible unlocked layer switches active_layer cleanly!
                    if let Ok(mut g) = studio.write() {
                        if let Some((hit_layer, _)) =
                            hit_test_screen(&g.project.grease_pencil, &camera, frame, local_x, local_y, w, h)
                        {
                            g.project.grease_pencil.active_layer = hit_layer;
                            g.notify_changed(None);
                        }
                    }
                } else if response.drag_started_by(egui::PointerButton::Primary) && !modifiers.alt {
                    interaction.hud_notice = None;
                    if let Ok(mut g) = studio.write() {
                        if let Some((hit_layer, _)) =
                            hit_test_screen(&g.project.grease_pencil, &camera, frame, local_x, local_y, w, h)
                        {
                            g.project.grease_pencil.active_layer = hit_layer;
                        }
                        let active_l = g.project.grease_pencil.active_layer.clone();
                        let locked = g.project.grease_pencil.layer(&active_l).map(|l| l.locked).unwrap_or(false);
                        if locked {
                            interaction.hud_notice = Some(format!(
                                "Layer '{active_l}' is LOCKED — unlock it in the Layers panel to transform"
                            ));
                            return;
                        }
                        let (base_t, base_r, base_s, interp, pivot_world) = g
                            .project
                            .grease_pencil
                            .layer(&active_l)
                            .map(|l| {
                                let (t, r, s) = l.transform_at(frame);
                                let ip = l
                                    .transform_keys
                                    .get(&frame)
                                    .map(|k| k.interpolation)
                                    .or_else(|| l.transform_keys.range(..=frame).next_back().map(|(_, k)| k.interpolation))
                                    .unwrap_or(TransformInterpolation::Smooth);
                                (t, r, s, ip, l.pivot_world_at(frame))
                            })
                            .unwrap_or(([0.0; 3], [0.0; 3], [1.0; 3], TransformInterpolation::Smooth, Vec3::ZERO));

                        let ctx_l = active_layer_context(&g.project.grease_pencil, frame);
                        let start_w = camera.unproject_to_plane(local_x, local_y, w, h, plane, ctx_l.origin);
                        let pivot_screen = camera
                            .project_point(pivot_world, w, h)
                            .map(|(sp, _, _)| Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y));

                        g.push_undo(format!("{} layer '{}'", interaction.select_mode.label(), active_l));
                        interaction.select_transforming = true;
                        interaction.select_last_world = start_w;
                        interaction.select_layer_baseline = Some(LayerTransformKey {
                            translation: base_t,
                            rotation: base_r,
                            scale: base_s,
                            interpolation: interp,
                        });
                        interaction.select_pivot_screen = pivot_screen;
                        if let Some(ps) = pivot_screen {
                            let d = pos - ps;
                            interaction.select_last_angle = d.y.atan2(d.x);
                            interaction.select_last_dist = d.length().max(12.0);
                        }
                    }
                } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                    if interaction.select_transforming {
                        if let Ok(mut g) = studio.write() {
                            let active_l = g.project.grease_pencil.active_layer.clone();
                            let f_start = g.project.timeline.frame_start;
                            let (mut loc, mut rot_v, mut scl, interp) = g
                                .project
                                .grease_pencil
                                .layer(&active_l)
                                .map(|l| {
                                    let (t, r, s) = l.transform_at(frame);
                                    let ip = l
                                        .transform_keys
                                        .get(&frame)
                                        .map(|k| k.interpolation)
                                        .or_else(|| l.transform_keys.range(..=frame).next_back().map(|(_, k)| k.interpolation))
                                        .unwrap_or(TransformInterpolation::Smooth);
                                    (t, r, s, ip)
                                })
                                .unwrap_or(([0.0; 3], [0.0; 3], [1.0; 3], TransformInterpolation::Smooth));

                            let mut changed_xf = false;
                            match interaction.select_mode {
                                SelectTransformMode::Move => {
                                    if let (Some(curr_w), Some(last_w)) = (world_pt, interaction.select_last_world) {
                                        let delta = curr_w - last_w;
                                        if delta.length_squared() > 1e-10 {
                                            loc[0] += delta.x;
                                            loc[1] += delta.y;
                                            loc[2] += delta.z;
                                            interaction.select_last_world = Some(curr_w);
                                            changed_xf = true;
                                        }
                                    }
                                }
                                SelectTransformMode::Rotate => {
                                    if let Some(ps) = interaction.select_pivot_screen {
                                        let d = pos - ps;
                                        if d.length() > 6.0 {
                                            let ang = d.y.atan2(d.x);
                                            let mut delta_ang = ang - interaction.select_last_angle;
                                            if delta_ang > std::f32::consts::PI {
                                                delta_ang -= std::f32::consts::TAU;
                                            } else if delta_ang < -std::f32::consts::PI {
                                                delta_ang += std::f32::consts::TAU;
                                            }
                                            if delta_ang.abs() > 1e-5 {
                                                rot_v[1] += delta_ang;
                                                interaction.select_last_angle = ang;
                                                changed_xf = true;
                                            }
                                        }
                                    }
                                }
                                SelectTransformMode::Scale => {
                                    if let Some(ps) = interaction.select_pivot_screen {
                                        let dist = (pos - ps).length().max(10.0);
                                        let ratio = (dist / interaction.select_last_dist.max(10.0)).clamp(0.5, 2.0);
                                        if (ratio - 1.0).abs() > 1e-4 {
                                            scl[0] = (scl[0] * ratio).clamp(0.05, 20.0);
                                            scl[1] = (scl[1] * ratio).clamp(0.05, 20.0);
                                            scl[2] = (scl[2] * ratio).clamp(0.05, 20.0);
                                            interaction.select_last_dist = dist;
                                            changed_xf = true;
                                        }
                                    }
                                }
                                SelectTransformMode::Pivot => {}
                            }

                            if changed_xf {
                                let new_key = LayerTransformKey {
                                    translation: loc,
                                    rotation: rot_v,
                                    scale: scl,
                                    interpolation: interp,
                                };
                                if auto_key {
                                    let base = interaction.select_layer_baseline.unwrap_or_default();
                                    let _ = g
                                        .project
                                        .grease_pencil
                                        .insert_layer_transform_key_with_baseline(
                                            &active_l,
                                            frame,
                                            f_start,
                                            base,
                                            new_key,
                                        );
                                } else if let Ok(l) = g.project.grease_pencil.layer_mut(&active_l) {
                                    // AutoKey is OFF: never auto-insert a keyframe!
                                    if l.transform_keys.is_empty() {
                                        l.translation = loc;
                                        l.rotation = rot_v;
                                        l.scale = scl;
                                    } else {
                                        // Hold as unkeyed pose on this frame until user presses `I` (or discards on scrub)
                                        l.unkeyed_transform = Some((frame, loc, rot_v, scl));
                                    }
                                }
                                g.notify_changed(None);
                            }
                        }
                    }
                } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                    interaction.cancel_select_gesture();
                }
                return;
            }

            // ---- MODE B: INDIVIDUAL STROKES SELECT / MOVE / ROTATE / SCALE ----
            if response.clicked_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.hud_notice = None;
                if let Ok(mut g) = studio.write() {
                    let hit = hit_test_screen(&g.project.grease_pencil, &camera, frame, local_x, local_y, w, h);
                    if let Some((hit_layer, hit_idx)) = hit {
                        if !modifiers.shift && g.project.grease_pencil.active_layer != hit_layer {
                            let old_layer = g.project.grease_pencil.active_layer.clone();
                            if let Ok(old_d) = g.project.grease_pencil.drawing_for_edit(&old_layer, frame, false) {
                                for s in &mut old_d.strokes {
                                    s.selected = false;
                                }
                            }
                        }
                        g.project.grease_pencil.active_layer = hit_layer.clone();
                        if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&hit_layer, frame, false) {
                            if !modifiers.shift {
                                for s in &mut drawing.strokes {
                                    s.selected = false;
                                }
                                if let Some(st) = drawing.strokes.get_mut(hit_idx) {
                                    st.selected = true;
                                }
                            } else if let Some(st) = drawing.strokes.get_mut(hit_idx) {
                                st.selected = !st.selected;
                            }
                            if let Some(st) = drawing.strokes.get(hit_idx) {
                                if st.selected {
                                    g.project.grease_pencil.active_material = st.material_index;
                                }
                            }
                        }
                        g.notify_changed(None);
                    } else if !modifiers.shift {
                        let cur = g.project.grease_pencil.active_layer.clone();
                        if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&cur, frame, false) {
                            for s in &mut drawing.strokes {
                                s.selected = false;
                            }
                        }
                        g.notify_changed(None);
                    }
                }
            } else if response.drag_started_by(egui::PointerButton::Primary) && !modifiers.alt {
                interaction.hud_notice = None;
                if let Ok(mut g) = studio.write() {
                    let existing_pivot = selected_strokes_centroid(
                        &g.project.grease_pencil,
                        &g.project.grease_pencil.active_layer,
                        frame,
                    );
                    let hit = hit_test_screen(&g.project.grease_pencil, &camera, frame, local_x, local_y, w, h);

                    // In Rotate/Scale mode with an active selection, dragging anywhere transforms the selection!
                    let start_rotate_or_scale = interaction.select_mode != SelectTransformMode::Move
                        && existing_pivot.is_some();

                    if hit.is_some() || start_rotate_or_scale {
                        if let Some((hit_layer, hit_idx)) = hit {
                            if !start_rotate_or_scale {
                                let already_selected = g
                                    .project
                                    .grease_pencil
                                    .layer(&hit_layer)
                                    .ok()
                                    .and_then(|l| l.drawing_index_at(frame))
                                    .and_then(|di| g.project.grease_pencil.drawings.get(di))
                                    .and_then(|d| d.strokes.get(hit_idx))
                                    .map(|s| s.selected)
                                    .unwrap_or(false);

                                if !already_selected {
                                    if !modifiers.shift && g.project.grease_pencil.active_layer != hit_layer {
                                        let old_layer = g.project.grease_pencil.active_layer.clone();
                                        if let Ok(old_d) = g.project.grease_pencil.drawing_for_edit(&old_layer, frame, false) {
                                            for s in &mut old_d.strokes {
                                                s.selected = false;
                                            }
                                        }
                                    }
                                    g.project.grease_pencil.active_layer = hit_layer.clone();
                                    if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&hit_layer, frame, false) {
                                        if !modifiers.shift {
                                            for s in &mut d.strokes {
                                                s.selected = false;
                                            }
                                        }
                                        if let Some(st) = d.strokes.get_mut(hit_idx) {
                                            st.selected = true;
                                            g.project.grease_pencil.active_material = st.material_index;
                                        }
                                    }
                                } else {
                                    g.project.grease_pencil.active_layer = hit_layer.clone();
                                }
                            }
                        }

                        let active_l = g.project.grease_pencil.active_layer.clone();
                        let new_ctx = active_layer_context(&g.project.grease_pencil, frame);
                        let pivot_local = selected_strokes_centroid(&g.project.grease_pencil, &active_l, frame)
                            .unwrap_or(Vec3::ZERO);
                        let pivot_world = new_ctx.transform.transform_point3(pivot_local);
                        let pivot_screen = camera
                            .project_point(pivot_world, w, h)
                            .map(|(sp, _, _)| Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y));

                        let start_w = camera.unproject_to_plane(local_x, local_y, w, h, plane, new_ctx.origin);
                        g.push_undo(format!("{} selected strokes", interaction.select_mode.label()));

                        // Respect AutoKey: clone held drawing onto a new keyframe BEFORE mutating!
                        if auto_key {
                            let _ = g.project.grease_pencil.drawing_for_edit(&active_l, frame, true);
                        }

                        interaction.select_transforming = true;
                        interaction.select_last_world = start_w;
                        interaction.select_pivot_local = pivot_local;
                        interaction.select_pivot_screen = pivot_screen;
                        if let Some(ps) = pivot_screen {
                            let d = pos - ps;
                            interaction.select_last_angle = d.y.atan2(d.x);
                            interaction.select_last_dist = d.length().max(12.0);
                        }
                        interaction.select_accum_label = None;
                        interaction.select_box_start = None;
                        interaction.select_box_curr = None;
                        g.notify_changed(None);
                    } else {
                        // Started dragging on empty canvas in Move mode -> Marquee Box Select!
                        interaction.cancel_select_gesture();
                        interaction.select_box_start = Some(pos);
                        interaction.select_box_curr = Some(pos);
                    }
                }
            } else if response.dragged_by(egui::PointerButton::Primary) && !modifiers.alt {
                if interaction.select_transforming {
                    match interaction.select_mode {
                        SelectTransformMode::Move => {
                            if let (Some(curr_w), Some(last_w)) = (world_pt, interaction.select_last_world) {
                                let delta_local = layer_ctx.inv_transform.transform_point3(curr_w)
                                    - layer_ctx.inv_transform.transform_point3(last_w);
                                if delta_local.length_squared() > 1e-10 {
                                    if let Ok(mut g) = studio.write() {
                                        let cur = g.project.grease_pencil.active_layer.clone();
                                        if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&cur, frame, false) {
                                            let xf = Mat4::from_translation(delta_local);
                                            for s in &mut drawing.strokes {
                                                if s.selected {
                                                    s.transform(xf);
                                                }
                                            }
                                        }
                                        g.notify_changed(None);
                                    }
                                    interaction.select_last_world = Some(curr_w);
                                }
                            }
                        }
                        SelectTransformMode::Rotate => {
                            if let Some(ps) = interaction.select_pivot_screen {
                                let d = pos - ps;
                                if d.length() > 6.0 {
                                    let ang = d.y.atan2(d.x);
                                    let mut delta_ang = ang - interaction.select_last_angle;
                                    if delta_ang > std::f32::consts::PI {
                                        delta_ang -= std::f32::consts::TAU;
                                    } else if delta_ang < -std::f32::consts::PI {
                                        delta_ang += std::f32::consts::TAU;
                                    }
                                    if delta_ang.abs() > 1e-5 {
                                        let axis = plane_rotation_axis(plane, &camera);
                                        let pivot = interaction.select_pivot_local;
                                        let xf = Mat4::from_translation(pivot)
                                            * Mat4::from_quat(Quat::from_axis_angle(axis, delta_ang))
                                            * Mat4::from_translation(-pivot);
                                        if let Ok(mut g) = studio.write() {
                                            let cur = g.project.grease_pencil.active_layer.clone();
                                            if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&cur, frame, false) {
                                                for s in &mut drawing.strokes {
                                                    if s.selected {
                                                        s.transform(xf);
                                                    }
                                                }
                                            }
                                            g.notify_changed(None);
                                        }
                                        interaction.select_last_angle = ang;
                                        interaction.select_accum_label = Some(format!(
                                            "Rotating ({:.1}°)",
                                            delta_ang.to_degrees()
                                        ));
                                    }
                                }
                            }
                        }
                        SelectTransformMode::Scale => {
                            if let Some(ps) = interaction.select_pivot_screen {
                                let dist = (pos - ps).length().max(10.0);
                                let ratio = (dist / interaction.select_last_dist.max(10.0)).clamp(0.5, 2.0);
                                if (ratio - 1.0).abs() > 1e-4 {
                                    let pivot = interaction.select_pivot_local;
                                    let xf = Mat4::from_translation(pivot)
                                        * Mat4::from_scale(Vec3::splat(ratio))
                                        * Mat4::from_translation(-pivot);
                                    if let Ok(mut g) = studio.write() {
                                        let cur = g.project.grease_pencil.active_layer.clone();
                                        if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&cur, frame, false) {
                                            for s in &mut drawing.strokes {
                                                if s.selected {
                                                    s.transform(xf);
                                                }
                                            }
                                        }
                                        g.notify_changed(None);
                                    }
                                    interaction.select_last_dist = dist;
                                    interaction.select_accum_label = Some(format!("Scaling ({:.0}%)", ratio * 100.0));
                                }
                            }
                        }
                        SelectTransformMode::Pivot => {}
                    }
                } else if interaction.select_box_start.is_some() {
                    interaction.select_box_curr = Some(pos);
                }
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                if interaction.select_transforming {
                    interaction.cancel_select_gesture();
                } else if let (Some(b0), Some(b1)) = (interaction.select_box_start.take(), interaction.select_box_curr.take()) {
                    let box_rect = Rect::from_two_pos(b0, b1);
                    if let Ok(mut g) = studio.write() {
                        let target_layer = g.project.grease_pencil.active_layer.clone();
                        let xf = g
                            .project
                            .grease_pencil
                            .layer(&target_layer)
                            .map(|l| l.local_transform_at(frame))
                            .unwrap_or(Mat4::IDENTITY);
                        let mut any_hit = false;
                        if let Ok(drawing) = g.project.grease_pencil.drawing_for_edit(&target_layer, frame, false) {
                            if !modifiers.shift {
                                for s in &mut drawing.strokes {
                                    s.selected = false;
                                }
                            }
                            for s in &mut drawing.strokes {
                                let hit = s.points.iter().any(|pt| {
                                    let wp = xf.transform_point3(pt.pos_vec3());
                                    if let Some((sp, _, _)) = camera.project_point(wp, w, h) {
                                        box_rect.contains(Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y))
                                    } else {
                                        false
                                    }
                                });
                                if hit {
                                    s.selected = true;
                                    any_hit = true;
                                }
                            }
                        }
                        if !any_hit {
                            let candidates: Vec<(String, Mat4)> = {
                                let mut ls = Vec::new();
                                g.project.grease_pencil.root_group.collect_layers(true, true, &mut ls);
                                ls.into_iter()
                                    .rev()
                                    .filter(|(l, vis, _)| *vis && !l.locked && l.name != target_layer)
                                    .map(|(l, _, _)| (l.name.clone(), l.local_transform_at(frame)))
                                    .collect()
                            };
                            for (lname, lxf) in candidates {
                                if let Ok(d) = g.project.grease_pencil.drawing_for_edit(&lname, frame, false) {
                                    let mut found = false;
                                    for s in &mut d.strokes {
                                        let hit = s.points.iter().any(|pt| {
                                            let wp = lxf.transform_point3(pt.pos_vec3());
                                            if let Some((sp, _, _)) = camera.project_point(wp, w, h) {
                                                box_rect.contains(Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y))
                                            } else {
                                                false
                                            }
                                        });
                                        if hit {
                                            s.selected = true;
                                            found = true;
                                        }
                                    }
                                    if found {
                                        g.project.grease_pencil.active_layer = lname;
                                        break;
                                    }
                                }
                            }
                        }
                        g.notify_changed(None);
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
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);

    // 1. Draw selection bounding box, control vertices, and Layer Pivot crosshair
    let (layer_name, frame, plane, ortho, mat_name, sel_count) = {
        let g = studio.read().unwrap();
        let gp = &g.project.grease_pencil;
        let f = g.project.timeline.current_frame;
        let mut selected_count = 0usize;
        if let Ok(layer) = gp.layer(&gp.active_layer) {
            // Draw Blender-style orange+white Layer Pivot / Origin crosshair when Select is in Layer mode!
            if interaction.tool == ActiveTool::Select && interaction.select_target == SelectTarget::Layer {
                let pw = layer.pivot_world_at(f);
                if let Some((sp, _, _)) = camera.project_point(pw, w, h) {
                    let c = Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y);
                    let outer_col = Color32::from_rgb(255, 148, 36);
                    let inner_col = Color32::WHITE;
                    painter.circle_stroke(c, 8.0, EguiStroke::new(2.0_f32, outer_col));
                    painter.circle_filled(c, 3.0, inner_col);
                    painter.line_segment([Pos2::new(c.x - 13.0, c.y), Pos2::new(c.x + 13.0, c.y)], EguiStroke::new(1.5_f32, outer_col));
                    painter.line_segment([Pos2::new(c.x, c.y - 13.0), Pos2::new(c.x, c.y + 13.0)], EguiStroke::new(1.5_f32, outer_col));
                    if interaction.select_mode == SelectTransformMode::Pivot {
                        painter.text(
                            Pos2::new(c.x + 12.0, c.y - 12.0),
                            egui::Align2::LEFT_BOTTOM,
                            "Pivot (click/drag to move)",
                            egui::FontId::proportional(11.5),
                            Color32::from_rgb(255, 225, 130),
                        );
                    }
                }
            }
            if let Some(d_idx) = layer.drawing_index_at(f) {
                if let Some(drawing) = gp.drawings.get(d_idx) {
                    let xf = layer.local_transform_at(f);
                    let mut min_p = Vec2::splat(f32::INFINITY);
                    let mut max_p = Vec2::splat(f32::NEG_INFINITY);
                    let sel_col = Color32::from_rgb(255, 148, 36);
                    let pt_col = Color32::from_rgba_unmultiplied(255, 185, 70, 220);

                    for s in &drawing.strokes {
                        if !s.selected {
                            continue;
                        }
                        selected_count += 1;
                        let step = (s.points.len() / 48).max(1);
                        for (idx, pt) in s.points.iter().enumerate() {
                            let wp = xf.transform_point3(pt.pos_vec3());
                            if let Some((sp, _, _)) = camera.project_point(wp, w, h) {
                                min_p = min_p.min(sp);
                                max_p = max_p.max(sp);
                                if idx % step == 0 {
                                    painter.circle_filled(
                                        Pos2::new(rect.min.x + sp.x, rect.min.y + sp.y),
                                        2.5,
                                        pt_col,
                                    );
                                }
                            }
                        }
                    }
                    if selected_count > 0 && min_p.x.is_finite() {
                        let bb = Rect::from_min_max(
                            Pos2::new(rect.min.x + min_p.x - 6.0, rect.min.y + min_p.y - 6.0),
                            Pos2::new(rect.min.x + max_p.x + 6.0, rect.min.y + max_p.y + 6.0),
                        );
                        painter.rect_stroke(
                            bb,
                            CornerRadius::same(2),
                            EguiStroke::new(1.5_f32, sel_col),
                            egui::StrokeKind::Middle,
                        );
                        for corner in [bb.left_top(), bb.right_top(), bb.left_bottom(), bb.right_bottom()] {
                            painter.rect_filled(
                                Rect::from_center_size(corner, egui::Vec2::splat(6.0)),
                                CornerRadius::same(1),
                                sel_col,
                            );
                        }
                        // Pivot crosshair at center of selection
                        let c = bb.center();
                        painter.line_segment(
                            [Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x + 6.0, c.y)],
                            EguiStroke::new(1.2_f32, Color32::from_rgb(90, 235, 255)),
                        );
                        painter.line_segment(
                            [Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x, c.y + 6.0)],
                            EguiStroke::new(1.2_f32, Color32::from_rgb(90, 235, 255)),
                        );
                    }
                }
            }
        }
        let mname = gp
            .materials
            .get(gp.active_material)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "None".into());
        (
            gp.active_layer.clone(),
            f,
            gp.drawing_plane,
            g.camera.orthographic,
            mname,
            selected_count,
        )
    };

    // Draw pivot-to-pointer guide line during active Rotate or Scale gesture
    if interaction.select_transforming && interaction.select_mode != SelectTransformMode::Move {
        if let (Some(ps), Some(cur_pos)) = (interaction.select_pivot_screen, response.interact_pointer_pos()) {
            painter.line_segment(
                [ps, cur_pos],
                EguiStroke::new(1.25_f32, Color32::from_rgb(90, 235, 255)),
            );
            painter.circle_filled(ps, 4.0, Color32::from_rgb(90, 235, 255));
        }
    }

    // 2. Draw marquee box-select rectangle while dragging
    if let (Some(b0), Some(b1)) = (interaction.select_box_start, interaction.select_box_curr) {
        let mrect = Rect::from_two_pos(b0, b1);
        painter.rect_filled(
            mrect,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(255, 148, 36, 36),
        );
        painter.rect_stroke(
            mrect,
            CornerRadius::same(2),
            EguiStroke::new(1.5_f32, Color32::from_rgb(255, 155, 45)),
            egui::StrokeKind::Middle,
        );
    }

    // 3. Top-left Blender-style HUD badge with high-contrast translucent pill
    let mode_suffix = if interaction.tool == ActiveTool::Select {
        let tgt = match interaction.select_target {
            SelectTarget::Layer => "Layer",
            SelectTarget::Strokes => "Strokes",
        };
        format!(" [{}: {}]", tgt, interaction.select_mode.label())
    } else {
        String::new()
    };
    let sel_suffix = if sel_count > 0 {
        format!(" | {sel_count} selected")
    } else {
        String::new()
    };
    let hud_text = format!(
        "({}) Layer: {} | Mat: {} | Frame {} | Plane: {:?} | Tool: {}{}{}",
        if ortho { "Ortho" } else { "Persp" },
        layer_name,
        mat_name,
        frame,
        plane,
        interaction.tool.label(),
        mode_suffix,
        sel_suffix
    );
    let galley = painter.layout_no_wrap(
        hud_text,
        egui::FontId::monospace(12.0),
        Color32::from_rgb(236, 238, 244),
    );
    let pill = Rect::from_min_size(
        Pos2::new(rect.min.x + 8.0, rect.min.y + 8.0),
        galley.size() + egui::Vec2::new(14.0, 8.0),
    );
    painter.rect_filled(
        pill,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(20, 22, 28, 195),
    );
    painter.galley(Pos2::new(rect.min.x + 15.0, rect.min.y + 12.0), galley, Color32::WHITE);

    // 4. Optional HUD warning banner (e.g. locked or hidden layer)
    if let Some(ref notice) = interaction.hud_notice {
        let ngalley = painter.layout_no_wrap(
            notice.clone(),
            egui::FontId::proportional(13.0),
            Color32::from_rgb(255, 220, 150),
        );
        let npill = Rect::from_min_size(
            Pos2::new(rect.min.x + 8.0, pill.max.y + 6.0),
            ngalley.size() + egui::Vec2::new(16.0, 8.0),
        );
        painter.rect_filled(
            npill,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(120, 48, 18, 220),
        );
        painter.galley(Pos2::new(rect.min.x + 16.0, pill.max.y + 10.0), ngalley, Color32::WHITE);
    }

    // 5. Draw brush/eraser ring cursor when hovering
    if response.hovered() && interaction.tool != ActiveTool::Select {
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
                Color32::from_rgba_unmultiplied(235, 80, 80, 210)
            } else {
                Color32::from_rgba_unmultiplied(245, 175, 75, 190)
            };
            painter.circle_stroke(pos, px_r, EguiStroke::new(1.25_f32, ring_col));
        }
    }
}

// SPDX-FileCopyrightText: 2023-2026 Blender Authors
// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Blender-style Z-up 3D/2D orbit camera with ray-plane unprojection for Grease Pencil drawing.

use glam::{Mat4, Vec2, Vec3, Vec4};
use gp_core::DrawingPlane;
use serde::{Deserialize, Serialize};

/// Blender-style Z-up orbit/pan/zoom camera.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewportCamera {
    pub target: Vec3,
    /// Azimuth around Z axis in radians. `0.0` places camera on `-Y` looking toward `+Y` (Front X-Z).
    pub yaw: f32,
    /// Elevation angle in radians (`0.0` = horizon, `+pi/2` = top down).
    pub pitch: f32,
    /// Distance from target.
    pub distance: f32,
    /// Vertical field of view in radians (perspective mode).
    pub fov_y_rad: f32,
    /// If true, uses orthographic projection.
    pub orthographic: bool,
    pub near: f32,
    pub far: f32,
}

impl Default for ViewportCamera {
    fn default() -> Self {
        Self::front()
    }
}

impl ViewportCamera {
    /// Blender Numpad 1: Front view looking along `+Y` onto the `X-Z` drawing plane.
    pub fn front() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            distance: 7.5,
            fov_y_rad: 42.0_f32.to_radians(),
            orthographic: false,
            near: 0.05,
            far: 500.0,
        }
    }

    /// Blender Numpad 7: Top view looking down `-Z` onto the `X-Y` plane.
    pub fn top() -> Self {
        Self {
            pitch: 1.56,
            ..Self::front()
        }
    }

    /// Blender Numpad 3: Right view looking along `-X` onto the `Y-Z` plane.
    pub fn right() -> Self {
        Self {
            yaw: std::f32::consts::FRAC_PI_2,
            ..Self::front()
        }
    }

    /// Three-quarter 3D perspective showcase angle.
    pub fn perspective_3d() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.55,
            pitch: 0.35,
            distance: 8.5,
            fov_y_rad: 45.0_f32.to_radians(),
            orthographic: false,
            near: 0.05,
            far: 500.0,
        }
    }

    /// World-space eye position.
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();
        // At yaw=0, pitch=0: eye is at (0, -distance, 0) looking toward (0, 0, 0).
        let offset = Vec3::new(sy * cp, -cy * cp, sp) * self.distance.max(0.1);
        self.target + offset
    }

    /// Unit forward vector from eye to target.
    pub fn forward(&self) -> Vec3 {
        (self.target - self.eye()).normalize_or_zero()
    }

    /// Camera right vector (Z-up).
    pub fn right_vec(&self) -> Vec3 {
        let fwd = self.forward();
        let up_ref = if fwd.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z };
        fwd.cross(up_ref).normalize_or_zero()
    }

    /// Camera true up vector.
    pub fn up_vec(&self) -> Vec3 {
        self.right_vec().cross(self.forward()).normalize_or_zero()
    }

    pub fn view_matrix(&self) -> Mat4 {
        let eye = self.eye();
        let up = self.up_vec();
        Mat4::look_at_rh(eye, self.target, up)
    }

    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        let aspect = aspect.max(0.05);
        if self.orthographic {
            let half_h = self.distance * (self.fov_y_rad * 0.5).tan();
            let half_w = half_h * aspect;
            Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, self.near, self.far)
        } else {
            Mat4::perspective_rh(self.fov_y_rad, aspect, self.near, self.far)
        }
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj_matrix(aspect) * self.view_matrix()
    }

    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        self.yaw += delta_yaw;
        self.pitch = (self.pitch + delta_pitch).clamp(-1.56, 1.56);
    }

    pub fn pan(&mut self, delta_screen_x: f32, delta_screen_y: f32, viewport_h: f32) {
        let world_per_px =
            (2.0 * self.distance * (self.fov_y_rad * 0.5).tan()) / viewport_h.max(1.0);
        let right = self.right_vec();
        let up = self.up_vec();
        self.target -= right * (delta_screen_x * world_per_px);
        self.target += up * (delta_screen_y * world_per_px);
    }

    pub fn zoom(&mut self, scroll_delta: f32) {
        let factor = (1.0 - scroll_delta * 0.1).clamp(0.5, 2.0);
        self.distance = (self.distance * factor).clamp(0.4, 120.0);
    }

    /// Project a world-space 3D point into pixel coordinates `(x, y, depth_ndc, clip_w)`.
    /// Origin `(0, 0)` is top-left of the viewport.
    pub fn project_point(&self, world: Vec3, width: f32, height: f32) -> Option<(Vec2, f32, f32)> {
        let vp = self.view_proj(width / height.max(1.0));
        let clip = vp * Vec4::new(world.x, world.y, world.z, 1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        let sx = (ndc.x * 0.5 + 0.5) * width;
        let sy = (0.5 - ndc.y * 0.5) * height;
        Some((Vec2::new(sx, sy), ndc.z, clip.w))
    }

    /// Convert a world-space Grease Pencil stroke radius to screen pixels at `world_pos`
    /// (mirrors `gpencil_stroke_thickness_modulate`).
    pub fn world_radius_to_pixels(
        &self,
        world_pos: Vec3,
        world_radius: f32,
        width: f32,
        height: f32,
    ) -> f32 {
        let aspect = width / height.max(1.0);
        let proj = self.proj_matrix(aspect);
        let clip = proj * self.view_matrix() * Vec4::new(world_pos.x, world_pos.y, world_pos.z, 1.0);
        let w = clip.w.abs().max(0.05);
        let px_radius = world_radius * proj.y_axis.y * (height * 0.5) / w;
        px_radius.max(0.65)
    }

    /// Construct a world-space ray `(origin, direction)` from viewport pixel `(sx, sy)`.
    pub fn screen_ray(&self, sx: f32, sy: f32, width: f32, height: f32) -> (Vec3, Vec3) {
        let ndc_x = (sx / width.max(1.0)) * 2.0 - 1.0;
        let ndc_y = 1.0 - (sy / height.max(1.0)) * 2.0;
        let inv_vp = self.view_proj(width / height.max(1.0)).inverse();

        let near_h = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far_h = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let near_p = near_h.truncate() / near_h.w;
        let far_p = far_h.truncate() / far_h.w;
        (near_p, (far_p - near_p).normalize_or_zero())
    }

    /// Unproject a viewport pixel `(sx, sy)` onto the active Grease Pencil `DrawingPlane`
    /// passing through `plane_origin`.
    pub fn unproject_to_plane(
        &self,
        sx: f32,
        sy: f32,
        width: f32,
        height: f32,
        plane: DrawingPlane,
        plane_origin: Vec3,
    ) -> Option<Vec3> {
        let (ray_origin, ray_dir) = self.screen_ray(sx, sy, width, height);
        let plane_normal = match plane {
            DrawingPlane::FrontXZ => Vec3::Y,
            DrawingPlane::TopXY => Vec3::Z,
            DrawingPlane::SideYZ => Vec3::X,
            DrawingPlane::View => -self.forward(),
        };
        let denom = ray_dir.dot(plane_normal);
        if denom.abs() < 1e-5 {
            // Ray nearly parallel to chosen plane; fall back to view-aligned plane
            let view_n = -self.forward();
            let d2 = ray_dir.dot(view_n);
            if d2.abs() < 1e-5 {
                return None;
            }
            let t = (plane_origin - ray_origin).dot(view_n) / d2;
            return Some(ray_origin + ray_dir * t);
        }
        let t = (plane_origin - ray_origin).dot(plane_normal) / denom;
        if t < 0.0 {
            return None;
        }
        Some(ray_origin + ray_dir * t)
    }

    /// Frame the camera cleanly around a 3D bounding box.
    pub fn frame_bounds(&mut self, min: Vec3, max: Vec3) {
        let center = (min + max) * 0.5;
        let extent = (max - min).length().max(1.0);
        self.target = center;
        self.distance = (extent / (2.0 * (self.fov_y_rad * 0.5).tan()) * 1.4).clamp(1.5, 80.0);
    }
}

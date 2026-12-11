// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use crate::branding::VIEWPORT_WATERMARK;
use crate::model::*;
use crate::physics::{corrosion_block_profile_at, SimFrame};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug)]
struct V3 {
    x: f32,
    y: f32,
    z: f32,
}

impl V3 {
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
    fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z)
            .sqrt()
            .max(1e-6)
    }
    fn norm(self) -> Self {
        self.scale(1.0 / self.len())
    }
}

struct Camera3D {
    yaw: f32,
    pitch: f32,
    dist: f32,
    focal: f32,
    center: Pos2,
}

impl Camera3D {
    fn transform(&self, p: V3) -> V3 {
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();
        let x1 = p.x * cy + p.z * sy;
        let z1 = -p.x * sy + p.z * cy;
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let y2 = p.y * cp - z1 * sp;
        let z2 = p.y * sp + z1 * cp;
        V3::new(x1, y2, z2 + self.dist)
    }

    fn transform_dir(&self, d: V3) -> V3 {
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();
        let x1 = d.x * cy + d.z * sy;
        let z1 = -d.x * sy + d.z * cy;
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let y2 = d.y * cp - z1 * sp;
        let z2 = d.y * sp + z1 * cp;
        V3::new(x1, y2, z2).norm()
    }

    fn project(&self, p: V3) -> Option<(Pos2, f32)> {
        let c = self.transform(p);
        if c.z < 15.0 {
            return None;
        }
        let s = self.focal / c.z;
        Some((
            Pos2::new(self.center.x + c.x * s, self.center.y - c.y * s),
            c.z,
        ))
    }
}

struct DrawQuad {
    pts: Vec<Pos2>,
    depth: f32,
    fill: Color32,
    stroke: Stroke,
}

struct Scene3D {
    quads: Vec<DrawQuad>,
    wireframe: bool,
    key_light: V3,
    fill_light: V3,
}

impl Scene3D {
    fn new(wireframe: bool) -> Self {
        Self {
            quads: Vec::with_capacity(3600),
            wireframe,
            key_light: V3::new(0.38, 0.78, -0.50).norm(),
            fill_light: V3::new(-0.55, 0.25, -0.60).norm(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_quad_smooth(
        &mut self,
        cam: &Camera3D,
        v0: V3,
        v1: V3,
        v2: V3,
        v3: V3,
        smooth_normal_world: Option<V3>,
        base: Color32,
        alpha: f32,
        metallic: bool,
        cull_backface: bool,
        depth_bias: f32,
        outline: Option<Color32>,
    ) {
        let c0 = cam.transform(v0);
        let c1 = cam.transform(v1);
        let c2 = cam.transform(v2);
        let c3 = cam.transform(v3);
        if c0.z < 20.0 || c1.z < 20.0 || c2.z < 20.0 || c3.z < 20.0 {
            return;
        }

        let face_n = c1.sub(c0).cross(c2.sub(c0)).norm();
        let view = V3::new(0.0, 0.0, -1.0);
        let n_cam = if let Some(wn) = smooth_normal_world {
            cam.transform_dir(wn)
        } else {
            face_n
        };

        if cull_backface && n_cam.dot(view) < -0.12 {
            return;
        }

        let n_shade = if n_cam.dot(view) < 0.0 {
            n_cam.scale(-1.0)
        } else {
            n_cam
        };
        let ndl_key = n_shade.dot(self.key_light).max(0.0);
        let ndl_fill = n_shade.dot(self.fill_light).max(0.0);
        let rim = (1.0 - n_shade.dot(view).abs()).powf(2.4) * 0.20;

        let half_key = self.key_light.add(view).norm();
        let spec = if metallic {
            n_shade.dot(half_key).max(0.0).powf(28.0) * 92.0
        } else {
            n_shade.dot(half_key).max(0.0).powf(11.0) * 30.0
        };

        let surface_grain = if metallic {
            let center = v0.add(v1).add(v2).add(v3).scale(0.25);
            0.97 + 0.025 * (center.x * 0.53 + center.y * 0.17).sin()
                + 0.015 * (center.z * 0.71 - center.x * 0.13).sin()
        } else {
            1.0
        };
        let shade =
            ((0.28 + 0.66 * ndl_key + 0.24 * ndl_fill + rim) * surface_grain).clamp(0.22, 1.25);

        let r = (base.r() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let g = (base.g() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let b = (base.b() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let a = (alpha * base.a() as f32).clamp(24.0, 255.0) as u8;

        let p0 = Pos2::new(
            cam.center.x + c0.x * cam.focal / c0.z,
            cam.center.y - c0.y * cam.focal / c0.z,
        );
        let p1 = Pos2::new(
            cam.center.x + c1.x * cam.focal / c1.z,
            cam.center.y - c1.y * cam.focal / c1.z,
        );
        let p2 = Pos2::new(
            cam.center.x + c2.x * cam.focal / c2.z,
            cam.center.y - c2.y * cam.focal / c2.z,
        );
        let p3 = Pos2::new(
            cam.center.x + c3.x * cam.focal / c3.z,
            cam.center.y - c3.y * cam.focal / c3.z,
        );

        let depth = 0.25 * (c0.z + c1.z + c2.z + c3.z) + depth_bias;
        let fill = Color32::from_rgba_unmultiplied(r, g, b, a);
        let stroke = if self.wireframe {
            Stroke::new(
                0.65_f32,
                Color32::from_rgba_unmultiplied(120, 200, 255, 115),
            )
        } else if let Some(oc) = outline {
            Stroke::new(0.85_f32, oc)
        } else {
            Stroke::NONE
        };
        let pts = if (p0.x - p3.x).abs() < 0.05 && (p0.y - p3.y).abs() < 0.05 {
            vec![p0, p1, p2]
        } else {
            vec![p0, p1, p2, p3]
        };
        self.quads.push(DrawQuad {
            pts,
            depth,
            fill,
            stroke,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn add_box(
        &mut self,
        cam: &Camera3D,
        origin: V3,
        ux: V3,
        uy: V3,
        uz: V3,
        hx: f32,
        hy: f32,
        hz: f32,
        col: Color32,
        alpha: f32,
        metallic: bool,
        depth_bias: f32,
        outline: Option<Color32>,
    ) {
        let p = |sx: f32, sy: f32, sz: f32| -> V3 {
            origin
                .add(ux.scale(sx * hx))
                .add(uy.scale(sy * hy))
                .add(uz.scale(sz * hz))
        };
        self.add_quad_smooth(
            cam,
            p(-1.0, -1.0, 1.0),
            p(1.0, -1.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(-1.0, 1.0, 1.0),
            Some(uz),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
        self.add_quad_smooth(
            cam,
            p(-1.0, -1.0, -1.0),
            p(-1.0, 1.0, -1.0),
            p(1.0, 1.0, -1.0),
            p(1.0, -1.0, -1.0),
            Some(uz.scale(-1.0)),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
        self.add_quad_smooth(
            cam,
            p(-1.0, 1.0, -1.0),
            p(-1.0, 1.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(1.0, 1.0, -1.0),
            Some(uy),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
        self.add_quad_smooth(
            cam,
            p(-1.0, -1.0, -1.0),
            p(1.0, -1.0, -1.0),
            p(1.0, -1.0, 1.0),
            p(-1.0, -1.0, 1.0),
            Some(uy.scale(-1.0)),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
        self.add_quad_smooth(
            cam,
            p(1.0, -1.0, -1.0),
            p(1.0, 1.0, -1.0),
            p(1.0, 1.0, 1.0),
            p(1.0, -1.0, 1.0),
            Some(ux),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
        self.add_quad_smooth(
            cam,
            p(-1.0, -1.0, -1.0),
            p(-1.0, -1.0, 1.0),
            p(-1.0, 1.0, 1.0),
            p(-1.0, 1.0, -1.0),
            Some(ux.scale(-1.0)),
            col,
            alpha,
            metallic,
            false,
            depth_bias,
            outline,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn add_cylinder(
        &mut self,
        cam: &Camera3D,
        base_center: V3,
        axis_up: V3,
        axis_x: V3,
        radius: f32,
        height: f32,
        segs: usize,
        col: Color32,
        alpha: f32,
        metallic: bool,
        depth_bias: f32,
    ) {
        let uy = axis_up.norm();
        let ux = axis_x.norm();
        let uz = ux.cross(uy).norm();
        let top_c = base_center.add(uy.scale(height));
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * TAU;
            let amid = 0.5 * (a0 + a1);
            let r0 = ux.scale(a0.cos() * radius).add(uz.scale(a0.sin() * radius));
            let r1 = ux.scale(a1.cos() * radius).add(uz.scale(a1.sin() * radius));
            let n_rad = ux.scale(amid.cos()).add(uz.scale(amid.sin())).norm();
            self.add_quad_smooth(
                cam,
                base_center.add(r0),
                base_center.add(r1),
                top_c.add(r1),
                top_c.add(r0),
                Some(n_rad),
                col,
                alpha,
                metallic,
                false,
                depth_bias,
                None,
            );
            // Top cap slice
            self.add_quad_smooth(
                cam,
                top_c,
                top_c.add(r0),
                top_c.add(r1),
                top_c,
                Some(uy),
                col,
                alpha,
                metallic,
                false,
                depth_bias - 0.2,
                None,
            );
        }
    }

    fn flush(mut self, painter: &egui::Painter) {
        self.quads.sort_by(|a, b| {
            b.depth
                .partial_cmp(&a.depth)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for q in self.quads {
            painter.add(Shape::convex_polygon(q.pts, q.fill, q.stroke));
        }
    }
}

/// Ray from `center` in 2D direction `(dx, dy)` intersected with axis-aligned box `[xmin..xmax] x [ymin..ymax]`
fn ray_rect_boundary(
    center: [f32; 2],
    dir: [f32; 2],
    xmin: f32,
    xmax: f32,
    ymin: f32,
    ymax: f32,
) -> [f32; 2] {
    let mut best_t = f32::MAX;
    if dir[0].abs() > 1e-5 {
        let tx1 = (xmin - center[0]) / dir[0];
        let tx2 = (xmax - center[0]) / dir[0];
        for t in [tx1, tx2] {
            if t > 0.0 {
                let y = center[1] + t * dir[1];
                if y >= ymin - 0.01 && y <= ymax + 0.01 && t < best_t {
                    best_t = t;
                }
            }
        }
    }
    if dir[1].abs() > 1e-5 {
        let ty1 = (ymin - center[1]) / dir[1];
        let ty2 = (ymax - center[1]) / dir[1];
        for t in [ty1, ty2] {
            if t > 0.0 {
                let x = center[0] + t * dir[0];
                if x >= xmin - 0.01 && x <= xmax + 0.01 && t < best_t {
                    best_t = t;
                }
            }
        }
    }
    if best_t == f32::MAX {
        center
    } else {
        [center[0] + best_t * dir[0], center[1] + best_t * dir[1]]
    }
}

fn visual_pipe_radii(state: &SimState) -> (f32, f32) {
    // Smoothly map ASME OD (60..610 mm) into studio visual radius (36..98 mm) while preserving exact wall ratio!
    let od = state.pipe_od_mm();
    let vis_r_out = (26.0 + od.sqrt() * 2.95).clamp(36.0, 98.0);
    let wt_ratio = (state.wall_thickness_mm / (od * 0.5)).clamp(0.05, 0.55);
    let vis_wt = (vis_r_out * wt_ratio * 1.35).clamp(4.5, vis_r_out * 0.58);
    (vis_r_out, (vis_r_out - vis_wt).max(12.0))
}

fn specimen_surface_frame(
    state: &SimState,
    axial_mm: f32,
    circ_angle: f32,
    depth_mm: f32,
) -> (V3, V3, V3) {
    let (r_out, r_in) = visual_pipe_radii(state);
    let wt = state.wall_thickness_mm.max(2.0);
    let vis_depth = (depth_mm / wt) * (r_out - r_in);
    let r = (r_out - vis_depth).max(8.0);
    let ca = circ_angle.cos();
    let sa = circ_angle.sin();

    match state.specimen_3d {
        Specimen3D::PipeWeld | Specimen3D::PipeSeamless | Specimen3D::Tee => {
            let pos = V3::new(axial_mm, r * ca, -r * sa);
            let normal = V3::new(0.0, ca, -sa).norm();
            let tangent = V3::new(1.0, 0.0, 0.0);
            (pos, normal, tangent)
        }
        Specimen3D::Elbow90 => {
            let bend_r = r_out * 2.5;
            let phi = (axial_mm / bend_r).clamp(-0.78, 0.78);
            let center_bend = V3::new(0.0, -bend_r, 0.0);
            let radial_bend = V3::new(phi.sin(), phi.cos(), 0.0);
            let axial_tan = V3::new(phi.cos(), -phi.sin(), 0.0);
            let binorm = V3::new(0.0, 0.0, -1.0);
            let spine = center_bend.add(radial_bend.scale(bend_r));
            let normal = radial_bend.scale(ca).add(binorm.scale(sa)).norm();
            let pos = spine.add(normal.scale(r));
            (pos, normal, axial_tan)
        }
        Specimen3D::Elbow45 => {
            let bend_r = r_out * 3.8;
            let phi = (axial_mm / bend_r).clamp(-0.39, 0.39);
            let center_bend = V3::new(0.0, -bend_r, 0.0);
            let radial_bend = V3::new(phi.sin(), phi.cos(), 0.0);
            let axial_tan = V3::new(phi.cos(), -phi.sin(), 0.0);
            let binorm = V3::new(0.0, 0.0, -1.0);
            let spine = center_bend.add(radial_bend.scale(bend_r));
            let normal = radial_bend.scale(ca).add(binorm.scale(sa)).norm();
            let pos = spine.add(normal.scale(r));
            (pos, normal, axial_tan)
        }
        Specimen3D::FlatPlate => {
            let z_pos = -((circ_angle / TAU) - 0.15) * 160.0;
            let pos = V3::new(axial_mm, 20.0 - depth_mm * 1.25, z_pos.clamp(-85.0, 85.0));
            let normal = V3::new(0.0, 1.0, 0.0);
            let tangent = V3::new(1.0, 0.0, 0.0);
            (pos, normal, tangent)
        }
    }
}

pub fn draw_3d_viewport(
    ui: &mut egui::Ui,
    state: &mut SimState,
    sim_frame: &SimFrame,
    rect: Rect,
) -> bool {
    let mut changed = false;
    let resp = ui.interact(rect, ui.id().with("viewport_3d"), Sense::click_and_drag());
    if resp.dragged() {
        let delta = resp.drag_delta();
        if ui.input(|i| i.pointer.secondary_down() || i.modifiers.shift) {
            let (xmin, xmax) = match state.cal_block {
                CalBlock::V1 => (-144.0, 144.0),
                CalBlock::V2 => (-23.0, 48.0),
                CalBlock::StepWedge => (-95.0, 95.0),
                CalBlock::CorrosionBlock => (-105.0, 105.0),
                _ => (-120.0, 120.0),
            };
            state.tx_x_mm = (state.tx_x_mm + delta.x * 0.5).clamp(xmin, xmax);
            let circ = state.pipe_circumference_mm();
            state.scan_pos_mm = (state.scan_pos_mm + delta.y * 0.85).rem_euclid(circ);
            changed = true;
        } else {
            state.cam_yaw_deg = (state.cam_yaw_deg + delta.x * 0.65) % 360.0;
            state.cam_pitch_deg = (state.cam_pitch_deg + delta.y * 0.55).clamp(-80.0, 80.0);
        }
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            state.cam_zoom = (state.cam_zoom * (1.0 + scroll * 0.0012)).clamp(0.45, 2.5);
        }
    }

    let p = ui.painter_at(rect);
    // Subtle dark gradient backdrop like Adobe Substance 3D Stager!
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(17, 19, 23));

    let cam = Camera3D {
        yaw: state.cam_yaw_deg.to_radians(),
        pitch: state.cam_pitch_deg.to_radians(),
        dist: 515.0 / state.cam_zoom,
        focal: rect.height().min(rect.width()) * 1.28,
        center: Pos2::new(rect.center().x, rect.center().y + 12.0),
    };

    // Studio floor grid
    let grid_y = -96.0_f32;
    for g in -6..=6 {
        let vx = g as f32 * 45.0;
        let col = if g == 0 {
            Color32::from_rgba_unmultiplied(65, 135, 215, 85)
        } else {
            Color32::from_rgba_unmultiplied(62, 70, 84, 55)
        };
        if let (Some((a, _)), Some((b, _))) = (
            cam.project(V3::new(vx, grid_y, -180.0)),
            cam.project(V3::new(vx, grid_y, 180.0)),
        ) {
            p.line_segment([a, b], Stroke::new(0.8_f32, col));
        }
    }
    for g in -4..=4 {
        let vz = g as f32 * 45.0;
        let col = if g == 0 {
            Color32::from_rgba_unmultiplied(65, 135, 215, 85)
        } else {
            Color32::from_rgba_unmultiplied(62, 70, 84, 55)
        };
        if let (Some((a, _)), Some((b, _))) = (
            cam.project(V3::new(-270.0, grid_y, vz)),
            cam.project(V3::new(270.0, grid_y, vz)),
        ) {
            p.line_segment([a, b], Stroke::new(0.8_f32, col));
        }
    }

    let mut scene = Scene3D::new(state.show_3d_wireframe);
    let mat = state.active_material();
    let steel_outer = mat.base_color_3d();
    let steel_inner = Color32::from_rgb(
        (steel_outer.r() as f32 * 0.62) as u8,
        (steel_outer.g() as f32 * 0.62) as u8,
        (steel_outer.b() as f32 * 0.64) as u8,
    );
    let weld_col = Color32::from_rgb(214, 200, 178);
    let haz_col = Color32::from_rgb(115, 124, 138);
    let alpha = state.xray_alpha.clamp(0.25, 1.0);
    let is_opaque = alpha >= 0.94;
    let (r_out, r_in) = visual_pipe_radii(state);

    if state.cal_block != CalBlock::None {
        build_cal_block_3d(&mut scene, &cam, state, steel_outer, alpha);
    } else {
        match state.specimen_3d {
            Specimen3D::PipeWeld | Specimen3D::PipeSeamless => {
                build_pipe_3d(
                    &mut scene,
                    &cam,
                    r_out,
                    r_in,
                    220.0,
                    state.specimen_3d.has_weld(),
                    state.flush_cap,
                    state.flush_root,
                    state.coating_thickness_mm > 0.05,
                    steel_outer,
                    steel_inner,
                    weld_col,
                    haz_col,
                    alpha,
                    is_opaque,
                );
            }
            Specimen3D::Elbow90 => {
                build_elbow_3d(
                    &mut scene,
                    &cam,
                    r_out,
                    r_in,
                    r_out * 2.5,
                    FRAC_PI_2,
                    !state.flush_cap,
                    steel_outer,
                    steel_inner,
                    weld_col,
                    haz_col,
                    alpha,
                    is_opaque,
                );
            }
            Specimen3D::Elbow45 => {
                build_elbow_3d(
                    &mut scene,
                    &cam,
                    r_out,
                    r_in,
                    r_out * 3.8,
                    PI * 0.25,
                    !state.flush_cap,
                    steel_outer,
                    steel_inner,
                    weld_col,
                    haz_col,
                    alpha,
                    is_opaque,
                );
            }
            Specimen3D::Tee => {
                build_pipe_3d(
                    &mut scene,
                    &cam,
                    r_out,
                    r_in,
                    220.0,
                    false,
                    true,
                    true,
                    false,
                    steel_outer,
                    steel_inner,
                    weld_col,
                    haz_col,
                    alpha,
                    is_opaque,
                );
                build_tee_branch_3d(
                    &mut scene,
                    &cam,
                    r_out * 0.72,
                    (r_out * 0.72 - (r_out - r_in) * 0.85).max(12.0),
                    r_out,
                    148.0,
                    steel_outer,
                    weld_col,
                    alpha,
                    is_opaque,
                );
            }
            Specimen3D::FlatPlate => {
                let plate_h = (state.wall_thickness_mm * 1.25).clamp(8.0, 65.0);
                scene.add_box(
                    &cam,
                    V3::new(0.0, 20.0 - plate_h * 0.5, 0.0),
                    V3::new(1.0, 0.0, 0.0),
                    V3::new(0.0, 1.0, 0.0),
                    V3::new(0.0, 0.0, 1.0),
                    190.0,
                    plate_h * 0.5,
                    95.0,
                    steel_outer,
                    alpha,
                    true,
                    0.0,
                    None,
                );
                if state.coating_thickness_mm > 0.05 {
                    scene.add_box(
                        &cam,
                        V3::new(0.0, 20.8, 0.0),
                        V3::new(1.0, 0.0, 0.0),
                        V3::new(0.0, 1.0, 0.0),
                        V3::new(0.0, 0.0, 1.0),
                        190.0,
                        0.8,
                        95.0,
                        Color32::from_rgb(48, 128, 95),
                        0.85,
                        false,
                        -0.8,
                        None,
                    );
                }
                if !state.flush_cap {
                    for iz in 0..16 {
                        let z0 = -95.0 + (iz as f32 / 16.0) * 190.0;
                        let z1 = -95.0 + ((iz + 1) as f32 / 16.0) * 190.0;
                        let ripple = if iz % 2 == 0 { 1.0 } else { 0.88 };
                        let wc = Color32::from_rgb(
                            (weld_col.r() as f32 * ripple) as u8,
                            (weld_col.g() as f32 * ripple) as u8,
                            (weld_col.b() as f32 * ripple) as u8,
                        );
                        scene.add_box(
                            &cam,
                            V3::new(0.0, 22.0, 0.5 * (z0 + z1)),
                            V3::new(1.0, 0.0, 0.0),
                            V3::new(0.0, 1.0, 0.0),
                            V3::new(0.0, 0.0, 1.0),
                            10.0,
                            2.5,
                            (z1 - z0) * 0.5,
                            wc,
                            (alpha + 0.25).min(1.0),
                            true,
                            -2.0,
                            None,
                        );
                    }
                }
            }
        }
    }

    // 3D Internal Weld Flaws, SDH/FBH & Corrosion Anomalies
    let circ = state.pipe_circumference_mm();
    if state.cal_block == CalBlock::None && !state.hide_defects {
        for def in &state.defects {
            if !def.enabled || def.segments.is_empty() {
                continue;
            }
            let d_col = def.kind.color_2d();
            let steps = 10;
            for &(a, b) in &def.segments {
                for s in 0..steps {
                    let c0 = ((def.circ_start_mm + (s as f32 / steps as f32) * def.circ_length_mm)
                        / circ)
                        * TAU;
                    let c1 = ((def.circ_start_mm
                        + ((s + 1) as f32 / steps as f32) * def.circ_length_mm)
                        / circ)
                        * TAU;
                    let b_eff = if (a[0] - b[0]).abs() < 0.8 && (a[1] - b[1]).abs() < 0.8 {
                        [a[0] + def.size_mm, a[1] + def.size_mm * 0.6]
                    } else {
                        b
                    };
                    let (p0, _, _) = specimen_surface_frame(state, a[0], c0, a[1]);
                    let (p1, _, _) = specimen_surface_frame(state, b_eff[0], c0, b_eff[1]);
                    let (p2, _, _) = specimen_surface_frame(state, b_eff[0], c1, b_eff[1]);
                    let (p3, _, _) = specimen_surface_frame(state, a[0], c1, a[1]);
                    scene.add_quad_smooth(
                        &cam,
                        p0,
                        p1,
                        p2,
                        p3,
                        None,
                        d_col,
                        0.95,
                        false,
                        false,
                        -3.0,
                        Some(Color32::from_rgb(120, 20, 20)),
                    );
                }
            }
        }
    }

    // 3D Ultrasonic Probe + Removable Shoe/Wedge + Couplant Film!
    let circ_angle = (state.scan_pos_mm / circ) * TAU;
    let mut probe_on_backside = false;
    if state.show_3d_probe {
        if state.cal_block != CalBlock::None {
            let x_3d = if state.cal_block == CalBlock::V2 {
                state.tx_x_mm * 2.0
            } else {
                state.tx_x_mm
            };
            let top_y = if state.cal_block == CalBlock::CorrosionBlock
                && state.coating_thickness_mm > 0.05
            {
                26.4
            } else {
                25.0
            };
            add_realistic_3d_probe(
                &mut scene,
                &cam,
                state,
                V3::new(x_3d, top_y, 0.0),
                V3::new(0.0, 1.0, 0.0),
                V3::new(1.0, 0.0, 0.0),
                state.probe_dir_right,
            );
        } else {
            let (pos, normal, tangent) =
                specimen_surface_frame(state, state.tx_x_mm, circ_angle, 0.0);
            let n_cam = cam.transform_dir(normal);
            probe_on_backside = n_cam.z > 0.25;
            add_realistic_3d_probe(
                &mut scene,
                &cam,
                state,
                pos,
                normal,
                tangent,
                state.probe_dir_right,
            );
            if state.mode == SimMode::Tofd
                || matches!(
                    state.probe_mode,
                    ProbeMode::ThroughTransmission | ProbeMode::TandemPitchCatch
                )
            {
                let (rpos, rnorm, rtan) =
                    specimen_surface_frame(state, state.rx_x_mm, circ_angle, 0.0);
                add_realistic_3d_probe(
                    &mut scene,
                    &cam,
                    state,
                    rpos,
                    rnorm,
                    rtan,
                    !state.probe_dir_right,
                );
            }
        }
    }

    scene.flush(&p);

    // 3D Ultrasonic Sound Beam Rays inside steel!
    if state.show_beam && state.couplant != CouplantType::NoneAir {
        for r in &sim_frame.rays {
            let (w0, w1) = if state.cal_block != CalBlock::None {
                let (sc_x, sc_y) = match state.cal_block {
                    CalBlock::V2 => (2.0, 2.0),
                    CalBlock::Asme => (
                        1.0,
                        (state.wall_thickness_mm * 2.0).clamp(32.0, 76.0)
                            / state.wall_thickness_mm.max(10.0),
                    ),
                    CalBlock::StepWedge | CalBlock::CorrosionBlock => (1.0, 2.0),
                    CalBlock::V1 | CalBlock::None => (1.0, 1.0),
                };
                (
                    V3::new(r.p0[0] * sc_x, 25.0 - r.p0[1] * sc_y, 0.0),
                    V3::new(
                        r.p1[0] * sc_x,
                        25.0 - r.p1[1] * sc_y,
                        (r.p1[0] - r.p0[0])
                            * state.advanced.probe_skew_deg.to_radians().tan()
                            * 0.22,
                    ),
                )
            } else {
                let skew_offset =
                    (r.p1[0] - r.p0[0]) * state.advanced.probe_skew_deg.to_radians().tan();
                let end_circ = circ_angle + (skew_offset / circ.max(1.0)) * TAU;
                let (a, _, _) = specimen_surface_frame(state, r.p0[0], circ_angle, r.p0[1]);
                let (b, _, _) = specimen_surface_frame(state, r.p1[0], end_circ, r.p1[1]);
                (a, b)
            };
            if let (Some((p0, _)), Some((p1, _))) = (cam.project(w0), cam.project(w1)) {
                if state.advanced.beam_volume_3d {
                    let width = if r.is_center { 12.0_f32 } else { 5.0_f32 };
                    let fill = if r.is_center {
                        Color32::from_rgba_unmultiplied(35, 235, 125, 34)
                    } else {
                        Color32::from_rgba_unmultiplied(55, 180, 255, 22)
                    };
                    p.line_segment([p0, p1], Stroke::new(width, fill));
                }
                let st = if r.is_center {
                    Stroke::new(2.2_f32, Color32::from_rgb(55, 255, 115))
                } else {
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(80, 225, 255, 145))
                };
                p.line_segment([p0, p1], st);
            }
        }
    }

    // 3D Engraved Labels & Coaxial Cable(s)
    draw_3d_block_annotations(&p, &cam, state);

    if state.show_3d_probe {
        let (base, normal, tangent) = if state.cal_block != CalBlock::None {
            let x_3d = if state.cal_block == CalBlock::V2 {
                state.tx_x_mm * 2.0
            } else {
                state.tx_x_mm
            };
            (
                V3::new(x_3d, 25.0, 0.0),
                V3::new(0.0, 1.0, 0.0),
                V3::new(1.0, 0.0, 0.0),
            )
        } else {
            specimen_surface_frame(state, state.tx_x_mm, circ_angle, 0.0)
        };
        let back = tangent.scale(if state.probe_dir_right { -1.0 } else { 1.0 });
        let uz = tangent.cross(normal).norm();
        // Dual-element D790 has TWIN side-by-side coaxial cables!
        let z_offsets: &[f32] = if state.wedge_shoe.is_dual_tr() {
            &[-3.2, 3.2]
        } else {
            &[0.0]
        };
        for &z_off in z_offsets {
            let c0 = base
                .add(normal.scale(if state.wedge_shoe.is_angled() {
                    30.0
                } else {
                    32.0
                }))
                .add(back.scale(if state.wedge_shoe.is_angled() {
                    5.0
                } else {
                    0.0
                }))
                .add(uz.scale(z_off));
            let mut cable_pts = Vec::new();
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let pt = c0
                    .add(normal.scale(38.0 * t * (1.0 - 0.60 * t)))
                    .add(back.scale(62.0 * t))
                    .add(V3::new(0.0, 0.0, -24.0 * t * t));
                if let Some((sp, _)) = cam.project(pt) {
                    cable_pts.push(sp);
                }
            }
            if cable_pts.len() >= 2 {
                p.add(Shape::line(
                    cable_pts.clone(),
                    Stroke::new(3.6_f32, Color32::from_rgb(16, 18, 22)),
                ));
                p.add(Shape::line(
                    cable_pts,
                    Stroke::new(1.6_f32, Color32::from_rgb(76, 84, 96)),
                ));
            }
        }

        if state.couplant == CouplantType::NoneAir {
            if let Some((sp, _)) = cam.project(base.add(normal.scale(44.0))) {
                let pill = Rect::from_center_size(sp, egui::vec2(142.0, 18.0));
                p.rect_filled(
                    pill,
                    CornerRadius::same(4),
                    Color32::from_rgba_unmultiplied(185, 25, 30, 230),
                );
                p.text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    "NO COUPLANT (AIR GAP)",
                    FontId::proportional(9.5),
                    Color32::WHITE,
                );
            }
        } else if probe_on_backside && is_opaque {
            if let Some((sp, _)) = cam.project(base.add(normal.scale(14.0))) {
                p.circle_stroke(sp, 9.0, Stroke::new(1.8_f32, state.wedge_shoe.color()));
                p.text(
                    Pos2::new(sp.x, sp.y - 14.0),
                    Align2::CENTER_CENTER,
                    "Probe (Back Side)",
                    FontId::proportional(9.5),
                    Color32::from_rgb(255, 225, 90),
                );
            }
        }
    }

    // Sleek floating HUD camera pill bar at top of 3D viewport
    let hud_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
        egui::vec2(rect.width() - 20.0, 54.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hud_rect), |ui| {
        ui.vertical(|ui| {
            let badge_txt = if state.cal_block != CalBlock::None {
                format!(
                    "{} • {}",
                    state.cal_block.label(),
                    state.active_material().short_label()
                )
            } else {
                format!(
                    "{} • {} {} ({:.1}mm {})",
                    state.specimen_3d.label(),
                    state.pipe_nps.short_label(),
                    state.pipe_schedule.label(),
                    state.wall_thickness_mm,
                    state.material.short_label()
                )
            };
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(24, 27, 34, 220))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 58, 70)))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(badge_txt)
                            .color(Color32::from_rgb(150, 215, 255))
                            .strong()
                            .size(10.2),
                    );
                });

            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = 64.0;
                if ui.small_button("Reset").clicked() {
                    state.cam_yaw_deg = -24.0;
                    state.cam_pitch_deg = 20.0;
                    state.cam_zoom = 1.0;
                }
                if ui.small_button("Front").clicked() {
                    state.cam_yaw_deg = 0.0;
                    state.cam_pitch_deg = 6.0;
                }
                if ui.small_button("Top").clicked() {
                    state.cam_yaw_deg = 0.0;
                    state.cam_pitch_deg = 78.0;
                }
                if ui.small_button("Focus Probe").clicked() {
                    let deg = (state.scan_pos_mm / state.pipe_circumference_mm()) * 360.0;
                    state.cam_yaw_deg = -22.0;
                    state.cam_pitch_deg = (36.0 - deg * 0.55).clamp(-65.0, 75.0);
                    state.cam_zoom = 1.08;
                }
                ui.checkbox(
                    &mut state.show_3d_wireframe,
                    egui::RichText::new("Wire").size(10.5),
                );
                ui.add(
                    egui::Slider::new(&mut state.xray_alpha, 0.25..=1.0)
                        .text(egui::RichText::new("X-Ray").size(10.5))
                        .show_value(false),
                );
            });
        });
    });

    p.text(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        "Orbit: Left-Drag   •   Zoom: Scroll   •   Scan 3D Probe: Right-Drag / Shift+Drag",
        FontId::proportional(9.8),
        Color32::from_rgb(132, 142, 158),
    );
    p.text(
        Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0),
        Align2::RIGHT_BOTTOM,
        VIEWPORT_WATERMARK,
        FontId::proportional(9.0),
        Color32::from_rgba_unmultiplied(128, 142, 162, 175),
    );
    p.text(
        Pos2::new(rect.right() - 12.0, rect.bottom() - 8.0),
        Align2::RIGHT_BOTTOM,
        VIEWPORT_WATERMARK,
        FontId::proportional(9.2),
        Color32::from_rgba_unmultiplied(150, 168, 192, 185),
    );

    changed
}

fn draw_3d_block_annotations(p: &egui::Painter, cam: &Camera3D, state: &SimState) {
    match state.cal_block {
        CalBlock::V1 if !state.v1_flat_25mm => {
            let z_front = -13.0_f32;
            let top_y = 25.0_f32;
            if let Some((pt, _)) = cam.project(V3::new(-28.0, top_y - 38.0, z_front)) {
                p.text(
                    pt,
                    Align2::CENTER_CENTER,
                    "IIW TYPE 1  •  1018 STEEL",
                    FontId::proportional(9.5),
                    Color32::from_rgb(225, 232, 240),
                );
            }
            if let Some((pt, _)) = cam.project(V3::new(50.0, top_y + 6.0, 0.0)) {
                p.text(
                    pt,
                    Align2::CENTER_CENTER,
                    "0 (R100)",
                    FontId::proportional(8.8),
                    Color32::from_rgb(255, 225, 70),
                );
            }
            for &deg in &[60_i32, 65, 70, 75] {
                let x_b = 38.1 + 35.0 * (deg as f32).to_radians().tan();
                if let Some((pt, _)) = cam.project(V3::new(x_b - 150.0, top_y - 6.0, z_front)) {
                    p.text(
                        pt,
                        Align2::CENTER_CENTER,
                        format!("{}°", deg),
                        FontId::proportional(8.0),
                        Color32::from_rgb(175, 225, 255),
                    );
                }
            }
        }
        CalBlock::V2 => {
            let sc = 2.0_f32;
            let top_y = 25.0_f32;
            let z_front = -13.5_f32;
            if let Some((pt, _)) = cam.project(V3::new(15.0 * sc, top_y - 19.0 * sc, z_front)) {
                p.text(
                    pt,
                    Align2::CENTER_CENTER,
                    format!("V2  •  {}", state.v2_material.short_label()),
                    FontId::proportional(9.8),
                    Color32::from_rgb(230, 236, 245),
                );
            }
            for &deg in &[35_i32, 45, 60, 65] {
                let x_mm = -2.5 + 20.0 * (deg as f32).to_radians().tan();
                if x_mm < 46.0 {
                    if let Some((pt, _)) = cam.project(V3::new(x_mm * sc, top_y - 5.5, z_front)) {
                        p.text(
                            pt,
                            Align2::CENTER_CENTER,
                            format!("{}°", deg),
                            FontId::proportional(8.0),
                            Color32::from_rgb(175, 225, 255),
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn build_pipe_3d(
    scene: &mut Scene3D,
    cam: &Camera3D,
    r_out: f32,
    r_in: f32,
    half_len: f32,
    has_weld: bool,
    flush_cap: bool,
    flush_root: bool,
    has_coating: bool,
    steel_out: Color32,
    steel_in: Color32,
    weld_col: Color32,
    haz_col: Color32,
    alpha: f32,
    is_opaque: bool,
) {
    let seg_a = 48;
    let axial_cuts: Vec<f32> = if has_weld {
        vec![
            -half_len, -155.0, -90.0, -35.0, -20.0, -17.0, -14.0, -11.0, -9.0, -7.0, -5.0, -3.0,
            -1.0, 1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 14.0, 17.0, 20.0, 35.0, 90.0, 155.0, half_len,
        ]
    } else {
        vec![-half_len, -145.0, -72.0, 0.0, 72.0, 145.0, half_len]
    };

    let crown_offset = |x: f32| -> f32 {
        if !has_weld || flush_cap {
            return 0.0;
        }
        let ax = x.abs();
        if ax < 11.0 {
            4.6 * (1.0 - (ax / 11.0).powi(2)).powi(2)
        } else {
            0.0
        }
    };

    let root_offset = |x: f32| -> f32 {
        if !has_weld || flush_root {
            return 0.0;
        }
        let ax = x.abs();
        if ax < 6.5 {
            2.5 * (1.0 - (ax / 6.5).powi(2))
        } else {
            0.0
        }
    };

    let coat_tint = Color32::from_rgb(54, 132, 102);

    for w in axial_cuts.windows(2) {
        let x0 = w[0];
        let x1 = w[1];
        let xmid = 0.5 * (x0 + x1);
        let is_weld = has_weld && xmid.abs() < 11.0;
        let is_haz = has_weld && !is_weld && xmid.abs() < 17.5;
        let dr0 = crown_offset(x0);
        let dr1 = crown_offset(x1);
        let ir0 = root_offset(x0);
        let ir1 = root_offset(x1);

        for ia in 0..seg_a {
            let a0 = (ia as f32 / seg_a as f32) * TAU;
            let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
            let amid = 0.5 * (a0 + a1);
            let (c0, s0) = (a0.cos(), a0.sin());
            let (c1, s1) = (a1.cos(), a1.sin());
            let n_out = V3::new(0.0, amid.cos(), -amid.sin()).norm();

            let base_col = if is_weld {
                let bead = (xmid * 1.65 + amid * 1.3).sin();
                let brushed = (amid * 49.0 + xmid * 0.4).sin();
                let rip = 0.91 + 0.075 * bead + 0.035 * brushed;
                Color32::from_rgb(
                    (weld_col.r() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.g() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.b() as f32 * rip).clamp(0.0, 255.0) as u8,
                )
            } else if is_haz {
                let heat = (xmid.abs() - 11.0) / 6.5;
                let temper = (1.0 - heat).clamp(0.0, 1.0);
                Color32::from_rgb(
                    (haz_col.r() as f32 * (1.0 - temper) + 96.0 * temper) as u8,
                    (haz_col.g() as f32 * (1.0 - temper) + 106.0 * temper) as u8,
                    (haz_col.b() as f32 * (1.0 - temper) + 118.0 * temper) as u8,
                )
            } else if has_coating {
                coat_tint
            } else {
                let brushed = 0.94 + 0.04 * (amid * 41.0 + xmid * 0.07).sin();
                Color32::from_rgb(
                    (steel_out.r() as f32 * brushed) as u8,
                    (steel_out.g() as f32 * brushed) as u8,
                    (steel_out.b() as f32 * brushed) as u8,
                )
            };
            let quad_alpha = if is_weld {
                (alpha + 0.22).min(1.0)
            } else {
                alpha
            };
            let bias = if is_weld { -1.5 } else { 0.0 };

            scene.add_quad_smooth(
                cam,
                V3::new(x0, (r_out + dr0) * c0, -(r_out + dr0) * s0),
                V3::new(x1, (r_out + dr1) * c0, -(r_out + dr1) * s0),
                V3::new(x1, (r_out + dr1) * c1, -(r_out + dr1) * s1),
                V3::new(x0, (r_out + dr0) * c1, -(r_out + dr0) * s1),
                Some(n_out),
                base_col,
                quad_alpha,
                !has_coating || is_weld,
                is_opaque,
                bias,
                None,
            );

            if !is_opaque || x0.abs() > half_len - 85.0 || x1.abs() > half_len - 85.0 {
                let in_col = if is_weld && !flush_root {
                    weld_col
                } else {
                    steel_in
                };
                scene.add_quad_smooth(
                    cam,
                    V3::new(x0, (r_in - ir0) * c0, -(r_in - ir0) * s0),
                    V3::new(x0, (r_in - ir0) * c1, -(r_in - ir0) * s1),
                    V3::new(x1, (r_in - ir1) * c1, -(r_in - ir1) * s1),
                    V3::new(x1, (r_in - ir1) * c0, -(r_in - ir1) * s0),
                    Some(n_out.scale(-1.0)),
                    in_col,
                    if is_opaque {
                        1.0
                    } else {
                        (alpha * 0.65).max(0.24)
                    },
                    true,
                    false,
                    0.5,
                    None,
                );
            }
        }
    }

    for &(ex, nx) in &[(-half_len, -1.0_f32), (half_len, 1.0_f32)] {
        let end_n = V3::new(nx, 0.0, 0.0);
        for ia in 0..seg_a {
            let a0 = (ia as f32 / seg_a as f32) * TAU;
            let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
            scene.add_quad_smooth(
                cam,
                V3::new(ex, r_in * a0.cos(), -r_in * a0.sin()),
                V3::new(ex, r_out * a0.cos(), -r_out * a0.sin()),
                V3::new(ex, r_out * a1.cos(), -r_out * a1.sin()),
                V3::new(ex, r_in * a1.cos(), -r_in * a1.sin()),
                Some(end_n),
                steel_out,
                (alpha + 0.18).min(1.0),
                true,
                false,
                0.0,
                None,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_elbow_3d(
    scene: &mut Scene3D,
    cam: &Camera3D,
    r_out: f32,
    r_in: f32,
    bend_r: f32,
    sweep_rad: f32,
    show_weld_seam: bool,
    steel_out: Color32,
    steel_in: Color32,
    weld_col: Color32,
    haz_col: Color32,
    alpha: f32,
    is_opaque: bool,
) {
    let seg_phi = 28;
    let seg_a = 36;
    let half_sw = sweep_rad * 0.5;
    let center_bend = V3::new(0.0, -bend_r, 0.0);

    let ring_frame = |phi: f32, a: f32, rad_tube: f32| -> (V3, V3) {
        let radial = V3::new(phi.sin(), phi.cos(), 0.0);
        let spine = center_bend.add(radial.scale(bend_r));
        let normal = radial
            .scale(a.cos())
            .add(V3::new(0.0, 0.0, -a.sin()))
            .norm();
        (spine.add(normal.scale(rad_tube)), normal)
    };

    let weld_dr = |phi: f32| -> f32 {
        if !show_weld_seam {
            return 0.0;
        }
        let arc_mm = phi.abs() * bend_r;
        if arc_mm < 10.5 {
            4.2 * (1.0 - (arc_mm / 10.5).powi(2))
        } else {
            0.0
        }
    };

    for ip in 0..seg_phi {
        let p0 = -half_sw + (ip as f32 / seg_phi as f32) * sweep_rad;
        let p1 = -half_sw + ((ip + 1) as f32 / seg_phi as f32) * sweep_rad;
        let pmid = 0.5 * (p0 + p1);
        let arc_mid = pmid.abs() * bend_r;
        let is_weld = show_weld_seam && (arc_mid < 10.5 || ip == 0 || ip == seg_phi - 1);
        let is_haz = show_weld_seam && !is_weld && arc_mid < 16.5;
        let dr0 = weld_dr(p0);
        let dr1 = weld_dr(p1);

        for ia in 0..seg_a {
            let a0 = (ia as f32 / seg_a as f32) * TAU;
            let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
            let amid = 0.5 * (a0 + a1);
            let (v0, _) = ring_frame(p0, a0, r_out + dr0);
            let (v1, _) = ring_frame(p1, a0, r_out + dr1);
            let (v2, _) = ring_frame(p1, a1, r_out + dr1);
            let (v3, _) = ring_frame(p0, a1, r_out + dr0);
            let (_, n_mid) = ring_frame(pmid, amid, r_out);

            let col = if is_weld {
                weld_col
            } else if is_haz {
                haz_col
            } else {
                steel_out
            };
            scene.add_quad_smooth(
                cam,
                v0,
                v1,
                v2,
                v3,
                Some(n_mid),
                col,
                if is_weld {
                    (alpha + 0.2).min(1.0)
                } else {
                    alpha
                },
                true,
                is_opaque,
                if is_weld { -1.5 } else { 0.0 },
                None,
            );

            if !is_opaque && ip % 2 == 0 {
                let p_end = -half_sw + ((ip + 2).min(seg_phi) as f32 / seg_phi as f32) * sweep_rad;
                let (i0, _) = ring_frame(p0, a0, r_in);
                let (i1, _) = ring_frame(p0, a1, r_in);
                let (i2, _) = ring_frame(p_end, a1, r_in);
                let (i3, _) = ring_frame(p_end, a0, r_in);
                scene.add_quad_smooth(
                    cam,
                    i0,
                    i1,
                    i2,
                    i3,
                    Some(n_mid.scale(-1.0)),
                    steel_in,
                    (alpha * 0.55).max(0.22),
                    true,
                    false,
                    0.5,
                    None,
                );
            }
        }
    }

    for &ep in &[-half_sw, half_sw] {
        let end_n = V3::new(ep.cos(), -ep.sin(), 0.0).scale(if ep > 0.0 { 1.0 } else { -1.0 });
        for ia in 0..seg_a {
            let a0 = (ia as f32 / seg_a as f32) * TAU;
            let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
            let (i0, _) = ring_frame(ep, a0, r_in);
            let (o0, _) = ring_frame(ep, a0, r_out);
            let (o1, _) = ring_frame(ep, a1, r_out);
            let (i1, _) = ring_frame(ep, a1, r_in);
            scene.add_quad_smooth(
                cam,
                i0,
                o0,
                o1,
                i1,
                Some(end_n),
                steel_out,
                (alpha + 0.15).min(1.0),
                true,
                false,
                0.0,
                None,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_tee_branch_3d(
    scene: &mut Scene3D,
    cam: &Camera3D,
    r_out: f32,
    r_in: f32,
    run_r_out: f32,
    branch_top_y: f32,
    steel_out: Color32,
    weld_col: Color32,
    alpha: f32,
    is_opaque: bool,
) {
    let seg_a = 36;
    let seg_y = 8;
    for iy in 0..seg_y {
        let frac0 = iy as f32 / seg_y as f32;
        let frac1 = (iy + 1) as f32 / seg_y as f32;
        let is_saddle = iy == 0;
        for ia in 0..seg_a {
            let a0 = (ia as f32 / seg_a as f32) * TAU;
            let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
            let amid = 0.5 * (a0 + a1);
            let n_out = V3::new(amid.cos(), 0.0, -amid.sin()).norm();
            let (x0, z0) = (r_out * a0.cos(), -r_out * a0.sin());
            let (x1, z1) = (r_out * a1.cos(), -r_out * a1.sin());
            let y_base0 = (run_r_out * run_r_out - z0 * z0).max(16.0).sqrt() - 3.0;
            let y_base1 = (run_r_out * run_r_out - z1 * z1).max(16.0).sqrt() - 3.0;
            let y00 = y_base0 + frac0 * (branch_top_y - y_base0);
            let y01 = y_base0 + frac1 * (branch_top_y - y_base0);
            let y10 = y_base1 + frac0 * (branch_top_y - y_base1);
            let y11 = y_base1 + frac1 * (branch_top_y - y_base1);
            let rad_boost = if is_saddle { 1.12 } else { 1.0 };
            let col = if is_saddle { weld_col } else { steel_out };
            scene.add_quad_smooth(
                cam,
                V3::new(x0 * rad_boost, y00, z0 * rad_boost),
                V3::new(x1 * rad_boost, y10, z1 * rad_boost),
                V3::new(x1, y11, z1),
                V3::new(x0, y01, z0),
                Some(n_out),
                col,
                if is_saddle {
                    (alpha + 0.2).min(1.0)
                } else {
                    alpha
                },
                true,
                is_opaque,
                if is_saddle { -1.5 } else { 0.0 },
                None,
            );
        }
    }
    for ia in 0..seg_a {
        let a0 = (ia as f32 / seg_a as f32) * TAU;
        let a1 = ((ia + 1) as f32 / seg_a as f32) * TAU;
        scene.add_quad_smooth(
            cam,
            V3::new(r_in * a0.cos(), branch_top_y, -r_in * a0.sin()),
            V3::new(r_out * a0.cos(), branch_top_y, -r_out * a0.sin()),
            V3::new(r_out * a1.cos(), branch_top_y, -r_out * a1.sin()),
            V3::new(r_in * a1.cos(), branch_top_y, -r_in * a1.sin()),
            Some(V3::new(0.0, 1.0, 0.0)),
            steel_out,
            (alpha + 0.15).min(1.0),
            true,
            false,
            0.0,
            None,
        );
    }
}

/// Builds TRUE CAD-accurate 3D Calibration Blocks with real perforated holes, slots, steps & coatings!
fn build_cal_block_3d(
    scene: &mut Scene3D,
    cam: &Camera3D,
    state: &SimState,
    steel: Color32,
    alpha: f32,
) {
    let ux = V3::new(1.0, 0.0, 0.0);
    let uy = V3::new(0.0, 1.0, 0.0);
    let uz = V3::new(0.0, 0.0, 1.0);
    let bore_dark = Color32::from_rgb(76, 84, 96);
    let perspex_col = Color32::from_rgb(185, 222, 245);

    match state.cal_block {
        // =========================================================================
        // TRUE IIW TYPE 1 / V1 BLOCK (300 x 100 x 25 mm) WITH REAL OPEN Ø50mm BORE!
        // =========================================================================
        CalBlock::V1 => {
            if state.v1_flat_25mm {
                scene.add_box(
                    cam,
                    V3::new(0.0, 12.5, 0.0),
                    ux,
                    uy,
                    uz,
                    150.0,
                    12.5,
                    50.0,
                    steel,
                    alpha,
                    true,
                    0.0,
                    None,
                );
                return;
            }
            let hz = 12.5_f32;
            let top_y = 25.0_f32;
            let bot_y = top_y - 100.0;
            let hole_cx = -150.0 + 38.1; // -111.9 mm
            let hole_cy = if state.v1_flipped_bottom {
                top_y - 65.0
            } else {
                top_y - 35.0
            };
            let sdh_cy = if state.v1_flipped_bottom {
                top_y - 15.0
            } else {
                top_y - 85.0
            };

            // 1. Left Perforated Section x in [-150.0 .. -75.0], y in [bot_y .. top_y]
            //    Radially meshed around Ø50mm hole (R = 25.0) so you literally see through the bore!
            let x_split = -75.0_f32;
            let n_rad = 32;
            for i in 0..n_rad {
                let a0 = (i as f32 / n_rad as f32) * TAU;
                let a1 = ((i + 1) as f32 / n_rad as f32) * TAU;
                let d0 = [a0.cos(), a0.sin()];
                let d1 = [a1.cos(), a1.sin()];
                let in0 = [hole_cx + 25.0 * d0[0], hole_cy + 25.0 * d0[1]];
                let in1 = [hole_cx + 25.0 * d1[0], hole_cy + 25.0 * d1[1]];
                let out0 = ray_rect_boundary([hole_cx, hole_cy], d0, -150.0, x_split, bot_y, top_y);
                let out1 = ray_rect_boundary([hole_cx, hole_cy], d1, -150.0, x_split, bot_y, top_y);

                for &zf in &[-hz, hz] {
                    scene.add_quad_smooth(
                        cam,
                        V3::new(in0[0], in0[1], zf),
                        V3::new(out0[0], out0[1], zf),
                        V3::new(out1[0], out1[1], zf),
                        V3::new(in1[0], in1[1], zf),
                        Some(V3::new(0.0, 0.0, zf.signum())),
                        steel,
                        alpha,
                        true,
                        false,
                        0.0,
                        None,
                    );
                }
                // Inner cylindrical wall of Ø50 mm bore!
                let amid = 0.5 * (a0 + a1);
                let n_bore = V3::new(-amid.cos(), -amid.sin(), 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(in0[0], in0[1], -hz),
                    V3::new(in1[0], in1[1], -hz),
                    V3::new(in1[0], in1[1], hz),
                    V3::new(in0[0], in0[1], hz),
                    Some(n_bore),
                    bore_dark,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Optional Perspex acrylic cylinder insert
                if state.v1_perspex_insert {
                    for &zf in &[-hz + 0.5, hz - 0.5] {
                        scene.add_quad_smooth(
                            cam,
                            V3::new(hole_cx, hole_cy, zf),
                            V3::new(in0[0], in0[1], zf),
                            V3::new(in1[0], in1[1], zf),
                            V3::new(hole_cx, hole_cy, zf),
                            Some(V3::new(0.0, 0.0, zf.signum())),
                            perspex_col,
                            0.55,
                            false,
                            false,
                            -0.5,
                            None,
                        );
                    }
                }
            }
            // Outer rim faces of left section (Left edge x=-150, Top [-150..x_split], Bottom [-150..x_split])
            scene.add_quad_smooth(
                cam,
                V3::new(-150.0, bot_y, -hz),
                V3::new(-150.0, top_y, -hz),
                V3::new(-150.0, top_y, hz),
                V3::new(-150.0, bot_y, hz),
                Some(ux.scale(-1.0)),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );
            scene.add_quad_smooth(
                cam,
                V3::new(-150.0, top_y, -hz),
                V3::new(x_split, top_y, -hz),
                V3::new(x_split, top_y, hz),
                V3::new(-150.0, top_y, hz),
                Some(uy),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );
            scene.add_quad_smooth(
                cam,
                V3::new(-150.0, bot_y, -hz),
                V3::new(x_split, bot_y, -hz),
                V3::new(x_split, bot_y, hz),
                V3::new(-150.0, bot_y, hz),
                Some(uy.scale(-1.0)),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );

            // Ø1.5 mm SDH dark pin cylinder at (hole_cx, sdh_cy)
            scene.add_cylinder(
                cam,
                V3::new(hole_cx, sdh_cy, -hz - 0.3),
                uz,
                ux,
                1.2,
                hz * 2.0 + 0.6,
                10,
                Color32::from_rgb(20, 24, 30),
                1.0,
                false,
                -2.0,
            );

            // 2. Center Rectangular Body x in [-75.0 .. +50.0] (x_b = 75..200, full 100mm height)
            scene.add_box(
                cam,
                V3::new(-12.5, top_y - 50.0, 0.0),
                ux,
                uy,
                uz,
                62.5,
                50.0,
                hz,
                steel,
                alpha,
                true,
                0.0,
                None,
            );

            // 3. 2.0 mm Wide x 15.0 mm Deep Resolution Slot Bridge at x in [+50.0 .. +52.0] (depth 85.0 mm!)
            scene.add_box(
                cam,
                V3::new(51.0, top_y - 42.5, 0.0),
                ux,
                uy,
                uz,
                1.0,
                42.5,
                hz,
                steel,
                alpha,
                true,
                0.0,
                None,
            );

            // 4. Right 91.0 mm Step Shelf (x in [+52.0 .. +91.46]) + R100 Curved Quadrant up to (+150.0, top_y)!
            let max_ang = (91.0_f32 / 100.0).asin(); // 65.5 deg from horizontal (+x) downward
                                                     // Shelf box x in [+52.0 .. +91.46]
            let x_arc_bot = 50.0 + 100.0 * max_ang.cos(); // 91.46
            let shelf_w = (x_arc_bot - 52.0) * 0.5;
            scene.add_box(
                cam,
                V3::new(52.0 + shelf_w, top_y - 45.5, 0.0),
                ux,
                uy,
                uz,
                shelf_w,
                45.5,
                hz,
                steel,
                alpha,
                true,
                0.0,
                None,
            );
            // Remaining R100 curved wedge x in [91.46 .. 150.0]
            let segs = 22;
            for i in 0..segs {
                let a0 = max_ang * (1.0 - i as f32 / segs as f32);
                let a1 = max_ang * (1.0 - (i + 1) as f32 / segs as f32);
                let x0 = 50.0 + 100.0 * a0.cos();
                let y0 = top_y - 100.0 * a0.sin();
                let x1 = 50.0 + 100.0 * a1.cos();
                let y1 = top_y - 100.0 * a1.sin();
                let amid = 0.5 * (a0 + a1);
                let n_arc = V3::new(amid.cos(), -amid.sin(), 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(x0, y0, -hz),
                    V3::new(x1, y1, -hz),
                    V3::new(x1, y1, hz),
                    V3::new(x0, y0, hz),
                    Some(n_arc),
                    steel,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                for &zf in &[-hz, hz] {
                    scene.add_quad_smooth(
                        cam,
                        V3::new(x_arc_bot, top_y, zf),
                        V3::new(x0, y0, zf),
                        V3::new(x1, y1, zf),
                        V3::new(x_arc_bot, top_y, zf),
                        Some(V3::new(0.0, 0.0, zf.signum())),
                        steel,
                        alpha,
                        true,
                        false,
                        0.0,
                        None,
                    );
                }
            }
            scene.add_quad_smooth(
                cam,
                V3::new(x_arc_bot, top_y, -hz),
                V3::new(150.0, top_y, -hz),
                V3::new(150.0, top_y, hz),
                V3::new(x_arc_bot, top_y, hz),
                Some(uy),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );
            // Yellow engraved R100 Zero Index line at x = +50 (200mm)
            scene.add_box(
                cam,
                V3::new(50.0, top_y + 0.4, 0.0),
                ux,
                uy,
                uz,
                0.6,
                0.5,
                hz + 0.3,
                Color32::from_rgb(255, 225, 65),
                1.0,
                false,
                -2.5,
                None,
            );
        }

        // =========================================================================
        // TRUE ISO 7963 V2 BLOCK (75 x 43 mm) WITH SLOPED TANGENT EDGE & OPEN HOLE!
        // =========================================================================
        CalBlock::V2 => {
            let sc = 2.0_f32;
            let top_y = 25.0_f32;
            let hz = 12.5_f32;
            let hole_c = [-2.5 * sc, top_y - 20.0 * sc];
            let hole_r = (if state.v2_hole_5mm { 2.5 } else { 0.85 }) * sc;

            // Exact perimeter vertices in 3D XY:
            // Top (-25..+50), Right R50 arc down to (25.51, 43.0), Sloped tangent to (-12.24, 21.80), Left R25 arc up to (-25, 0)!
            let mut perim = Vec::with_capacity(48);
            for i in 0..12 {
                let x = -25.0 + (i as f32 / 12.0) * 75.0;
                perim.push([x * sc, top_y]);
            }
            let max_r50 = (43.0_f32 / 50.0).asin(); // 59.32 deg
            for i in 0..=14 {
                let a = (i as f32 / 14.0) * max_r50;
                perim.push([50.0 * a.cos() * sc, top_y - 50.0 * a.sin() * sc]);
            }
            // Straight diagonal tangent edge from (25.51, 43.0) to (-12.24, 21.80)
            for i in 1..=8 {
                let t = i as f32 / 8.0;
                let x = 25.51 + t * (-12.24 - 25.51);
                let y = 43.0 + t * (21.80 - 43.0);
                perim.push([x * sc, top_y - y * sc]);
            }
            // Left R25 arc from (-12.24, 21.80) [angle = acos(-12.24/25) = 119.3° -> sin/cos from +y] up to (-25, 0)
            let ang_tan = (21.80_f32 / 25.0).asin(); // 60.7 deg below -x
            for i in 1..12 {
                let a = ang_tan * (1.0 - i as f32 / 12.0);
                perim.push([-25.0 * a.cos() * sc, top_y - 25.0 * a.sin() * sc]);
            }

            // Connect each perimeter segment directly to the circular hole ring around `hole_c` -> TRUE OPEN THROUGH-HOLE!
            let n = perim.len();
            for i in 0..n {
                let p0 = perim[i];
                let p1 = perim[(i + 1) % n];
                let a0 = (p0[1] - hole_c[1]).atan2(p0[0] - hole_c[0]);
                let a1 = (p1[1] - hole_c[1]).atan2(p1[0] - hole_c[0]);
                let h0 = [hole_c[0] + hole_r * a0.cos(), hole_c[1] + hole_r * a0.sin()];
                let h1 = [hole_c[0] + hole_r * a1.cos(), hole_c[1] + hole_r * a1.sin()];

                // Outer edge quad
                let edge_n = V3::new(p0[1] - p1[1], p1[0] - p0[0], 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(p0[0], p0[1], -hz),
                    V3::new(p1[0], p1[1], -hz),
                    V3::new(p1[0], p1[1], hz),
                    V3::new(p0[0], p0[1], hz),
                    Some(edge_n),
                    steel,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Inner hole cylindrical bore quad
                let bore_n = V3::new(-a0.cos(), -a0.sin(), 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(h0[0], h0[1], -hz),
                    V3::new(h1[0], h1[1], -hz),
                    V3::new(h1[0], h1[1], hz),
                    V3::new(h0[0], h0[1], hz),
                    Some(bore_n),
                    bore_dark,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Front & back perforated ring quads!
                for &zf in &[-hz, hz] {
                    scene.add_quad_smooth(
                        cam,
                        V3::new(h0[0], h0[1], zf),
                        V3::new(p0[0], p0[1], zf),
                        V3::new(p1[0], p1[1], zf),
                        V3::new(h1[0], h1[1], zf),
                        Some(V3::new(0.0, 0.0, zf.signum())),
                        steel,
                        alpha,
                        true,
                        false,
                        0.0,
                        None,
                    );
                }
            }
            // Concentric index mark at x = 0
            scene.add_box(
                cam,
                V3::new(0.0, top_y + 0.5, 0.0),
                ux,
                uy,
                uz,
                0.8,
                0.5,
                hz + 0.3,
                Color32::from_rgb(255, 225, 65),
                1.0,
                false,
                -2.5,
                None,
            );
        }

        // =========================================================================
        // ASME SEC V BASIC BLOCK (T-434.2.1)
        // =========================================================================
        CalBlock::Asme => {
            let h = (state.wall_thickness_mm * 2.0).clamp(32.0, 76.0);
            let top_y = 25.0_f32;
            let hz = 30.0_f32;
            scene.add_box(
                cam,
                V3::new(0.0, top_y - h * 0.5, 0.0),
                ux,
                uy,
                uz,
                120.0,
                h * 0.5,
                hz,
                steel,
                alpha,
                true,
                0.0,
                None,
            );
            for &(hx, frac) in &[(-25.0_f32, 0.25_f32), (0.0, 0.50), (25.0, 0.75)] {
                scene.add_cylinder(
                    cam,
                    V3::new(hx, top_y - h * frac, -hz - 0.5),
                    uz,
                    ux,
                    2.6,
                    hz * 2.0 + 1.0,
                    12,
                    Color32::from_rgb(35, 200, 245),
                    0.98,
                    false,
                    -2.5,
                );
            }
            scene.add_box(
                cam,
                V3::new(70.0, top_y - 1.2, 0.0),
                ux,
                uy,
                uz,
                1.4,
                1.4,
                hz + 0.4,
                Color32::YELLOW,
                0.95,
                false,
                -2.5,
                None,
            );
            scene.add_box(
                cam,
                V3::new(-70.0, top_y - h + 1.2, 0.0),
                ux,
                uy,
                uz,
                1.4,
                1.4,
                hz + 0.4,
                Color32::YELLOW,
                0.95,
                false,
                -2.5,
                None,
            );
        }

        // =========================================================================
        // 5-STEP CALIBRATION WEDGE (5, 10, 15, 20, 25 mm)
        // =========================================================================
        CalBlock::StepWedge => {
            for s in 0..5 {
                let x = -80.0 + s as f32 * 40.0;
                let h = (s + 1) as f32 * 10.0;
                scene.add_box(
                    cam,
                    V3::new(x, 25.0 - h * 0.5, 0.0),
                    ux,
                    uy,
                    uz,
                    20.0,
                    h * 0.5,
                    24.0,
                    steel,
                    alpha,
                    true,
                    0.0,
                    None,
                );
            }
        }

        // =========================================================================
        // CORROSION & PITTING STEP BLOCK (Erosion Bowl + FBH Blind Holes + Pitting + Coating!)
        // =========================================================================
        CalBlock::CorrosionBlock => {
            let top_y = 25.0_f32;
            let hz = 24.0_f32;
            let y_sc = 2.0_f32;
            let slices = 44;
            for i in 0..slices {
                let x0 = -110.0 + (i as f32 / slices as f32) * 220.0;
                let x1 = -110.0 + ((i + 1) as f32 / slices as f32) * 220.0;
                let (bw0, _, pit0) = corrosion_block_profile_at(x0);
                let (bw1, _, _) = corrosion_block_profile_at(x1);
                let yb0 = top_y - bw0 * y_sc;
                let yb1 = top_y - bw1 * y_sc;
                let bot_col = if pit0 {
                    Color32::from_rgb(155, 95, 58)
                } else {
                    steel
                };

                // Top face
                scene.add_quad_smooth(
                    cam,
                    V3::new(x0, top_y, -hz),
                    V3::new(x1, top_y, -hz),
                    V3::new(x1, top_y, hz),
                    V3::new(x0, top_y, hz),
                    Some(uy),
                    steel,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Corroded/eroded bottom profile face
                let bn = V3::new(yb0 - yb1, x0 - x1, 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(x0, yb0, -hz),
                    V3::new(x1, yb1, -hz),
                    V3::new(x1, yb1, hz),
                    V3::new(x0, yb0, hz),
                    Some(bn),
                    bot_col,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Front & back walls
                for &zf in &[-hz, hz] {
                    scene.add_quad_smooth(
                        cam,
                        V3::new(x0, yb0, zf),
                        V3::new(x0, top_y, zf),
                        V3::new(x1, top_y, zf),
                        V3::new(x1, yb1, zf),
                        Some(V3::new(0.0, 0.0, zf.signum())),
                        steel,
                        alpha,
                        true,
                        false,
                        0.0,
                        None,
                    );
                }
            }
            // Left & right end caps
            scene.add_quad_smooth(
                cam,
                V3::new(-110.0, top_y - 40.0, -hz),
                V3::new(-110.0, top_y, -hz),
                V3::new(-110.0, top_y, hz),
                V3::new(-110.0, top_y - 40.0, hz),
                Some(ux.scale(-1.0)),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );
            scene.add_quad_smooth(
                cam,
                V3::new(110.0, top_y - 21.0, -hz),
                V3::new(110.0, top_y, -hz),
                V3::new(110.0, top_y, hz),
                V3::new(110.0, top_y - 21.0, hz),
                Some(ux),
                steel,
                alpha,
                true,
                false,
                0.0,
                None,
            );

            // Render the two machined Flat-Bottom Holes rising from the 16mm step bottom!
            for &(fx, f_depth, f_dia) in &[(12.0_f32, 9.5_f32, 4.2_f32), (38.0, 11.5, 2.5)] {
                let y_bot = top_y - 16.0 * y_sc;
                let h_cyl = (16.0 - f_depth) * y_sc;
                scene.add_cylinder(
                    cam,
                    V3::new(fx, y_bot, 0.0),
                    uy,
                    ux,
                    f_dia,
                    h_cyl,
                    14,
                    Color32::from_rgb(40, 210, 250),
                    0.92,
                    false,
                    -2.5,
                );
            }
            // Optional top paint/epoxy coating layer!
            if state.coating_thickness_mm > 0.05 {
                scene.add_box(
                    cam,
                    V3::new(0.0, top_y + 0.8, 0.0),
                    ux,
                    uy,
                    uz,
                    110.0,
                    0.8,
                    hz,
                    Color32::from_rgb(46, 145, 105),
                    0.88,
                    false,
                    -1.2,
                    None,
                );
            }
        }
        CalBlock::None => {}
    }
}

/// Renders authentic 3D Olympus transducers:
/// - Direct Contact (cylindrical knurled body, no wedge!)
/// - Delay-Line (translucent Rexolite column + V202 crystal)
/// - Dual-Element D790 (split cylindrical body with acoustic barrier!)
/// - Removable Rexolite / Perspex Angle Shoe ("Sepatu Wedge") with crystal screwed onto angled back!
fn add_realistic_3d_probe(
    scene: &mut Scene3D,
    cam: &Camera3D,
    state: &SimState,
    surface_pos: V3,
    normal: V3,
    axial_tan: V3,
    dir_right: bool,
) {
    let dir = if dir_right { 1.0 } else { -1.0 };
    let ux = axial_tan.scale(dir).norm();
    let uy = normal.norm();
    let uz = ux.cross(uy).norm();
    let outline = Some(Color32::from_rgb(18, 22, 28));
    let n_cam = cam.transform_dir(uy);
    let bias = if n_cam.z <= 0.15 { -18.0 } else { 0.0 };

    // Scale physical crystal radius smoothly (Ø6.35..25.4mm -> visual radius 6.5..16.5mm)
    let crys_r = (state.crystal_dia_mm * 0.68).clamp(5.5, 16.5);

    // 1. Couplant Film Pad (disappears completely when Couplant == NoneAir!)
    if let Some(c_col) = state.couplant.film_color() {
        let pad_hx = if state.wedge_shoe.is_angled() {
            crys_r + 6.5
        } else {
            crys_r + 2.0
        };
        scene.add_box(
            cam,
            surface_pos.add(uy.scale(0.8)),
            ux,
            uy,
            uz,
            pad_hx,
            0.8,
            crys_r + 2.0,
            c_col,
            0.90,
            false,
            bias,
            None,
        );
    }

    match state.wedge_shoe {
        WedgeShoe::NoneDirect => {
            // Direct contact straight-beam transducer (NO WEDGE!): white alumina wearplate + dark knurled body + stainless collar + BNC
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(1.2)),
                uy,
                ux,
                crys_r,
                2.2,
                18,
                Color32::from_rgb(230, 234, 240),
                1.0,
                false,
                bias - 0.5,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(3.4)),
                uy,
                ux,
                crys_r,
                17.0,
                18,
                Color32::from_rgb(48, 52, 60),
                1.0,
                true,
                bias - 1.0,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(20.4)),
                uy,
                ux,
                crys_r * 0.92,
                5.0,
                18,
                Color32::from_rgb(198, 206, 216),
                1.0,
                true,
                bias - 1.5,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(25.4)),
                uy,
                ux,
                3.6,
                6.5,
                12,
                Color32::from_rgb(225, 198, 105),
                1.0,
                true,
                bias - 2.0,
            );
        }
        WedgeShoe::DelayLine10mm => {
            // Translucent honey Rexolite delay cylinder + compact high-freq V202 housing
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(1.2)),
                uy,
                ux,
                crys_r,
                12.5,
                16,
                Color32::from_rgb(225, 188, 118),
                0.86,
                false,
                bias - 0.8,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(13.7)),
                uy,
                ux,
                crys_r * 1.06,
                13.0,
                16,
                Color32::from_rgb(52, 58, 68),
                1.0,
                true,
                bias - 1.3,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(26.7)),
                uy,
                ux,
                3.2,
                5.5,
                12,
                Color32::from_rgb(225, 198, 105),
                1.0,
                true,
                bias - 2.0,
            );
        }
        WedgeShoe::DualRoof6Deg => {
            // Olympus D790 Dual-Element Corrosion Transducer: Rexolite base + central dark cork barrier + twin top connectors!
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(1.2)),
                uy,
                ux,
                crys_r * 1.05,
                7.5,
                18,
                Color32::from_rgb(218, 184, 118),
                0.92,
                false,
                bias - 0.6,
            );
            scene.add_cylinder(
                cam,
                surface_pos.add(uy.scale(8.7)),
                uy,
                ux,
                crys_r * 1.05,
                16.5,
                18,
                Color32::from_rgb(42, 72, 88),
                1.0,
                true,
                bias - 1.1,
            );
            // Acoustic barrier split line along X
            scene.add_box(
                cam,
                surface_pos.add(uy.scale(13.0)),
                ux,
                uy,
                uz,
                crys_r * 1.08,
                12.0,
                0.7,
                Color32::from_rgb(18, 20, 24),
                1.0,
                false,
                bias - 1.5,
                None,
            );
            for &z_off in &[-3.2_f32, 3.2] {
                scene.add_cylinder(
                    cam,
                    surface_pos.add(uy.scale(25.2)).add(uz.scale(z_off)),
                    uy,
                    ux,
                    2.5,
                    6.0,
                    10,
                    Color32::from_rgb(228, 202, 110),
                    1.0,
                    true,
                    bias - 2.0,
                );
            }
        }
        _ => {
            // Angled Rexolite (warm amber) or Perspex (clear icy acrylic) Shoe ("Sepatu Wedge") + Screw-in Crystal!
            let is_perspex = matches!(
                state.wedge_shoe,
                WedgeShoe::Perspex45 | WedgeShoe::Perspex60 | WedgeShoe::Perspex70
            );
            let shoe_col = if is_perspex {
                Color32::from_rgb(185, 222, 248)
            } else {
                // Classic honey/amber Rexolite wedge with colored angle stripe!
                Color32::from_rgb(222, 186, 122)
            };
            let shoe_alpha = if is_perspex { 0.78 } else { 0.90 };
            let inc_rad = state.wedge_shoe.incident_angle_deg().to_radians();
            let hx = (crys_r + 7.5).clamp(13.5, 22.0);
            let hz = (crys_r + 2.5).clamp(8.5, 16.0);
            let front_h = 9.0_f32;
            let back_h = front_h + (2.0 * hx * inc_rad.tan()).clamp(8.0, 20.0);

            let p = |sx: f32, y_off: f32, sz: f32| -> V3 {
                surface_pos
                    .add(ux.scale(sx * hx))
                    .add(uy.scale(1.5 + y_off))
                    .add(uz.scale(sz * hz))
            };
            let slope_n = uy.scale(inc_rad.cos()).add(ux.scale(inc_rad.sin())).norm();
            scene.add_quad_smooth(
                cam,
                p(-1.0, back_h, -1.0),
                p(-1.0, back_h, 1.0),
                p(1.0, front_h, 1.0),
                p(1.0, front_h, -1.0),
                Some(slope_n),
                shoe_col,
                shoe_alpha,
                false,
                false,
                bias - 1.0,
                outline,
            );
            scene.add_quad_smooth(
                cam,
                p(1.0, 0.0, -1.0),
                p(1.0, front_h, -1.0),
                p(1.0, front_h, 1.0),
                p(1.0, 0.0, 1.0),
                Some(ux),
                shoe_col,
                shoe_alpha,
                false,
                false,
                bias - 1.0,
                outline,
            );
            scene.add_quad_smooth(
                cam,
                p(-1.0, 0.0, -1.0),
                p(-1.0, 0.0, 1.0),
                p(-1.0, back_h, 1.0),
                p(-1.0, back_h, -1.0),
                Some(ux.scale(-1.0)),
                shoe_col,
                shoe_alpha,
                false,
                false,
                bias - 1.0,
                outline,
            );
            scene.add_quad_smooth(
                cam,
                p(-1.0, 0.0, 1.0),
                p(1.0, 0.0, 1.0),
                p(1.0, front_h, 1.0),
                p(-1.0, back_h, 1.0),
                Some(uz),
                shoe_col,
                shoe_alpha,
                false,
                false,
                bias - 1.0,
                outline,
            );
            scene.add_quad_smooth(
                cam,
                p(-1.0, 0.0, -1.0),
                p(-1.0, back_h, -1.0),
                p(1.0, front_h, -1.0),
                p(1.0, 0.0, -1.0),
                Some(uz.scale(-1.0)),
                shoe_col,
                shoe_alpha,
                false,
                false,
                bias - 1.0,
                outline,
            );

            // White Beam-Exit Index Tick right at x = 0 on the wedge side!
            scene.add_box(
                cam,
                surface_pos.add(uy.scale(4.2)),
                ux,
                uy,
                uz,
                0.65,
                2.8,
                hz + 0.35,
                Color32::WHITE,
                1.0,
                false,
                bias - 1.8,
                None,
            );

            // Screw-in angle-beam transducer housing mounted perpendicular to sloped wedge face!
            let mount_c = surface_pos
                .add(ux.scale(-hx * 0.18))
                .add(uy.scale(1.5 + 0.59 * back_h + 0.41 * front_h));
            let tan_slope = ux.scale(inc_rad.cos()).sub(uy.scale(inc_rad.sin())).norm();
            scene.add_cylinder(
                cam,
                mount_c,
                slope_n,
                tan_slope,
                crys_r * 0.78,
                11.5,
                16,
                state.wedge_shoe.color(),
                1.0,
                true,
                bias - 2.2,
            );
            scene.add_cylinder(
                cam,
                mount_c.add(slope_n.scale(11.5)),
                slope_n,
                tan_slope,
                3.0,
                5.0,
                10,
                Color32::from_rgb(232, 205, 112),
                1.0,
                true,
                bias - 2.8,
            );
        }
    }
}

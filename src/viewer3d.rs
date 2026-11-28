use crate::model::*;
use crate::physics::SimFrame;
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
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt().max(1e-6)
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
        Some((Pos2::new(self.center.x + c.x * s, self.center.y - c.y * s), c.z))
    }
}

struct DrawQuad {
    pts: [Pos2; 4],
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
            quads: Vec::with_capacity(2800),
            wireframe,
            key_light: V3::new(0.38, 0.78, -0.50).norm(),
            fill_light: V3::new(-0.55, 0.25, -0.60).norm(),
        }
    }

    /// Adds a shaded quad with smooth-normal lighting, optional back-face culling, and depth bias.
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
        // Camera looks along +Z; front-facing points toward -Z (view vector is (0,0,-1))
        let view = V3::new(0.0, 0.0, -1.0);
        let n_cam = if let Some(wn) = smooth_normal_world {
            cam.transform_dir(wn)
        } else {
            face_n
        };

        if cull_backface && n_cam.dot(view) < -0.12 {
            return;
        }

        let n_shade = if n_cam.dot(view) < 0.0 { n_cam.scale(-1.0) } else { n_cam };
        let ndl_key = n_shade.dot(self.key_light).max(0.0);
        let ndl_fill = n_shade.dot(self.fill_light).max(0.0);
        let rim = (1.0 - n_shade.dot(view).abs()).powf(2.4) * 0.20;

        let half_key = self.key_light.add(view).norm();
        let spec = if metallic {
            n_shade.dot(half_key).max(0.0).powf(26.0) * 95.0
        } else {
            n_shade.dot(half_key).max(0.0).powf(10.0) * 32.0
        };

        let shade = (0.26 + 0.68 * ndl_key + 0.24 * ndl_fill + rim).clamp(0.22, 1.25);

        let r = (base.r() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let g = (base.g() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let b = (base.b() as f32 * shade + spec).clamp(0.0, 255.0) as u8;
        let a = (alpha * base.a() as f32).clamp(24.0, 255.0) as u8;

        let p0 = Pos2::new(cam.center.x + c0.x * cam.focal / c0.z, cam.center.y - c0.y * cam.focal / c0.z);
        let p1 = Pos2::new(cam.center.x + c1.x * cam.focal / c1.z, cam.center.y - c1.y * cam.focal / c1.z);
        let p2 = Pos2::new(cam.center.x + c2.x * cam.focal / c2.z, cam.center.y - c2.y * cam.focal / c2.z);
        let p3 = Pos2::new(cam.center.x + c3.x * cam.focal / c3.z, cam.center.y - c3.y * cam.focal / c3.z);

        let depth = 0.25 * (c0.z + c1.z + c2.z + c3.z) + depth_bias;
        let fill = Color32::from_rgba_unmultiplied(r, g, b, a);
        let stroke = if self.wireframe {
            Stroke::new(0.65_f32, Color32::from_rgba_unmultiplied(180, 215, 250, 125))
        } else if let Some(oc) = outline {
            Stroke::new(0.9_f32, oc)
        } else {
            Stroke::NONE
        };
        self.quads.push(DrawQuad {
            pts: [p0, p1, p2, p3],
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
            origin.add(ux.scale(sx * hx)).add(uy.scale(sy * hy)).add(uz.scale(sz * hz))
        };
        self.add_quad_smooth(cam, p(-1.0, -1.0, 1.0), p(1.0, -1.0, 1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0), Some(uz), col, alpha, metallic, false, depth_bias, outline);
        self.add_quad_smooth(cam, p(-1.0, -1.0, -1.0), p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, -1.0, -1.0), Some(uz.scale(-1.0)), col, alpha, metallic, false, depth_bias, outline);
        self.add_quad_smooth(cam, p(-1.0, 1.0, -1.0), p(-1.0, 1.0, 1.0), p(1.0, 1.0, 1.0), p(1.0, 1.0, -1.0), Some(uy), col, alpha, metallic, false, depth_bias, outline);
        self.add_quad_smooth(cam, p(-1.0, -1.0, -1.0), p(1.0, -1.0, -1.0), p(1.0, -1.0, 1.0), p(-1.0, -1.0, 1.0), Some(uy.scale(-1.0)), col, alpha, metallic, false, depth_bias, outline);
        self.add_quad_smooth(cam, p(1.0, -1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, 1.0, 1.0), p(1.0, -1.0, 1.0), Some(ux), col, alpha, metallic, false, depth_bias, outline);
        self.add_quad_smooth(cam, p(-1.0, -1.0, -1.0), p(-1.0, -1.0, 1.0), p(-1.0, 1.0, 1.0), p(-1.0, 1.0, -1.0), Some(ux.scale(-1.0)), col, alpha, metallic, false, depth_bias, outline);
    }

    fn flush(mut self, painter: &egui::Painter) {
        self.quads.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));
        for q in self.quads {
            painter.add(Shape::convex_polygon(q.pts.to_vec(), q.fill, q.stroke));
        }
    }
}

/// Maps local specimen coordinates (axial_mm, circ_angle_rad, depth_from_outer_mm) -> (world_pos, surface_outward_normal, axial_tangent)
fn specimen_surface_frame(
    state: &SimState,
    axial_mm: f32,
    circ_angle: f32,
    depth_mm: f32,
) -> (V3, V3, V3) {
    let r_out = (state.pipe_diameter_inch * 11.5).clamp(48.0, 92.0);
    let r = (r_out - depth_mm).max(8.0);
    // Offset circ_angle slightly toward top-front (+Y, -Z) so circ=0 starts at 12 o'clock top of pipe!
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
            let pos = V3::new(axial_mm, 20.0 - depth_mm, z_pos.clamp(-85.0, 85.0));
            let normal = V3::new(0.0, 1.0, 0.0);
            let tangent = V3::new(1.0, 0.0, 0.0);
            (pos, normal, tangent)
        }
    }
}

/// Renders the interactive 3D Specimen + 3D Articulated Ultrasonic Probe + 3D Weld Bead + 3D Beam Rays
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
            state.tx_x_mm = (state.tx_x_mm + delta.x * 0.55).clamp(-120.0, 120.0);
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
            state.cam_zoom = (state.cam_zoom * (1.0 + scroll * 0.0012)).clamp(0.45, 2.4);
        }
    }

    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(22, 25, 30));

    let cam = Camera3D {
        yaw: state.cam_yaw_deg.to_radians(),
        pitch: state.cam_pitch_deg.to_radians(),
        dist: 520.0 / state.cam_zoom,
        focal: rect.height().min(rect.width()) * 1.25,
        center: Pos2::new(rect.center().x, rect.center().y + 12.0),
    };

    // Extended studio perspective floor grid matching longer pipeline spool
    let grid_y = -95.0_f32;
    let grid_col = Color32::from_rgba_unmultiplied(70, 82, 98, 65);
    for g in -6..=6 {
        let vx = g as f32 * 45.0;
        if let (Some((a, _)), Some((b, _))) = (cam.project(V3::new(vx, grid_y, -180.0)), cam.project(V3::new(vx, grid_y, 180.0))) {
            p.line_segment([a, b], Stroke::new(0.8_f32, grid_col));
        }
    }
    for g in -4..=4 {
        let vz = g as f32 * 45.0;
        if let (Some((a, _)), Some((b, _))) = (cam.project(V3::new(-270.0, grid_y, vz)), cam.project(V3::new(270.0, grid_y, vz))) {
            p.line_segment([a, b], Stroke::new(0.8_f32, grid_col));
        }
    }

    let mut scene = Scene3D::new(state.show_3d_wireframe);
    let steel_outer = Color32::from_rgb(144, 156, 172);
    let steel_inner = Color32::from_rgb(86, 94, 108);
    let weld_col = Color32::from_rgb(212, 198, 174); // Distinct warm brushed weld-metal bead tone!
    let haz_col = Color32::from_rgb(112, 120, 134);  // Subtle heat-affected zone border
    let alpha = state.xray_alpha.clamp(0.25, 1.0);
    let is_opaque = alpha >= 0.94;
    let wt = state.wall_thickness_mm.clamp(8.0, 42.0);
    let r_out = (state.pipe_diameter_inch * 11.5).clamp(48.0, 92.0);
    let r_in = (r_out - wt).max(16.0);

    if state.cal_block != CalBlock::None {
        build_cal_block_3d(&mut scene, &cam, state, steel_outer, alpha);
    } else {
        match state.specimen_3d {
            Specimen3D::PipeWeld | Specimen3D::PipeSeamless => {
                // LONG, SMOOTH 440mm pipeline cylinder (half_len = 220mm, 48 smooth radial segments!)
                build_pipe_3d(
                    &mut scene,
                    &cam,
                    r_out,
                    r_in,
                    220.0,
                    state.specimen_3d.has_weld(),
                    state.flush_cap,
                    state.flush_root,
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
                    (r_out * 0.72 - wt * 0.85).max(12.0),
                    r_out,
                    148.0,
                    steel_outer,
                    weld_col,
                    alpha,
                    is_opaque,
                );
            }
            Specimen3D::FlatPlate => {
                scene.add_box(
                    &cam,
                    V3::new(0.0, 20.0 - wt * 0.5, 0.0),
                    V3::new(1.0, 0.0, 0.0),
                    V3::new(0.0, 1.0, 0.0),
                    V3::new(0.0, 0.0, 1.0),
                    190.0,
                    wt * 0.5,
                    95.0,
                    steel_outer,
                    alpha,
                    true,
                    0.0,
                    None,
                );
                if !state.flush_cap {
                    // Multi-strip curved weld crown along Z across flat plate
                    for iz in 0..16 {
                        let z0 = -95.0 + (iz as f32 / 16.0) * 190.0;
                        let z1 = -95.0 + ((iz + 1) as f32 / 16.0) * 190.0;
                        let ripple = if iz % 2 == 0 { 1.0 } else { 0.88 };
                        let wc = Color32::from_rgb((weld_col.r() as f32 * ripple) as u8, (weld_col.g() as f32 * ripple) as u8, (weld_col.b() as f32 * ripple) as u8);
                        scene.add_box(
                            &cam,
                            V3::new(0.0, 22.0, 0.5 * (z0 + z1)),
                            V3::new(1.0, 0.0, 0.0),
                            V3::new(0.0, 1.0, 0.0),
                            V3::new(0.0, 0.0, 1.0),
                            11.0,
                            2.8,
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

    // Add 3D Red Defects inside the translucent steel wall (unless HIDE is ON)
    let circ = state.pipe_circumference_mm();
    if state.cal_block == CalBlock::None && !state.hide_defects {
        for def in &state.defects {
            if !def.enabled || def.segments.is_empty() {
                continue;
            }
            let steps = 10;
            for &(a, b) in &def.segments {
                for s in 0..steps {
                    let c0 = ((def.circ_start_mm + (s as f32 / steps as f32) * def.circ_length_mm) / circ) * TAU;
                    let c1 = ((def.circ_start_mm + ((s + 1) as f32 / steps as f32) * def.circ_length_mm) / circ) * TAU;
                    let (p0, _, _) = specimen_surface_frame(state, a[0], c0, a[1]);
                    let (p1, _, _) = specimen_surface_frame(state, b[0], c0, b[1]);
                    let (p2, _, _) = specimen_surface_frame(state, b[0], c1, b[1]);
                    let (p3, _, _) = specimen_surface_frame(state, a[0], c1, a[1]);
                    scene.add_quad_smooth(
                        &cam,
                        p0,
                        p1,
                        p2,
                        p3,
                        None,
                        Color32::from_rgb(255, 40, 40),
                        0.96,
                        false,
                        false,
                        -3.0,
                        Some(Color32::from_rgb(160, 0, 0)),
                    );
                }
            }
        }
    }

    // Add Articulated 3D Ultrasonic Probe(s) riding directly on the outer surface!
    let circ_angle = (state.scan_pos_mm / circ) * TAU;
    let mut probe_on_backside = false;
    if state.show_3d_probe {
        let probe_col = state.probe_angle.color();
        if state.cal_block != CalBlock::None {
            let x_3d = if state.cal_block == CalBlock::V2 { state.tx_x_mm * 2.0 } else { state.tx_x_mm };
            let base = V3::new(x_3d, 25.0, 0.0);
            add_3d_probe_mesh(&mut scene, &cam, base, V3::new(0.0, 1.0, 0.0), V3::new(1.0, 0.0, 0.0), probe_col, state.probe_dir_right, state.probe_angle.is_compression());
        } else {
            let (pos, normal, tangent) = specimen_surface_frame(state, state.tx_x_mm, circ_angle, 0.0);
            // Check whether probe faces away from camera so we can show a subtle indicator/button
            let n_cam = cam.transform_dir(normal);
            probe_on_backside = n_cam.z > 0.25;
            add_3d_probe_mesh(&mut scene, &cam, pos, normal, tangent, probe_col, state.probe_dir_right, state.probe_angle.is_compression());
            if state.mode == SimMode::Tofd || state.probe_mode != ProbeMode::PulseEcho {
                let (rpos, rnorm, rtan) = specimen_surface_frame(state, state.rx_x_mm, circ_angle, 0.0);
                add_3d_probe_mesh(&mut scene, &cam, rpos, rnorm, rtan, probe_col, !state.probe_dir_right, state.probe_angle.is_compression());
            }
        }
    }

    // Flush Z-sorted solid & translucent 3D geometry
    scene.flush(&p);

    // Draw 3D Ultrasonic Sound Beam Rays glowing inside the steel specimen!
    if state.show_beam {
        for r in &sim_frame.rays {
            let (w0, w1) = if state.cal_block != CalBlock::None {
                let sc_x = if state.cal_block == CalBlock::V2 { 2.0 } else { 1.0 };
                let sc_y = match state.cal_block {
                    CalBlock::V2 => 2.0,
                    CalBlock::Asme => 2.2,
                    CalBlock::StepWedge => 2.0,
                    _ => 1.0,
                };
                (V3::new(r.p0[0] * sc_x, 25.0 - r.p0[1] * sc_y, 0.0), V3::new(r.p1[0] * sc_x, 25.0 - r.p1[1] * sc_y, 0.0))
            } else {
                let (a, _, _) = specimen_surface_frame(state, r.p0[0], circ_angle, r.p0[1]);
                let (b, _, _) = specimen_surface_frame(state, r.p1[0], circ_angle, r.p1[1]);
                (a, b)
            };
            if let (Some((p0, _)), Some((p1, _))) = (cam.project(w0), cam.project(w1)) {
                let st = if r.is_center {
                    Stroke::new(2.2_f32, Color32::from_rgb(60, 255, 115))
                } else {
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(80, 230, 255, 155))
                };
                p.line_segment([p0, p1], st);
            }
        }
    }

    // Draw 3D Coaxial Cable arcing gracefully out of the TX probe connector
    if state.show_3d_probe {
        let (base, normal, tangent) = if state.cal_block != CalBlock::None {
            let x_3d = if state.cal_block == CalBlock::V2 { state.tx_x_mm * 2.0 } else { state.tx_x_mm };
            (V3::new(x_3d, 25.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(1.0, 0.0, 0.0))
        } else {
            specimen_surface_frame(state, state.tx_x_mm, circ_angle, 0.0)
        };
        let back = tangent.scale(if state.probe_dir_right { -1.0 } else { 1.0 });
        let c0 = base.add(normal.scale(34.0)).add(back.scale(7.0));
        let mut cable_pts = Vec::new();
        for i in 0..=12 {
            let t = i as f32 / 12.0;
            let pt = c0
                .add(normal.scale(42.0 * t * (1.0 - 0.62 * t)))
                .add(back.scale(68.0 * t))
                .add(V3::new(0.0, 0.0, -28.0 * t * t));
            if let Some((sp, _)) = cam.project(pt) {
                cable_pts.push(sp);
            }
        }
        if cable_pts.len() >= 2 {
            p.add(Shape::line(cable_pts.clone(), Stroke::new(4.0_f32, Color32::from_rgb(14, 16, 20))));
            p.add(Shape::line(cable_pts, Stroke::new(2.0_f32, Color32::from_rgb(72, 78, 88))));
        }

        // If probe is on the back side of an opaque pipe, show a clear HUD indicator dot so user never loses it!
        if probe_on_backside && is_opaque {
            if let Some((sp, _)) = cam.project(base.add(normal.scale(14.0))) {
                p.circle_stroke(sp, 9.0, Stroke::new(1.8_f32, state.probe_angle.color()));
                p.text(Pos2::new(sp.x, sp.y - 14.0), Align2::CENTER_CENTER, "Probe (Back Side)", FontId::proportional(9.5), Color32::from_rgb(255, 225, 90));
            }
        }
    }

    // Top-left compact HUD overlay inside 3D viewport
    let hud_rect = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 8.0), egui::vec2(rect.width() - 16.0, 28.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hud_rect), |ui| {
        ui.horizontal(|ui| {
            let title = if state.cal_block != CalBlock::None {
                format!("3D CAL BLOCK: {}", state.cal_block.label())
            } else {
                format!("3D SPECIMEN: {}", state.specimen_3d.label())
            };
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 22, 26, 215))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(65, 72, 82)))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(title).color(Color32::from_rgb(130, 210, 255)).strong().size(11.5));
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Reset Cam").clicked() {
                    state.cam_yaw_deg = -28.0;
                    state.cam_pitch_deg = 22.0;
                    state.cam_zoom = 1.0;
                }
                if ui.small_button("View Probe").clicked() {
                    // Rotate camera smoothly to face the 3D probe directly!
                    let deg = (state.scan_pos_mm / state.pipe_circumference_mm()) * 360.0;
                    state.cam_yaw_deg = -24.0;
                    state.cam_pitch_deg = (38.0 - deg * 0.6).clamp(-65.0, 75.0);
                    state.cam_zoom = 1.05;
                }
                if ui.small_button("Top").clicked() {
                    state.cam_yaw_deg = 0.0;
                    state.cam_pitch_deg = 78.0;
                }
                if ui.small_button("Side").clicked() {
                    state.cam_yaw_deg = 0.0;
                    state.cam_pitch_deg = 8.0;
                }
                ui.checkbox(&mut state.show_3d_wireframe, egui::RichText::new("Wire").size(10.5));
                ui.add(egui::Slider::new(&mut state.xray_alpha, 0.25..=1.0).text(egui::RichText::new("X-Ray").size(10.5)).show_value(false));
            });
        });
    });

    p.text(
        Pos2::new(rect.left() + 10.0, rect.bottom() - 10.0),
        Align2::LEFT_BOTTOM,
        "Left-Drag: Orbit 3D  |  Scroll: Zoom  |  Right-Drag / Shift+Drag: Move 3D Probe",
        FontId::proportional(10.0),
        Color32::from_rgb(155, 165, 178),
    );

    changed
}

/// Long, high-resolution smooth 3D pipe cylinder with explicit raised metallic butt-weld bead & inner root bead!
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
    steel_out: Color32,
    steel_in: Color32,
    weld_col: Color32,
    haz_col: Color32,
    alpha: f32,
    is_opaque: bool,
) {
    // 48 smooth circumferential facets = butter-smooth cylindrical pipe!
    let seg_a = 48;

    // Explicit axial rings so the center weld seam [-12..+12mm] + HAZ [-18..-12, +12..+18] ALWAYS exist!
    let axial_cuts: Vec<f32> = if has_weld {
        vec![
            -half_len, -155.0, -90.0, -35.0, -17.0, -11.0, -6.5, 0.0, 6.5, 11.0, 17.0, 35.0, 90.0, 155.0, half_len,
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
            let t = 1.0 - (ax / 11.0).powi(2);
            4.8 * t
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
            2.6 * (1.0 - (ax / 6.5).powi(2))
        } else {
            0.0
        }
    };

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

            // Subtle circumferential weld-ripple texture on the weld crown so the weld looks unmistakably real!
            let base_col = if is_weld {
                let rip = 0.94 + 0.08 * (amid * 18.0).sin();
                Color32::from_rgb(
                    (weld_col.r() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.g() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.b() as f32 * rip).clamp(0.0, 255.0) as u8,
                )
            } else if is_haz {
                haz_col
            } else {
                steel_out
            };
            let quad_alpha = if is_weld { (alpha + 0.22).min(1.0) } else { alpha };
            let bias = if is_weld { -1.5 } else { 0.0 };

            // Outer wall
            scene.add_quad_smooth(
                cam,
                V3::new(x0, (r_out + dr0) * c0, -(r_out + dr0) * s0),
                V3::new(x1, (r_out + dr1) * c0, -(r_out + dr1) * s0),
                V3::new(x1, (r_out + dr1) * c1, -(r_out + dr1) * s1),
                V3::new(x0, (r_out + dr0) * c1, -(r_out + dr0) * s1),
                Some(n_out),
                base_col,
                quad_alpha,
                true,
                is_opaque,
                bias,
                None,
            );

            // Inner bore wall (skip when fully opaque except near open ends to save draw cost & avoid bleed)
            if !is_opaque || x0.abs() > half_len - 85.0 || x1.abs() > half_len - 85.0 {
                let in_col = if is_weld && !flush_root { weld_col } else { steel_in };
                scene.add_quad_smooth(
                    cam,
                    V3::new(x0, (r_in - ir0) * c0, -(r_in - ir0) * s0),
                    V3::new(x0, (r_in - ir0) * c1, -(r_in - ir0) * s1),
                    V3::new(x1, (r_in - ir1) * c1, -(r_in - ir1) * s1),
                    V3::new(x1, (r_in - ir1) * c0, -(r_in - ir1) * s0),
                    Some(n_out.scale(-1.0)),
                    in_col,
                    if is_opaque { 1.0 } else { (alpha * 0.65).max(0.24) },
                    true,
                    false,
                    0.5,
                    None,
                );
            }
        }
    }

    // Smooth open pipe end bevel faces showing exact wall thickness!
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
                Color32::from_rgb(176, 186, 200),
                (alpha + 0.18).min(1.0),
                true,
                false,
                0.0,
                None,
            );
        }
    }
}

/// Smooth 3D Elbow (90° or 45°) with explicit raised butt-weld crown at center and ends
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
        let normal = radial.scale(a.cos()).add(V3::new(0.0, 0.0, -a.sin())).norm();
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
        let dr0 = weld_dr(p0) + if show_weld_seam && (ip == 0 || ip == seg_phi - 1) { 2.5 } else { 0.0 };
        let dr1 = weld_dr(p1) + if show_weld_seam && (ip == 0 || ip == seg_phi - 1) { 2.5 } else { 0.0 };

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
                let rip = 0.94 + 0.08 * (amid * 16.0).sin();
                Color32::from_rgb(
                    (weld_col.r() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.g() as f32 * rip).clamp(0.0, 255.0) as u8,
                    (weld_col.b() as f32 * rip).clamp(0.0, 255.0) as u8,
                )
            } else if is_haz {
                haz_col
            } else {
                steel_out
            };

            scene.add_quad_smooth(cam, v0, v1, v2, v3, Some(n_mid), col, if is_weld { (alpha + 0.2).min(1.0) } else { alpha }, true, is_opaque, if is_weld { -1.5 } else { 0.0 }, None);

            if !is_opaque && ip % 2 == 0 {
                let p_end = -half_sw + ((ip + 2).min(seg_phi) as f32 / seg_phi as f32) * sweep_rad;
                let (i0, _) = ring_frame(p0, a0, r_in);
                let (i1, _) = ring_frame(p0, a1, r_in);
                let (i2, _) = ring_frame(p_end, a1, r_in);
                let (i3, _) = ring_frame(p_end, a0, r_in);
                scene.add_quad_smooth(cam, i0, i1, i2, i3, Some(n_mid.scale(-1.0)), steel_in, (alpha * 0.55).max(0.22), true, false, 0.5, None);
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
            scene.add_quad_smooth(cam, i0, o0, o1, i1, Some(end_n), Color32::from_rgb(174, 184, 198), (alpha + 0.15).min(1.0), true, false, 0.0, None);
        }
    }
}

/// Smooth 3D Pipe TEE vertical branch + prominent saddle weld collar!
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
                if is_saddle { (alpha + 0.2).min(1.0) } else { alpha },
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
            Color32::from_rgb(175, 185, 200),
            (alpha + 0.15).min(1.0),
            true,
            false,
            0.0,
            None,
        );
    }
}

fn build_cal_block_3d(scene: &mut Scene3D, cam: &Camera3D, state: &SimState, steel: Color32, alpha: f32) {
    let ux = V3::new(1.0, 0.0, 0.0);
    let uy = V3::new(0.0, 1.0, 0.0);
    let uz = V3::new(0.0, 0.0, 1.0);
    let perspex = Color32::from_rgb(195, 222, 240);
    let hole_col = Color32::from_rgb(30, 195, 245);

    match state.cal_block {
        // ISO 2400 IIW V1 Block (300 x 100 x 25 mm): Left 200mm rect + Right R100 quadrant + Ø50 Perspex insert + 85/91mm step!
        CalBlock::V1 => {
            if state.v1_flat_25mm {
                // Lying flat (25 mm thickness vertical)
                scene.add_box(cam, V3::new(0.0, 12.5, 0.0), ux, uy, uz, 150.0, 12.5, 50.0, steel, alpha, true, 0.0, None);
            } else {
                // Standing (100 mm height vertical, 25 mm thickness along Z, x in [-150..+150], top y = +25)
                let hz = 12.5_f32;
                let top_y = 25.0_f32;
                // Left main body: x in [-150..+50], y in [-75..+25] (with 85mm left step cut!)
                scene.add_box(cam, V3::new(-139.0, top_y - 42.5, 0.0), ux, uy, uz, 11.0, 42.5, hz, steel, alpha, true, 0.0, None);
                scene.add_box(cam, V3::new(-39.0, top_y - 50.0, 0.0), ux, uy, uz, 89.0, 50.0, hz, steel, alpha, true, 0.0, None);
                // Right R100 curved quadrant centered at (x=+50, y=+25) sweeping 0..90 deg!
                let segs = 18;
                let cx = 50.0_f32;
                let cy = top_y;
                for i in 0..segs {
                    let a0 = (i as f32 / segs as f32) * FRAC_PI_2;
                    let a1 = ((i + 1) as f32 / segs as f32) * FRAC_PI_2;
                    let x0 = cx + 100.0 * a0.sin();
                    let y0 = cy - 100.0 * a0.cos();
                    let x1 = cx + 100.0 * a1.sin();
                    let y1 = cy - 100.0 * a1.cos();
                    let amid = 0.5 * (a0 + a1);
                    let n_arc = V3::new(amid.sin(), -amid.cos(), 0.0).norm();
                    // Curved outer face of R100 quadrant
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
                    // Front & back quadrant slices
                    for &zf in &[-hz, hz] {
                        let nz = V3::new(0.0, 0.0, zf.signum());
                        scene.add_quad_smooth(
                            cam,
                            V3::new(cx, cy, zf),
                            V3::new(x0, y0, zf),
                            V3::new(x1, y1, zf),
                            V3::new(cx, cy, zf),
                            Some(nz),
                            steel,
                            alpha,
                            true,
                            false,
                            0.0,
                            None,
                        );
                    }
                }
                // Top face over R100 quadrant (x in [+50..+150])
                scene.add_quad_smooth(
                    cam,
                    V3::new(50.0, top_y, -hz),
                    V3::new(150.0, top_y, -hz),
                    V3::new(150.0, top_y, hz),
                    V3::new(50.0, top_y, hz),
                    Some(uy),
                    steel,
                    alpha,
                    true,
                    false,
                    0.0,
                    None,
                );
                // Ø50 mm Perspex circular insert centered at x_b=120 -> x=-30, y=top_y-35=-10!
                let px = -30.0_f32;
                let py = top_y - 35.0;
                let psegs = 20;
                for i in 0..psegs {
                    let a0 = (i as f32 / psegs as f32) * TAU;
                    let a1 = ((i + 1) as f32 / psegs as f32) * TAU;
                    for &zf in &[-(hz + 0.4), hz + 0.4] {
                        scene.add_quad_smooth(
                            cam,
                            V3::new(px, py, zf),
                            V3::new(px + 25.0 * a0.cos(), py + 25.0 * a0.sin(), zf),
                            V3::new(px + 25.0 * a1.cos(), py + 25.0 * a1.sin(), zf),
                            V3::new(px, py, zf),
                            Some(V3::new(0.0, 0.0, zf.signum())),
                            perspex,
                            0.85,
                            false,
                            false,
                            -2.0,
                            None,
                        );
                    }
                }
                // Engraved index mark at x=+50 (200mm mark)
                scene.add_box(cam, V3::new(50.0, top_y + 0.6, 0.0), ux, uy, uz, 0.8, 0.8, hz + 0.5, Color32::YELLOW, 1.0, false, -3.0, None);
            }
        }

        // ISO 7963 IIW V2 Miniature Block (75 x 43 x 20 mm): Left R25 arc + Right R50 arc concentric at (0, top_y) + Ø5mm hole!
        CalBlock::V2 => {
            let scale = 2.0_f32; // Display 2x larger in 3D studio for clear inspection!
            let top_y = 25.0_f32;
            let hz = 16.0_f32;
            let h_blk = 43.0 * scale;
            let r25 = 25.0 * scale;
            let r50 = 50.0 * scale;
            // Build perimeter points of true ISO 7963 V2 silhouette:
            // Top flat edge (-r25..+r50, top_y), Right R50 arc down to y=top_y-h_blk, Bottom flat edge, Left R25 arc up to (-r25, top_y)
            let mut perim = Vec::new();
            // Right R50 arc from angle 0 (right) down to y = h_blk (asin(43/50) = 59.3 deg)
            let max_r50_ang = (43.0_f32 / 50.0).asin();
            for i in 0..=14 {
                let a = (i as f32 / 14.0) * max_r50_ang;
                perim.push([r50 * a.cos(), top_y - r50 * a.sin()]);
            }
            // Bottom flat edge going left from (r50*cos(59.3°), top_y - h_blk) to (-12*scale, top_y - h_blk)
            perim.push([-10.0 * scale, top_y - h_blk]);
            // Left R25 arc from bottom-left up to (-r25, top_y)
            for i in 0..=12 {
                let a = FRAC_PI_2 - (i as f32 / 12.0) * FRAC_PI_2;
                perim.push([-r25 * a.cos(), top_y - r25 * a.sin()]);
            }
            // Extrude V2 front/back/side faces cleanly
            let center_pt = [8.0 * scale, top_y - 18.0 * scale];
            for w in 0..perim.len() {
                let a = perim[w];
                let b = perim[(w + 1) % perim.len()];
                let edge_n = V3::new(a[1] - b[1], b[0] - a[0], 0.0).norm();
                scene.add_quad_smooth(
                    cam,
                    V3::new(a[0], a[1], -hz),
                    V3::new(b[0], b[1], -hz),
                    V3::new(b[0], b[1], hz),
                    V3::new(a[0], a[1], hz),
                    Some(edge_n),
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
                        V3::new(center_pt[0], center_pt[1], zf),
                        V3::new(a[0], a[1], zf),
                        V3::new(b[0], b[1], zf),
                        V3::new(center_pt[0], center_pt[1], zf),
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
            // Ø5 mm Reference Hole at (0, top_y - 15*scale)
            scene.add_box(cam, V3::new(0.0, top_y - 15.0 * scale, 0.0), ux, uy, uz, 2.5 * scale, 2.5 * scale, hz + 1.0, hole_col, 0.95, false, -3.0, None);
            // Concentric index mark at x=0
            scene.add_box(cam, V3::new(0.0, top_y + 0.8, 0.0), ux, uy, uz, 1.0, 1.0, hz + 0.5, Color32::YELLOW, 1.0, false, -3.0, None);
        }

        // ASME Sec V Art 4 Basic Block with staggered 1/4T, 1/2T, 3/4T SDHs + OD/ID notches!
        CalBlock::Asme => {
            let h = (state.wall_thickness_mm * 2.2).clamp(32.0, 75.0);
            let top_y = 25.0_f32;
            scene.add_box(cam, V3::new(0.0, top_y - h * 0.5, 0.0), ux, uy, uz, 120.0, h * 0.5, 32.0, steel, alpha, true, 0.0, None);
            for &(hx, frac) in &[(-20.0_f32, 0.25_f32), (0.0, 0.50), (20.0, 0.75)] {
                scene.add_box(cam, V3::new(hx, top_y - h * frac, 0.0), ux, uy, uz, 2.5, 2.5, 33.5, hole_col, 0.98, false, -2.5, None);
            }
            // 2% T OD and ID EDM notches
            scene.add_box(cam, V3::new(65.0, top_y - 1.2, 0.0), ux, uy, uz, 1.5, 1.5, 22.0, Color32::YELLOW, 0.95, false, -2.5, None);
            scene.add_box(cam, V3::new(-65.0, top_y - h + 1.2, 0.0), ux, uy, uz, 1.5, 1.5, 22.0, Color32::YELLOW, 0.95, false, -2.5, None);
        }

        // 5-Step Steel Calibration Wedge (5, 10, 15, 20, 25 mm)
        CalBlock::StepWedge => {
            for s in 0..5 {
                let x = -80.0 + s as f32 * 40.0;
                let h = (s + 1) as f32 * 10.0;
                scene.add_box(cam, V3::new(x, 25.0 - h * 0.5, 0.0), ux, uy, uz, 20.0, h * 0.5, 26.0, steel, alpha, true, 0.0, None);
            }
        }
        CalBlock::None => {}
    }
}

/// Renders a crisp, unmistakable, articulated 3D Ultrasonic Probe with depth priority so it NEVER disappears into the pipe shell!
#[allow(clippy::too_many_arguments)]
fn add_3d_probe_mesh(
    scene: &mut Scene3D,
    cam: &Camera3D,
    surface_pos: V3,
    normal: V3,
    axial_tan: V3,
    wedge_col: Color32,
    dir_right: bool,
    is_zero: bool,
) {
    let dir = if dir_right { 1.0 } else { -1.0 };
    let ux = axial_tan.scale(dir).norm();
    let uy = normal.norm();
    let uz = ux.cross(uy).norm();
    let probe_outline = Some(Color32::from_rgb(20, 24, 30));
    // Give probe a slight foreground depth bias when facing camera so it cleanly sits ON TOP of the curved pipe!
    let n_cam = cam.transform_dir(uy);
    let bias = if n_cam.z <= 0.15 { -18.0 } else { 0.0 };

    // 1. Bright cyan couplant film pad on steel surface
    scene.add_box(
        cam,
        surface_pos.add(uy.scale(1.2)),
        ux,
        uy,
        uz,
        16.5,
        1.2,
        12.5,
        Color32::from_rgb(35, 240, 255),
        0.95,
        false,
        bias,
        None,
    );

    if is_zero {
        // 0-degree cylindrical-style compression transducer
        scene.add_box(cam, surface_pos.add(uy.scale(14.5)), ux, uy, uz, 12.5, 12.5, 12.5, wedge_col, 1.0, false, bias - 1.0, probe_outline);
        scene.add_box(cam, surface_pos.add(uy.scale(29.0)), ux, uy, uz, 10.0, 3.0, 10.0, Color32::from_rgb(205, 212, 220), 1.0, true, bias - 2.0, probe_outline);
        scene.add_box(cam, surface_pos.add(uy.scale(35.0)), ux, uy, uz, 3.8, 4.5, 3.8, Color32::from_rgb(235, 210, 115), 1.0, true, bias - 3.0, probe_outline);
    } else {
        // Angled acrylic/perspex shear-wave wedge housing (clearly visible proportions)
        let front_h = 14.5;
        let back_h = 25.0;
        let hx = 16.0;
        let hz = 11.5;
        let p = |sx: f32, y_off: f32, sz: f32| -> V3 {
            surface_pos.add(ux.scale(sx * hx)).add(uy.scale(2.4 + y_off)).add(uz.scale(sz * hz))
        };
        scene.add_quad_smooth(cam, p(-1.0, back_h, -1.0), p(-1.0, back_h, 1.0), p(1.0, front_h, 1.0), p(1.0, front_h, -1.0), Some(uy), wedge_col, 1.0, false, false, bias - 1.0, probe_outline);
        scene.add_quad_smooth(cam, p(1.0, 0.0, -1.0), p(1.0, front_h, -1.0), p(1.0, front_h, 1.0), p(1.0, 0.0, 1.0), Some(ux), wedge_col, 1.0, false, false, bias - 1.0, probe_outline);
        scene.add_quad_smooth(cam, p(-1.0, 0.0, -1.0), p(-1.0, 0.0, 1.0), p(-1.0, back_h, 1.0), p(-1.0, back_h, -1.0), Some(ux.scale(-1.0)), wedge_col, 1.0, false, false, bias - 1.0, probe_outline);
        scene.add_quad_smooth(cam, p(-1.0, 0.0, 1.0), p(1.0, 0.0, 1.0), p(1.0, front_h, 1.0), p(-1.0, back_h, 1.0), Some(uz), wedge_col, 1.0, false, false, bias - 1.0, probe_outline);
        scene.add_quad_smooth(cam, p(-1.0, 0.0, -1.0), p(-1.0, back_h, -1.0), p(1.0, front_h, -1.0), p(1.0, 0.0, -1.0), Some(uz.scale(-1.0)), wedge_col, 1.0, false, false, bias - 1.0, probe_outline);

        // Dark charcoal grip collar + brushed steel piezoelectric transducer block
        scene.add_box(cam, surface_pos.add(ux.scale(-5.5)).add(uy.scale(25.5)), ux, uy, uz, 8.0, 5.5, 9.0, Color32::from_rgb(198, 206, 216), 1.0, true, bias - 2.0, probe_outline);
        // Gold/brass LEMO coaxial connector post on top
        scene.add_box(cam, surface_pos.add(ux.scale(-6.5)).add(uy.scale(34.0)), ux, uy, uz, 3.2, 4.5, 3.2, Color32::from_rgb(235, 205, 110), 1.0, true, bias - 3.0, probe_outline);
    }
}

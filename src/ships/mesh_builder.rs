//! Procedural CAD mesh builder producing high-detail PBR geometry for ships,
//! megastructures, resource crystals, and the articulated pilot character.

use crate::render::types::Vertex;
use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct MatPbr {
    pub albedo: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: f32,
}

impl MatPbr {
    pub const fn new(albedo: [f32; 3], metallic: f32, roughness: f32, emissive: f32) -> Self {
        Self {
            albedo,
            metallic,
            roughness,
            emissive,
        }
    }

    pub const fn paint(albedo: [f32; 3], metallic: f32, roughness: f32) -> Self {
        Self::new(albedo, metallic, roughness, 0.0)
    }

    pub const fn glow(albedo: [f32; 3], strength: f32) -> Self {
        Self::new(albedo, 0.1, 0.2, strength)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, ua: Vec2, ub: Vec2, uc: Vec2, m: MatPbr) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n.length_squared() < 1e-6 {
            return;
        }
        let base = self.vertices.len() as u32;
        for (p, uv) in [(a, ua), (b, ub), (c, uc)] {
            self.vertices.push(Vertex {
                position: p.to_array(),
                normal: n.to_array(),
                albedo: m.albedo,
                pbr: [m.metallic, m.roughness, m.emissive],
                uv: uv.to_array(),
            });
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    pub fn push_quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        uv_scale: Vec2,
        m: MatPbr,
    ) {
        let ua = Vec2::new(0.0, 0.0);
        let ub = Vec2::new(uv_scale.x, 0.0);
        let uc = Vec2::new(uv_scale.x, uv_scale.y);
        let ud = Vec2::new(0.0, uv_scale.y);
        self.push_tri(a, b, c, ua, ub, uc, m);
        self.push_tri(a, c, d, ua, uc, ud, m);
    }

    pub fn add_box(&mut self, center: Vec3, half: Vec3, rot: Quat, m: MatPbr) {
        let t = Mat4::from_rotation_translation(rot, center);
        let p = |x: f32, y: f32, z: f32| t.transform_point3(Vec3::new(x * half.x, y * half.y, z * half.z));
        // +Z front
        self.push_quad(p(-1.0, -1.0, 1.0), p(1.0, -1.0, 1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0), Vec2::ONE, m);
        // -Z back
        self.push_quad(p(1.0, -1.0, -1.0), p(-1.0, -1.0, -1.0), p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0), Vec2::ONE, m);
        // +X right
        self.push_quad(p(1.0, -1.0, 1.0), p(1.0, -1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, 1.0, 1.0), Vec2::ONE, m);
        // -X left
        self.push_quad(p(-1.0, -1.0, -1.0), p(-1.0, -1.0, 1.0), p(-1.0, 1.0, 1.0), p(-1.0, 1.0, -1.0), Vec2::ONE, m);
        // +Y top
        self.push_quad(p(-1.0, 1.0, 1.0), p(1.0, 1.0, 1.0), p(1.0, 1.0, -1.0), p(-1.0, 1.0, -1.0), Vec2::ONE, m);
        // -Y bottom
        self.push_quad(p(-1.0, -1.0, -1.0), p(1.0, -1.0, -1.0), p(1.0, -1.0, 1.0), p(-1.0, -1.0, 1.0), Vec2::ONE, m);
    }

    /// Beveled box with chamfered outer frame (gives high-detail mechanical catchlights under RTX).
    pub fn add_beveled_box(&mut self, center: Vec3, half: Vec3, bevel: f32, rot: Quat, m: MatPbr) {
        let b = bevel.min(half.min_element() * 0.45);
        self.add_box(center, Vec3::new(half.x - b, half.y, half.z - b), rot, m);
        self.add_box(center, Vec3::new(half.x, half.y - b, half.z - b), rot, m);
        self.add_box(center, Vec3::new(half.x - b, half.y - b, half.z), rot, m);
    }

    /// Mirror helper along X axis for symmetric hull details.
    pub fn add_beveled_box_sym(&mut self, center: Vec3, half: Vec3, bevel: f32, rot: Quat, m: MatPbr) {
        self.add_beveled_box(center, half, bevel, rot, m);
        if center.x.abs() > 0.01 {
            let (ax, ang) = rot.to_axis_angle();
            let mir_rot = Quat::from_axis_angle(Vec3::new(ax.x, -ax.y, -ax.z), ang);
            self.add_beveled_box(Vec3::new(-center.x, center.y, center.z), half, bevel, mir_rot, m);
        }
    }

    /// Smoothly tapered cylinder / fuselage segment along local axis from `start` to `end`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_tapered_tube(
        &mut self,
        start: Vec3,
        end: Vec3,
        r_start: Vec2,
        r_end: Vec2,
        segs: usize,
        cap_start: bool,
        cap_end: bool,
        m: MatPbr,
    ) {
        let axis = end - start;
        let len = axis.length();
        if len < 1e-4 {
            return;
        }
        let dir = axis / len;
        let up_ref = if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let right = up_ref.cross(dir).normalize();
        let up = dir.cross(right).normalize();

        let base_idx = self.vertices.len() as u32;
        for ring in 0..=1 {
            let center = if ring == 0 { start } else { end };
            let rx = if ring == 0 { r_start.x } else { r_end.x };
            let ry = if ring == 0 { r_start.y } else { r_end.y };
            let v_uv = if ring == 0 { 0.0 } else { 1.0 };
            for i in 0..=segs {
                let u_uv = (i as f32) / (segs as f32);
                let ang = u_uv * TAU;
                let (s, c) = ang.sin_cos();
                let local = right * (c * rx) + up * (s * ry);
                let n = (right * (c / rx.max(1e-4)) + up * (s / ry.max(1e-4))).normalize_or_zero();
                self.vertices.push(Vertex {
                    position: (center + local).to_array(),
                    normal: n.to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [u_uv * 2.0, v_uv],
                });
            }
        }
        let row = (segs + 1) as u32;
        for i in 0..segs as u32 {
            let a = base_idx + i;
            let b = base_idx + i + 1;
            let c = base_idx + row + i + 1;
            let d = base_idx + row + i;
            self.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }

        if cap_start && r_start.length() > 1e-4 {
            let c_idx = self.vertices.len() as u32;
            self.vertices.push(Vertex {
                position: start.to_array(),
                normal: (-dir).to_array(),
                albedo: m.albedo,
                pbr: [m.metallic, m.roughness, m.emissive],
                uv: [0.5, 0.5],
            });
            for i in 0..segs {
                let a0 = (i as f32) / (segs as f32) * TAU;
                let a1 = ((i + 1) as f32) / (segs as f32) * TAU;
                let p0 = start + right * (a0.cos() * r_start.x) + up * (a0.sin() * r_start.y);
                let p1 = start + right * (a1.cos() * r_start.x) + up * (a1.sin() * r_start.y);
                let i0 = self.vertices.len() as u32;
                self.vertices.push(Vertex {
                    position: p1.to_array(),
                    normal: (-dir).to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [0.5 + a1.cos() * 0.5, 0.5 + a1.sin() * 0.5],
                });
                self.vertices.push(Vertex {
                    position: p0.to_array(),
                    normal: (-dir).to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [0.5 + a0.cos() * 0.5, 0.5 + a0.sin() * 0.5],
                });
                self.indices.extend_from_slice(&[c_idx, i0, i0 + 1]);
            }
        }
        if cap_end && r_end.length() > 1e-4 {
            let c_idx = self.vertices.len() as u32;
            self.vertices.push(Vertex {
                position: end.to_array(),
                normal: dir.to_array(),
                albedo: m.albedo,
                pbr: [m.metallic, m.roughness, m.emissive],
                uv: [0.5, 0.5],
            });
            for i in 0..segs {
                let a0 = (i as f32) / (segs as f32) * TAU;
                let a1 = ((i + 1) as f32) / (segs as f32) * TAU;
                let p0 = end + right * (a0.cos() * r_end.x) + up * (a0.sin() * r_end.y);
                let p1 = end + right * (a1.cos() * r_end.x) + up * (a1.sin() * r_end.y);
                let i0 = self.vertices.len() as u32;
                self.vertices.push(Vertex {
                    position: p0.to_array(),
                    normal: dir.to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [0.5 + a0.cos() * 0.5, 0.5 + a0.sin() * 0.5],
                });
                self.vertices.push(Vertex {
                    position: p1.to_array(),
                    normal: dir.to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [0.5 + a1.cos() * 0.5, 0.5 + a1.sin() * 0.5],
                });
                self.indices.extend_from_slice(&[c_idx, i0, i0 + 1]);
            }
        }
    }

    /// Detailed turbine exhaust nozzle with outer shroud, cooling ribs, and recessed glowing core.
    #[allow(clippy::too_many_arguments)]
    pub fn add_turbine_nozzle(
        &mut self,
        front: Vec3,
        back: Vec3,
        radius: f32,
        segs: usize,
        hull_m: MatPbr,
        dark_m: MatPbr,
        glow_m: MatPbr,
    ) {
        let dir = (back - front).normalize();
        let len = (back - front).length();
        // Main housing
        self.add_tapered_tube(front, back, Vec2::splat(radius * 0.96), Vec2::splat(radius), segs, true, false, hull_m);
        // Cooling ribs
        for i in 0..4 {
            let t = 0.2 + (i as f32) * 0.2;
            let p0 = front + dir * (len * t);
            let p1 = p0 + dir * (len * 0.06);
            self.add_tapered_tube(p0, p1, Vec2::splat(radius * 1.09), Vec2::splat(radius * 1.09), segs, true, true, dark_m);
        }
        // Tapered nozzle petals rim
        let lip = back + dir * (len * 0.22);
        self.add_tapered_tube(back, lip, Vec2::splat(radius * 1.02), Vec2::splat(radius * 0.78), segs, false, true, dark_m);
        // Recessed glowing core disc
        let core_p = back + dir * (len * 0.14);
        self.add_tapered_tube(core_p - dir * 0.12, core_p, Vec2::splat(radius * 0.65), Vec2::splat(radius * 0.65), segs, false, true, glow_m);
    }

    /// Smooth UV sphere / ellipsoid (used for canopies, asteroids, radar domes, pilot helmet).
    pub fn add_ellipsoid(&mut self, center: Vec3, radii: Vec3, stacks: usize, slices: usize, m: MatPbr) {
        let base = self.vertices.len() as u32;
        for st in 0..=stacks {
            let v = (st as f32) / (stacks as f32);
            let phi = v * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for sl in 0..=slices {
                let u = (sl as f32) / (slices as f32);
                let theta = u * TAU;
                let stheta = theta.sin();
                let ctheta = theta.cos();
                let dir = Vec3::new(sp * ctheta, cp, sp * stheta);
                let pos = center + dir * radii;
                let n = (dir / radii.max(Vec3::splat(1e-4))).normalize_or_zero();
                self.vertices.push(Vertex {
                    position: pos.to_array(),
                    normal: n.to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [u, v],
                });
            }
        }
        let row = (slices + 1) as u32;
        for st in 0..stacks as u32 {
            for sl in 0..slices as u32 {
                let a = base + st * row + sl;
                let b = a + 1;
                let c = a + row + 1;
                let d = a + row;
                self.indices.extend_from_slice(&[a, d, c, a, c, b]);
            }
        }
    }

    /// Hollow torus / ring (used for orbital station ring, astrogation rings, boost rings, ion rings).
    #[allow(clippy::too_many_arguments)]
    pub fn add_torus(
        &mut self,
        center: Vec3,
        rot: Quat,
        major_r: f32,
        minor_r: f32,
        major_segs: usize,
        minor_segs: usize,
        m: MatPbr,
    ) {
        let base = self.vertices.len() as u32;
        for i in 0..=major_segs {
            let u = (i as f32) / (major_segs as f32);
            let a = u * TAU;
            let (sa, ca) = a.sin_cos();
            let ring_c = Vec3::new(ca * major_r, 0.0, sa * major_r);
            let radial = Vec3::new(ca, 0.0, sa);
            for j in 0..=minor_segs {
                let v = (j as f32) / (minor_segs as f32);
                let b = v * TAU;
                let (sb, cb) = b.sin_cos();
                let local_n = (radial * cb + Vec3::Y * sb).normalize();
                let local_p = ring_c + local_n * minor_r;
                self.vertices.push(Vertex {
                    position: (center + rot * local_p).to_array(),
                    normal: (rot * local_n).to_array(),
                    albedo: m.albedo,
                    pbr: [m.metallic, m.roughness, m.emissive],
                    uv: [u * 4.0, v],
                });
            }
        }
        let row = (minor_segs + 1) as u32;
        for i in 0..major_segs as u32 {
            for j in 0..minor_segs as u32 {
                let a = base + i * row + j;
                let b = a + 1;
                let c = a + row + 1;
                let d = a + row;
                self.indices.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
    }

    /// Swept wing slab with beveled leading/trailing taper.
    #[allow(clippy::too_many_arguments)]
    pub fn add_wing_prism(
        &mut self,
        root_le: Vec3,
        root_te: Vec3,
        tip_le: Vec3,
        tip_te: Vec3,
        root_thick: f32,
        tip_thick: f32,
        m: MatPbr,
    ) {
        let rt = Vec3::new(0.0, root_thick * 0.5, 0.0);
        let tt = Vec3::new(0.0, tip_thick * 0.5, 0.0);
        let rl_t = root_le + rt;
        let rl_b = root_le - rt;
        let rt_t = root_te + rt * 0.45;
        let rt_b = root_te - rt * 0.45;
        let tl_t = tip_le + tt;
        let tl_b = tip_le - tt;
        let tt_t = tip_te + tt * 0.45;
        let tt_b = tip_te - tt * 0.45;

        // Top
        self.push_quad(rl_t, tl_t, tt_t, rt_t, Vec2::new(2.0, 1.0), m);
        // Bottom
        self.push_quad(rl_b, rt_b, tt_b, tl_b, Vec2::new(2.0, 1.0), m);
        // Leading edge
        self.push_quad(rl_b, tl_b, tl_t, rl_t, Vec2::new(2.0, 0.4), m);
        // Trailing edge
        self.push_quad(rt_t, tt_t, tt_b, rt_b, Vec2::new(2.0, 0.4), m);
        // Tip cap
        self.push_quad(tl_b, tt_b, tt_t, tl_t, Vec2::new(0.5, 0.5), m);
        // Root cap
        self.push_quad(rl_t, rt_t, rt_b, rl_b, Vec2::new(0.5, 0.5), m);
    }

    pub fn add_wing_sym(
        &mut self,
        root_le: Vec3,
        root_te: Vec3,
        tip_le: Vec3,
        tip_te: Vec3,
        root_thick: f32,
        tip_thick: f32,
        m: MatPbr,
    ) {
        self.add_wing_prism(root_le, root_te, tip_le, tip_te, root_thick, tip_thick, m);
        let mx = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        self.add_wing_prism(
            mx(tip_le),
            mx(tip_te),
            mx(root_le),
            mx(root_te),
            tip_thick,
            root_thick,
            m,
        );
    }

    /// Detailed tripod landing gear leg with shock piston and wide pad foot.
    pub fn add_landing_leg(&mut self, top: Vec3, foot: Vec3, m_metal: MatPbr, m_pad: MatPbr) {
        self.add_tapered_tube(top, foot, Vec2::splat(0.14), Vec2::splat(0.10), 8, true, true, m_metal);
        let mid = top.lerp(foot, 0.5);
        self.add_tapered_tube(top, mid, Vec2::splat(0.20), Vec2::splat(0.19), 8, true, true, m_pad);
        self.add_beveled_box(foot, Vec3::new(0.38, 0.09, 0.46), 0.03, Quat::IDENTITY, m_pad);
    }

    pub fn add_landing_leg_sym(&mut self, top: Vec3, foot: Vec3, m_metal: MatPbr, m_pad: MatPbr) {
        self.add_landing_leg(top, foot, m_metal, m_pad);
        self.add_landing_leg(
            Vec3::new(-top.x, top.y, top.z),
            Vec3::new(-foot.x, foot.y, foot.z),
            m_metal,
            m_pad,
        );
    }

    /// Parabolic radar dish antenna.
    pub fn add_dish_antenna(&mut self, mount: Vec3, radius: f32, tilt: Quat, m_dish: MatPbr, m_dark: MatPbr) {
        self.add_tapered_tube(mount, mount + Vec3::Y * 0.55, Vec2::splat(0.12), Vec2::splat(0.09), 8, true, true, m_dark);
        let dish_c = mount + Vec3::Y * 0.65;
        let up = tilt * Vec3::Y;
        let p0 = dish_c - up * 0.08;
        let p1 = dish_c + up * 0.22;
        self.add_tapered_tube(p0, p1, Vec2::splat(radius * 0.25), Vec2::splat(radius), 16, true, true, m_dish);
        let tip = dish_c + up * (radius * 0.72);
        self.add_tapered_tube(p0, tip, Vec2::splat(0.05), Vec2::splat(0.03), 6, true, true, m_dark);
        self.add_ellipsoid(tip, Vec3::splat(0.09), 6, 8, m_dark);
    }
}

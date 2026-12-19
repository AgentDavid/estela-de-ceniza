//! Seamless open-world space & planetary sandbox (20 km x 20 km horizontal, 0..3,800m altitude).
//! Includes:
//!  - Procedural canyon & mesa terrain
//!  - Puerto Corona (central citadel + 5 octagonal landing pads + rotating radar tower)
//!  - Fosa del Coloso (fallen dreadnought skeleton & hollow 80m turbine fly-through tunnel)
//!  - Agujas de Sámara (monolith arches & golden boost rings above the cloud sea)
//!  - Estación Anular & Cinturón de Brea (rotating orbital ring station + asteroids + harvestable crystals)

use crate::math_util::{hash_range, smoothstep};
use crate::render::types::RtPrimitive;
use crate::ships::mesh_builder::{MatPbr, MeshBuilder};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

pub const CLOUD_BASE_Y: f32 = 360.0;
pub const CLOUD_TOP_Y: f32 = 620.0;
pub const SPACE_TRANSITION_START: f32 = 950.0;
pub const SPACE_TRANSITION_END: f32 = 2050.0;
pub const ORBITAL_STATION_POS: Vec3 = Vec3::new(0.0, 2250.0, -450.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    ChatarraTitanio = 0,
    AmbarEstelar = 1,
    AleacionCromada = 2,
    NucleoReliquia = 3,
    CelulaPlasma = 4,
}

impl ResourceKind {
    pub const ALL: [ResourceKind; 5] = [
        ResourceKind::ChatarraTitanio,
        ResourceKind::AmbarEstelar,
        ResourceKind::AleacionCromada,
        ResourceKind::NucleoReliquia,
        ResourceKind::CelulaPlasma,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ResourceKind::ChatarraTitanio => "Chatarra de Titanio",
            ResourceKind::AmbarEstelar => "Ámbar Estelar",
            ResourceKind::AleacionCromada => "Aleación Cromada",
            ResourceKind::NucleoReliquia => "Núcleo Reliquia",
            ResourceKind::CelulaPlasma => "Célula de Plasma",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            ResourceKind::ChatarraTitanio => "Titanio",
            ResourceKind::AmbarEstelar => "Ámbar",
            ResourceKind::AleacionCromada => "Cromado",
            ResourceKind::NucleoReliquia => "Reliquia",
            ResourceKind::CelulaPlasma => "Plasma",
        }
    }

    pub fn color_rgb(self) -> [f32; 3] {
        match self {
            ResourceKind::ChatarraTitanio => [0.68, 0.72, 0.78],
            ResourceKind::AmbarEstelar => [1.0, 0.68, 0.20],
            ResourceKind::AleacionCromada => [0.76, 0.90, 1.0],
            ResourceKind::NucleoReliquia => [0.85, 0.42, 1.0],
            ResourceKind::CelulaPlasma => [1.0, 0.28, 0.34],
        }
    }
}

#[derive(Clone, Debug)]
pub struct LandingPad {
    pub index: usize,
    pub center: Vec3,
    pub radius: f32,
    pub spawn_yaw: f32,
    pub label: &'static str,
}

#[derive(Clone, Debug)]
pub struct BoostRing {
    pub center: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub cooldown: f32,
}

#[derive(Clone, Debug)]
pub struct ResourceNode {
    pub id: u32,
    pub kind: ResourceKind,
    pub position: Vec3,
    pub radius: f32,
    pub amount: f32,
    pub max_amount: f32,
    pub respawn_timer: f32,
}

#[derive(Clone, Debug)]
pub struct Asteroid {
    pub position: Vec3,
    pub rotation: Quat,
    pub rot_axis: Vec3,
    pub rot_speed: f32,
    pub scale: f32,
}

pub struct WorldData {
    pub terrain_mesh: MeshBuilder,
    pub megastructure_mesh: MeshBuilder,
    pub orbital_station_mesh: MeshBuilder,
    pub radar_tower_mesh: MeshBuilder,
    pub asteroid_mesh: MeshBuilder,
    pub crystal_mesh: MeshBuilder,
    pub boost_ring_mesh: MeshBuilder,

    pub pads: Vec<LandingPad>,
    pub boost_rings: Vec<BoostRing>,
    pub resources: Vec<ResourceNode>,
    pub asteroids: Vec<Asteroid>,
    pub static_rt_prims: Vec<RtPrimitive>,

    pub station_angle: f32,
    pub radar_angle: f32,
}

/// Deterministic planetary canyon & mesa height function.
/// Central basin around Puerto Corona (r < 220m) is flat at y = 0.0.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let flat_mask = smoothstep(190.0, 420.0, r);
    if flat_mask <= 0.001 {
        return 0.0;
    }
    let w1 = (x * 0.0021).sin() * (z * 0.0018).cos() * 145.0;
    let w2 = ((x * 0.0052 + 1.3).sin() + (z * 0.0049 - 0.7).cos()) * 42.0;
    let w3 = ((x * 0.011 - z * 0.008).sin()) * 16.0;
    // Terraced mesa steps for Star Wars / sci-fi desert canyon feel
    let raw = (w1 + w2 + w3 + 95.0).max(0.0);
    let terraced = (raw / 38.0).floor() * 38.0 + ((raw % 38.0) / 38.0).powf(2.4) * 38.0;
    // Outer canyon ring rises gently around the playable basin
    let rim = smoothstep(1800.0, 5600.0, r) * 290.0;
    (terraced * 0.78 + rim) * flat_mask
}

impl WorldData {
    pub fn generate() -> Self {
        let mut static_rt_prims = Vec::new();
        let mut mega = MeshBuilder::new();

        // 5 octagonal landing pads arranged radially around Puerto Corona Citadel
        let pad_labels = ["PAD 1", "PAD 2", "PAD 3", "PAD 4", "PAD 5"];
        let mut pads = Vec::with_capacity(5);
        for i in 0..5 {
            let ang = (i as f32) * (TAU / 5.0) - std::f32::consts::FRAC_PI_2;
            let dist = 74.0;
            let center = Vec3::new(ang.cos() * dist, 18.0, ang.sin() * dist);
            let spawn_yaw = -ang - std::f32::consts::FRAC_PI_2;
            pads.push(LandingPad {
                index: i,
                center,
                radius: 22.0,
                spawn_yaw,
                label: pad_labels[i],
            });
        }

        build_puerto_corona(&mut mega, &pads, &mut static_rt_prims);
        build_fosa_del_coloso(&mut mega, &mut static_rt_prims);
        let boost_rings = build_agujas_de_samara(&mut mega, &mut static_rt_prims);

        let terrain_mesh = build_terrain_mesh();
        let orbital_station_mesh = build_orbital_station();
        let radar_tower_mesh = build_radar_spinner();
        let asteroid_mesh = build_asteroid_mesh();
        let crystal_mesh = build_crystal_mesh();
        let boost_ring_mesh = build_boost_ring_mesh();

        // Orbital asteroids & harvestable crystals (Cinturón de Brea + canyon nodes)
        let mut asteroids = Vec::new();
        for i in 0..130_u32 {
            let ang = hash_range(i * 17 + 3, 0.0, TAU);
            let rad = hash_range(i * 31 + 7, 320.0, 2200.0);
            let y = ORBITAL_STATION_POS.y + hash_range(i * 43 + 11, -340.0, 480.0);
            let pos = Vec3::new(
                ORBITAL_STATION_POS.x + ang.cos() * rad,
                y,
                ORBITAL_STATION_POS.z + ang.sin() * rad,
            );
            let axis = Vec3::new(
                hash_range(i * 5 + 1, -1.0, 1.0),
                hash_range(i * 5 + 2, -1.0, 1.0),
                hash_range(i * 5 + 3, -1.0, 1.0),
            )
            .normalize_or_zero();
            asteroids.push(Asteroid {
                position: pos,
                rotation: Quat::from_axis_angle(axis, hash_range(i * 13, 0.0, TAU)),
                rot_axis: axis,
                rot_speed: hash_range(i * 19, 0.04, 0.28),
                scale: hash_range(i * 23, 8.0, 42.0),
            });
        }

        let mut resources = Vec::new();
        let mut nid = 1_u32;
        // Planetary surface / canyon glowing crystals (accessible on foot or low flight!)
        for i in 0..22_u32 {
            let ang = hash_range(i * 61 + 5, 0.0, TAU);
            let rad = hash_range(i * 67 + 9, 130.0, 920.0);
            let x = ang.cos() * rad;
            let z = ang.sin() * rad;
            let y = terrain_height(x, z) + 5.0;
            let kind = match i % 5 {
                0 | 1 => ResourceKind::ChatarraTitanio,
                2 => ResourceKind::AmbarEstelar,
                3 => ResourceKind::AleacionCromada,
                _ => ResourceKind::NucleoReliquia,
            };
            resources.push(ResourceNode {
                id: nid,
                kind,
                position: Vec3::new(x, y, z),
                radius: 5.5,
                amount: 6.0,
                max_amount: 6.0,
                respawn_timer: 0.0,
            });
            nid += 1;
        }
        // Sky monolith & Orbital belt rich nodes
        for i in 0..26_u32 {
            let ang = hash_range(i * 71 + 13, 0.0, TAU);
            let is_sky = i < 10;
            let (rad, y_base, y_span, center) = if is_sky {
                (hash_range(i * 73, 420.0, 1250.0), 660.0, 180.0, Vec3::ZERO)
            } else {
                (
                    hash_range(i * 79, 240.0, 1450.0),
                    ORBITAL_STATION_POS.y,
                    320.0,
                    ORBITAL_STATION_POS,
                )
            };
            let pos = Vec3::new(
                center.x + ang.cos() * rad,
                y_base + hash_range(i * 83, -y_span, y_span),
                center.z + ang.sin() * rad,
            );
            let kind = match i % 4 {
                0 => ResourceKind::AmbarEstelar,
                1 => ResourceKind::CelulaPlasma,
                2 => ResourceKind::AleacionCromada,
                _ => ResourceKind::NucleoReliquia,
            };
            resources.push(ResourceNode {
                id: nid,
                kind,
                position: pos,
                radius: 7.5,
                amount: 8.0,
                max_amount: 8.0,
                respawn_timer: 0.0,
            });
            nid += 1;
        }

        // Add orbital station RT ring core proxy
        static_rt_prims.push(RtPrimitive::cylinder(
            ORBITAL_STATION_POS,
            260.0,
            24.0,
            Quat::IDENTITY,
            [0.72, 0.76, 0.82],
            0.85,
            0.28,
            [0.10, 0.32, 0.45],
            900.0,
        ));

        Self {
            terrain_mesh,
            megastructure_mesh: mega,
            orbital_station_mesh,
            radar_tower_mesh,
            asteroid_mesh,
            crystal_mesh,
            boost_ring_mesh,
            pads,
            boost_rings,
            resources,
            asteroids,
            static_rt_prims,
            station_angle: 0.0,
            radar_angle: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.station_angle = (self.station_angle + dt * 0.045) % TAU;
        self.radar_angle = (self.radar_angle + dt * 0.55) % TAU;
        for ast in &mut self.asteroids {
            ast.rotation = (Quat::from_axis_angle(ast.rot_axis, ast.rot_speed * dt) * ast.rotation).normalize();
        }
        for ring in &mut self.boost_rings {
            ring.cooldown = (ring.cooldown - dt).max(0.0);
        }
        for node in &mut self.resources {
            if node.amount <= 0.0 {
                node.respawn_timer -= dt;
                if node.respawn_timer <= 0.0 {
                    node.amount = node.max_amount;
                }
            }
        }
    }

    /// Surface height at (x, z), accounting for the 5 elevated landing pads and central deck.
    pub fn support_height(&self, x: f32, z: f32, current_y: f32) -> f32 {
        let mut h = terrain_height(x, z);
        // Central plaza deck
        let r_center = (x * x + z * z).sqrt();
        if r_center < 40.0 && current_y >= 12.0 {
            h = h.max(18.0);
        }
        for pad in &self.pads {
            let d = Vec2::new(x - pad.center.x, z - pad.center.z).length();
            if d < pad.radius && current_y >= pad.center.y - 6.0 {
                h = h.max(pad.center.y);
            }
        }
        h
    }
}

fn build_terrain_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let grid = 96;
    let span = 6200.0;
    let step = (span * 2.0) / (grid as f32);

    let sand_lo = [0.56, 0.34, 0.22];
    let rock_mid = [0.36, 0.26, 0.22];
    let slate_hi = [0.24, 0.24, 0.28];

    let sample_col = |h: f32| -> [f32; 3] {
        if h < 40.0 {
            sand_lo
        } else if h < 130.0 {
            let t = (h - 40.0) / 90.0;
            [
                sand_lo[0] + (rock_mid[0] - sand_lo[0]) * t,
                sand_lo[1] + (rock_mid[1] - sand_lo[1]) * t,
                sand_lo[2] + (rock_mid[2] - sand_lo[2]) * t,
            ]
        } else {
            let t = ((h - 130.0) / 220.0).clamp(0.0, 1.0);
            [
                rock_mid[0] + (slate_hi[0] - rock_mid[0]) * t,
                rock_mid[1] + (slate_hi[1] - rock_mid[1]) * t,
                rock_mid[2] + (slate_hi[2] - rock_mid[2]) * t,
            ]
        }
    };

    for gz in 0..grid {
        let z0 = -span + (gz as f32) * step;
        let z1 = z0 + step;
        for gx in 0..grid {
            let x0 = -span + (gx as f32) * step;
            let x1 = x0 + step;
            let p00 = Vec3::new(x0, terrain_height(x0, z0), z0);
            let p10 = Vec3::new(x1, terrain_height(x1, z0), z0);
            let p11 = Vec3::new(x1, terrain_height(x1, z1), z1);
            let p01 = Vec3::new(x0, terrain_height(x0, z1), z1);
            let avg_h = (p00.y + p10.y + p11.y + p01.y) * 0.25;
            let mat = MatPbr::paint(sample_col(avg_h), 0.08, 0.88);
            m.push_quad(p00, p01, p11, p10, Vec2::splat(2.0), mat);
        }
    }
    m
}

/// Megastructure 1: Puerto Corona — Central Citadel rising into the clouds + 5 octagonal landing pads.
fn build_puerto_corona(
    m: &mut MeshBuilder,
    pads: &[LandingPad],
    rt: &mut Vec<RtPrimitive>,
) {
    let steel = MatPbr::paint([0.46, 0.49, 0.54], 0.80, 0.34);
    let dark = MatPbr::paint([0.16, 0.17, 0.21], 0.72, 0.48);
    let concrete = MatPbr::paint([0.62, 0.59, 0.55], 0.20, 0.72);
    let brass = MatPbr::paint([0.78, 0.58, 0.28], 0.88, 0.26);
    let cyan = MatPbr::glow([0.22, 0.86, 1.0], 5.5);
    let amber = MatPbr::glow([1.0, 0.62, 0.18], 4.8);

    // Lower deck pedestal & central courtyard
    m.add_tapered_tube(Vec3::new(0.0, -4.0, 0.0), Vec3::new(0.0, 18.0, 0.0), Vec2::splat(48.0), Vec2::splat(42.0), 16, true, true, concrete);
    m.add_torus(Vec3::new(0.0, 18.0, 0.0), Quat::IDENTITY, 41.5, 1.2, 32, 8, steel);

    // Towering multi-tier spire rising right through the cloud deck (y = 18..510m)
    m.add_tapered_tube(Vec3::new(0.0, 18.0, 0.0), Vec3::new(0.0, 150.0, 0.0), Vec2::splat(16.0), Vec2::splat(12.5), 12, true, true, steel);
    m.add_tapered_tube(Vec3::new(0.0, 150.0, 0.0), Vec3::new(0.0, 320.0, 0.0), Vec2::splat(11.0), Vec2::splat(8.0), 12, true, true, concrete);
    m.add_tapered_tube(Vec3::new(0.0, 320.0, 0.0), Vec3::new(0.0, 505.0, 0.0), Vec2::splat(6.5), Vec2::splat(2.8), 10, true, true, steel);
    m.add_ellipsoid(Vec3::new(0.0, 512.0, 0.0), Vec3::splat(4.5), 10, 12, amber);

    // Glowing architectural observation rings along the spire
    for (y, r, g) in [(95.0, 22.0, cyan), (210.0, 19.0, amber), (380.0, 26.0, cyan)] {
        m.add_torus(Vec3::new(0.0, y, 0.0), Quat::IDENTITY, r, 2.2, 24, 8, dark);
        m.add_torus(Vec3::new(0.0, y + 1.8, 0.0), Quat::IDENTITY, r + 0.5, 0.45, 24, 8, g);
    }

    // 4 heavy diagonal buttress legs anchoring spire to the canyon floor
    for i in 0..4 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_2 + 0.4;
        let top = Vec3::new(ang.cos() * 14.0, 130.0, ang.sin() * 14.0);
        let foot = Vec3::new(ang.cos() * 58.0, -5.0, ang.sin() * 58.0);
        m.add_tapered_tube(top, foot, Vec2::splat(3.5), Vec2::splat(6.5), 8, true, true, dark);
    }

    rt.push(RtPrimitive::cylinder(
        Vec3::new(0.0, 250.0, 0.0),
        14.0,
        250.0,
        Quat::IDENTITY,
        [0.52, 0.54, 0.58],
        0.78,
        0.34,
        [0.05, 0.14, 0.18],
        901.0,
    ));

    // 5 detailed octagonal Landing Pads + Skybridges + Gantries
    for pad in pads {
        let c = pad.center;
        let dir = Vec3::new(c.x, 0.0, c.z).normalize();
        let yaw = (-dir.x).atan2(-dir.z);
        let rot = Quat::from_rotation_y(yaw);

        // Support pillar reaching terrain
        m.add_tapered_tube(Vec3::new(c.x, -4.0, c.z), Vec3::new(c.x, c.y - 1.5, c.z), Vec2::splat(11.5), Vec2::splat(8.5), 8, true, true, dark);
        // Main landing deck
        m.add_tapered_tube(Vec3::new(c.x, c.y - 2.2, c.z), Vec3::new(c.x, c.y, c.z), Vec2::splat(pad.radius + 1.5), Vec2::splat(pad.radius), 8, true, true, concrete);
        // Rim bumper + glowing landing guide halo
        m.add_torus(Vec3::new(c.x, c.y + 0.1, c.z), Quat::IDENTITY, pad.radius - 0.8, 0.55, 8, 6, steel);
        m.add_torus(Vec3::new(c.x, c.y + 0.15, c.z), Quat::IDENTITY, pad.radius - 4.5, 0.20, 24, 6, if pad.index == 0 { amber } else { cyan });

        // Bridge connecting central spire plaza to pad
        let mid = Vec3::new(dir.x * 46.0, c.y - 0.8, dir.z * 46.0);
        m.add_beveled_box(mid, Vec3::new(5.5, 0.9, 17.0), 0.2, rot, steel);
        m.add_beveled_box(mid + Vec3::Y * 0.95, Vec3::new(5.8, 0.15, 17.0), 0.05, rot, brass);

        // Twin blast deflector / cargo gantry towers on the pad edge
        let right = rot * Vec3::X;
        for sx in [-1.0_f32, 1.0_f32] {
            let p_post = c + dir * 18.0 + right * (sx * 11.0);
            m.add_beveled_box(p_post + Vec3::Y * 5.0, Vec3::new(1.1, 5.2, 1.2), 0.12, rot, dark);
            m.add_ellipsoid(p_post + Vec3::Y * 10.6, Vec3::splat(0.75), 6, 8, amber);
        }

        rt.push(RtPrimitive::cylinder(
            Vec3::new(c.x, c.y - 1.1, c.z),
            pad.radius,
            1.1,
            Quat::IDENTITY,
            [0.62, 0.59, 0.55],
            0.25,
            0.68,
            [0.0, 0.0, 0.0],
            910.0 + pad.index as f32,
        ));
    }
}

/// Megastructure 2: Fosa del Coloso — Crashed dreadnought skeleton & hollow 80m turbine fly-through.
fn build_fosa_del_coloso(m: &mut MeshBuilder, rt: &mut Vec<RtPrimitive>) {
    let rust = MatPbr::paint([0.42, 0.24, 0.18], 0.58, 0.62);
    let hull = MatPbr::paint([0.32, 0.34, 0.37], 0.80, 0.45);
    let dark = MatPbr::paint([0.14, 0.14, 0.16], 0.72, 0.58);
    let amber = MatPbr::glow([1.0, 0.46, 0.15], 4.2);

    let origin = Vec3::new(620.0, terrain_height(620.0, 260.0) + 18.0, 260.0);
    let tilt = Quat::from_euler(glam::EulerRot::YXZ, 0.45, -0.18, 0.14);

    // Colossal broken hull ribs arching overhead (flyable tunnel!)
    for i in 0..8 {
        let z_off = (i as f32) * 48.0 - 160.0;
        let p = origin + tilt * Vec3::new(0.0, 0.0, z_off);
        m.add_torus(
            p,
            tilt * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            56.0,
            6.5,
            24,
            8,
            if i % 2 == 0 { rust } else { hull },
        );
    }

    // Twin massive longitudinal spine beams flanking the tunnel
    for sx in [-1.0_f32, 1.0_f32] {
        let b_pos = origin + tilt * Vec3::new(sx * 52.0, 12.0, 0.0);
        m.add_beveled_box(b_pos, Vec3::new(8.5, 16.0, 210.0), 1.5, tilt, hull);
        rt.push(RtPrimitive::obb(
            b_pos,
            Vec3::new(8.5, 16.0, 210.0),
            tilt,
            [0.34, 0.30, 0.28],
            0.65,
            0.52,
            [0.0, 0.0, 0.0],
            920.0 + sx,
        ));
    }

    // Residual glowing reactor core deep in the wreck
    let core_pos = origin + tilt * Vec3::new(0.0, 2.0, 140.0);
    m.add_torus(core_pos, tilt * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 28.0, 2.0, 24, 8, dark);
    m.add_torus(core_pos, tilt * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 25.0, 0.85, 24, 8, amber);
}

/// Megastructure 3: Agujas de Sámara — Ancient monolith arches rising above the cloud sea + Boost Rings.
fn build_agujas_de_samara(m: &mut MeshBuilder, rt: &mut Vec<RtPrimitive>) -> Vec<BoostRing> {
    let stone = MatPbr::paint([0.54, 0.52, 0.48], 0.14, 0.78);
    let gold = MatPbr::paint([0.84, 0.66, 0.28], 0.92, 0.20);
    let mut rings = Vec::new();

    let spire_coords = [
        (Vec3::new(-480.0, 0.0, -520.0), 790.0),
        (Vec3::new(-840.0, 0.0, -240.0), 730.0),
        (Vec3::new(-280.0, 0.0, -960.0), 860.0),
        (Vec3::new(540.0, 0.0, -820.0), 760.0),
        (Vec3::new(820.0, 0.0, -340.0), 690.0),
        (Vec3::new(0.0, 0.0, -1150.0), 940.0),
    ];

    for (idx, (base, h)) in spire_coords.iter().enumerate() {
        let base_y = terrain_height(base.x, base.z) - 20.0;
        let top = Vec3::new(base.x, *h, base.z);
        m.add_tapered_tube(
            Vec3::new(base.x, base_y, base.z),
            top,
            Vec2::splat(36.0),
            Vec2::splat(13.0),
            8,
            true,
            true,
            stone,
        );
        // Sculpted golden terrace crown above the clouds
        m.add_tapered_tube(top, top + Vec3::Y * 14.0, Vec2::splat(22.0), Vec2::splat(26.0), 8, true, true, stone);
        m.add_torus(top + Vec3::Y * 14.0, Quat::IDENTITY, 24.5, 1.4, 24, 8, gold);

        rt.push(RtPrimitive::cylinder(
            Vec3::new(base.x, (base_y + *h) * 0.5, base.z),
            20.0,
            (*h - base_y) * 0.5,
            Quat::IDENTITY,
            [0.54, 0.52, 0.48],
            0.15,
            0.76,
            [0.0, 0.0, 0.0],
            930.0 + idx as f32,
        ));

        // Floating golden boost ring near the spire summit
        let ring_pos = top + Vec3::new(62.0, 38.0, 0.0);
        let dir_to_next = if idx + 1 < spire_coords.len() {
            let n = spire_coords[idx + 1].0;
            (Vec3::new(n.x, spire_coords[idx + 1].1 + 38.0, n.z) - ring_pos).normalize()
        } else {
            Vec3::NEG_Z
        };
        rings.push(BoostRing {
            center: ring_pos,
            normal: dir_to_next,
            radius: 26.0,
            cooldown: 0.0,
        });
    }

    // High-altitude ring chain climbing toward Estación Anular in orbit!
    for step in 0..4 {
        let t = (step as f32) / 3.0;
        let p = Vec3::new(0.0, 1080.0 + t * 880.0, -760.0 + t * 240.0);
        rings.push(BoostRing {
            center: p,
            normal: Vec3::new(0.0, 0.92, 0.39).normalize(),
            radius: 30.0,
            cooldown: 0.0,
        });
    }

    rings
}

/// Megastructure 4: Estación Anular — Huge rotating orbital wheel station (y = 2,250m).
fn build_orbital_station() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let white = MatPbr::paint([0.84, 0.87, 0.91], 0.55, 0.28);
    let steel = MatPbr::paint([0.42, 0.45, 0.50], 0.88, 0.24);
    let dark = MatPbr::paint([0.14, 0.16, 0.20], 0.78, 0.42);
    let cyan = MatPbr::glow([0.25, 0.88, 1.0], 6.0);
    let amber = MatPbr::glow([1.0, 0.62, 0.18], 5.0);

    // Outer double habitation wheel
    m.add_torus(Vec3::ZERO, Quat::IDENTITY, 240.0, 20.0, 48, 14, white);
    m.add_torus(Vec3::new(0.0, 18.0, 0.0), Quat::IDENTITY, 240.0, 5.5, 48, 8, steel);
    m.add_torus(Vec3::new(0.0, -18.0, 0.0), Quat::IDENTITY, 240.0, 5.5, 48, 8, steel);
    m.add_torus(Vec3::ZERO, Quat::IDENTITY, 220.0, 2.2, 48, 6, cyan);

    // Central docking hub spire
    m.add_tapered_tube(Vec3::new(0.0, -90.0, 0.0), Vec3::new(0.0, 90.0, 0.0), Vec2::splat(38.0), Vec2::splat(38.0), 20, true, true, steel);
    m.add_torus(Vec3::new(0.0, 50.0, 0.0), Quat::IDENTITY, 46.0, 4.0, 24, 8, dark);
    m.add_torus(Vec3::new(0.0, -50.0, 0.0), Quat::IDENTITY, 46.0, 4.0, 24, 8, amber);
    m.add_ellipsoid(Vec3::new(0.0, 102.0, 0.0), Vec3::splat(16.0), 10, 14, cyan);

    // 6 heavy radial spokes connecting core to outer ring
    for i in 0..6 {
        let ang = (i as f32) * (TAU / 6.0);
        let p_end = Vec3::new(ang.cos() * 235.0, 0.0, ang.sin() * 235.0);
        m.add_tapered_tube(Vec3::ZERO, p_end, Vec2::splat(9.5), Vec2::splat(7.5), 10, true, true, dark);
        let box_p = p_end * 0.55;
        m.add_beveled_box(box_p, Vec3::new(14.0, 11.0, 22.0), 1.5, Quat::from_rotation_y(-ang), white);
    }

    m
}

fn build_radar_spinner() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let steel = MatPbr::paint([0.65, 0.68, 0.72], 0.86, 0.28);
    let amber = MatPbr::glow([1.0, 0.65, 0.20], 5.5);
    m.add_beveled_box(Vec3::ZERO, Vec3::new(18.0, 1.8, 2.6), 0.3, Quat::IDENTITY, steel);
    m.add_ellipsoid(Vec3::new(18.5, 0.0, 0.0), Vec3::splat(1.2), 6, 8, amber);
    m.add_ellipsoid(Vec3::new(-18.5, 0.0, 0.0), Vec3::splat(1.2), 6, 8, amber);
    m
}

fn build_asteroid_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let rock = MatPbr::paint([0.32, 0.29, 0.26], 0.16, 0.86);
    m.add_ellipsoid(Vec3::ZERO, Vec3::new(1.1, 0.82, 0.96), 8, 10, rock);
    // Displace vertices deterministically for rugged asteroid silhouette
    for v in &mut m.vertices {
        let p = Vec3::from_array(v.position);
        let n = ((p.x * 3.1).sin() * (p.y * 4.3).cos() + (p.z * 2.7).sin()) * 0.18;
        let dp = p * (1.0 + n);
        v.position = dp.to_array();
    }
    m
}

fn build_crystal_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let mat = MatPbr::glow([1.0, 1.0, 1.0], 4.8);
    m.add_tapered_tube(Vec3::new(0.0, -1.2, 0.0), Vec3::new(0.0, 0.2, 0.0), Vec2::splat(0.18), Vec2::splat(0.62), 6, true, false, mat);
    m.add_tapered_tube(Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.0, 1.6, 0.0), Vec2::splat(0.62), Vec2::splat(0.04), 6, false, true, mat);
    m
}

fn build_boost_ring_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let gold = MatPbr::glow([1.0, 0.78, 0.24], 5.5);
    m.add_torus(Vec3::ZERO, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 1.0, 0.055, 36, 10, gold);
    m
}

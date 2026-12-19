pub mod designs;
pub mod mesh_builder;

use crate::render::types::RtPrimitive;
use glam::{Mat4, Quat, Vec3};

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShipId {
    VencejoIV = 0,
    GarzaBlanca = 1,
    ZorroViejo = 2,
    MantisTartarus = 3,
    EspectroSolar = 4,
}

impl ShipId {
    pub const ALL: [ShipId; 5] = [
        ShipId::VencejoIV,
        ShipId::GarzaBlanca,
        ShipId::ZorroViejo,
        ShipId::MantisTartarus,
        ShipId::EspectroSolar,
    ];

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }
}

#[derive(Clone, Debug)]
pub struct ShipSpec {
    pub id: ShipId,
    pub name: &'static str,
    pub class_label: &'static str,
    pub summary: &'static str,
    pub max_speed: f32,
    pub boost_speed: f32,
    pub turn_rate: f32,
    pub accel: f32,
    pub glide_lift: f32,
    pub max_hull: f32,
    pub max_fuel: f32,
    pub cargo_capacity: u32,
    pub mining_mult: f32,
    pub thruster_color: [f32; 3],
    pub thruster_offsets: &'static [[f32; 3]],
    pub thruster_scale: f32,
    pub rt_half_extents: [f32; 3],
    pub rt_albedo: [f32; 3],
    pub rt_metallic: f32,
    pub rt_roughness: f32,
    pub pad_ground_offset: f32,
}

pub const SHIP_SPECS: [ShipSpec; 5] = [
    ShipSpec {
        id: ShipId::VencejoIV,
        name: "Vencejo-IV",
        class_label: "Interceptor Chatarrero",
        summary: "Equilibrado, turbinas dobles y bodega compacta",
        max_speed: 145.0,
        boost_speed: 310.0,
        turn_rate: 1.85,
        accel: 120.0,
        glide_lift: 0.68,
        max_hull: 110.0,
        max_fuel: 100.0,
        cargo_capacity: 24,
        mining_mult: 1.15,
        thruster_color: [0.28, 0.80, 1.0],
        thruster_offsets: &[[-1.65, 0.05, 5.1], [1.65, 0.05, 5.1]],
        thruster_scale: 1.05,
        rt_half_extents: [5.4, 1.4, 5.8],
        rt_albedo: [0.78, 0.30, 0.13],
        rt_metallic: 0.45,
        rt_roughness: 0.42,
        pad_ground_offset: 1.85,
    },
    ShipSpec {
        id: ShipId::GarzaBlanca,
        name: "Garza Blanca",
        class_label: "Explorador Cartográfico",
        summary: "Cromo espejo RTX, máximo planeo y gran autonomía",
        max_speed: 165.0,
        boost_speed: 345.0,
        turn_rate: 2.05,
        accel: 130.0,
        glide_lift: 1.00,
        max_hull: 95.0,
        max_fuel: 135.0,
        cargo_capacity: 20,
        mining_mult: 1.0,
        thruster_color: [0.22, 0.94, 1.0],
        thruster_offsets: &[[0.0, 0.22, 6.0], [-1.15, -0.04, 5.5], [1.15, -0.04, 5.5]],
        thruster_scale: 0.85,
        rt_half_extents: [6.8, 1.2, 6.4],
        rt_albedo: [0.90, 0.93, 0.97],
        rt_metallic: 0.96,
        rt_roughness: 0.08,
        pad_ground_offset: 1.85,
    },
    ShipSpec {
        id: ShipId::ZorroViejo,
        name: "Zorro Viejo",
        class_label: "Corredor Asimétrico",
        summary: "Casco pesado, hiperimpulsor ancho y bodega de 40",
        max_speed: 122.0,
        boost_speed: 280.0,
        turn_rate: 1.35,
        accel: 96.0,
        glide_lift: 0.55,
        max_hull: 185.0,
        max_fuel: 150.0,
        cargo_capacity: 40,
        mining_mult: 1.25,
        thruster_color: [0.36, 0.82, 1.0],
        thruster_offsets: &[[-2.2, 0.14, 4.9], [0.0, 0.14, 5.1], [2.2, 0.14, 4.9]],
        thruster_scale: 1.15,
        rt_half_extents: [5.6, 1.5, 6.2],
        rt_albedo: [0.68, 0.66, 0.62],
        rt_metallic: 0.50,
        rt_roughness: 0.44,
        pad_ground_offset: 2.15,
    },
    ShipSpec {
        id: ShipId::MantisTartarus,
        name: "Mantis de Tartarus",
        class_label: "Extractor Industrial",
        summary: "4 propulsores VTOL y doble rendimiento de extracción",
        max_speed: 112.0,
        boost_speed: 245.0,
        turn_rate: 1.25,
        accel: 108.0,
        glide_lift: 0.60,
        max_hull: 220.0,
        max_fuel: 125.0,
        cargo_capacity: 36,
        mining_mult: 2.0,
        thruster_color: [1.0, 0.60, 0.16],
        thruster_offsets: &[[-4.85, 0.30, 5.0], [4.85, 0.30, 5.0]],
        thruster_scale: 1.0,
        rt_half_extents: [5.6, 1.9, 6.4],
        rt_albedo: [0.88, 0.62, 0.12],
        rt_metallic: 0.40,
        rt_roughness: 0.45,
        pad_ground_offset: 2.15,
    },
    ShipSpec {
        id: ShipId::EspectroSolar,
        name: "Espectro Solar",
        class_label: "Interceptor del Directorio",
        summary: "Obsidiana y plasma carmesí: velocidad máxima extrema",
        max_speed: 195.0,
        boost_speed: 410.0,
        turn_rate: 2.35,
        accel: 165.0,
        glide_lift: 0.82,
        max_hull: 88.0,
        max_fuel: 115.0,
        cargo_capacity: 18,
        mining_mult: 1.0,
        thruster_color: [1.0, 0.14, 0.18],
        thruster_offsets: &[[-1.38, 0.0, 5.05], [1.38, 0.0, 5.05]],
        thruster_scale: 1.15,
        rt_half_extents: [6.4, 2.0, 5.6],
        rt_albedo: [0.09, 0.09, 0.11],
        rt_metallic: 0.72,
        rt_roughness: 0.24,
        pad_ground_offset: 2.05,
    },
];

pub fn ship_spec(id: ShipId) -> &'static ShipSpec {
    &SHIP_SPECS[id as usize]
}

#[derive(Clone, Debug)]
pub struct ShipInstance {
    pub id: ShipId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub rotation: Quat,
    pub prev_rotation: Quat,
    pub velocity: Vec3,
    pub throttle: f32,
    pub boost_energy: f32,
    pub boosting: bool,
    pub landed: bool,
    pub hull: f32,
    pub fuel: f32,
    pub rt_object_id: f32,
}

impl ShipInstance {
    pub fn new(id: ShipId, position: Vec3, yaw: f32, rt_object_id: f32) -> Self {
        let spec = ship_spec(id);
        let rot = Quat::from_rotation_y(yaw);
        Self {
            id,
            position,
            prev_position: position,
            rotation: rot,
            prev_rotation: rot,
            velocity: Vec3::ZERO,
            throttle: 0.0,
            boost_energy: 1.0,
            boosting: false,
            landed: true,
            hull: spec.max_hull,
            fuel: spec.max_fuel,
            rt_object_id,
        }
    }

    pub fn spec(&self) -> &'static ShipSpec {
        ship_spec(self.id)
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position)
    }

    pub fn prev_model_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.prev_rotation, self.prev_position)
    }

    pub fn snapshot_prev(&mut self) {
        self.prev_position = self.position;
        self.prev_rotation = self.rotation;
    }

    pub fn to_rt_primitive(&self) -> RtPrimitive {
        let spec = self.spec();
        let emissive = if self.boosting {
            [
                spec.thruster_color[0] * 1.4,
                spec.thruster_color[1] * 1.4,
                spec.thruster_color[2] * 1.4,
            ]
        } else {
            [
                spec.thruster_color[0] * 0.2,
                spec.thruster_color[1] * 0.2,
                spec.thruster_color[2] * 0.2,
            ]
        };
        RtPrimitive::obb(
            self.position,
            Vec3::from_array(spec.rt_half_extents),
            self.rotation,
            spec.rt_albedo,
            spec.rt_metallic,
            spec.rt_roughness,
            emissive,
            self.rt_object_id,
        )
    }
}

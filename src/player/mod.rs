//! Player progression, dual Flight/On-Foot mode, Inventory, 4 minimalist Skills,
//! 4-slot Body Modifications, and articulated Pilot mesh builder.

use crate::ships::mesh_builder::{MatPbr, MeshBuilder};
use crate::world::ResourceKind;
use glam::{Quat, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    Flight,
    OnFoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillId {
    Vuelo = 0,
    Pulso = 1,
    Sombra = 2,
    Chispa = 3,
}

impl SkillId {
    pub const ALL: [SkillId; 4] = [SkillId::Vuelo, SkillId::Pulso, SkillId::Sombra, SkillId::Chispa];

    pub fn name(self) -> &'static str {
        match self {
            SkillId::Vuelo => "Vuelo",
            SkillId::Pulso => "Pulso",
            SkillId::Sombra => "Sombra",
            SkillId::Chispa => "Chispa",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            SkillId::Vuelo => "Velocidad, agilidad y planeo",
            SkillId::Pulso => "Eficacia de recarga y enlaces",
            SkillId::Sombra => "Estabilidad térmica y sigilo",
            SkillId::Chispa => "Potencia de minería e ingeniería",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodySlot {
    Visor = 0,
    Torso = 1,
    Brazos = 2,
    Piernas = 3,
}

impl BodySlot {
    pub const ALL: [BodySlot; 4] = [
        BodySlot::Visor,
        BodySlot::Torso,
        BodySlot::Brazos,
        BodySlot::Piernas,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BodySlot::Visor => "Visor / Ojos",
            BodySlot::Torso => "Torso / Pulmones",
            BodySlot::Brazos => "Brazos / Manos",
            BodySlot::Piernas => "Piernas / Botas",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BodyModSpec {
    pub name: &'static str,
    pub bonus_text: &'static str,
    pub color: [f32; 3],
    pub humanity_cost: f32,
}

pub const VISOR_MODS: [BodyModSpec; 3] = [
    BodyModSpec {
        name: "Gafas de Piloto",
        bonus_text: "Base natural sin marcadores HUD",
        color: [0.38, 0.44, 0.50],
        humanity_cost: 0.0,
    },
    BodyModSpec {
        name: "Óptica de Rastreo II",
        bonus_text: "Marcadores HUD de recursos y naves",
        color: [0.22, 0.88, 1.0],
        humanity_cost: 8.0,
    },
    BodyModSpec {
        name: "Visor Cuántico RTX",
        bonus_text: "Rastreo de largo alcance +18% brillo",
        color: [1.0, 0.72, 0.22],
        humanity_cost: 16.0,
    },
];

pub const TORSO_MODS: [BodyModSpec; 3] = [
    BodyModSpec {
        name: "Chaqueta de Vuelo",
        bonus_text: "Base ligera, 100% comodidad",
        color: [0.58, 0.34, 0.20],
        humanity_cost: 0.0,
    },
    BodyModSpec {
        name: "Pulmón Filtrante III",
        bonus_text: "Recarga de impulso +30% en atmósfera",
        color: [0.26, 0.82, 0.72],
        humanity_cost: 10.0,
    },
    BodyModSpec {
        name: "Núcleo de Adrenalina",
        bonus_text: "Impulso +55% y combustible -25%",
        color: [1.0, 0.26, 0.32],
        humanity_cost: 20.0,
    },
];

pub const ARM_MODS: [BodyModSpec; 3] = [
    BodyModSpec {
        name: "Guantes de Cuero",
        bonus_text: "Control estándar",
        color: [0.46, 0.32, 0.24],
        humanity_cost: 0.0,
    },
    BodyModSpec {
        name: "Mano Magnética",
        bonus_text: "Radio de recolección ×3 y carga +6",
        color: [0.78, 0.84, 0.92],
        humanity_cost: 12.0,
    },
    BodyModSpec {
        name: "Enlace Neural de Piloto",
        bonus_text: "Giro de nave +25% y carga +10",
        color: [0.24, 0.85, 1.0],
        humanity_cost: 18.0,
    },
];

pub const LEG_MODS: [BodyModSpec; 3] = [
    BodyModSpec {
        name: "Botas de Cubierta",
        bonus_text: "Caminata estándar",
        color: [0.28, 0.26, 0.25],
        humanity_cost: 0.0,
    },
    BodyModSpec {
        name: "Amortiguadores Mk.I",
        bonus_text: "Velocidad a pie +35% y salto alto",
        color: [0.82, 0.62, 0.24],
        humanity_cost: 8.0,
    },
    BodyModSpec {
        name: "Botas Propulsoras II",
        bonus_text: "Vuelo jetpack a pie en ruinas",
        color: [1.0, 0.56, 0.16],
        humanity_cost: 15.0,
    },
];

pub fn mods_for_slot(slot: BodySlot) -> &'static [BodyModSpec; 3] {
    match slot {
        BodySlot::Visor => &VISOR_MODS,
        BodySlot::Torso => &TORSO_MODS,
        BodySlot::Brazos => &ARM_MODS,
        BodySlot::Piernas => &LEG_MODS,
    }
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub mode: ControlMode,
    pub active_ship_idx: usize,

    // On-foot transform
    pub foot_pos: Vec3,
    pub prev_foot_pos: Vec3,
    pub foot_vel: Vec3,
    pub foot_yaw: f32,
    pub grounded: bool,

    // Inventory (index maps to ResourceKind)
    pub items: [u32; 5],
    pub credits: u32,
    pub skill_points: u32,

    // 4 Minimalist Skills [1..10]
    pub skills: [u32; 4],

    // 4 Equipped Body Modification indices [0..2]
    pub equipped_mods: [usize; 4],

    // Mining / salvage laser active state
    pub mining_active: bool,
    pub mining_target: Option<Vec3>,
    pub mining_target_color: [f32; 3],
}

impl PlayerState {
    pub fn new(start_pos: Vec3) -> Self {
        Self {
            mode: ControlMode::Flight,
            active_ship_idx: 0,
            foot_pos: start_pos,
            prev_foot_pos: start_pos,
            foot_vel: Vec3::ZERO,
            foot_yaw: 0.0,
            grounded: true,
            items: [4, 2, 1, 0, 1],
            credits: 120,
            skill_points: 2,
            skills: [2, 1, 1, 2],
            equipped_mods: [1, 0, 1, 2], // Starts with Tracking Optics, Magnetic Hand, Jump Boots to showcase immediately!
            mining_active: false,
            mining_target: None,
            mining_target_color: [0.32, 0.88, 1.0],
        }
    }

    pub fn total_items(&self) -> u32 {
        self.items.iter().sum()
    }

    pub fn extra_cargo_capacity(&self) -> u32 {
        match self.equipped_mods[BodySlot::Brazos as usize] {
            1 => 6,
            2 => 10,
            _ => 0,
        }
    }

    pub fn humanity_pct(&self) -> f32 {
        let mut cost = 0.0;
        for slot in BodySlot::ALL {
            let idx = self.equipped_mods[slot as usize].min(2);
            cost += mods_for_slot(slot)[idx].humanity_cost;
        }
        (100.0 - cost).clamp(15.0, 100.0)
    }

    pub fn flight_turn_mult(&self) -> f32 {
        let base = 1.0 + ((self.skills[SkillId::Vuelo as usize] - 1) as f32) * 0.06;
        let neural = if self.equipped_mods[BodySlot::Brazos as usize] == 2 {
            1.25
        } else {
            1.0
        };
        base * neural
    }

    pub fn flight_speed_mult(&self) -> f32 {
        1.0 + ((self.skills[SkillId::Vuelo as usize] - 1) as f32) * 0.055
    }

    pub fn boost_regen_mult(&self) -> f32 {
        let base = 1.0 + ((self.skills[SkillId::Pulso as usize] - 1) as f32) * 0.07;
        let torso = match self.equipped_mods[BodySlot::Torso as usize] {
            1 => 1.30,
            2 => 1.55,
            _ => 1.0,
        };
        base * torso
    }

    pub fn mining_power_mult(&self) -> f32 {
        1.0 + ((self.skills[SkillId::Chispa as usize] - 1) as f32) * 0.16
    }

    pub fn pickup_radius(&self) -> f32 {
        match self.equipped_mods[BodySlot::Brazos as usize] {
            1 => 160.0,
            2 => 105.0,
            _ => 55.0,
        }
    }

    pub fn has_hud_scanner(&self) -> bool {
        self.equipped_mods[BodySlot::Visor as usize] >= 1
    }

    pub fn on_foot_speed(&self) -> f32 {
        match self.equipped_mods[BodySlot::Piernas as usize] {
            1 => 14.5,
            2 => 17.0,
            _ => 10.5,
        }
    }

    pub fn has_jetpack_boots(&self) -> bool {
        self.equipped_mods[BodySlot::Piernas as usize] == 2
    }

    pub fn add_resource(&mut self, kind: ResourceKind, count: u32, max_cap: u32) -> u32 {
        let free = max_cap.saturating_sub(self.total_items());
        let added = count.min(free);
        self.items[kind as usize] += added;
        self.credits += added * (15 + (kind as u32) * 12);
        added
    }

    pub fn upgrade_skill(&mut self, skill: SkillId) -> bool {
        let idx = skill as usize;
        if self.skill_points > 0 && self.skills[idx] < 10 {
            self.skills[idx] += 1;
            self.skill_points -= 1;
            true
        } else {
            false
        }
    }

    pub fn craft_skill_point(&mut self) -> bool {
        // Synthesize 1 skill point from 2 Titanium + 1 Amber
        if self.items[ResourceKind::ChatarraTitanio as usize] >= 2
            && self.items[ResourceKind::AmbarEstelar as usize] >= 1
        {
            self.items[ResourceKind::ChatarraTitanio as usize] -= 2;
            self.items[ResourceKind::AmbarEstelar as usize] -= 1;
            self.skill_points += 1;
            true
        } else {
            false
        }
    }
}

/// Build an articulated 3rd-person Pilot mesh whose visor, chest core, cybernetic arm,
/// and jetpack boots reflect the player's currently equipped Body Modifications!
pub fn build_pilot_mesh(equipped_mods: [usize; 4]) -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let visor_c = VISOR_MODS[equipped_mods[0].min(2)].color;
    let torso_c = TORSO_MODS[equipped_mods[1].min(2)].color;
    let arm_c = ARM_MODS[equipped_mods[2].min(2)].color;
    let leg_c = LEG_MODS[equipped_mods[3].min(2)].color;

    let suit = MatPbr::paint([0.22, 0.24, 0.28], 0.32, 0.62);
    let armor = MatPbr::paint([0.62, 0.64, 0.68], 0.78, 0.32);
    let visor_m = if equipped_mods[0] > 0 {
        MatPbr::glow(visor_c, 5.0)
    } else {
        MatPbr::paint(visor_c, 0.85, 0.14)
    };
    let torso_m = MatPbr::paint(torso_c, 0.55, 0.42);
    let arm_m = MatPbr::paint(arm_c, if equipped_mods[2] > 0 { 0.90 } else { 0.25 }, 0.28);
    let leg_m = MatPbr::paint(leg_c, if equipped_mods[3] > 0 { 0.82 } else { 0.28 }, 0.34);

    // Helmet & glowing visor
    m.add_ellipsoid(Vec3::new(0.0, 1.66, 0.0), Vec3::new(0.18, 0.20, 0.20), 10, 12, armor);
    m.add_beveled_box(Vec3::new(0.0, 1.66, -0.17), Vec3::new(0.13, 0.055, 0.05), 0.01, Quat::IDENTITY, visor_m);

    // Torso & shoulder poncho
    m.add_beveled_box(Vec3::new(0.0, 1.18, 0.0), Vec3::new(0.24, 0.32, 0.15), 0.05, Quat::IDENTITY, torso_m);
    if equipped_mods[1] > 0 {
        m.add_ellipsoid(Vec3::new(0.0, 1.24, -0.16), Vec3::splat(0.065), 8, 8, MatPbr::glow(torso_c, 4.5));
    }
    // Small backpack thruster unit
    m.add_beveled_box(Vec3::new(0.0, 1.22, 0.20), Vec3::new(0.17, 0.22, 0.09), 0.03, Quat::IDENTITY, armor);

    // Arms (right arm showcases cybernetic upgrade visibly!)
    m.add_tapered_tube(Vec3::new(-0.30, 1.38, 0.0), Vec3::new(-0.32, 0.84, -0.02), Vec2::splat(0.065), Vec2::splat(0.055), 8, true, true, suit);
    m.add_tapered_tube(Vec3::new(0.30, 1.38, 0.0), Vec3::new(0.32, 0.84, -0.02), Vec2::splat(0.070), Vec2::splat(0.058), 8, true, true, arm_m);
    m.add_ellipsoid(Vec3::new(0.32, 0.82, -0.02), Vec3::splat(0.06), 6, 8, arm_m);

    // Legs & jetpack boots
    for sx in [-0.12_f32, 0.12_f32] {
        m.add_tapered_tube(Vec3::new(sx, 0.88, 0.0), Vec3::new(sx, 0.16, 0.0), Vec2::splat(0.085), Vec2::splat(0.070), 8, true, true, suit);
        m.add_beveled_box(Vec3::new(sx, 0.10, -0.04), Vec3::new(0.085, 0.10, 0.15), 0.02, Quat::IDENTITY, leg_m);
        if equipped_mods[3] == 2 {
            m.add_ellipsoid(Vec3::new(sx, 0.03, 0.10), Vec3::splat(0.05), 6, 6, MatPbr::glow(leg_c, 5.2));
        }
    }

    m
}

/// Reusable glowing mining/salvage beam unit tube along +Z (0..1).
pub fn build_mining_beam_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let glow = MatPbr::glow([1.0, 1.0, 1.0], 8.5);
    m.add_tapered_tube(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec2::splat(0.28), Vec2::splat(0.14), 10, true, true, glow);
    m
}

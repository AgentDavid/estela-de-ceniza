//! Five distinct, high-detail procedural spacecraft (>1,200 triangles each).
//! Local frame: -Z = forward nose, +Y = up, +X = starboard.

use crate::ships::mesh_builder::{MatPbr, MeshBuilder};
use crate::ships::ShipId;
use glam::{Quat, Vec2, Vec3};

pub fn build_ship_mesh(id: ShipId) -> MeshBuilder {
    match id {
        ShipId::VencejoIV => build_vencejo_iv(),
        ShipId::GarzaBlanca => build_garza_blanca(),
        ShipId::ZorroViejo => build_zorro_viejo(),
        ShipId::MantisTartarus => build_mantis_tartarus(),
        ShipId::EspectroSolar => build_espectro_solar(),
    }
}

/// 1. Vencejo-IV: Scrapyard interceptor. Rust-orange & brushed steel, twin oversized turbines,
/// copper cooling pipes, gull wings with airbrake fins, bubble cockpit, external cargo pods.
fn build_vencejo_iv() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let rust = MatPbr::paint([0.78, 0.30, 0.13], 0.35, 0.48);
    let steel = MatPbr::paint([0.52, 0.54, 0.57], 0.85, 0.32);
    let dark = MatPbr::paint([0.14, 0.15, 0.17], 0.72, 0.52);
    let copper = MatPbr::paint([0.78, 0.44, 0.22], 0.90, 0.26);
    let glass = MatPbr::paint([0.08, 0.20, 0.28], 0.94, 0.08);
    let glow = MatPbr::glow([0.32, 0.82, 1.0], 5.5);
    let amber = MatPbr::glow([1.0, 0.58, 0.18], 4.2);

    // Multi-segment tapered fuselage
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -6.2), Vec3::new(0.0, 0.0, -3.5), Vec2::new(0.32, 0.26), Vec2::new(1.05, 0.78), 16, true, false, rust);
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -3.5), Vec3::new(0.0, 0.05, 1.6), Vec2::new(1.05, 0.78), Vec2::new(1.38, 1.02), 16, false, false, steel);
    m.add_tapered_tube(Vec3::new(0.0, 0.05, 1.6), Vec3::new(0.0, 0.0, 4.4), Vec2::new(1.38, 1.02), Vec2::new(1.02, 0.82), 16, false, true, dark);

    // Nose radar cone & sensor probes
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -7.1), Vec3::new(0.0, 0.0, -6.2), Vec2::new(0.06, 0.06), Vec2::new(0.32, 0.26), 12, true, false, dark);
    m.add_tapered_tube(Vec3::new(0.28, -0.1, -6.5), Vec3::new(0.28, -0.1, -7.9), Vec2::splat(0.03), Vec2::splat(0.02), 6, true, true, steel);

    // Armored side cheek fairings & ventral keel
    m.add_beveled_box_sym(Vec3::new(1.05, -0.06, -1.6), Vec3::new(0.42, 0.44, 2.2), 0.12, Quat::IDENTITY, rust);
    m.add_beveled_box(Vec3::new(0.0, -0.82, 0.2), Vec3::new(0.85, 0.22, 3.1), 0.06, Quat::IDENTITY, dark);

    // Bubble glass canopy + canopy ribs
    m.add_ellipsoid(Vec3::new(0.0, 0.78, -1.45), Vec3::new(0.78, 0.56, 1.75), 14, 18, glass);
    m.add_beveled_box(Vec3::new(0.0, 0.92, -0.25), Vec3::new(0.88, 0.36, 0.72), 0.10, Quat::IDENTITY, rust);
    m.add_tapered_tube(Vec3::new(0.0, 1.15, -2.6), Vec3::new(0.0, 1.18, -0.4), Vec2::splat(0.05), Vec2::splat(0.05), 8, true, true, dark);
    m.add_beveled_box_sym(Vec3::new(0.62, 0.94, -1.3), Vec3::new(0.08, 0.28, 0.08), 0.02, Quat::from_rotation_x(-0.25), dark);

    // Dorsal spine & maintenance hatches
    m.add_beveled_box(Vec3::new(0.0, 0.98, 1.85), Vec3::new(0.55, 0.24, 1.9), 0.08, Quat::IDENTITY, steel);
    m.add_beveled_box_sym(Vec3::new(0.46, 1.08, 1.5), Vec3::new(0.14, 0.16, 1.1), 0.04, Quat::IDENTITY, rust);

    // Oversized twin rear turbines + copper cooling conduits
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_turbine_nozzle(
            Vec3::new(sx * 1.65, 0.05, 0.2),
            Vec3::new(sx * 1.65, 0.05, 4.9),
            0.88,
            18,
            steel,
            dark,
            glow,
        );
        // Forward intake lip
        m.add_torus(
            Vec3::new(sx * 1.65, 0.05, 0.15),
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            0.84,
            0.12,
            18,
            8,
            rust,
        );
        // Copper coolant pipes running along fuselage
        m.add_tapered_tube(
            Vec3::new(sx * 1.15, 0.62, -0.4),
            Vec3::new(sx * 1.48, 0.72, 3.6),
            Vec2::splat(0.09),
            Vec2::splat(0.09),
            8,
            true,
            true,
            copper,
        );
        m.add_tapered_tube(
            Vec3::new(sx * 1.12, -0.52, -0.3),
            Vec3::new(sx * 1.45, -0.60, 3.5),
            Vec2::splat(0.08),
            Vec2::splat(0.08),
            8,
            true,
            true,
            copper,
        );
        // External cargo pods clamped under wings
        m.add_beveled_box(Vec3::new(sx * 2.95, -0.48, 1.1), Vec3::new(0.42, 0.36, 1.15), 0.08, Quat::IDENTITY, rust);
        m.add_beveled_box(Vec3::new(sx * 2.95, -0.48, 1.1), Vec3::new(0.45, 0.10, 0.18), 0.02, Quat::IDENTITY, steel);
    }

    // Gull wings with dihedral kinks + winglets + airbrake flaps
    m.add_wing_sym(
        Vec3::new(1.5, 0.08, -0.5),
        Vec3::new(1.5, 0.08, 3.2),
        Vec3::new(4.2, 0.55, 0.7),
        Vec3::new(4.2, 0.55, 2.9),
        0.34,
        0.22,
        rust,
    );
    m.add_wing_sym(
        Vec3::new(4.1, 0.55, 0.7),
        Vec3::new(4.1, 0.55, 2.9),
        Vec3::new(6.8, -0.15, 2.0),
        Vec3::new(6.8, -0.15, 3.4),
        0.22,
        0.11,
        steel,
    );
    // Wingtip vertical fins + amber beacons
    m.add_beveled_box_sym(Vec3::new(6.8, 0.35, 2.7), Vec3::new(0.08, 0.85, 0.72), 0.03, Quat::from_rotation_x(0.28), rust);
    m.add_ellipsoid(Vec3::new(6.85, -0.12, 2.05), Vec3::splat(0.14), 8, 10, amber);
    m.add_ellipsoid(Vec3::new(-6.85, -0.12, 2.05), Vec3::splat(0.14), 8, 10, glow);

    // Twin canted dorsal tail stabilizers
    m.add_beveled_box_sym(
        Vec3::new(1.35, 1.35, 3.3),
        Vec3::new(0.09, 1.15, 0.95),
        0.03,
        Quat::from_rotation_z(-0.26),
        rust,
    );
    m.add_beveled_box_sym(
        Vec3::new(2.75, 0.42, 3.05),
        Vec3::new(0.95, 0.06, 0.28),
        0.02,
        Quat::from_rotation_x(-0.25),
        dark,
    );

    // Twin nose mining/cannon barrels
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_tapered_tube(
            Vec3::new(sx * 1.1, -0.35, -3.5),
            Vec3::new(sx * 1.1, -0.35, -5.8),
            Vec2::splat(0.11),
            Vec2::splat(0.07),
            10,
            true,
            true,
            dark,
        );
    }

    // Small dorsal dish + extended landing gear
    m.add_dish_antenna(Vec3::new(-0.55, 1.22, 0.65), 0.42, Quat::from_rotation_x(0.55), steel, dark);
    m.add_landing_leg(Vec3::new(0.0, -0.82, -3.6), Vec3::new(0.0, -1.85, -3.7), steel, dark);
    m.add_landing_leg_sym(Vec3::new(2.1, -0.62, 1.4), Vec3::new(2.45, -1.85, 1.5), steel, dark);

    m
}

/// 2. Garza Blanca: Mirror-chrome & pearl-white cartographic explorer.
/// Showcases real-time GPU Ray-Traced Reflections over curved metallic surfaces!
fn build_garza_blanca() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let pearl = MatPbr::paint([0.92, 0.94, 0.97], 0.35, 0.14);
    let chrome = MatPbr::paint([0.88, 0.91, 0.95], 0.97, 0.07); // mirror-like RTX showcase!
    let dark = MatPbr::paint([0.10, 0.13, 0.18], 0.80, 0.25);
    let cyan_glow = MatPbr::glow([0.20, 0.92, 1.0], 6.5);
    let gold = MatPbr::paint([0.86, 0.68, 0.30], 0.94, 0.18);

    // Sleek needle fuselage
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -8.8), Vec3::new(0.0, 0.02, -4.2), Vec2::new(0.05, 0.05), Vec2::new(0.88, 0.56), 20, true, false, chrome);
    m.add_tapered_tube(Vec3::new(0.0, 0.02, -4.2), Vec3::new(0.0, 0.08, 1.2), Vec2::new(0.88, 0.56), Vec2::new(1.42, 0.88), 20, false, false, pearl);
    m.add_tapered_tube(Vec3::new(0.0, 0.08, 1.2), Vec3::new(0.0, 0.04, 5.2), Vec2::new(1.42, 0.88), Vec2::new(0.75, 0.48), 20, false, true, pearl);

    // Seamless mirror canopy
    m.add_ellipsoid(Vec3::new(0.0, 0.62, -2.4), Vec3::new(0.68, 0.48, 2.35), 16, 20, chrome);
    m.add_tapered_tube(Vec3::new(0.0, 0.98, -0.4), Vec3::new(0.0, 0.82, 3.8), Vec2::new(0.28, 0.18), Vec2::new(0.12, 0.08), 10, true, true, gold);

    // Forward-swept crescent wings
    m.add_wing_sym(
        Vec3::new(1.2, 0.06, -0.6),
        Vec3::new(1.2, 0.06, 3.6),
        Vec3::new(4.8, 0.22, -1.6),
        Vec3::new(4.8, 0.22, 1.8),
        0.28,
        0.18,
        pearl,
    );
    m.add_wing_sym(
        Vec3::new(4.7, 0.22, -1.6),
        Vec3::new(4.7, 0.22, 1.8),
        Vec3::new(8.2, 0.95, -3.5),
        Vec3::new(8.2, 0.95, -1.6),
        0.18,
        0.08,
        chrome,
    );
    // Glowing cyan leading-edge strips
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_tapered_tube(
            Vec3::new(sx * 1.4, 0.06, -0.65),
            Vec3::new(sx * 4.8, 0.22, -1.65),
            Vec2::splat(0.06),
            Vec2::splat(0.05),
            8,
            true,
            true,
            cyan_glow,
        );
        m.add_tapered_tube(
            Vec3::new(sx * 4.8, 0.22, -1.65),
            Vec3::new(sx * 8.2, 0.95, -3.55),
            Vec2::splat(0.05),
            Vec2::splat(0.04),
            8,
            true,
            true,
            cyan_glow,
        );
    }

    // Astrogation golden halo ring mounted dorsally around aft fuselage
    m.add_torus(
        Vec3::new(0.0, 0.35, 2.35),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        2.35,
        0.12,
        28,
        10,
        gold,
    );
    m.add_torus(
        Vec3::new(0.0, 0.35, 2.35),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        2.05,
        0.05,
        28,
        8,
        cyan_glow,
    );

    // Central twin-stacked sleek chrome ion engines
    m.add_turbine_nozzle(Vec3::new(0.0, 0.22, 3.4), Vec3::new(0.0, 0.22, 5.9), 0.62, 20, chrome, dark, cyan_glow);
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_turbine_nozzle(Vec3::new(sx * 1.15, -0.04, 2.6), Vec3::new(sx * 1.15, -0.04, 5.4), 0.44, 16, chrome, dark, cyan_glow);
        // Under-wing sensor nacelles
        m.add_tapered_tube(Vec3::new(sx * 3.1, -0.22, -1.8), Vec3::new(sx * 3.1, -0.22, 1.9), Vec2::splat(0.22), Vec2::splat(0.18), 12, true, true, chrome);
        m.add_ellipsoid(Vec3::new(sx * 3.1, -0.22, -1.9), Vec3::splat(0.18), 8, 10, cyan_glow);
    }

    // Elegant high dorsal fin
    m.add_beveled_box(Vec3::new(0.0, 1.45, 3.2), Vec3::new(0.07, 1.25, 1.15), 0.03, Quat::from_rotation_x(0.45), pearl);
    m.add_landing_leg(Vec3::new(0.0, -0.62, -4.4), Vec3::new(0.0, -1.85, -4.5), chrome, dark);
    m.add_landing_leg_sym(Vec3::new(2.2, -0.45, 1.6), Vec3::new(2.6, -1.85, 1.6), chrome, dark);

    m
}

/// 3. Zorro Viejo: Asymmetric smuggling freighter (Millennium Falcon meets Outer Rim).
/// Saucer hull, forward mandibles, offset starboard cockpit tunnel, rotating radar dish, wide blue hyperdrive.
fn build_zorro_viejo() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let hull = MatPbr::paint([0.68, 0.66, 0.62], 0.48, 0.44);
    let armor = MatPbr::paint([0.46, 0.44, 0.42], 0.65, 0.50);
    let stripe = MatPbr::paint([0.56, 0.24, 0.19], 0.30, 0.52);
    let dark = MatPbr::paint([0.16, 0.17, 0.19], 0.78, 0.48);
    let glass = MatPbr::paint([0.07, 0.18, 0.24], 0.94, 0.09);
    let drive_glow = MatPbr::glow([0.36, 0.80, 1.0], 7.0);
    let warn_glow = MatPbr::glow([1.0, 0.62, 0.20], 4.0);

    // Core saucer disc built from stacked tapered cylinders
    m.add_tapered_tube(Vec3::new(0.0, -0.82, 0.4), Vec3::new(0.0, -0.22, 0.4), Vec2::splat(3.9), Vec2::splat(5.15), 24, true, false, armor);
    m.add_tapered_tube(Vec3::new(0.0, -0.22, 0.4), Vec3::new(0.0, 0.38, 0.4), Vec2::splat(5.15), Vec2::splat(5.05), 24, false, false, hull);
    m.add_tapered_tube(Vec3::new(0.0, 0.38, 0.4), Vec3::new(0.0, 0.98, 0.4), Vec2::splat(5.05), Vec2::splat(3.65), 24, false, true, hull);

    // Raised armored docking rings on port & starboard sides
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_tapered_tube(
            Vec3::new(sx * 4.4, 0.08, 0.4),
            Vec3::new(sx * 5.65, 0.08, 0.4),
            Vec2::splat(1.15),
            Vec2::splat(0.95),
            16,
            true,
            true,
            armor,
        );
        m.add_torus(
            Vec3::new(sx * 5.65, 0.08, 0.4),
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            0.90,
            0.14,
            16,
            8,
            dark,
        );
    }

    // Twin heavy forward cargo mandibles
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_beveled_box(Vec3::new(sx * 1.95, 0.08, -4.6), Vec3::new(1.15, 0.48, 2.85), 0.14, Quat::IDENTITY, hull);
        m.add_beveled_box(Vec3::new(sx * 1.95, 0.56, -4.4), Vec3::new(0.75, 0.12, 2.4), 0.04, Quat::IDENTITY, stripe);
        m.add_beveled_box(Vec3::new(sx * 1.95, 0.08, -7.2), Vec3::new(0.82, 0.36, 0.65), 0.08, Quat::IDENTITY, armor);
        m.add_ellipsoid(Vec3::new(sx * 1.95, 0.08, -7.8), Vec3::new(0.32, 0.18, 0.14), 8, 10, warn_glow);
        // Inner jaw hydraulic bumpers
        m.add_beveled_box(Vec3::new(sx * 0.85, 0.08, -4.8), Vec3::new(0.22, 0.32, 2.1), 0.05, Quat::IDENTITY, dark);
    }

    // Signature asymmetric starboard cockpit & angled access corridor
    m.add_tapered_tube(Vec3::new(3.6, 0.28, -0.4), Vec3::new(5.15, 0.36, -3.1), Vec2::splat(0.78), Vec2::splat(0.72), 14, true, true, armor);
    m.add_tapered_tube(Vec3::new(5.15, 0.36, -2.5), Vec3::new(5.15, 0.36, -4.95), Vec2::splat(0.95), Vec2::splat(0.78), 16, true, true, hull);
    m.add_ellipsoid(Vec3::new(5.15, 0.42, -5.15), Vec3::new(0.74, 0.68, 0.88), 12, 16, glass);
    m.add_torus(
        Vec3::new(5.15, 0.36, -4.75),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        0.79,
        0.09,
        16,
        8,
        stripe,
    );

    // Central dorsal gun turret well + twin barrels + exhaust vents
    m.add_tapered_tube(Vec3::new(0.0, 0.96, 0.4), Vec3::new(0.0, 1.38, 0.4), Vec2::splat(1.25), Vec2::splat(0.98), 16, false, true, armor);
    m.add_ellipsoid(Vec3::new(0.0, 1.38, 0.4), Vec3::new(0.86, 0.28, 0.86), 8, 12, glass);
    for sx in [-0.22_f32, 0.22_f32] {
        m.add_tapered_tube(Vec3::new(sx, 1.44, -0.2), Vec3::new(sx, 1.44, -1.6), Vec2::splat(0.07), Vec2::splat(0.06), 8, true, true, dark);
    }
    for i in 0..6 {
        let ang = (i as f32) * 0.42 - 1.05;
        let x = ang.sin() * 3.1;
        let z = 0.4 + ang.cos() * 3.1;
        m.add_tapered_tube(Vec3::new(x, 0.72, z), Vec3::new(x, 1.06, z), Vec2::splat(0.45), Vec2::splat(0.42), 10, true, true, dark);
    }

    // Broad glowing hyperdrive engine strip along rear arc
    for i in 0..7 {
        let t = (i as f32) - 3.0;
        let ang = t * 0.21;
        let pos = Vec3::new(ang.sin() * 4.55, 0.14, 0.4 + ang.cos() * 4.55);
        let rot = Quat::from_rotation_y(ang);
        m.add_beveled_box(pos, Vec3::new(0.56, 0.42, 0.35), 0.06, rot, dark);
        m.add_beveled_box(pos + rot * Vec3::new(0.0, 0.0, 0.28), Vec3::new(0.46, 0.28, 0.14), 0.04, rot, drive_glow);
    }

    // Heavy rectangular port radar dish + extra antennas
    m.add_dish_antenna(Vec3::new(-2.4, 0.92, -1.2), 1.05, Quat::from_rotation_x(0.45), armor, dark);
    m.add_tapered_tube(Vec3::new(-3.2, 0.85, 1.8), Vec3::new(-3.2, 2.55, 2.2), Vec2::splat(0.05), Vec2::splat(0.03), 6, true, true, dark);

    // 4 heavy freighter landing legs
    m.add_landing_leg_sym(Vec3::new(2.7, -0.78, -2.5), Vec3::new(2.9, -2.15, -2.6), armor, dark);
    m.add_landing_leg_sym(Vec3::new(3.1, -0.78, 2.8), Vec3::new(3.3, -2.15, 2.9), armor, dark);

    m
}

/// 4. Mantis de Tartarus: Industrial mining rig. Hazard-yellow & ribbed gunmetal,
/// 4 outboard VTOL thruster nacelles, dual forward magnetic salvage claws, underside floodlights.
fn build_mantis_tartarus() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let yellow = MatPbr::paint([0.88, 0.62, 0.12], 0.35, 0.46);
    let gunmetal = MatPbr::paint([0.24, 0.26, 0.29], 0.84, 0.42);
    let dark = MatPbr::paint([0.11, 0.12, 0.14], 0.78, 0.56);
    let steel = MatPbr::paint([0.62, 0.64, 0.66], 0.92, 0.28);
    let glass = MatPbr::paint([0.12, 0.22, 0.18], 0.90, 0.12);
    let plasma = MatPbr::glow([1.0, 0.62, 0.15], 6.0);
    let lamp = MatPbr::glow([1.0, 0.92, 0.75], 5.0);

    // Heavy armored core block
    m.add_beveled_box(Vec3::new(0.0, 0.25, 0.0), Vec3::new(2.1, 1.15, 3.8), 0.24, Quat::IDENTITY, gunmetal);
    m.add_beveled_box(Vec3::new(0.0, 1.15, -0.4), Vec3::new(1.55, 0.58, 2.2), 0.16, Quat::IDENTITY, yellow);
    m.add_beveled_box(Vec3::new(0.0, 1.25, -2.4), Vec3::new(1.18, 0.48, 0.85), 0.10, Quat::IDENTITY, glass);
    // Roof roll-cage bars
    for z in [-1.8_f32, -0.2, 1.4] {
        m.add_beveled_box(Vec3::new(0.0, 1.82, z), Vec3::new(1.35, 0.08, 0.12), 0.02, Quat::IDENTITY, yellow);
    }
    m.add_beveled_box_sym(Vec3::new(1.32, 1.45, -0.2), Vec3::new(0.08, 0.42, 1.9), 0.02, Quat::IDENTITY, dark);

    // Dual forward industrial salvage claws (signature Mantis silhouette)
    for sx in [-1.0_f32, 1.0_f32] {
        m.add_beveled_box(Vec3::new(sx * 2.15, -0.15, -4.4), Vec3::new(0.55, 0.62, 2.1), 0.12, Quat::IDENTITY, yellow);
        m.add_beveled_box(Vec3::new(sx * 1.95, -0.15, -6.5), Vec3::new(0.28, 0.48, 1.45), 0.06, Quat::from_rotation_y(sx * 0.22), steel);
        m.add_tapered_tube(Vec3::new(sx * 1.7, -0.15, -7.2), Vec3::new(sx * 1.25, -0.15, -8.3), Vec2::splat(0.18), Vec2::splat(0.08), 8, true, true, plasma);
        // Hydraulic pistons
        m.add_tapered_tube(Vec3::new(sx * 1.5, 0.45, -2.5), Vec3::new(sx * 2.1, 0.45, -5.6), Vec2::splat(0.16), Vec2::splat(0.12), 8, true, true, steel);
        // Underside searchlights
        m.add_ellipsoid(Vec3::new(sx * 2.15, -0.78, -5.8), Vec3::new(0.28, 0.22, 0.16), 8, 10, lamp);
    }

    // 4 heavy crossbeam outriggers with VTOL gimbaled thruster nacelles
    for (sx, sz) in [(-1.0_f32, -1.8_f32), (1.0, -1.8), (-1.0, 2.5), (1.0, 2.5)] {
        m.add_beveled_box(Vec3::new(sx * 3.15, 0.35, sz), Vec3::new(1.55, 0.36, 0.48), 0.08, Quat::IDENTITY, yellow);
        let pod_c = Vec3::new(sx * 4.85, 0.15, sz);
        // Outer VTOL duct ring + vertical turbine
        m.add_torus(pod_c, Quat::IDENTITY, 1.15, 0.28, 18, 10, gunmetal);
        m.add_tapered_tube(pod_c + Vec3::Y * 0.45, pod_c - Vec3::Y * 0.52, Vec2::splat(0.88), Vec2::splat(0.76), 16, true, true, dark);
        m.add_tapered_tube(pod_c - Vec3::Y * 0.54, pod_c - Vec3::Y * 0.62, Vec2::splat(0.68), Vec2::splat(0.62), 14, false, true, plasma);
        // Aft horizontal push nozzle on rear pods
        if sz > 0.0 {
            m.add_turbine_nozzle(pod_c + Vec3::new(0.0, 0.15, 0.4), pod_c + Vec3::new(0.0, 0.15, 2.45), 0.68, 16, gunmetal, dark, plasma);
        }
    }

    // Rear ore containment drums
    for sx in [-0.95_f32, 0.95_f32] {
        m.add_tapered_tube(Vec3::new(sx, 0.25, 3.6), Vec3::new(sx, 0.25, 5.75), Vec2::splat(0.82), Vec2::splat(0.78), 16, true, true, yellow);
        m.add_torus(Vec3::new(sx, 0.25, 4.7), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 0.84, 0.09, 16, 8, dark);
    }

    // Wide industrial landing skids
    m.add_landing_leg_sym(Vec3::new(2.2, -0.88, -2.1), Vec3::new(2.4, -2.15, -2.2), steel, dark);
    m.add_landing_leg_sym(Vec3::new(2.2, -0.88, 2.7), Vec3::new(2.4, -2.15, 2.8), steel, dark);

    m
}

/// 5. Espectro Solar: Imperial-style obsidian interceptor. Matte carbon armor,
/// crimson plasma veins, split angled solar radiator wings, twin ion exhaust rings.
fn build_espectro_solar() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let obsidian = MatPbr::paint([0.07, 0.075, 0.09], 0.65, 0.28);
    let titanium = MatPbr::paint([0.24, 0.25, 0.28], 0.90, 0.24);
    let crimson = MatPbr::glow([1.0, 0.14, 0.18], 7.5);
    let visor = MatPbr::glow([1.0, 0.20, 0.18], 3.8);

    // Sharp dagger fuselage
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -7.8), Vec3::new(0.0, 0.0, -3.2), Vec2::new(0.08, 0.06), Vec2::new(1.05, 0.62), 6, true, false, obsidian);
    m.add_tapered_tube(Vec3::new(0.0, 0.0, -3.2), Vec3::new(0.0, 0.0, 3.6), Vec2::new(1.05, 0.62), Vec2::new(1.38, 0.86), 6, false, true, obsidian);

    // Razor dorsal crest & glowing crimson cockpit slit
    m.add_beveled_box(Vec3::new(0.0, 0.68, -1.6), Vec3::new(0.58, 0.32, 1.95), 0.09, Quat::IDENTITY, titanium);
    m.add_beveled_box(Vec3::new(0.0, 0.72, -3.45), Vec3::new(0.52, 0.08, 0.22), 0.02, Quat::IDENTITY, visor);
    // Crimson fuselage energy spine veins
    m.add_beveled_box_sym(Vec3::new(0.82, 0.28, -0.4), Vec3::new(0.05, 0.06, 3.6), 0.01, Quat::IDENTITY, crimson);
    m.add_beveled_box_sym(Vec3::new(0.82, -0.28, -0.4), Vec3::new(0.05, 0.06, 3.6), 0.01, Quat::IDENTITY, crimson);

    // Split quad-panel angular solar radiator wings (top & bottom dihedral)
    for sx in [-1.0_f32, 1.0_f32] {
        // Horizontal strut
        m.add_beveled_box(Vec3::new(sx * 2.45, 0.0, 0.8), Vec3::new(1.45, 0.22, 0.75), 0.05, Quat::IDENTITY, titanium);
        // Upper swept blade wing
        let q_up = Quat::from_rotation_z(sx * -0.48);
        m.add_beveled_box(Vec3::new(sx * 4.9, 1.55, 1.15), Vec3::new(2.85, 0.10, 2.45), 0.04, q_up, obsidian);
        m.add_beveled_box(Vec3::new(sx * 4.9, 1.66, 1.15), Vec3::new(2.45, 0.04, 0.16), 0.01, q_up, crimson);
        m.add_beveled_box(Vec3::new(sx * 4.9, 1.66, 2.35), Vec3::new(2.15, 0.04, 0.12), 0.01, q_up, crimson);
        // Lower swept blade wing
        let q_dn = Quat::from_rotation_z(sx * 0.48);
        m.add_beveled_box(Vec3::new(sx * 4.9, -1.55, 1.15), Vec3::new(2.85, 0.10, 2.45), 0.04, q_dn, obsidian);
        m.add_beveled_box(Vec3::new(sx * 4.9, -1.66, 1.15), Vec3::new(2.45, 0.04, 0.16), 0.01, q_dn, crimson);

        // Twin ion ring pods
        m.add_turbine_nozzle(Vec3::new(sx * 1.38, 0.0, 1.4), Vec3::new(sx * 1.38, 0.0, 4.9), 0.62, 16, titanium, obsidian, crimson);
        m.add_torus(Vec3::new(sx * 1.38, 0.0, 4.95), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 0.72, 0.07, 20, 8, crimson);

        // Forward laser spears
        m.add_tapered_tube(Vec3::new(sx * 1.25, -0.18, -3.5), Vec3::new(sx * 1.25, -0.18, -6.9), Vec2::splat(0.08), Vec2::splat(0.04), 8, true, true, titanium);
    }

    // Center crimson reactor core fin
    m.add_torus(Vec3::new(0.0, 0.0, 3.85), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), 0.92, 0.12, 20, 8, titanium);
    m.add_tapered_tube(Vec3::new(0.0, 0.0, 3.5), Vec3::new(0.0, 0.0, 3.95), Vec2::splat(0.58), Vec2::splat(0.58), 16, false, true, crimson);

    // Tall sleek ventral/dorsal landing stabilizers
    m.add_landing_leg(Vec3::new(0.0, -0.68, -4.1), Vec3::new(0.0, -2.05, -4.1), titanium, obsidian);
    m.add_landing_leg_sym(Vec3::new(2.0, -0.35, 0.8), Vec3::new(2.2, -2.05, 0.9), titanium, obsidian);

    m
}

/// Reusable engine thruster plasma plume cone (drawn additively and scaled by throttle/boost).
pub fn build_thruster_plume() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let core = MatPbr::glow([1.0, 1.0, 1.0], 8.0);
    m.add_tapered_tube(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, 5.5),
        Vec2::splat(0.65),
        Vec2::splat(0.02),
        14,
        true,
        true,
        core,
    );
    m
}

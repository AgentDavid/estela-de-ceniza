use estela_de_ceniza::math_util::{halton_jitter_px, jitter_px_to_ndc};
use estela_de_ceniza::player::{BodySlot, PlayerState, SkillId};
use estela_de_ceniza::render::types::{
    FrameUniforms, ModelUniforms, PostUniforms, RtPrimitive, UpscaleUniforms,
};
use estela_de_ceniza::render::upscaler::UpscaleMode;
use estela_de_ceniza::ships::designs::build_ship_mesh;
use estela_de_ceniza::ships::{ship_spec, ShipId};
use estela_de_ceniza::world::{terrain_height, ResourceKind, WorldData};
use glam::Vec3;
use std::mem::size_of;

fn validate_wgsl(name: &str, src: &str) {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("WGSL parse failed in {name}: {}", e.emit_to_string(src)));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validation failed in {name}: {e:?}"));
}

#[test]
fn validate_all_wgsl_shaders() {
    validate_wgsl(
        "scene_rt.wgsl",
        include_str!("../src/render/shaders/scene_rt.wgsl"),
    );
    validate_wgsl(
        "tsr_upscale.wgsl",
        include_str!("../src/render/shaders/tsr_upscale.wgsl"),
    );
    validate_wgsl(
        "tonemap_bloom.wgsl",
        include_str!("../src/render/shaders/tonemap_bloom.wgsl"),
    );
}

#[test]
fn gpu_structs_are_16_byte_aligned() {
    assert_eq!(size_of::<FrameUniforms>(), 384);
    assert_eq!(size_of::<FrameUniforms>() % 16, 0);
    assert_eq!(size_of::<ModelUniforms>(), 160);
    assert_eq!(size_of::<ModelUniforms>() % 16, 0);
    assert_eq!(size_of::<RtPrimitive>(), 96);
    assert_eq!(size_of::<RtPrimitive>() % 16, 0);
    assert_eq!(size_of::<UpscaleUniforms>(), 64);
    assert_eq!(size_of::<UpscaleUniforms>() % 16, 0);
    assert_eq!(size_of::<PostUniforms>(), 32);
    assert_eq!(size_of::<PostUniforms>() % 16, 0);
}

#[test]
fn all_five_ships_are_high_detail_and_valid() {
    for id in ShipId::ALL {
        let mesh = build_ship_mesh(id);
        let tris = mesh.triangle_count();
        assert!(
            tris >= 1200,
            "Ship {:?} expected >= 1200 triangles, got {}",
            id,
            tris
        );
        for v in &mesh.vertices {
            assert!(v.position.iter().all(|c| c.is_finite()));
            assert!(v.normal.iter().all(|c| c.is_finite()));
            let n_len = Vec3::from_array(v.normal).length();
            assert!(n_len > 0.5 && n_len < 1.5, "Bad normal len {n_len} on {id:?}");
        }
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
        assert!(ship_spec(id).thruster_offsets.len() >= 2);
    }
}

#[test]
fn open_world_pads_and_structures_valid() {
    let world = WorldData::generate();
    assert_eq!(world.pads.len(), 5);
    assert!(world.boost_rings.len() >= 8);
    assert!(world.resources.len() >= 40);
    assert!(world.asteroids.len() >= 100);
    assert_eq!(terrain_height(0.0, 0.0), 0.0);
    assert!(terrain_height(2200.0, 1800.0) > 20.0);
}

#[test]
fn player_inventory_skills_and_body_mods() {
    let mut p = PlayerState::new(Vec3::ZERO);
    let start_items = p.total_items();
    let added = p.add_resource(ResourceKind::AmbarEstelar, 3, 24);
    assert_eq!(added, 3);
    assert_eq!(p.total_items(), start_items + 3);

    // Body mod arm bonus
    p.equipped_mods[BodySlot::Brazos as usize] = 2; // Enlace Neural de Piloto
    assert_eq!(p.extra_cargo_capacity(), 10);
    assert!(p.flight_turn_mult() > 1.25);

    // Upgrade skill
    let before = p.skills[SkillId::Vuelo as usize];
    assert!(p.upgrade_skill(SkillId::Vuelo));
    assert_eq!(p.skills[SkillId::Vuelo as usize], before + 1);
}

#[test]
fn upscaler_resolution_and_jitter_math() {
    let (qw, qh) = UpscaleMode::Quality.internal_size(1920, 1080);
    assert_eq!((qw, qh), (1286, 724));
    let (pw, ph) = UpscaleMode::Performance.internal_size(1920, 1080);
    assert_eq!((pw, ph), (960, 540));
    let (nw, nh) = UpscaleMode::NativeTaa.internal_size(1920, 1080);
    assert_eq!((nw, nh), (1920, 1080));

    let (jx, jy) = halton_jitter_px(3);
    assert!(jx >= -0.5 && jx <= 0.5 && jy >= -0.5 && jy <= 0.5);
    let (nx, ny) = jitter_px_to_ndc(jx, jy, 1280, 720);
    assert!(nx.abs() < 0.002 && ny.abs() < 0.002);
}

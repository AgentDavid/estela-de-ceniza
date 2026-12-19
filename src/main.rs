//! Estela de Ceniza — Seamless Open-World Space & Planetary Engine MVP
//! Tuned for Windows 11 + NVIDIA GeForce RTX 3060 Mobile (Vulkan/DX12, GPU RT, TSR/DLSS).

use estela_de_ceniza::math_util::{
    apply_jitter, halton_jitter_px, jitter_px_to_ndc, look_at_rh, perspective_rh, smoothstep,
};
use estela_de_ceniza::player::{
    build_mining_beam_mesh, build_pilot_mesh, ControlMode, PlayerState,
};
use estela_de_ceniza::render::types::{FrameUniforms, ModelUniforms, RtPrimitive};
use estela_de_ceniza::render::{DrawCmd, GpuMesh, Renderer, MAX_RT_PRIMITIVES};
use estela_de_ceniza::ships::designs::{build_ship_mesh, build_thruster_plume};
use estela_de_ceniza::ships::{ShipId, ShipInstance};
use estela_de_ceniza::ui::{draw_ui, HudMarker, MenuTab, UiInputSnapshot};
use estela_de_ceniza::world::{
    WorldData, CLOUD_BASE_Y, CLOUD_TOP_Y, ORBITAL_STATION_POS, SPACE_TRANSITION_END,
    SPACE_TRANSITION_START,
};
use glam::{Mat4, Quat, Vec3};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

// Force Windows 11 laptops with hybrid graphics (Optimus / PowerXpress) to run on the
// discrete NVIDIA GeForce RTX 3060 Laptop GPU instead of the integrated GPU.
#[cfg(target_os = "windows")]
#[no_mangle]
pub static NvOptimusEnablement: u32 = 0x0000_0001;

#[cfg(target_os = "windows")]
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

struct EngineState {
    window: Arc<Window>,
    renderer: Renderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,

    world: WorldData,
    ships: [ShipInstance; 5],
    player: PlayerState,

    // GPU meshes
    ship_meshes: [GpuMesh; 5],
    thruster_mesh: GpuMesh,
    terrain_mesh: GpuMesh,
    mega_mesh: GpuMesh,
    station_mesh: GpuMesh,
    radar_mesh: GpuMesh,
    asteroid_mesh: GpuMesh,
    crystal_mesh: GpuMesh,
    boost_ring_mesh: GpuMesh,
    pilot_mesh: GpuMesh,
    mining_beam_mesh: GpuMesh,

    // Frame & input state
    keys: HashSet<KeyCode>,
    mouse_left: bool,
    mouse_right: bool,
    mouse_delta: (f32, f32),
    cursor_locked: bool,

    // Camera state
    cam_pos: Vec3,
    cam_target: Vec3,
    cam_up: Vec3,
    cam_orbit_yaw: f32,
    cam_orbit_pitch: f32,
    close_cam: bool,
    prev_view_proj: Mat4,
    prev_jitter_ndc: (f32, f32),

    // UI state
    menu_open: bool,
    active_tab: MenuTab,
    show_perf_pill: bool,
    toast: Option<(String, f32)>,

    // Timing
    start_time: Instant,
    last_frame: Instant,
    fps_smooth: f32,
    prev_station_angle: f32,
    prev_radar_angle: f32,
}

impl EngineState {
    fn new(window: Arc<Window>) -> Result<Self, String> {
        let renderer = Renderer::new(window.clone())?;
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let world = WorldData::generate();
        let dev = &renderer.gpu.device;

        // Spawn all 5 detailed ships parked around Puerto Corona (Pads 1..5)
        let ships = [
            ShipInstance::new(
                ShipId::VencejoIV,
                world.pads[0].center + Vec3::Y * estela_de_ceniza::ships::ship_spec(ShipId::VencejoIV).pad_ground_offset,
                world.pads[0].spawn_yaw,
                1.0,
            ),
            ShipInstance::new(
                ShipId::GarzaBlanca,
                world.pads[1].center + Vec3::Y * estela_de_ceniza::ships::ship_spec(ShipId::GarzaBlanca).pad_ground_offset,
                world.pads[1].spawn_yaw,
                2.0,
            ),
            ShipInstance::new(
                ShipId::ZorroViejo,
                world.pads[2].center + Vec3::Y * estela_de_ceniza::ships::ship_spec(ShipId::ZorroViejo).pad_ground_offset,
                world.pads[2].spawn_yaw,
                3.0,
            ),
            ShipInstance::new(
                ShipId::MantisTartarus,
                world.pads[3].center + Vec3::Y * estela_de_ceniza::ships::ship_spec(ShipId::MantisTartarus).pad_ground_offset,
                world.pads[3].spawn_yaw,
                4.0,
            ),
            ShipInstance::new(
                ShipId::EspectroSolar,
                world.pads[4].center + Vec3::Y * estela_de_ceniza::ships::ship_spec(ShipId::EspectroSolar).pad_ground_offset,
                world.pads[4].spawn_yaw,
                5.0,
            ),
        ];

        let ship_meshes = [
            upload_builder(dev, "vencejo_iv", &build_ship_mesh(ShipId::VencejoIV)),
            upload_builder(dev, "garza_blanca", &build_ship_mesh(ShipId::GarzaBlanca)),
            upload_builder(dev, "zorro_viejo", &build_ship_mesh(ShipId::ZorroViejo)),
            upload_builder(dev, "mantis_tartarus", &build_ship_mesh(ShipId::MantisTartarus)),
            upload_builder(dev, "espectro_solar", &build_ship_mesh(ShipId::EspectroSolar)),
        ];

        let player_spawn = ships[0].position + ships[0].right() * 7.5;
        let player = PlayerState::new(Vec3::new(player_spawn.x, world.pads[0].center.y, player_spawn.z));
        let pilot_mesh = upload_builder(dev, "pilot", &build_pilot_mesh(player.equipped_mods));

        let thruster_mesh = upload_builder(dev, "thruster", &build_thruster_plume());
        let terrain_mesh = upload_builder(dev, "terrain", &world.terrain_mesh);
        let mega_mesh = upload_builder(dev, "megastructures", &world.megastructure_mesh);
        let station_mesh = upload_builder(dev, "orbital_station", &world.orbital_station_mesh);
        let radar_mesh = upload_builder(dev, "radar_spinner", &world.radar_tower_mesh);
        let asteroid_mesh = upload_builder(dev, "asteroid", &world.asteroid_mesh);
        let crystal_mesh = upload_builder(dev, "crystal", &world.crystal_mesh);
        let boost_ring_mesh = upload_builder(dev, "boost_ring", &world.boost_ring_mesh);
        let mining_beam_mesh = upload_builder(dev, "mining_beam", &build_mining_beam_mesh());

        let cam_pos = ships[0].position - ships[0].forward() * 24.0 + Vec3::Y * 9.0;
        let cam_target = ships[0].position + Vec3::Y * 1.5;

        let now = Instant::now();
        let mut st = Self {
            window,
            renderer,
            egui_ctx,
            egui_state,
            ship_meshes,
            thruster_mesh,
            terrain_mesh,
            mega_mesh,
            station_mesh,
            radar_mesh,
            asteroid_mesh,
            crystal_mesh,
            boost_ring_mesh,
            pilot_mesh,
            mining_beam_mesh,
            world,
            ships,
            player,
            keys: HashSet::new(),
            mouse_left: false,
            mouse_right: false,
            mouse_delta: (0.0, 0.0),
            cursor_locked: false,
            cam_pos,
            cam_target,
            cam_up: Vec3::Y,
            cam_orbit_yaw: 0.0,
            cam_orbit_pitch: 0.22,
            close_cam: false,
            prev_view_proj: Mat4::IDENTITY,
            prev_jitter_ndc: (0.0, 0.0),
            menu_open: false,
            active_tab: MenuTab::Inventario,
            show_perf_pill: true,
            toast: Some((
                "Motor listo • Pulsa W para despegar o [TAB] para Menú Minimalista".to_string(),
                5.0,
            )),
            start_time: now,
            last_frame: now,
            fps_smooth: 60.0,
            prev_station_angle: 0.0,
            prev_radar_angle: 0.0,
        };
        st.set_cursor_lock(true);
        Ok(st)
    }

    fn set_cursor_lock(&mut self, lock: bool) {
        self.cursor_locked = lock;
        if lock {
            let _ = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
            self.window.set_cursor_visible(false);
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>, secs: f32) {
        self.toast = Some((msg.into(), secs));
    }

    fn select_ship(&mut self, idx: usize) {
        if idx >= 5 {
            return;
        }
        self.player.active_ship_idx = idx;
        self.player.mode = ControlMode::Flight;
        let name = self.ships[idx].spec().name;
        self.show_toast(format!("Pilotando {name}"), 2.6);
    }

    fn toggle_embark(&mut self) {
        match self.player.mode {
            ControlMode::Flight => {
                let s = &mut self.ships[self.player.active_ship_idx];
                let ground_y = self
                    .world
                    .support_height(s.position.x, s.position.z, s.position.y);
                let dist_ground = s.position.y - ground_y;
                if dist_ground < 12.0 && s.velocity.length() < 42.0 {
                    s.landed = true;
                    s.velocity = Vec3::ZERO;
                    s.throttle = 0.0;
                    s.position.y = ground_y + s.spec().pad_ground_offset;
                    // Level ship gently on landing pad / terrain
                    let fwd = s.forward();
                    let flat_yaw = (-fwd.x).atan2(-fwd.z);
                    s.rotation = Quat::from_rotation_y(flat_yaw);
                    let exit_p = s.position + s.right() * 6.5;
                    self.player.foot_pos = Vec3::new(
                        exit_p.x,
                        self.world.support_height(exit_p.x, exit_p.z, s.position.y),
                        exit_p.z,
                    );
                    self.player.prev_foot_pos = self.player.foot_pos;
                    self.player.foot_yaw = flat_yaw;
                    self.player.foot_vel = Vec3::ZERO;
                    self.player.mode = ControlMode::OnFoot;
                    self.show_toast("A pie • Acércate a otra nave y pulsa [E] para abordar", 3.0);
                } else {
                    self.show_toast("Acércate al suelo o a un Pad y reduce velocidad para bajar", 2.4);
                }
            }
            ControlMode::OnFoot => {
                let mut nearest: Option<(usize, f32)> = None;
                for (i, s) in self.ships.iter().enumerate() {
                    let d = s.position.distance(self.player.foot_pos);
                    if d < 16.0 && nearest.map(|(_, bd)| d < bd).unwrap_or(true) {
                        nearest = Some((i, d));
                    }
                }
                if let Some((i, _)) = nearest {
                    self.select_ship(i);
                } else {
                    self.show_toast("No hay ninguna nave cerca (pulsa [1-5] para enlace rápido)", 2.2);
                }
            }
        }
    }

    fn update_and_render(&mut self) {
        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f32().clamp(0.0005, 0.05);
        self.last_frame = now;
        let elapsed = (now - self.start_time).as_secs_f32();
        let inst_fps = 1.0 / raw_dt;
        self.fps_smooth = self.fps_smooth * 0.92 + inst_fps * 0.08;

        if let Some((_, ref mut timer)) = self.toast {
            *timer -= raw_dt;
            if *timer <= 0.0 {
                self.toast = None;
            }
        }

        // Snapshot previous transforms for TSR/DLSS motion vectors
        self.prev_station_angle = self.world.station_angle;
        self.prev_radar_angle = self.world.radar_angle;
        for s in &mut self.ships {
            s.snapshot_prev();
        }
        self.player.prev_foot_pos = self.player.foot_pos;

        self.world.update(raw_dt);
        self.update_gameplay(raw_dt);

        // Compute context hint
        let context_hint = self.compute_context_hint();

        // Build view / projection matrices with 16-phase Halton(2,3) jitter
        let (int_w, int_h) = self.renderer.internal_size();
        let (disp_w, disp_h) = self.renderer.display_size();
        let aspect = (disp_w.max(1) as f32) / (disp_h.max(1) as f32);
        let active_ship = &self.ships[self.player.active_ship_idx];
        let boost_warp = if self.player.mode == ControlMode::Flight && active_ship.boosting {
            smoothstep(120.0, active_ship.spec().boost_speed, active_ship.velocity.length())
        } else {
            0.0
        };
        let fov = (64.0 + boost_warp * 16.0).to_radians();
        let near = 0.4;
        let far = 24000.0;

        let proj_unjittered = perspective_rh(fov, aspect, near, far);
        let jitter_px = halton_jitter_px(self.renderer.frame_index);
        let jitter_ndc = jitter_px_to_ndc(jitter_px.0, jitter_px.1, int_w, int_h);
        let proj = apply_jitter(proj_unjittered, jitter_ndc.0, jitter_ndc.1);
        let view = look_at_rh(self.cam_pos, self.cam_target, self.cam_up);
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        // Collect minimalist in-world HUD markers for ships & resource crystals
        let markers = self.build_hud_markers(view_proj, disp_w as f32, disp_h as f32);

        // Assemble RT primitives (static megastructures + all 5 dynamic ships)
        let mut rt_prims: Vec<RtPrimitive> = Vec::with_capacity(MAX_RT_PRIMITIVES);
        for p in &self.world.static_rt_prims {
            if rt_prims.len() < MAX_RT_PRIMITIVES {
                rt_prims.push(*p);
            }
        }
        for s in &self.ships {
            if rt_prims.len() < MAX_RT_PRIMITIVES {
                rt_prims.push(s.to_rt_primitive());
            }
        }

        // Assemble DrawCmd list
        let mut draws: Vec<DrawCmd<'_>> = Vec::with_capacity(240);

        // Terrain
        draws.push(DrawCmd {
            mesh: &self.terrain_mesh,
            model: ModelUniforms {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                prev_model: Mat4::IDENTITY.to_cols_array_2d(),
                emissive_override: [0.0; 4],
                material_params: [0.0, 0.0, 800.0, 0.0],
            },
            additive_vfx: false,
        });

        // Puerto Corona + Fosa del Coloso + Agujas de Sámara
        draws.push(DrawCmd {
            mesh: &self.mega_mesh,
            model: ModelUniforms {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                prev_model: Mat4::IDENTITY.to_cols_array_2d(),
                emissive_override: [0.0; 4],
                material_params: [2.2, 0.25, 901.0, 0.0],
            },
            additive_vfx: false,
        });

        // Rotating radar tower on top of Puerto Corona
        let radar_m = Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.world.radar_angle),
            Vec3::new(0.0, 495.0, 0.0),
        );
        let prev_radar_m = Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.prev_radar_angle),
            Vec3::new(0.0, 495.0, 0.0),
        );
        draws.push(DrawCmd {
            mesh: &self.radar_mesh,
            model: ModelUniforms {
                model: radar_m.to_cols_array_2d(),
                prev_model: prev_radar_m.to_cols_array_2d(),
                emissive_override: [0.0; 4],
                material_params: [2.0, 0.2, 902.0, 0.0],
            },
            additive_vfx: false,
        });

        // Rotating orbital station (Estación Anular)
        let st_m = Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.world.station_angle),
            ORBITAL_STATION_POS,
        );
        let prev_st_m = Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.prev_station_angle),
            ORBITAL_STATION_POS,
        );
        draws.push(DrawCmd {
            mesh: &self.station_mesh,
            model: ModelUniforms {
                model: st_m.to_cols_array_2d(),
                prev_model: prev_st_m.to_cols_array_2d(),
                emissive_override: [0.0; 4],
                material_params: [3.0, 0.15, 900.0, 0.0],
            },
            additive_vfx: false,
        });

        // All 5 Detailed Ships + dynamic thruster plasma cones
        for (i, s) in self.ships.iter().enumerate() {
            let mm = s.model_matrix();
            let pmm = s.prev_model_matrix();
            draws.push(DrawCmd {
                mesh: &self.ship_meshes[i],
                model: ModelUniforms {
                    model: mm.to_cols_array_2d(),
                    prev_model: pmm.to_cols_array_2d(),
                    emissive_override: [0.0; 4],
                    material_params: [3.5, 0.35, s.rt_object_id, 0.0],
                },
                additive_vfx: false,
            });

            // Thruster flames scaled by active throttle/boost
            let flame_pow = if i == self.player.active_ship_idx && !s.landed {
                (0.28 + s.throttle.max(0.0) * 0.9 + if s.boosting { 1.45 } else { 0.0 }).clamp(0.2, 2.8)
            } else if !s.landed {
                0.45
            } else {
                0.0
            };
            if flame_pow > 0.05 {
                let spec = s.spec();
                for off in spec.thruster_offsets {
                    let local_m = Mat4::from_scale_rotation_translation(
                        Vec3::new(
                            spec.thruster_scale * 0.72,
                            spec.thruster_scale * 0.72,
                            flame_pow * spec.thruster_scale,
                        ),
                        Quat::IDENTITY,
                        Vec3::from_array(*off),
                    );
                    let fm = mm * local_m;
                    draws.push(DrawCmd {
                        mesh: &self.thruster_mesh,
                        model: ModelUniforms {
                            model: fm.to_cols_array_2d(),
                            prev_model: fm.to_cols_array_2d(),
                            emissive_override: [
                                spec.thruster_color[0],
                                spec.thruster_color[1],
                                spec.thruster_color[2],
                                3.8 + flame_pow * 1.4,
                            ],
                            material_params: [0.0, 0.0, 0.0, 1.0],
                        },
                        additive_vfx: true,
                    });
                }
            }
        }

        // Articulated Pilot mesh when walking on foot
        if self.player.mode == ControlMode::OnFoot {
            let pm = Mat4::from_rotation_translation(
                Quat::from_rotation_y(self.player.foot_yaw),
                self.player.foot_pos,
            );
            let ppm = Mat4::from_rotation_translation(
                Quat::from_rotation_y(self.player.foot_yaw),
                self.player.prev_foot_pos,
            );
            draws.push(DrawCmd {
                mesh: &self.pilot_mesh,
                model: ModelUniforms {
                    model: pm.to_cols_array_2d(),
                    prev_model: ppm.to_cols_array_2d(),
                    emissive_override: [0.0; 4],
                    material_params: [1.0, 0.1, 777.0, 0.0],
                },
                additive_vfx: false,
            });
        }

        // Active Mining / Salvage Laser Beam
        if self.player.mining_active {
            if let Some(target) = self.player.mining_target {
                let origin = match self.player.mode {
                    ControlMode::Flight => {
                        let s = &self.ships[self.player.active_ship_idx];
                        s.position + s.forward() * 5.5 - s.up() * 0.6
                    }
                    ControlMode::OnFoot => self.player.foot_pos + Vec3::Y * 1.3,
                };
                let delta = target - origin;
                let len = delta.length();
                if len > 0.5 {
                    let dir = delta / len;
                    let q = Quat::from_rotation_arc(Vec3::Z, dir);
                    let bm = Mat4::from_scale_rotation_translation(Vec3::new(0.85, 0.85, len), q, origin);
                    draws.push(DrawCmd {
                        mesh: &self.mining_beam_mesh,
                        model: ModelUniforms {
                            model: bm.to_cols_array_2d(),
                            prev_model: bm.to_cols_array_2d(),
                            emissive_override: [
                                self.player.mining_target_color[0],
                                self.player.mining_target_color[1],
                                self.player.mining_target_color[2],
                                6.5,
                            ],
                            material_params: [0.0, 0.0, 0.0, 1.0],
                        },
                        additive_vfx: true,
                    });
                }
            }
        }

        // Golden Boost Rings (Agujas de Sámara & Orbital Ascent Chain)
        for ring in &self.world.boost_rings {
            let rot = Quat::from_rotation_arc(Vec3::Y, ring.normal.normalize_or_zero());
            let rm = Mat4::from_scale_rotation_translation(Vec3::splat(ring.radius), rot, ring.center);
            let boost_glow = if ring.cooldown > 0.0 { 1.2 } else { 3.6 };
            draws.push(DrawCmd {
                mesh: &self.boost_ring_mesh,
                model: ModelUniforms {
                    model: rm.to_cols_array_2d(),
                    prev_model: rm.to_cols_array_2d(),
                    emissive_override: [1.0, 0.78, 0.24, boost_glow],
                    material_params: [0.0, 0.0, 0.0, 1.0],
                },
                additive_vfx: true,
            });
        }

        // Orbital Asteroids (only draw within range to keep draw calls lean & fast)
        for ast in &self.world.asteroids {
            if ast.position.distance_squared(self.cam_pos) > 7500.0 * 7500.0 {
                continue;
            }
            let am = Mat4::from_scale_rotation_translation(
                Vec3::splat(ast.scale),
                ast.rotation,
                ast.position,
            );
            draws.push(DrawCmd {
                mesh: &self.asteroid_mesh,
                model: ModelUniforms {
                    model: am.to_cols_array_2d(),
                    prev_model: am.to_cols_array_2d(),
                    emissive_override: [0.0; 4],
                    material_params: [1.5, 0.4, 950.0, 0.0],
                },
                additive_vfx: false,
            });
        }

        // Glowing Harvestable Resource Crystals
        for node in &self.world.resources {
            if node.amount <= 0.0 {
                continue;
            }
            let bob = (elapsed * 1.8 + node.id as f32).sin() * 0.9;
            let spin = Quat::from_rotation_y(elapsed * 0.8 + node.id as f32);
            let nm = Mat4::from_scale_rotation_translation(
                Vec3::splat(node.radius * 0.75 * (0.4 + 0.6 * node.amount / node.max_amount)),
                spin,
                node.position + Vec3::Y * bob,
            );
            let c = node.kind.color_rgb();
            draws.push(DrawCmd {
                mesh: &self.crystal_mesh,
                model: ModelUniforms {
                    model: nm.to_cols_array_2d(),
                    prev_model: nm.to_cols_array_2d(),
                    emissive_override: [c[0], c[1], c[2], 3.2],
                    material_params: [0.0, 0.0, 0.0, 1.0],
                },
                additive_vfx: true,
            });
        }

        // Build FrameUniforms
        let space_blend = smoothstep(SPACE_TRANSITION_START, SPACE_TRANSITION_END, self.cam_pos.y);
        let sun_dir = Vec3::new(0.62, 0.34, -0.71).normalize();
        let exposure = if self.player.equipped_mods[0] == 2 {
            1.14
        } else {
            1.0
        };
        let frame_u = FrameUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: self.prev_view_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            view: view.to_cols_array_2d(),
            camera_pos_time: [self.cam_pos.x, self.cam_pos.y, self.cam_pos.z, elapsed],
            sun_dir_radius: [sun_dir.x, sun_dir.y, sun_dir.z, 0.025],
            resolution: [int_w as f32, int_h as f32, disp_w as f32, disp_h as f32],
            jitter: [
                jitter_ndc.0,
                jitter_ndc.1,
                self.prev_jitter_ndc.0,
                self.prev_jitter_ndc.1,
            ],
            rt_params: [
                self.renderer.rt_quality as u32 as f32,
                rt_prims.len() as f32,
                self.renderer.frame_index as f32,
                exposure,
            ],
            atmosphere: [CLOUD_BASE_Y, CLOUD_TOP_Y, space_blend, 0.0],
            sky_tint: [0.12, 0.36, 0.48, 0.26],
            post_params: [near, far, self.renderer.upscale_mode.sharpen(), boost_warp],
        };

        // Run minimalist egui pass
        let raw_input = self.egui_state.take_egui_input(&self.window);
        let mut ui_actions = Default::default();
        let egui_output = self.egui_ctx.run_ui(raw_input, |ctx| {
            ui_actions = draw_ui(
                ctx,
                UiInputSnapshot {
                    menu_open: self.menu_open,
                    active_tab: &mut self.active_tab,
                    show_perf_pill: self.show_perf_pill,
                    fps: self.fps_smooth,
                    gpu_name: &self.renderer.gpu.adapter_name,
                    backend_name: &self.renderer.gpu.backend_name,
                    dlss_status: self.renderer.dlss.status.short_label(),
                    internal_res: (int_w, int_h),
                    display_res: (disp_w, disp_h),
                    vsync: self.renderer.gpu.vsync,
                    rt_quality: self.renderer.rt_quality,
                    upscale_mode: self.renderer.upscale_mode,
                    player: &mut self.player,
                    ships: &mut self.ships,
                    context_hint: context_hint.as_deref(),
                    markers: &markers,
                    toast: self.toast.as_ref().map(|(s, _)| s.as_str()),
                },
            );
        });
        self.egui_state
            .handle_platform_output(&self.window, egui_output.platform_output.clone());

        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [disp_w, disp_h],
            pixels_per_point: self.window.scale_factor() as f32,
        };

        let _ = self.renderer.render_frame(
            &frame_u,
            &rt_prims,
            &draws,
            jitter_px,
            boost_warp,
            elapsed,
            &self.egui_ctx,
            egui_output,
            screen_desc,
        );
        drop(draws);

        // Apply UI actions safely for the next frame
        if let Some(i) = ui_actions.select_ship {
            self.select_ship(i);
        }
        if let Some(q) = ui_actions.set_rt {
            self.renderer.rt_quality = q;
            self.show_toast(format!("Ray Tracing: {}", q.label()), 2.0);
        }
        if let Some(m) = ui_actions.set_upscale {
            self.renderer.set_upscale_mode(m);
            self.show_toast(format!("DLSS/TSR: {}", m.label()), 2.0);
        }
        if ui_actions.toggle_vsync {
            self.renderer.gpu.toggle_vsync();
        }
        if ui_actions.rebuild_pilot_mesh {
            self.pilot_mesh = upload_builder(
                &self.renderer.gpu.device,
                "pilot",
                &build_pilot_mesh(self.player.equipped_mods),
            );
            self.show_toast("Implantes corporales actualizados", 2.0);
        }
        if ui_actions.refuel_active {
            let s = &mut self.ships[self.player.active_ship_idx];
            s.fuel = s.spec().max_fuel;
            self.show_toast("Combustible al 100%", 1.8);
        }
        if ui_actions.repair_active {
            let s = &mut self.ships[self.player.active_ship_idx];
            s.hull = s.spec().max_hull;
            self.show_toast("Casco reparado al 100%", 1.8);
        }
        if ui_actions.teleport_orbit {
            let s = &mut self.ships[self.player.active_ship_idx];
            s.position = ORBITAL_STATION_POS + Vec3::new(0.0, 95.0, 390.0);
            s.prev_position = s.position;
            s.velocity = Vec3::ZERO;
            s.landed = false;
            self.player.mode = ControlMode::Flight;
            self.show_toast("Órbita • Estación Anular", 2.5);
        }
        if ui_actions.teleport_port {
            let idx = self.player.active_ship_idx;
            let s = &mut self.ships[idx];
            let pad = &self.world.pads[idx];
            s.position = pad.center + Vec3::Y * s.spec().pad_ground_offset;
            s.prev_position = s.position;
            s.rotation = Quat::from_rotation_y(pad.spawn_yaw);
            s.velocity = Vec3::ZERO;
            s.landed = true;
            self.player.mode = ControlMode::Flight;
            self.show_toast(format!("Puerto Corona • {}", pad.label), 2.5);
        }
        if ui_actions.close_menu {
            self.menu_open = false;
            self.set_cursor_lock(true);
        }

        self.prev_view_proj = view_proj;
        self.prev_jitter_ndc = jitter_ndc;
        self.mouse_delta = (0.0, 0.0);
    }

    fn update_gameplay(&mut self, dt: f32) {
        if self.menu_open {
            self.player.mining_active = false;
            self.player.mining_target = None;
            return;
        }

        let turn_mult = self.player.flight_turn_mult();
        let speed_mult = self.player.flight_speed_mult();
        let regen_mult = self.player.boost_regen_mult();
        let mining_mult = self.player.mining_power_mult();
        let pickup_r = self.player.pickup_radius();
        let extra_cargo = self.player.extra_cargo_capacity();

        let (mdx, mdy) = if self.cursor_locked {
            self.mouse_delta
        } else {
            (0.0, 0.0)
        };

        let w_key = self.keys.contains(&KeyCode::KeyW);
        let s_key = self.keys.contains(&KeyCode::KeyS);
        let a_key = self.keys.contains(&KeyCode::KeyA);
        let d_key = self.keys.contains(&KeyCode::KeyD);
        let up_key = self.keys.contains(&KeyCode::ArrowUp);
        let dn_key = self.keys.contains(&KeyCode::ArrowDown);
        let lt_key = self.keys.contains(&KeyCode::ArrowLeft);
        let rt_key = self.keys.contains(&KeyCode::ArrowRight);
        let space = self.keys.contains(&KeyCode::Space);
        let ctrl = self.keys.contains(&KeyCode::ControlLeft) || self.keys.contains(&KeyCode::ControlRight);
        let shift = self.keys.contains(&KeyCode::ShiftLeft) || self.keys.contains(&KeyCode::ShiftRight);
        let f_key = self.keys.contains(&KeyCode::KeyF);

        match self.player.mode {
            ControlMode::Flight => {
                let idx = self.player.active_ship_idx;
                let ship = &mut self.ships[idx];
                let spec = ship.spec();

                // Orbit free-look when holding Right Mouse / Alt
                let free_orbit = self.mouse_right || self.keys.contains(&KeyCode::AltLeft);
                if free_orbit {
                    self.cam_orbit_yaw -= mdx * 0.004;
                    self.cam_orbit_pitch = (self.cam_orbit_pitch + mdy * 0.003).clamp(-0.6, 1.1);
                } else {
                    self.cam_orbit_yaw *= (1.0 - dt * 5.0).max(0.0);
                    self.cam_orbit_pitch += (0.20 - self.cam_orbit_pitch) * (dt * 4.0).min(1.0);
                    // Ship pitch, yaw & roll steering
                    let yaw_in = -mdx * 0.0022
                        + (if lt_key { 1.0 } else { 0.0 } - if rt_key { 1.0 } else { 0.0 }) * 1.1;
                    let pitch_in = -mdy * 0.0022
                        + (if dn_key { 1.0 } else { 0.0 } - if up_key { 1.0 } else { 0.0 }) * 1.0;
                    let roll_in = if a_key { 1.0 } else { 0.0 } - if d_key { 1.0 } else { 0.0 };

                    if !ship.landed {
                        let tr = spec.turn_rate * turn_mult;
                        let dq_yaw = Quat::from_rotation_y(yaw_in * tr * dt * 1.5);
                        let dq_pitch = Quat::from_rotation_x(pitch_in * tr * dt * 1.4);
                        let dq_roll = Quat::from_rotation_z(roll_in * tr * dt * 1.35);
                        ship.rotation = (dq_yaw * ship.rotation * dq_pitch * dq_roll).normalize();
                    }
                }

                // Throttle & vertical VTOL lift
                let thr_cmd = if w_key { 1.0 } else { 0.0 } - if s_key { 1.0 } else { 0.0 };
                let vert_cmd = if space { 1.0 } else { 0.0 } - if ctrl { 1.0 } else { 0.0 };

                if ship.landed && (w_key || space || shift) {
                    ship.landed = false;
                    ship.velocity += Vec3::Y * 18.0;
                }

                if !ship.landed {
                    ship.throttle = (ship.throttle + thr_cmd * dt * 1.45).clamp(-0.35, 1.0);
                    if thr_cmd == 0.0 && !shift {
                        ship.throttle *= (1.0 - dt * 0.85).max(0.0);
                    }

                    let wants_boost = shift && ship.boost_energy > 0.04 && ship.fuel > 0.1;
                    ship.boosting = wants_boost;
                    let space_blend = smoothstep(SPACE_TRANSITION_START, SPACE_TRANSITION_END, ship.position.y);

                    if wants_boost {
                        ship.boost_energy = (ship.boost_energy - dt * 0.24).max(0.0);
                        let fuel_drain = if self.player.equipped_mods[1] == 2 { 1.35 } else { 1.8 };
                        ship.fuel = (ship.fuel - dt * fuel_drain).max(0.0);
                    } else {
                        ship.boost_energy = (ship.boost_energy + dt * 0.20 * regen_mult).min(1.0);
                    }

                    let max_spd = (if wants_boost {
                        spec.boost_speed
                    } else {
                        spec.max_speed
                    }) * speed_mult;

                    let thrust_dir = ship.forward() * if wants_boost { 1.4 } else { ship.throttle };
                    let target_vel = thrust_dir * max_spd + ship.up() * (vert_cmd * 58.0);
                    let resp = (spec.accel / max_spd.max(1.0)) * 2.1;
                    ship.velocity += (target_vel - ship.velocity) * (resp * dt).min(1.0);

                    // Gentle atmospheric glide & cloud-sea buoy lift
                    if space_blend < 0.9 {
                        let gentle_drag = (1.0 - dt * 0.22 * (1.0 - space_blend)).max(0.0);
                        ship.velocity *= gentle_drag;
                    }
                    ship.position += ship.velocity * dt;

                    // Soft terrain / pad floor collision (no punishing crash explosion in sandbox)
                    let floor_y = self
                        .world
                        .support_height(ship.position.x, ship.position.z, ship.position.y)
                        + spec.pad_ground_offset;
                    if ship.position.y < floor_y {
                        ship.position.y = floor_y;
                        if ship.velocity.y < 0.0 {
                            ship.velocity.y = 0.0;
                        }
                    }

                    // Keep within 10km radius basin / 4km ceiling
                    let r_xz = Vec3::new(ship.position.x, 0.0, ship.position.z).length();
                    if r_xz > 5600.0 {
                        let back = -Vec3::new(ship.position.x, 0.0, ship.position.z).normalize();
                        ship.velocity += back * 40.0 * dt;
                    }
                    ship.position.y = ship.position.y.min(3650.0);

                    // Golden boost ring pass-through check
                    for ring in &mut self.world.boost_rings {
                        if ring.cooldown <= 0.0 && ship.position.distance(ring.center) < ring.radius {
                            ring.cooldown = 3.0;
                            ship.boost_energy = 1.0;
                            ship.fuel = (ship.fuel + 18.0).min(spec.max_fuel);
                            ship.velocity += ship.forward() * 95.0;
                            self.toast = Some(("✦ Anillo de impulso: Energía 100%".to_string(), 2.0));
                        }
                    }
                }

                // Snapshot ship transform & mining stats before mutably borrowing self
                let origin = ship.position;
                let fwd = ship.forward();
                let ship_rot = ship.rotation;
                let ship_up = ship.up();
                let ship_boosting = ship.boosting;
                let max_cap = spec.cargo_capacity + extra_cargo;
                let mining_pwr = spec.mining_mult * mining_mult;
                self.update_mining(self.mouse_left || f_key, origin, fwd, pickup_r, mining_pwr, max_cap, dt);

                // Smooth chase camera (with toggleable close/cinematic offset via C)
                let dist_back = if self.close_cam { 16.5 } else { 25.5 } + if ship_boosting { 5.0 } else { 0.0 };
                let height_up = if self.close_cam { 5.2 } else { 8.4 };
                let orbit_q = Quat::from_euler(glam::EulerRot::YXZ, self.cam_orbit_yaw, self.cam_orbit_pitch, 0.0);
                let local_cam = orbit_q * Vec3::new(0.0, height_up, dist_back);
                let desired_pos = origin + ship_rot * local_cam;
                let desired_tgt = origin + fwd * 14.0 + ship_up * 1.4;
                let blend = (dt * 7.5).min(1.0);
                self.cam_pos = self.cam_pos.lerp(desired_pos, blend);
                self.cam_target = self.cam_target.lerp(desired_tgt, blend);
                let up_blend = (dt * 4.5).min(1.0);
                self.cam_up = self.cam_up.lerp(ship_up.lerp(Vec3::Y, 0.45).normalize(), up_blend).normalize();
            }

            ControlMode::OnFoot => {
                self.player.foot_yaw -= mdx * 0.003;
                self.cam_orbit_pitch = (self.cam_orbit_pitch + mdy * 0.0025).clamp(-0.45, 0.95);
                let rot_y = Quat::from_rotation_y(self.player.foot_yaw);
                let fwd = rot_y * Vec3::NEG_Z;
                let right = rot_y * Vec3::X;
                let mut move_dir = Vec3::ZERO;
                if w_key {
                    move_dir += fwd;
                }
                if s_key {
                    move_dir -= fwd;
                }
                if d_key {
                    move_dir += right;
                }
                if a_key {
                    move_dir -= right;
                }
                if move_dir.length_squared() > 0.0 {
                    move_dir = move_dir.normalize();
                }
                let spd = self.player.on_foot_speed() * if shift { 1.45 } else { 1.0 };
                self.player.foot_vel.x = move_dir.x * spd;
                self.player.foot_vel.z = move_dir.z * spd;

                if space {
                    if self.player.grounded {
                        let jump = if self.player.equipped_mods[3] >= 1 { 14.5 } else { 8.5 };
                        self.player.foot_vel.y = jump;
                        self.player.grounded = false;
                    } else if self.player.has_jetpack_boots() {
                        self.player.foot_vel.y = (self.player.foot_vel.y + 38.0 * dt).min(18.0);
                    }
                }
                self.player.foot_vel.y -= 22.0 * dt;
                self.player.foot_pos += self.player.foot_vel * dt;

                let support_y = self.world.support_height(
                    self.player.foot_pos.x,
                    self.player.foot_pos.z,
                    self.player.foot_pos.y + 2.0,
                );
                if self.player.foot_pos.y <= support_y {
                    self.player.foot_pos.y = support_y;
                    self.player.foot_vel.y = 0.0;
                    self.player.grounded = true;
                }

                let max_cap = self.ships[self.player.active_ship_idx].spec().cargo_capacity + extra_cargo;
                self.update_mining(
                    self.mouse_left || f_key,
                    self.player.foot_pos + Vec3::Y * 1.4,
                    fwd,
                    pickup_r * 0.45,
                    mining_mult,
                    max_cap,
                    dt,
                );

                let cam_back = Vec3::new(0.0, 2.8 + self.cam_orbit_pitch * 4.0, 7.2);
                let desired_pos = self.player.foot_pos + rot_y * cam_back;
                let desired_tgt = self.player.foot_pos + Vec3::Y * 1.6 + fwd * 4.0;
                self.cam_pos = self.cam_pos.lerp(desired_pos, (dt * 9.0).min(1.0));
                self.cam_target = self.cam_target.lerp(desired_tgt, (dt * 11.0).min(1.0));
                self.cam_up = self.cam_up.lerp(Vec3::Y, (dt * 6.0).min(1.0)).normalize();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_mining(
        &mut self,
        active: bool,
        origin: Vec3,
        fwd: Vec3,
        range: f32,
        power: f32,
        max_cap: u32,
        dt: f32,
    ) {
        self.player.mining_active = false;
        self.player.mining_target = None;
        if !active {
            return;
        }
        let mut best: Option<(usize, f32)> = None;
        for (i, node) in self.world.resources.iter().enumerate() {
            if node.amount <= 0.0 {
                continue;
            }
            let to = node.position - origin;
            let d = to.length();
            if d < range && d > 1.0 && (to / d).dot(fwd) > 0.72 {
                if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((i, d));
                }
            }
        }
        if let Some((idx, _)) = best {
            let node = &mut self.world.resources[idx];
            self.player.mining_active = true;
            self.player.mining_target = Some(node.position);
            self.player.mining_target_color = node.kind.color_rgb();
            let before = node.amount.ceil() as u32;
            node.amount -= dt * 2.2 * power;
            let after = node.amount.max(0.0).ceil() as u32;
            if after < before {
                let added = self.player.add_resource(node.kind, before - after, max_cap);
                if added > 0 {
                    self.toast = Some((
                        format!("+{} {}", added, node.kind.name()),
                        1.8,
                    ));
                } else {
                    self.toast = Some(("Bodega llena • Abre [TAB] Inventario".to_string(), 1.8));
                }
            }
            if node.amount <= 0.0 {
                node.amount = 0.0;
                node.respawn_timer = 45.0;
            }
        }
    }

    fn compute_context_hint(&self) -> Option<String> {
        match self.player.mode {
            ControlMode::OnFoot => {
                for s in &self.ships {
                    if s.position.distance(self.player.foot_pos) < 16.0 {
                        return Some(format!("[E] Abordar {}", s.spec().name));
                    }
                }
                None
            }
            ControlMode::Flight => {
                let s = &self.ships[self.player.active_ship_idx];
                let range = self.player.pickup_radius();
                for n in &self.world.resources {
                    if n.amount > 0.0 && n.position.distance(s.position) < range {
                        let to = (n.position - s.position).normalize_or_zero();
                        if to.dot(s.forward()) > 0.78 {
                            return Some(format!("[Click Izq / F] Extraer {}", n.kind.name()));
                        }
                    }
                }
                let ground_y = self
                    .world
                    .support_height(s.position.x, s.position.z, s.position.y);
                if s.position.y - ground_y < 10.0 && s.velocity.length() < 35.0 {
                    return Some("[E] Bajar de la nave  •  [W/Espacio] Despegar".to_string());
                }
                None
            }
        }
    }

    fn build_hud_markers(&self, view_proj: Mat4, disp_w: f32, disp_h: f32) -> Vec<HudMarker> {
        let mut out = Vec::new();
        let proj_pt = |p: Vec3| -> Option<[f32; 2]> {
            let clip = view_proj * p.extend(1.0);
            if clip.w <= 0.1 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            if ndc.x.abs() > 0.96 || ndc.y.abs() > 0.96 {
                return None;
            }
            Some([(ndc.x * 0.5 + 0.5) * disp_w, (0.5 - ndc.y * 0.5) * disp_h])
        };

        let origin = match self.player.mode {
            ControlMode::Flight => self.ships[self.player.active_ship_idx].position,
            ControlMode::OnFoot => self.player.foot_pos,
        };

        // Mark other parked ships
        for (i, s) in self.ships.iter().enumerate() {
            if i == self.player.active_ship_idx && self.player.mode == ControlMode::Flight {
                continue;
            }
            if let Some(sp) = proj_pt(s.position + Vec3::Y * 4.5) {
                out.push(HudMarker {
                    screen_pos: sp,
                    label: s.spec().name.to_string(),
                    distance_m: s.position.distance(origin),
                    color: [0.55, 0.88, 1.0],
                    is_ship: true,
                });
            }
        }

        // Mark Estación Anular in orbit
        if let Some(sp) = proj_pt(ORBITAL_STATION_POS) {
            let d = ORBITAL_STATION_POS.distance(origin);
            if d > 280.0 {
                out.push(HudMarker {
                    screen_pos: sp,
                    label: "Estación Anular".to_string(),
                    distance_m: d,
                    color: [1.0, 0.82, 0.36],
                    is_ship: true,
                });
            }
        }

        // Mark nearby resource crystals (up to 10 closest)
        let max_scan = if self.player.equipped_mods[0] == 2 {
            1650.0
        } else {
            950.0
        };
        let mut count = 0;
        for n in &self.world.resources {
            if n.amount <= 0.0 || count >= 10 {
                continue;
            }
            let d = n.position.distance(origin);
            if d < max_scan && d > 12.0 {
                if let Some(sp) = proj_pt(n.position) {
                    out.push(HudMarker {
                        screen_pos: sp,
                        label: n.kind.short_name().to_string(),
                        distance_m: d,
                        color: n.kind.color_rgb(),
                        is_ship: false,
                    });
                    count += 1;
                }
            }
        }

        out
    }
}

fn upload_builder(
    device: &wgpu::Device,
    label: &str,
    b: &estela_de_ceniza::ships::mesh_builder::MeshBuilder,
) -> GpuMesh {
    GpuMesh::upload(device, label, &b.vertices, &b.indices)
}

#[derive(Default)]
struct App {
    state: Option<EngineState>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Estela de Ceniza — Motor Open-World (RTX / Vulkan / TSR-DLSS)")
            .with_inner_size(LogicalSize::new(1440.0, 810.0));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("No se pudo crear la ventana principal"),
        );
        match EngineState::new(window) {
            Ok(state) => self.state = Some(state),
            Err(err) => {
                log::error!("Error iniciando motor: {err}");
                event_loop.exit();
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let (Some(st), DeviceEvent::MouseMotion { delta: (dx, dy) }) =
            (self.state.as_mut(), event)
        {
            if st.cursor_locked && !st.menu_open {
                st.mouse_delta.0 += dx as f32;
                st.mouse_delta.1 += dy as f32;
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(st) = self.state.as_mut() else {
            return;
        };

        let resp = st.egui_state.on_window_event(&st.window, &event);
        if resp.consumed && st.menu_open {
            if !matches!(event, WindowEvent::RedrawRequested | WindowEvent::Resized(_)) {
                return;
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                st.renderer.resize(new_size.width, new_size.height);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => {
                        st.mouse_left = pressed;
                        if pressed && !st.menu_open && !st.cursor_locked {
                            st.set_cursor_lock(true);
                        }
                    }
                    MouseButton::Right => st.mouse_right = pressed,
                    _ => {}
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    if pressed {
                        st.keys.insert(code);
                    } else {
                        st.keys.remove(&code);
                    }
                    if pressed && !event.repeat {
                        match code {
                            KeyCode::Tab => {
                                st.menu_open = !st.menu_open;
                                st.set_cursor_lock(!st.menu_open);
                            }
                            KeyCode::Escape => {
                                if st.menu_open {
                                    st.menu_open = false;
                                    st.set_cursor_lock(true);
                                } else {
                                    st.set_cursor_lock(!st.cursor_locked);
                                }
                            }
                            KeyCode::KeyE if !st.menu_open => st.toggle_embark(),
                            KeyCode::KeyC if !st.menu_open => {
                                st.close_cam = !st.close_cam;
                            }
                            KeyCode::F1 => st.show_perf_pill = !st.show_perf_pill,
                            KeyCode::F2 => {
                                let next = st.renderer.rt_quality.cycle();
                                st.renderer.rt_quality = next;
                                st.show_toast(format!("Ray Tracing: {}", next.label()), 2.0);
                            }
                            KeyCode::F3 => {
                                let next = st.renderer.upscale_mode.cycle();
                                st.renderer.set_upscale_mode(next);
                                st.show_toast(format!("DLSS/TSR: {}", next.label()), 2.0);
                            }
                            KeyCode::Digit1 => st.select_ship(0),
                            KeyCode::Digit2 => st.select_ship(1),
                            KeyCode::Digit3 => st.select_ship(2),
                            KeyCode::Digit4 => st.select_ship(3),
                            KeyCode::Digit5 => st.select_ship(4),
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                st.update_and_render();
                st.window.request_redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let event_loop = EventLoop::new().expect("No se pudo iniciar EventLoop");
    let mut app = App::default();
    let _ = event_loop.run_app(&mut app);
}

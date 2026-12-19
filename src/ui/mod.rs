//! Minimalist frosted-glass UI (Inventory, 4 Skills, 4-slot Body Modifications,
//! quick-switch among the 5 ships, and live RTX / DLSS-TSR controls).

use crate::player::{mods_for_slot, BodySlot, ControlMode, PlayerState, SkillId};
use crate::render::types::RtQuality;
use crate::render::upscaler::UpscaleMode;
use crate::ships::{ship_spec, ShipId, ShipInstance};
use crate::world::ResourceKind;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTab {
    Inventario,
    Habilidades,
    Modificaciones,
}

#[derive(Clone, Debug)]
pub struct HudMarker {
    pub screen_pos: [f32; 2],
    pub label: String,
    pub distance_m: f32,
    pub color: [f32; 3],
    pub is_ship: bool,
}

pub struct UiInputSnapshot<'a> {
    pub menu_open: bool,
    pub active_tab: &'a mut MenuTab,
    pub show_perf_pill: bool,
    pub fps: f32,
    pub gpu_name: &'a str,
    pub backend_name: &'a str,
    pub dlss_status: &'a str,
    pub internal_res: (u32, u32),
    pub display_res: (u32, u32),
    pub vsync: bool,
    pub rt_quality: RtQuality,
    pub upscale_mode: UpscaleMode,
    pub player: &'a mut PlayerState,
    pub ships: &'a mut [ShipInstance; 5],
    pub context_hint: Option<&'a str>,
    pub markers: &'a [HudMarker],
    pub toast: Option<&'a str>,
}

#[derive(Default)]
pub struct UiActions {
    pub select_ship: Option<usize>,
    pub set_rt: Option<RtQuality>,
    pub set_upscale: Option<UpscaleMode>,
    pub toggle_vsync: bool,
    pub rebuild_pilot_mesh: bool,
    pub refuel_active: bool,
    pub repair_active: bool,
    pub close_menu: bool,
    pub teleport_orbit: bool,
    pub teleport_port: bool,
}

pub fn draw_ui(ctx: &egui::Context, snap: UiInputSnapshot<'_>) -> UiActions {
    let mut actions = UiActions::default();

    // Dark translucent minimalist theme
    let mut style = (*ctx.global_style()).clone();
    style.visuals.window_fill = Color32::from_rgba_unmultiplied(10, 14, 22, 212);
    style.visuals.panel_fill = Color32::from_rgba_unmultiplied(10, 14, 22, 212);
    style.visuals.window_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(140, 195, 235, 65));
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(28, 38, 54, 190);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(46, 68, 96, 220);
    style.visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(54, 130, 180, 240);
    ctx.set_global_style(style);

    let active_ship = &snap.ships[snap.player.active_ship_idx];
    let spec = active_ship.spec();

    // 1. Minimalist In-World Scanner Diamonds (when Óptica de Rastreo II+ is equipped)
    if !snap.menu_open && snap.player.has_hud_scanner() {
        let painter = ctx.layer_painter(egui::LayerId::background());
        for mk in snap.markers {
            let p = Pos2::new(mk.screen_pos[0], mk.screen_pos[1]);
            let c = Color32::from_rgba_unmultiplied(
                (mk.color[0] * 255.0) as u8,
                (mk.color[1] * 255.0) as u8,
                (mk.color[2] * 255.0) as u8,
                if mk.is_ship { 205 } else { 155 },
            );
            let s = if mk.is_ship { 7.0 } else { 4.5 };
            let pts = vec![
                Pos2::new(p.x, p.y - s),
                Pos2::new(p.x + s, p.y),
                Pos2::new(p.x, p.y + s),
                Pos2::new(p.x - s, p.y),
            ];
            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.3, c)));
            painter.text(
                Pos2::new(p.x, p.y - s - 4.0),
                Align2::CENTER_BOTTOM,
                format!("{} {:.0}m", mk.label, mk.distance_m),
                FontId::proportional(10.5),
                c,
            );
        }
    }

    // 2. Whisper-minimalist Center Reticle & Bottom Telemetry Capsule
    if !snap.menu_open {
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let center = screen.center();
        let ret_col = Color32::from_rgba_unmultiplied(235, 245, 255, 130);
        painter.circle_stroke(center, 11.0, Stroke::new(1.0, ret_col));
        painter.circle_filled(center, 1.8, ret_col);

        // Thin horizontal attitude ticks
        painter.line_segment(
            [Pos2::new(center.x - 24.0, center.y), Pos2::new(center.x - 14.0, center.y)],
            Stroke::new(1.0, ret_col),
        );
        painter.line_segment(
            [Pos2::new(center.x + 14.0, center.y), Pos2::new(center.x + 24.0, center.y)],
            Stroke::new(1.0, ret_col),
        );

        // Contextual hint (e.g. "[E] Abordar Garza Blanca")
        if let Some(hint) = snap.context_hint {
            let pill_pos = Pos2::new(center.x, screen.bottom() - 88.0);
            painter.text(
                pill_pos,
                Align2::CENTER_CENTER,
                hint,
                FontId::proportional(14.0),
                Color32::from_rgb(255, 224, 152),
            );
        }

        // Bottom minimal status bar
        egui::Area::new(egui::Id::unique("hud_bottom"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -18.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(8, 12, 20, 150))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(180, 220, 255, 45)))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(egui::Margin::symmetric(18, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mode_txt = match snap.player.mode {
                                ControlMode::Flight => format!("✦ {}", spec.name),
                                ControlMode::OnFoot => "◈ PILOTO A PIE".to_string(),
                            };
                            ui.label(RichText::new(mode_txt).strong().color(Color32::from_rgb(232, 244, 255)));
                            ui.separator();

                            let speed = match snap.player.mode {
                                ControlMode::Flight => active_ship.velocity.length(),
                                ControlMode::OnFoot => snap.player.foot_vel.length(),
                            };
                            let alt = match snap.player.mode {
                                ControlMode::Flight => active_ship.position.y,
                                ControlMode::OnFoot => snap.player.foot_pos.y,
                            };
                            ui.label(
                                RichText::new(format!("{speed:4.0} m/s"))
                                    .monospace()
                                    .color(Color32::from_rgb(175, 225, 255)),
                            );
                            ui.label(
                                RichText::new(format!("ALT {alt:4.0} m"))
                                    .monospace()
                                    .color(if alt > 1800.0 {
                                        Color32::from_rgb(160, 235, 255)
                                    } else {
                                        Color32::from_rgb(245, 206, 148)
                                    }),
                            );
                            ui.separator();
                            let boost_pct = (active_ship.boost_energy * 100.0).round() as u32;
                            let bar_col = if active_ship.boosting {
                                Color32::from_rgb(255, 165, 65)
                            } else {
                                Color32::from_rgb(80, 210, 255)
                            };
                            ui.label(RichText::new(format!("IMP {boost_pct}%")).small().color(bar_col));
                            let fuel_pct = ((active_ship.fuel / spec.max_fuel) * 100.0).round() as u32;
                            ui.label(
                                RichText::new(format!("COMB {fuel_pct}%"))
                                    .small()
                                    .color(Color32::from_rgb(220, 225, 235)),
                            );
                            ui.separator();
                            ui.label(
                                RichText::new("[TAB] Menú  [1-5] Naves  [E] Salir/Entrar")
                                    .small()
                                    .color(Color32::from_rgba_unmultiplied(200, 218, 235, 175)),
                            );
                        });
                    });
            });
    }

    // 3. Optional Top-Right GPU / RTX / TSR-DLSS Pill (Toggle with F1)
    if snap.show_perf_pill {
        egui::Area::new(egui::Id::unique("gpu_pill"))
            .anchor(Align2::RIGHT_TOP, [-14.0, 14.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(8, 12, 20, 168))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(110, 210, 255, 65)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{:.0} FPS  •  {} ({})", snap.fps, snap.backend_name, snap.rt_quality.label()))
                                .monospace()
                                .small()
                                .color(Color32::from_rgb(130, 232, 255)),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  •  {} {}×{}→{}×{}",
                                snap.dlss_status,
                                snap.upscale_mode.short_label(),
                                snap.internal_res.0,
                                snap.internal_res.1,
                                snap.display_res.0,
                                snap.display_res.1
                            ))
                            .small()
                            .color(Color32::from_rgb(195, 212, 228)),
                        );
                        ui.label(
                            RichText::new(snap.gpu_name)
                                .small()
                                .color(Color32::from_rgba_unmultiplied(170, 190, 210, 180)),
                        );
                    });
            });
    }

    // 4. Toast Notification (pickup / boost / swap feedback)
    if let Some(msg) = snap.toast {
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_TOP, [0.0, 22.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(14, 22, 34, 210))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(100, 210, 255)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(16, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(Color32::from_rgb(230, 245, 255)));
                    });
            });
    }

    // 5. Minimalist Frosted-Glass TAB Menu (ONLY Inventory, 4 Skills, 4-slot Body Mods + Quick Controls)
    if snap.menu_open {
        let screen = ctx.content_rect();
        // Subtle backdrop tint
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            screen,
            0.0,
            Color32::from_rgba_unmultiplied(4, 7, 13, 128),
        );

        let win_w = (screen.width() * 0.84).clamp(720.0, 1020.0);
        let win_h = (screen.height() * 0.80).clamp(480.0, 680.0);

        egui::Window::new("minimal_menu")
            .title_bar(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([win_w, win_h])
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(11, 16, 26, 232))
                    .stroke(Stroke::new(1.2, Color32::from_rgba_unmultiplied(120, 200, 245, 90)))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                // Header + close button
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ESTELA DE CENIZA")
                            .size(18.0)
                            .strong()
                            .color(Color32::from_rgb(236, 244, 255)),
                    );
                    ui.label(
                        RichText::new("SANDBOX ENGINE v0.1")
                            .small()
                            .color(Color32::from_rgb(120, 195, 230)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Cerrar [TAB]").clicked() {
                            actions.close_menu = true;
                        }
                        if ui.button("Órbita").clicked() {
                            actions.teleport_orbit = true;
                        }
                        if ui.button("Puerto Corona").clicked() {
                            actions.teleport_port = true;
                        }
                    });
                });

                ui.add_space(8.0);

                // Quick-switch bar for the 5 Ships
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("NAVE:").small().strong().color(Color32::from_rgb(160, 185, 210)));
                    for (idx, sid) in ShipId::ALL.iter().enumerate() {
                        let s = ship_spec(*sid);
                        let selected = snap.player.active_ship_idx == idx;
                        let btn = egui::Button::new(
                            RichText::new(format!("[{}] {}", idx + 1, s.name))
                                .small()
                                .color(if selected { Color32::BLACK } else { Color32::WHITE }),
                        )
                        .fill(if selected {
                            Color32::from_rgb(110, 218, 255)
                        } else {
                            Color32::from_rgba_unmultiplied(30, 42, 60, 200)
                        });
                        if ui.add(btn).clicked() {
                            actions.select_ship = Some(idx);
                        }
                    }
                });

                // Live GPU Ray Tracing & DLSS/TSR bar
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("RT:").small().strong().color(Color32::from_rgb(160, 185, 210)));
                    for q in [RtQuality::Off, RtQuality::Medium, RtQuality::Ultra] {
                        let sel = snap.rt_quality == q;
                        if ui.selectable_label(sel, q.label()).clicked() {
                            actions.set_rt = Some(q);
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("DLSS/TSR:").small().strong().color(Color32::from_rgb(160, 185, 210)));
                    for m in UpscaleMode::ALL {
                        let sel = snap.upscale_mode == m;
                        if ui.selectable_label(sel, m.short_label()).clicked() {
                            actions.set_upscale = Some(m);
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(snap.vsync, if snap.vsync { "VSync ON" } else { "VSync OFF" })
                        .clicked()
                    {
                        actions.toggle_vsync = true;
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                // The 3 Minimalist Tabs: INVENTARIO | HABILIDADES | MODIFICACIONES DE CUERPO
                ui.horizontal(|ui| {
                    let max_cap = spec.cargo_capacity + snap.player.extra_cargo_capacity();
                    let inv_lbl = format!("  INVENTARIO ({}/{})  ", snap.player.total_items(), max_cap);
                    let skill_lbl = if snap.player.skill_points > 0 {
                        format!("  HABILIDADES (+{})  ", snap.player.skill_points)
                    } else {
                        "  HABILIDADES  ".to_string()
                    };
                    let mod_lbl = "  MODIFICACIONES DE CUERPO  ";

                    for (tab, label) in [
                        (MenuTab::Inventario, inv_lbl),
                        (MenuTab::Habilidades, skill_lbl),
                        (MenuTab::Modificaciones, mod_lbl.to_string()),
                    ] {
                        let sel = *snap.active_tab == tab;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(13.5)
                                .strong()
                                .color(if sel { Color32::BLACK } else { Color32::from_rgb(215, 232, 248) }),
                        )
                        .fill(if sel {
                            Color32::from_rgb(248, 200, 118)
                        } else {
                            Color32::from_rgba_unmultiplied(24, 34, 50, 210)
                        })
                        .corner_radius(CornerRadius::same(8));
                        if ui.add(btn).clicked() {
                            *snap.active_tab = tab;
                        }
                    }
                });

                ui.add_space(14.0);

                match *snap.active_tab {
                    MenuTab::Inventario => draw_inventory_tab(ui, snap.player, snap.ships, &mut actions),
                    MenuTab::Habilidades => draw_skills_tab(ui, snap.player),
                    MenuTab::Modificaciones => {
                        if draw_body_mods_tab(ui, snap.player) {
                            actions.rebuild_pilot_mesh = true;
                        }
                    }
                }
            });
    }

    actions
}

fn draw_inventory_tab(
    ui: &mut egui::Ui,
    player: &mut PlayerState,
    ships: &[ShipInstance; 5],
    actions: &mut UiActions,
) {
    let ship = &ships[player.active_ship_idx];
    let spec = ship.spec();
    let max_cap = spec.cargo_capacity + player.extra_cargo_capacity();
    let used = player.total_items();

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{}  •  {}", spec.name, spec.class_label))
                .strong()
                .size(15.0)
                .color(Color32::from_rgb(235, 242, 255)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} cr", player.credits))
                    .strong()
                    .color(Color32::from_rgb(255, 214, 112)),
            );
        });
    });
    ui.label(RichText::new(spec.summary).small().color(Color32::from_rgb(168, 188, 210)));
    ui.add_space(8.0);

    // Cargo bar
    let ratio = (used as f32 / max_cap.max(1) as f32).clamp(0.0, 1.0);
    ui.add(
        egui::ProgressBar::new(ratio)
            .text(format!("Bodega: {used} / {max_cap}"))
            .fill(Color32::from_rgb(78, 198, 245)),
    );
    ui.add_space(14.0);

    // Clean Resource Grid
    ui.horizontal_wrapped(|ui| {
        for kind in ResourceKind::ALL {
            let count = player.items[kind as usize];
            let rgb = kind.color_rgb();
            let accent = Color32::from_rgb(
                (rgb[0] * 255.0) as u8,
                (rgb[1] * 255.0) as u8,
                (rgb[2] * 255.0) as u8,
            );
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(18, 26, 40, 220))
                .stroke(Stroke::new(1.0, accent.gamma_multiply(0.45)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(148.0, 74.0));
                    ui.label(RichText::new(kind.name()).small().color(accent));
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{count}")).size(26.0).strong().color(Color32::WHITE));
                });
        }
    });

    ui.add_space(20.0);
    ui.separator();
    ui.add_space(12.0);

    // Practical 1-click ship actions
    ui.horizontal_wrapped(|ui| {
        let fuel_pct = (ship.fuel / spec.max_fuel * 100.0).round() as u32;
        if ui
            .button(format!("Recargar combustible ({fuel_pct}% → 100%)"))
            .clicked()
        {
            actions.refuel_active = true;
        }
        let hull_pct = (ship.hull / spec.max_hull * 100.0).round() as u32;
        if ui
            .button(format!("Reparar casco ({hull_pct}% → 100%)"))
            .clicked()
        {
            actions.repair_active = true;
        }
        let can_craft = player.items[ResourceKind::ChatarraTitanio as usize] >= 2
            && player.items[ResourceKind::AmbarEstelar as usize] >= 1;
        if ui
            .add_enabled(
                can_craft,
                egui::Button::new("Sintetizar +1 Punto de Habilidad (2 Titanio + 1 Ámbar)"),
            )
            .clicked()
        {
            player.craft_skill_point();
        }
    });

    ui.add_space(16.0);
    ui.label(
        RichText::new("Controles: W/S acelerar • Ratón/Flechas girar • A/D alabeo • Shift impulso • Click Izq / F láser extractor • E aterrizar/salir • C cámara • F2 RT • F3 DLSS/TSR")
            .small()
            .color(Color32::from_rgb(155, 175, 198)),
    );
}

fn draw_skills_tab(ui: &mut egui::Ui, player: &mut PlayerState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("STATS DE HABILIDADES").strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("Puntos disponibles: {}", player.skill_points))
                    .strong()
                    .color(if player.skill_points > 0 {
                        Color32::from_rgb(255, 214, 102)
                    } else {
                        Color32::from_rgb(160, 175, 195)
                    }),
            );
        });
    });
    ui.add_space(14.0);

    let bar_colors = [
        Color32::from_rgb(90, 210, 255),
        Color32::from_rgb(255, 188, 92),
        Color32::from_rgb(164, 140, 255),
        Color32::from_rgb(112, 232, 168),
    ];

    for (idx, skill) in SkillId::ALL.iter().enumerate() {
        let lvl = player.skills[idx];
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(18, 26, 40, 210))
            .stroke(Stroke::new(1.0, bar_colors[idx].gamma_multiply(0.35)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(skill.name()).strong().size(15.0).color(bar_colors[idx]));
                        ui.label(RichText::new(skill.desc()).small().color(Color32::from_rgb(175, 192, 212)));
                    });
                    ui.add_space(24.0);
                    ui.add(
                        egui::ProgressBar::new((lvl as f32) / 10.0)
                            .desired_width(300.0)
                            .text(format!("Nv. {lvl} / 10"))
                            .fill(bar_colors[idx]),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_up = player.skill_points > 0 && lvl < 10;
                        if ui.add_enabled(can_up, egui::Button::new("  + Subir  ")).clicked() {
                            player.upgrade_skill(*skill);
                        }
                    });
                });
            });
        ui.add_space(10.0);
    }

    ui.add_space(10.0);
    ui.label(
        RichText::new(format!(
            "Bonos activos  →  Velocidad ×{:.2}  •  Giro ×{:.2}  •  Recarga Impulso ×{:.2}  •  Extracción ×{:.2}",
            player.flight_speed_mult(),
            player.flight_turn_mult(),
            player.boost_regen_mult(),
            player.mining_power_mult()
        ))
        .small()
        .color(Color32::from_rgb(165, 220, 245)),
    );
}

fn draw_body_mods_tab(ui: &mut egui::Ui, player: &mut PlayerState) -> bool {
    let mut changed = false;
    let humanity = player.humanity_pct();

    ui.columns(2, |cols| {
        // Left column: Clean Pilot Body Silhouette showing active implants
        let ui_l = &mut cols[0];
        ui_l.vertical_centered(|ui| {
            ui.label(RichText::new("PILOTO & IMPLANTES").strong().size(14.0));
            ui.add_space(8.0);
            let desired = Vec2::new(250.0, 310.0);
            let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
            let p = ui.painter_at(rect);

            p.rect_filled(rect, CornerRadius::same(12), Color32::from_rgba_unmultiplied(15, 22, 34, 210));
            let cx = rect.center().x;
            let top = rect.top() + 36.0;

            let col_of = |slot: BodySlot| -> Color32 {
                let c = mods_for_slot(slot)[player.equipped_mods[slot as usize].min(2)].color;
                Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
            };

            let base_s = Stroke::new(2.0, Color32::from_rgb(120, 145, 175));
            // Head & Visor
            let head_c = Pos2::new(cx, top + 28.0);
            p.circle_stroke(head_c, 24.0, base_s);
            p.rect_filled(
                Rect::from_center_size(head_c + Vec2::new(0.0, -2.0), Vec2::new(34.0, 10.0)),
                CornerRadius::same(3),
                col_of(BodySlot::Visor),
            );
            // Torso
            let torso_r = Rect::from_center_size(Pos2::new(cx, top + 114.0), Vec2::new(72.0, 106.0));
            p.rect_filled(torso_r, CornerRadius::same(14), col_of(BodySlot::Torso).gamma_multiply(0.35));
            p.rect_stroke(torso_r, CornerRadius::same(14), Stroke::new(2.0, col_of(BodySlot::Torso)), egui::StrokeKind::Middle);
            // Arms
            for sx in [-1.0_f32, 1.0_f32] {
                let ar = Rect::from_center_size(Pos2::new(cx + sx * 54.0, top + 118.0), Vec2::new(22.0, 96.0));
                p.rect_filled(ar, CornerRadius::same(10), col_of(BodySlot::Brazos).gamma_multiply(if sx > 0.0 { 0.65 } else { 0.25 }));
                p.rect_stroke(ar, CornerRadius::same(10), Stroke::new(1.8, col_of(BodySlot::Brazos)), egui::StrokeKind::Middle);
            }
            // Legs & Boots
            for sx in [-1.0_f32, 1.0_f32] {
                let lr = Rect::from_center_size(Pos2::new(cx + sx * 21.0, top + 220.0), Vec2::new(24.0, 92.0));
                p.rect_filled(lr, CornerRadius::same(10), col_of(BodySlot::Piernas).gamma_multiply(0.42));
                p.rect_stroke(lr, CornerRadius::same(10), Stroke::new(1.8, col_of(BodySlot::Piernas)), egui::StrokeKind::Middle);
            }

            ui.add_space(10.0);
            ui.add(
                egui::ProgressBar::new(humanity / 100.0)
                    .desired_width(240.0)
                    .text(format!("Pulso Natural: {humanity:.0}%"))
                    .fill(Color32::from_rgb(100, 224, 178)),
            );
        });

        // Right column: 4 Clean Implant Selectors
        let ui_r = &mut cols[1];
        for slot in BodySlot::ALL {
            let slot_idx = slot as usize;
            let specs = mods_for_slot(slot);
            ui_r.label(RichText::new(slot.label()).strong().color(Color32::from_rgb(185, 225, 255)));
            ui_r.horizontal_wrapped(|ui| {
                for (i, m) in specs.iter().enumerate() {
                    let sel = player.equipped_mods[slot_idx] == i;
                    let c = Color32::from_rgb(
                        (m.color[0] * 255.0) as u8,
                        (m.color[1] * 255.0) as u8,
                        (m.color[2] * 255.0) as u8,
                    );
                    let btn = egui::Button::new(
                        RichText::new(m.name)
                            .small()
                            .color(if sel { Color32::BLACK } else { Color32::WHITE }),
                    )
                    .fill(if sel {
                        c
                    } else {
                        Color32::from_rgba_unmultiplied(28, 38, 54, 210)
                    });
                    if ui.add(btn).clicked() && !sel {
                        player.equipped_mods[slot_idx] = i;
                        changed = true;
                    }
                }
            });
            let eq = specs[player.equipped_mods[slot_idx].min(2)];
            ui_r.label(RichText::new(eq.bonus_text).small().color(Color32::from_rgb(165, 185, 208)));
            ui_r.add_space(10.0);
        }
    });

    changed
}

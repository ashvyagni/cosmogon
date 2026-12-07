//! In-universe HUD: top bar, timeline, toasts, pause menu, debug and help.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use cosmogon_sim::time::{format_duration, SPEEDS};

use super::{icon, UiState, ACCENT, CIV, LIFE, MUTED, TEXT};
use crate::camera::{find_target, CameraRig};
use crate::persistence::{list_saves, UserSettings};
use crate::render::ViewInfo;
use crate::sim::{Sim, Target};
use crate::state::AppState;
use crate::input::{Action,Bindings};

// Bevy supplies each independently owned input/UI resource.
#[allow(clippy::too_many_arguments)]
pub fn keyboard(mut contexts: EguiContexts, keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>, mut ui: ResMut<UiState>, mut settings: ResMut<UserSettings>, time: Res<Time>, args: Res<crate::args::Args>, bindings:Res<Bindings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if args.capture.is_some() || bindings.blocked {
        return Ok(());
    }
    let now = time.elapsed_secs_f64();
    let cmd = crate::input::command_modifier(&keys);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // Shortcuts that work even while a text field has focus.
    if cmd && keys.just_pressed(KeyCode::KeyK) {
        ui.palette_open = !ui.palette_open;
    }
    if cmd && keys.just_pressed(KeyCode::KeyS) {
        super::tools::run_command(super::tools::Cmd::Save, &mut ui, &mut sim, &mut settings, now);
    }
    if ctx.wants_keyboard_input() {
        return Ok(());
    }
    if cmd && keys.just_pressed(KeyCode::KeyZ) {
        if shift { sim.redo(now) } else { sim.undo(now) }
        return Ok(());
    }
    if cmd && keys.just_pressed(KeyCode::KeyY) {
        sim.redo(now);
        return Ok(());
    }
    if cmd {return Ok(());}
    if bindings.pressed(&keys,Action::Pause) {
        sim.paused = !sim.paused;
    }
    if bindings.pressed(&keys,Action::SpeedUp) || bindings.pressed(&keys,Action::SpeedUpAlt) {
        sim.speed = (sim.speed + 1).min(SPEEDS.len() - 1);
    }
    if bindings.pressed(&keys,Action::SpeedDown) || bindings.pressed(&keys,Action::SpeedDownAlt) {
        sim.speed = sim.speed.saturating_sub(1);
    }
    if bindings.pressed(&keys,Action::HideInterface) {
        ui.hidden = !ui.hidden;
    }
    if bindings.pressed(&keys,Action::Photo) {
        ui.photo_requested = true;
    }
    if bindings.pressed(&keys,Action::Debug) {
        ui.debug = !ui.debug;
    }
    if bindings.pressed(&keys,Action::Help) {
        ui.help = !ui.help;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if matches!(sim.tool, crate::sim::Tool::Launch(_)) {
            sim.tool = crate::sim::Tool::Select;
        } else if ui.create_open {
            ui.create_open = false;
        } else if ui.guide_open {
            ui.guide_open = false;
        } else if ui.clone_dialog.is_some() || ui.save_as_dialog.is_some() {
            // The dialog closes itself on Escape; don't also open the menu behind it.
        } else {
            ui.pause_menu = !ui.pause_menu;
        }
    }
    Ok(())
}

/// A square icon button with a tooltip; `on` draws it as active.
pub fn icon_button(ui: &mut egui::Ui, glyph: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    use super::brand::{lerp, EMBER, GRAPHITE_UP};
    let (rect, r) = ui.allocate_exact_size(egui::vec2(32.0, 30.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    // Micro-motion: hover eases the glyph toward ember and lifts a pill; "on" grows an ember tick.
    let hot = ui.ctx().animate_bool_with_time(r.id.with("hot"), enabled && r.hovered(), 0.14);
    let lit = ui.ctx().animate_bool_with_time(r.id.with("on"), on, 0.2);
    let press = if r.is_pointer_button_down_on() { 0.94 } else { 1.0 };
    let p = ui.painter();
    if hot > 0.0 || lit > 0.0 {
        p.rect_filled(rect.shrink(1.0), 7.0, GRAPHITE_UP.gamma_multiply((hot * 0.9 + lit * 0.6).min(1.0)));
    }
    if lit > 0.0 {
        let w = 12.0 * lit;
        p.line_segment([egui::pos2(rect.center().x - w * 0.5, rect.bottom() - 2.0), egui::pos2(rect.center().x + w * 0.5, rect.bottom() - 2.0)], egui::Stroke::new(2.0_f32, EMBER));
    }
    let base = if !enabled { MUTED.gamma_multiply(0.5) } else { lerp(TEXT, ACCENT, lit) };
    let color = lerp(base, EMBER, hot * 0.6 * (1.0 - lit));
    p.text(rect.center() - egui::vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(17.0 * press), color);
    r.on_hover_text(tip)
}

#[derive(Clone, Copy, PartialEq)]
enum Workspace {
    Explore,
    Research,
    Habitat,
    Vehicles,
    Guide,
}

#[allow(clippy::too_many_arguments)]
pub fn top_bar(mut contexts: EguiContexts, mut ui_state: ResMut<UiState>, mut sim: ResMut<Sim>, mut rig: ResMut<CameraRig>, mut settings: ResMut<UserSettings>, time: Res<Time>, bindings:Res<Bindings>, mut research: ResMut<crate::research::Research>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if ui_state.hidden {
        return Ok(());
    }
    let now = time.elapsed_secs_f64();
    let frame = super::brand::island(egui::Margin { left: 8, right: 8, top: 8, bottom: 0 }, egui::Margin::symmetric(10, 6));
    egui::TopBottomPanel::top("top").exact_height(58.0).frame(frame).show_separator_line(false).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            if icon_button(ui, icon::LIST, "Menu (Esc)", ui_state.pause_menu, true).clicked() {
                ui_state.pause_menu = !ui_state.pause_menu;
            }
            ui.label(egui::RichText::new("COSMOGON").size(13.0).color(TEXT).extra_letter_spacing(3.5));
            let reference = sim.is_reference();
            let (badge, color) = if reference { ("REFERENCE", egui::Color32::from_rgb(110, 180, 240)) } else { ("SANDBOX", ACCENT) };
            egui::Frame::new().fill(color.gamma_multiply(0.12)).corner_radius(10).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                ui.label(egui::RichText::new(badge).size(9.5).color(color).extra_letter_spacing(1.2));
            });
            let title = sim.session.title();
            ui.scope(|ui| {
                ui.set_max_width(170.0);
                ui.add(egui::Label::new(egui::RichText::new(format!("{title}{}", if sim.dirty && !reference { "  •" } else { "" })).color(MUTED).size(12.5)).truncate()).on_hover_text(format!("{title}\n{}", if sim.dirty { "Unsaved changes (Cmd/Ctrl+S; autosave also runs)" } else { "Saved" }));
            });
            if reference && ui.add(egui::Button::new(egui::RichText::new(format!("{}  Clone to sandbox", icon::COPY)).color(ACCENT)).corner_radius(7)).on_hover_text("Copy this real-data state into your own experiment").clicked() {
                ui_state.clone_dialog = Some("My Solar System experiment".into());
            }

            // Workspaces: one focused tool at a time; Explore closes them all.
            ui.add_space(14.0);
            ui.painter().line_segment([ui.cursor().left_top() + egui::vec2(0.0, 6.0), ui.cursor().left_bottom() - egui::vec2(0.0, 6.0)], egui::Stroke::new(1.0_f32, super::brand::LINE));
            ui.add_space(14.0);
            let mut ws = if ui_state.guide_open { Workspace::Guide } else if research.open { Workspace::Research } else if ui_state.habitat_open { Workspace::Habitat } else if ui_state.vehicle_open { Workspace::Vehicles } else { Workspace::Explore };
            let items = [
                (Workspace::Explore, "Explore", "Just the universe: inspector and lists, no tool windows"),
                (Workspace::Research, "Research", "Edit parameters, see models and sources, plot, export and run experiments on the selected object"),
                (Workspace::Habitat, "Habitat", "Design a crewed surface cabin with finite air, water, food, power and heat"),
                (Workspace::Vehicles, "Vehicles", "Design, fly, land and unload supply spacecraft"),
                (Workspace::Guide, "Guide", "What every part of Cosmogon does, with buttons that open it"),
            ];
            if super::brand::tabs(ui, "workspace", &mut ws, &items, 13.0) {
                ui_state.guide_open = false;
                research.open = false;
                ui_state.habitat_open = false;
                ui_state.vehicle_open = false;
                match ws {
                    Workspace::Explore => {}
                    Workspace::Research => {
                        if sim.selected.is_none() && rig.focus.is_none() {
                            sim.status = Some(("Select an object first: Research works on the selection.".into(), now));
                        }
                        ui_state.research_requested = Some(research.tab);
                    }
                    Workspace::Habitat => ui_state.habitat_open = true,
                    Workspace::Vehicles => ui_state.vehicle_open = true,
                    Workspace::Guide => ui_state.guide_open = true,
                }
            }

            // Search (Enter jumps there; Cmd/Ctrl+K opens every command).
            // Size from what the right-hand icons left over last frame, so the box never runs under them.
            let cluster_id = egui::Id::new("top_bar_right_cluster");
            let right_w = ctx.data(|d| d.get_temp::<f32>(cluster_id)).unwrap_or(400.0);
            let free = (ui.available_width() - right_w - 24.0).max(0.0);
            let search_w = (free - 110.0).clamp(70.0, 190.0);
            ui.add_space((free - search_w - 110.0).clamp(8.0, 90.0));
            egui::Frame::new().fill(egui::Color32::from_rgb(11, 12, 16)).corner_radius(9).stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 47, 56))).inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icon::MAGNIFYING_GLASS).color(MUTED));
                    let resp = ui.add(egui::TextEdit::singleline(&mut ui_state.search).hint_text("Search worlds, stars…").frame(false).desired_width(search_w));
                    // Shortcut hint as a key cap, not squeezed into the placeholder.
                    egui::Frame::new().fill(egui::Color32::from_rgb(24, 27, 34)).corner_radius(5).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
                        ui.label(egui::RichText::new(if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" }).size(11.0).color(MUTED));
                    }).response.on_hover_text("Command palette");
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let q = ui_state.search.trim().to_string();
                        let found = find_target(&sim, &q).or_else(|| sim.universe.civs.iter().find(|c| c.name.to_lowercase().contains(&q.to_lowercase())).map(|c| Target::Body(cosmogon_sim::BodyRef { system: c.system, body: c.body })));
                        match found {
                            Some(t) => {
                                sim.selected = Some(t);
                                rig.focus_on(t, &sim, None);
                                ui_state.search.clear();
                            }
                            None => sim.status = Some((format!("Nothing called “{q}”"), now)),
                        }
                    }
                });
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icon::SIDEBAR_SIMPLE, "Inspector panel", ui_state.show_right, true).clicked() {
                    ui_state.show_right = !ui_state.show_right;
                }
                if icon_button(ui, icon::TREE_STRUCTURE, "Universe panel (worlds, chronicle, civilizations)", ui_state.show_left, true).clicked() {
                    ui_state.show_left = !ui_state.show_left;
                }
                if icon_button(ui, icon::QUESTION, &format!("Controls ({})",bindings.label(Action::Help)), ui_state.help, true).clicked() {
                    ui_state.help = !ui_state.help;
                }
                if icon_button(ui, icon::CAMERA, &format!("Photo ({}): save a clean screenshot to Pictures/Cosmogon",bindings.label(Action::Photo)), false, true).clicked() {
                    ui_state.photo_requested = true;
                }
                ui.menu_button(egui::RichText::new(icon::EYE).size(17.0), |ui| {
                    ui.label(egui::RichText::new("SHOW").size(10.0).color(ACCENT));
                    if ui.button("Control Panel & Research").clicked() { ui_state.research_requested = Some(0); ui.close(); }
                    ui.checkbox(&mut ui_state.performance_open, "Performance");
                    ui.checkbox(&mut ui_state.camera_open, "Camera & Photo");
                    ui.checkbox(&mut ui_state.surface_study_open, "Mars terrain section");
                    ui.checkbox(&mut ui_state.habitat_open,"Habitat engineering");
                    ui.checkbox(&mut ui_state.vehicle_open,"Supply vehicles · design & flight");
                    ui.checkbox(&mut ui_state.alerts_open, "Sound & Alerts");
                    ui.checkbox(&mut settings.show_orbits, "Orbits");
                    ui.checkbox(&mut settings.show_labels, "Labels");
                    ui.checkbox(&mut settings.show_trails, "Trails (past path)");
                    ui.checkbox(&mut settings.show_predictions, "Predicted trajectory");
                    ui.checkbox(&mut settings.show_velocity, "Velocity vector");
                    ui.separator();
                    ui.checkbox(&mut settings.advanced, "Advanced mode (all fields, scientific units)");
                })
                .response
                .on_hover_text("What to show");
                if icon_button(ui, icon::ATOM, "Physics: gravity model, accuracy, diagnostics", ui_state.physics_open, true).clicked() {
                    ui_state.physics_open = !ui_state.physics_open;
                }
                if !reference {
                    ui.separator();
                    if icon_button(ui, icon::FLOPPY_DISK, "Save (Cmd/Ctrl+S)", false, true).clicked() {
                        super::tools::run_command(super::tools::Cmd::Save, &mut ui_state, &mut sim, &mut settings, now);
                    }
                    let redo = sim.redo_label().map(|s| s.to_string());
                    if icon_button(ui, icon::ARROW_CLOCKWISE, &redo.clone().map(|u| format!("Redo: {u} (Shift+Cmd/Ctrl+Z)")).unwrap_or_else(|| "Nothing to redo".into()), false, redo.is_some()).clicked() {
                        sim.redo(now);
                    }
                    let undo = sim.undo_label().map(|s| s.to_string());
                    if icon_button(ui, icon::ARROW_COUNTER_CLOCKWISE, &undo.clone().map(|u| format!("Undo: {u} (Cmd/Ctrl+Z)")).unwrap_or_else(|| "Nothing to undo".into()), false, undo.is_some()).clicked() {
                        sim.undo(now);
                    }
                }
                let cluster_w = ui.min_rect().width();
                ui.ctx().data_mut(|d| d.insert_temp(cluster_id, cluster_w));
                // Status floats under the bar: inside the right cluster it ran over the search box.
                if let Some((m, at)) = sim.status.clone() {
                    if now - at < 5.0 {
                        let k = ((5.0 - (now - at)) / 0.3).clamp(0.0, 1.0) as f32;
                        egui::Area::new(egui::Id::new("top_bar_status")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 70.0)).interactable(false).show(ui.ctx(), |ui| {
                            ui.set_opacity(k);
                            super::brand::island(egui::Margin::ZERO, egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                                ui.label(egui::RichText::new(m).color(ACCENT).size(12.0));
                            });
                        });
                    }
                }
            });
        });
    });
    Ok(())
}

pub fn bottom_bar(mut contexts: EguiContexts, ui_state: Res<UiState>, mut sim: ResMut<Sim>, mut rig: ResMut<CameraRig>, mut settings: ResMut<UserSettings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if ui_state.hidden {
        return Ok(());
    }
    let frame = super::brand::island(egui::Margin { left: 8, right: 8, top: 0, bottom: 8 }, egui::Margin::symmetric(14, 8));
    egui::TopBottomPanel::bottom("timeline").exact_height(70.0).frame(frame).show_separator_line(false).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            // Play / pause.
            let (glyph, tip) = if sim.paused { (icon::PLAY, "Resume (Space)") } else { (icon::PAUSE, "Pause (Space)") };
            let play = egui::Button::new(egui::RichText::new(glyph).size(20.0).color(egui::Color32::from_rgb(20, 16, 8))).fill(ACCENT).corner_radius(20).min_size(egui::vec2(40.0, 40.0));
            if ui.add(play).on_hover_text(tip).clicked() {
                sim.paused = !sim.paused;
            }
            ui.add_space(6.0);
            // Speed: a stepped slider over every available rate.
            ui.vertical(|ui| {
                ui.set_width(210.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icon::GAUGE).color(MUTED));
                    ui.label(egui::RichText::new(SPEEDS[sim.speed].label).color(ACCENT).size(13.0));
                    let requested = sim.rate();
                    if !sim.paused && sim.effective_rate > 0.0 && sim.effective_rate < requested * 0.7 {
                        ui.label(egui::RichText::new(format!("{} CPU-limited · {}/s", icon::WARNING, format_duration(sim.effective_rate))).size(10.0).color(MUTED))
                            .on_hover_text("Every step is computed — gravity, climate, every civilization year — and none is skipped to go faster. It is running as fast as this computer allows.");
                    }
                });
                let mut idx = sim.speed as f32;
                let max = (SPEEDS.len() - 1) as f32;
                ui.spacing_mut().slider_width = 196.0;
                let slider = egui::Slider::new(&mut idx, 0.0..=max).step_by(1.0).show_value(false).trailing_fill(true);
                if ui.add(slider).on_hover_text("Simulation speed (, and . keys)").changed() {
                    sim.speed = idx.round() as usize;
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.vertical(|ui| {
                let u = &sim.universe;
                // Human-scale speeds get a calendar clock; geological ones a year count.
                let clock = if u.gregorian() && sim.rate() < 1000.0 * cosmogon_sim::time::SECONDS_PER_YEAR { cosmogon_sim::time::format_datetime(u.time) } else { u.date_label() };
                ui.label(egui::RichText::new(clock).size(17.0).color(TEXT));
                let dynamic = rig.focus.map(|f| u.system(f.system()).is_dynamic()).unwrap_or(false);
                let model = if dynamic { "N-body gravity" } else { "Kepler orbits" };
                ui.label(egui::RichText::new(format!("{} elapsed · {model}", format_duration(u.time - u.start_time))).size(10.5).color(MUTED));
            });
            ui.separator();
            ui.checkbox(&mut settings.auto_slow, egui::RichText::new("auto-slow").size(11.0).color(MUTED)).on_hover_text("Slow down automatically for milestones");
            ui.separator();
            // Recent notable events, newest first, as compact chips.
            let events: Vec<_> = sim.universe.history.events.iter().rev().filter(|e| e.importance >= 4).take(3).cloned().collect();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for e in events {
                    use cosmogon_sim::history::Category as C;
                    let (glyph, color) = match e.category {
                        C::Life => (icon::LEAF, LIFE),
                        C::Technology => (icon::LIGHTBULB, CIV),
                        C::Civilization => (icon::BUILDINGS, CIV),
                        C::Space => (icon::ROCKET_LAUNCH, CIV),
                        C::Contact => (icon::BROADCAST, CIV),
                        C::Disaster => (icon::WARNING, super::DANGER),
                        C::War => (icon::SWORD, super::DANGER),
                        C::Astronomy => (icon::STAR, TEXT),
                    };
                    let resp = ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(glyph).size(12.0).color(color));
                        ui.label(egui::RichText::new(cosmogon_sim::time::format_date(e.time, sim.universe.start_time, sim.universe.gregorian())).size(10.5).color(MUTED));
                        ui.add(egui::Label::new(egui::RichText::new(&e.title).size(11.5).color(color)).truncate());
                    });
                    let resp = resp.response.interact(egui::Sense::click()).on_hover_text(&e.detail);
                    if resp.clicked() {
                        if let (Some(s), Some(b)) = (e.system, e.body) {
                            let t = Target::Body(cosmogon_sim::BodyRef { system: s, body: b });
                            sim.selected = Some(t);
                            rig.focus_on(t, &sim, None);
                        }
                    }
                }
            });
        });
    });
    Ok(())
}

pub fn toasts(mut contexts: EguiContexts, mut sim: ResMut<Sim>, mut rig: ResMut<CameraRig>, time: Res<Time>, ui_state: Res<UiState>, settings: Res<UserSettings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if ui_state.hidden {
        return Ok(());
    }
    let now = time.elapsed_secs_f64();
    if settings.notifications.do_not_disturb || ui_state.photo_mode { return Ok(()); }
    let toasts = sim.toasts.clone();
    let mut go = None;
    egui::Area::new(egui::Id::new("toasts")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 78.0)).interactable(true).show(ctx, |ui| {
        use super::brand::{GLASS, INK_DIM, LINE};
        for t in toasts.iter() {
            let age = (now - t.born) as f32;
            // Ease in over 0.25 s while dropping 10 px into place; fade out from 7.5 s.
            let enter = 1.0 - (1.0 - (age / 0.25).clamp(0.0, 1.0)).powi(3);
            let alpha = (1.0 - ((age - 7.5) / 1.5).clamp(0.0, 1.0)) * enter;
            if enter < 1.0 || alpha < 1.0 {
                ctx.request_repaint();
            }
            ui.scope(|ui| {
                ui.set_opacity(alpha);
                ui.add_space(10.0 * (1.0 - enter));
                let r = egui::Frame::new().fill(GLASS).stroke(egui::Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(egui::Margin { left: 18, right: 12, top: 10, bottom: 10 })
                    .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(110) })
                    .show(ui, |ui| {
                        ui.set_width(500.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(420.0);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(egui::RichText::new(&t.title).size(13.5).color(TEXT));
                                ui.label(egui::RichText::new(&t.detail).size(11.5).color(INK_DIM));
                            });
                            if t.target.is_some() {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(format!("Go  {}", icon::ARROW_RIGHT)).clicked() {
                                        go = t.target;
                                    }
                                });
                            }
                        });
                    });
                // Ember spine: the toast's accent, without boxing the whole card in amber.
                let rect = r.response.rect;
                ui.painter().line_segment([rect.left_top() + egui::vec2(7.0, 12.0), rect.left_bottom() + egui::vec2(7.0, -12.0)], egui::Stroke::new(2.0_f32, ACCENT));
            });
            ui.add_space(6.0);
        }
    });
    if let Some(t) = go {
        sim.selected = Some(t);
        rig.focus_on(t, &sim, None);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn overlays_windows(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    mut sim: ResMut<Sim>,
    mut settings: ResMut<UserSettings>,
    diagnostics: Res<DiagnosticsStore>,
    view: Res<ViewInfo>,
    rig: Res<CameraRig>,
    lod: Res<crate::render::terrain_lod::TerrainLod>,
    entities: Query<Entity>,
    pending: Query<(), With<crate::render::PendingBake>>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time>,
    bindings:Res<Bindings>,
) -> Result {
    if ui_state.hidden || ui_state.photo_mode { return Ok(()); }
    let ctx = contexts.ctx_mut()?;
    let now = time.elapsed_secs_f64();
    if ui_state.debug {
        let fps = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0);
        let ms = diagnostics.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|d| d.smoothed()).unwrap_or(0.0);
        let mut open = true;
        super::brand::window(ctx, egui::Window::new("Developer").default_pos([344.0, 70.0]), "Developer", &mut open, |ui| {
            // Readouts in mono so changing digits don't jitter the column.
            let m = |v: String| egui::RichText::new(v).font(super::brand::mono(11.5)).color(super::brand::INK);
            egui::Grid::new("dbg").num_columns(2).show(ui, |ui| {
                let u = &sim.universe;
                super::kv(ui, "FPS", m(format!("{fps:.0}  ({ms:.1} ms)")));
                super::kv(ui, "Sim CPU / frame", m(format!("{:.2} ms  ({} steps{})", sim.sim_ms, sim.last.steps, if sim.last.lagging { ", lagging" } else { "" })));
                super::kv(ui, "Speed", m(format!("{} req · {}/s achieved", SPEEDS[sim.speed].label, format_duration(sim.effective_rate))));
                super::kv(ui, "Entities", m(entities.iter().count().to_string()));
                super::kv(ui, "Texture bakes in flight", m(pending.iter().count().to_string()));
                super::kv(ui, "Systems / bodies", m(format!("{} / {}", u.systems.len(), u.systems.iter().map(|s| s.bodies.len()).sum::<usize>())));
                super::kv(ui, "Biospheres / civs", m(format!("{} / {}", u.biospheres.len(), u.civs.len())));
                super::kv(ui, "History events", m(u.history.events.len().to_string()));
                super::kv(ui, "Seed", m(u.settings.seed.to_string()));
                super::kv(ui, "Sim time (s)", m(format!("{:.6e}", u.time)));
                super::kv(ui, "Camera mode", m((if rig.free.is_some() { "Free flight" } else { "Orbit" }).to_string()));
                super::kv(ui, "Clearance", m(super::distance(rig.clearance)));
                if let Some(f) = rig.focus {
                    let center = crate::camera::target_info(&sim, f).0;
                    let star = crate::render::to_render(sim.universe.system(f.system()).star_position(sim.universe.time));
                    let up = (view.origin - center).normalize();
                    let sun = (star - center).normalize();
                    super::kv(ui, "Sun elevation at camera", m(format!("{:.1}°", up.dot(sun).clamp(-1.0, 1.0).asin().to_degrees())));
                }
                super::kv(ui, "Terrain patches", m(format!("{} visible, {} building", lod.visible_patches, lod.building)));
                super::kv(ui, "Floating origin", m(format!("({:.3e}, {:.3e}, {:.3e})", view.origin.x, view.origin.y, view.origin.z)));
            });
        });
        ui_state.debug = open;
    }
    if ui_state.help {
        let mut open = true;
        let mut customize = false;
        super::brand::window(ctx, egui::Window::new("Controls").default_pos([344.0,70.0]).default_width(560.0).max_height((ctx.available_rect().height()-190.0).max(220.0)), "Controls", &mut open, |ui| { egui::ScrollArea::vertical().show(ui, |ui| {
            if ui.button("Customize keyboard controls").clicked(){ui_state.camera_open=true;ui_state.camera_tab=4;customize=true;}
            ui.label(egui::RichText::new("Physical keys use US position labels; printed letters may differ.").small().color(MUTED));
            egui::Grid::new("help").num_columns(2).striped(true).show(ui, |ui| {
                let pair=|a,b|format!("{} / {}",bindings.label(a),bindings.label(b));
                for (k,v) in [
                    ("Drag (left or right)".into(),"Orbit the camera"),
                    (format!("Scroll · {}",pair(Action::Forward,Action::Backward)),"Zoom from metres to light-years"),
                    ("Click marker / list item".into(),"Select"),
                    (format!("Double-click · {}",bindings.label(Action::OrbitSelection)),"Fly to selection"),
                    (bindings.label(Action::ViewSystem),"View the star system"),
                    (bindings.label(Action::ToggleFlight),"Switch orbit / free camera"),
                    (format!("Free: {} · {} · {}",pair(Action::Forward,Action::Backward),pair(Action::Left,Action::Right),pair(Action::Up,Action::Down)),"Move · sideways · up / down"),
                    (format!("Free: {} · {}",pair(Action::LookLeft,Action::LookRight),pair(Action::LookUp,Action::LookDown)),"Look horizontally / vertically"),
                    (format!("Free: {}",pair(Action::RollLeft,Action::RollRight)),"Roll"),
                    ("Free: right-drag · wheel · Shift · Alt".into(),"Look · speed · boost · fine movement"),
                    (bindings.label(Action::Pause),"Pause / resume"),
                    (format!("{} · {}",pair(Action::SpeedDown,Action::SpeedDownAlt),pair(Action::SpeedUp,Action::SpeedUpAlt)),"Slower / faster"),
                    (bindings.label(Action::HideInterface),"Hide / show interface"),
                    (bindings.label(Action::Photo),"Save a clean screenshot to Pictures/Cosmogon"),
                    (bindings.label(Action::Help),"Show / hide controls help"),
                    (bindings.label(Action::Debug),"Developer overlay"),
                    ("Ctrl/⌘ + S".into(),"Save sandbox"),
                    ("Ctrl/⌘ + Z / ⇧Z · Y".into(),"Undo / redo"),
                    ("Ctrl/⌘ + K".into(),"Command palette"),
                    ("Escape".into(),"Cancel / menu"),
                ] {
                    ui.label(egui::RichText::new(k).color(ACCENT));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });});
        ui_state.help = open && !customize;
    }
    // Pause menu: a modal over a scrim. Drawn while its presence fades out too, inert then.
    let k = super::brand::presence(ctx, "pause_menu", ui_state.pause_menu, 0.2);
    if k > 0.0 {
        use super::brand::{self, INK_DIM};
        let live = ui_state.pause_menu;
        let mut close = false;
        let reference = sim.is_reference();
        let (_, scrim) = brand::dialog(ctx, "pause_menu", k, egui::Align2::CENTER_CENTER, egui::Vec2::ZERO, 760.0_f32.min(ctx.content_rect().width() - 80.0), |ui| {
            if !live {
                ui.disable();
            }
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(46.0, 40.0), egui::Sense::hover());
                brand::mark(ui.painter(), r.center(), 17.0, now as f32, 1.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(brand::caption(if sim.paused { "paused" } else { "menu · still running" }, brand::EMBER));
                    let dirty = if sim.dirty && !reference { "  •" } else { "" };
                    ui.label(egui::RichText::new(format!("{}{dirty}", sim.session.title())).size(19.0).color(TEXT));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if brand::close_button(ui).clicked() {
                        close = true;
                    }
                    ui.label(egui::RichText::new("to resume").size(11.0).color(INK_DIM));
                    brand::keycap(ui, "Esc");
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut n = 0;
                    let mut row = |ui: &mut egui::Ui, label: &str, desc: &str, danger: bool| {
                        n += 1;
                        brand::menu_row(ui, n, label, desc, danger).clicked()
                    };
                    if row(ui, "Resume", "Back to the universe", false) {
                        close = true;
                    }
                    if reference {
                        if row(ui, "Clone to sandbox", "Copy this real-data moment into your own experiment", false) {
                            ui_state.clone_dialog = Some("My Solar System experiment".into());
                            close = true;
                        }
                    } else {
                        if row(ui, "Save", if sim.dirty { "Unsaved changes · Cmd/Ctrl+S" } else { "Everything is saved" }, false) {
                            match sim.save(now) {
                                Ok(_) => close = true,
                                Err(e) => sim.status = Some((format!("Save failed: {e}"), now)),
                            }
                        }
                        if row(ui, "Save as new sandbox", "Branch this state into a separate sandbox", false) {
                            ui_state.save_as_dialog = Some(format!("{} (branch)", sim.session.title()));
                            close = true;
                        }
                    }
                    if row(ui, "Open another sandbox", "Autosaves this one, then opens the library", false) {
                        let _ = sim.autosave();
                        ui_state.sandboxes = crate::persistence::list_sandboxes();
                        ui_state.saves = list_saves();
                        ui_state.menu = super::MenuScreen::Load;
                        next.set(AppState::MainMenu);
                        close = true;
                    }
                    if row(ui, "Home", "Autosaves, then returns to HOME", false) {
                        let _ = sim.autosave();
                        ui_state.menu = super::MenuScreen::Home;
                        next.set(AppState::MainMenu);
                        close = true;
                    }
                    if row(ui, "Quit to desktop", "Autosaves, then closes Cosmogon", true) {
                        let _ = sim.autosave();
                        exit.write(AppExit::Success);
                    }
                    if !reference {
                        ui.add_space(14.0);
                        ui.label(brand::caption("checkpoints", INK_DIM));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut ui_state.checkpoint_label).hint_text("Checkpoint name").desired_width(210.0));
                            if ui.button(format!("{}  Create", icon::BOOKMARK_SIMPLE)).clicked() {
                                let label = if ui_state.checkpoint_label.trim().is_empty() { sim.universe.date_label() } else { ui_state.checkpoint_label.trim().to_string() };
                                let u = sim.universe.clone();
                                if let crate::sim::Session::Sandbox(m) = &mut sim.session {
                                    match crate::persistence::create_checkpoint(m, &u, &label) {
                                        Ok(()) => sim.status = Some((format!("Checkpoint “{label}” saved"), now)),
                                        Err(e) => sim.status = Some((format!("Checkpoint failed: {e}"), now)),
                                    }
                                }
                                ui_state.checkpoint_label.clear();
                            }
                        });
                        let checkpoints = match &sim.session {
                            crate::sim::Session::Sandbox(m) => m.checkpoints.iter().map(|c| (c.label.clone(), c.sim_date.clone(), m.dir().join(&c.file))).collect::<Vec<_>>(),
                            _ => Vec::new(),
                        };
                        if checkpoints.is_empty() {
                            ui.label(egui::RichText::new("None yet. A checkpoint is a named moment you can restore (undoable).").size(11.0).color(INK_DIM));
                        }
                        for (label, date, path) in checkpoints.iter().rev().take(8) {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(label).size(12.0).color(TEXT));
                                ui.label(egui::RichText::new(date).font(brand::mono(10.5)).color(INK_DIM));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Restore").on_hover_text("Undoable").clicked() {
                                        match crate::persistence::load_universe_file(path) {
                                            Ok(u) => {
                                                sim.replace_universe(u, &format!("Restored checkpoint “{label}”"), now);
                                                close = true;
                                            }
                                            Err(e) => sim.status = Some((format!("Restore failed: {e}"), now)),
                                        }
                                    }
                                });
                            });
                        }
                    }
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 260.0).clamp(240.0, 520.0)).show(ui, |ui| {
                        super::home::settings_ui(ui, &mut settings);
                    });
                });
            });
        });
        if live && (close || scrim) {
            settings.save();
            ui_state.pause_menu = false;
        }
    }
    Ok(())
}

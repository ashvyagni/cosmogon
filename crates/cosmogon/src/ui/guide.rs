//! The Guide: what every workspace is for, how to use it, and a button that opens it.
//! Key names come from the live bindings, so a remapped key is described correctly.

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

use super::brand::{self, EMBER, GRAPHITE, INK, INK_DIM, LINE};
use super::UiState;
use crate::input::{Action, Bindings};
use crate::research_workspace::Guidance;

#[derive(Clone, Copy)]
enum Open {
    Research(usize),
    Habitat,
    Vehicles,
    Camera(usize),
    Alerts,
    Performance,
    Palette,
    Create,
    Physics,
}

struct Topic {
    title: &'static str,
    /// One sentence: what this is for.
    lede: &'static str,
}

const TOPICS: [Topic; 10] = [
    Topic { title: "Start here", lede: "Cosmogon simulates a universe you can watch, edit and measure. Four moves get you going." },
    Topic { title: "Moving around", lede: "Fly the camera, pick things, and jump anywhere by name." },
    Topic { title: "Time", lede: "The universe only changes while time runs. You control how fast." },
    Topic { title: "Reading a value", lede: "The inspector on the right shows the selected object; every number says where it came from." },
    Topic { title: "Sandbox tools", lede: "The dock at the bottom changes what a click in space does." },
    Topic { title: "Research workspace", lede: "Edit an object's real parameters, see the models behind them, record, plot, export and run controlled experiments." },
    Topic { title: "Habitat engineering", lede: "Design a crewed surface cabin with finite oxygen, water, food, power and heat, then watch whether it survives." },
    Topic { title: "Supply vehicles", lede: "Design a spacecraft with finite propellant and cargo, fly it through the real world, land it and deliver to a habitat." },
    Topic { title: "Camera, photos & paths", lede: "Frame shots, save viewpoints, author camera paths and take clean photos." },
    Topic { title: "Profiles & files", lede: "What belongs to your profile and where your work is written on disk." },
];

fn step(ui: &mut egui::Ui, n: usize, title: &str, body: &str) {
    ui.horizontal_top(|ui| {
        ui.label(egui::RichText::new(format!("{n:02}")).font(brand::mono(11.0)).color(EMBER));
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).size(14.0).color(INK));
            ui.label(egui::RichText::new(body).size(12.0).color(INK_DIM));
        });
    });
    ui.add_space(8.0);
}

fn open_button(ui: &mut egui::Ui, label: &str, open: Open, out: &mut Option<Open>) {
    if ui.add(egui::Button::new(egui::RichText::new(format!("{label}  {}", super::icon::ARROW_RIGHT)).color(EMBER)).fill(EMBER.gamma_multiply(0.1)).stroke(egui::Stroke::new(1.0_f32, EMBER.gamma_multiply(0.5)))).clicked() {
        *out = Some(open);
    }
}

fn body(ui: &mut egui::Ui, topic: usize, b: &Bindings, level: Guidance, out: &mut Option<Open>) {
    let k = |a: Action| b.label(a);
    let palette = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl+K" };
    match topic {
        0 => {
            step(ui, 1, "Pick something", "Click a world in space or in the list on the left, or type its name in the search bar.");
            step(ui, 2, "Read it", "The inspector on the right shows its orbit, physics, environment, life and history in tabs.");
            step(ui, 3, "Let time run", &format!("{} plays and pauses. Watch orbits, climates and civilizations change.", k(Action::Pause)));
            step(ui, 4, "Open a workspace", "The tabs at the top (Research, Habitat, Vehicles) each open one focused tool. Explore closes them all.");
            ui.add_space(4.0);
            let note = match level {
                Guidance::Explore => "Your profile is set to Explorer: the research workspace hides solver and diagnostic sections until you search for them.",
                Guidance::Learn => "Your profile is set to Learner: research values show how they are calculated, and each tab explains itself.",
                Guidance::Research => "Your profile is set to Researcher: everything is shown and walkthrough text stays out of the way.",
            };
            ui.label(egui::RichText::new(note).size(12.0).italics().color(INK_DIM));
        }
        1 => {
            step(ui, 1, "Fly", &format!("{} {} {} {} move; {} and {} go up and down. Drag with the mouse to turn the view, scroll to zoom.", k(Action::Forward), k(Action::Left), k(Action::Backward), k(Action::Right), k(Action::Up), k(Action::Down)));
            step(ui, 2, "Orbit or free flight", &format!("{} switches between orbiting the selection and free flight. {} returns to orbiting what you selected; {} frames the whole star system.", k(Action::ToggleFlight), k(Action::OrbitSelection), k(Action::ViewSystem)));
            step(ui, 3, "Find by name", "Type in the search bar and press Enter to fly to a world, star or civilization.");
            step(ui, 4, "Command palette", &format!("{palette} lists every panel and action by name. Use it when you don't know where something lives."));
            open_button(ui, "Open command palette", Open::Palette, out);
            ui.add_space(4.0);
            open_button(ui, "Change key bindings", Open::Camera(4), out);
        }
        2 => {
            step(ui, 1, "Play and pause", &format!("{} or the round button bottom-left.", k(Action::Pause)));
            step(ui, 2, "Speed", &format!("{} / {} or the slider. The label shows simulated time per real second.", k(Action::SpeedUp), k(Action::SpeedDown)));
            step(ui, 3, "Auto-slow", "When a milestone event happens at high speed, time drops back so you can see it. Untick auto-slow to keep your speed.");
            step(ui, 4, "Timeline", "The strip above the clock collects snapshots while time runs. Hover a marker for its details.");
        }
        3 => {
            step(ui, 1, "Inspector tabs", "Overview, Orbit, Physics, Environment, Life, Surface, Civilization, History and Data. Tabs appear only when they apply to the object.");
            step(ui, 2, "Editable values", "Boxed numbers can be edited; derived values update from them. Every edit is undoable.");
            step(ui, 3, "Where a number came from", "The small coloured tag beside a value:");
            egui::Grid::new("guide_states").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
                for (tag, meaning) in [
                    ("MEASURED", "recorded by an instrument or observation"),
                    ("DERIVED", "computed exactly from measured inputs"),
                    ("ESTIMATED", "inferred where the evidence is incomplete"),
                    ("MODELLED", "produced by the physics model"),
                    ("PROCEDURAL", "generated to fill what no data resolves"),
                    ("USER MODIFIED", "edited by you in this session"),
                ] {
                    ui.label(egui::RichText::new(tag).font(brand::mono(10.0)).color(EMBER));
                    ui.label(egui::RichText::new(meaning).size(12.0).color(INK_DIM));
                    ui.end_row();
                }
            });
        }
        4 => {
            step(ui, 1, "Select", "Click to inspect; double-click to fly there.");
            step(ui, 2, "Throw", "Press and drag in space to throw a planet, star, asteroid or black hole.");
            step(ui, 3, "Grab", "Drag an existing object to a new place.");
            step(ui, 4, "Aim", "Aim an object at a target precisely and preview the impact before it happens.");
            step(ui, 5, "Create", "Add an object on an orbit you specify with exact values.");
            step(ui, 6, "Experiments", "Curated what-if experiments, run on your sandbox.");
            ui.horizontal(|ui| {
                open_button(ui, "Create object", Open::Create, out);
                open_button(ui, "Gravity & solver", Open::Physics, out);
            });
        }
        5 => {
            ui.label(egui::RichText::new("Works on the object you have selected. Five tabs, left to right:").size(12.0).color(INK_DIM));
            ui.add_space(6.0);
            let tabs = [
                ("Controls", "Search and edit every typed parameter of the selection (mass, orbit, atmosphere…). Units are switchable; edits are undoable; derived values stay locked to their inputs."),
                ("Models", "Which physics model computes what, the gravity/solver in use, and fixed validation runs against analytic and JPL references."),
                ("Data", "The datasets and papers behind the selection's values, and the provenance state of each one."),
                ("Plots & Export", "Record chosen quantities over time, plot them live, and export CSV plus a reproducibility bundle."),
                ("Experiments", "Freeze a starting state, change one input, run copies in the background and compare outcomes. Your live universe is untouched."),
            ];
            for (i, (name, what)) in tabs.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(380.0);
                        ui.label(egui::RichText::new(*name).size(14.0).color(INK));
                        ui.label(egui::RichText::new(*what).size(12.0).color(INK_DIM));
                    });
                    open_button(ui, "Open", Open::Research(i), out);
                });
                ui.add_space(8.0);
            }
        }
        6 => {
            step(ui, 1, "Build", "Budgets, Controls and Build & import set crew, stores, power and the site. Start from a nominal design and change one thing.");
            step(ui, 2, "Life support", "Oxygen, Water recovery, Humidity, Breach, Installed crops and Maintenance each add one physical process you can switch on.");
            step(ui, 3, "Run and record", "Let time run; Recordings keeps the trajectory. WHY explains each power, heat, water and air transfer.");
            step(ui, 4, "Compare", "In Recordings, switch to Run experiment: it branches the design from one common state and shows paired results side by side.");
            open_button(ui, "Open Habitat engineering", Open::Habitat, out);
        }
        7 => {
            step(ui, 1, "Design", "Set dry mass, tanks, propellant and payload. Burn plan adds constant-Isp burns; Results shows cutoff and delta-v.");
            step(ui, 2, "Fly", "World flight flies the craft in the real system with gravity and finite fuel; Recorded flight replays it exactly.");
            step(ui, 3, "Land", "Approach and Footprint & loads check touchdown speed, terrain contact and support on the feet.");
            step(ui, 4, "Deliver", "Cargo epochs tracks cargo removal between burns; a supported craft can transfer cargo to a habitat in one undoable step.");
            open_button(ui, "Open Supply vehicles", Open::Vehicles, out);
        }
        8 => {
            step(ui, 1, "Navigate", "Flight speed, mouse sensitivity, field of view and exposure.");
            step(ui, 2, "Photo", &format!("{} saves a clean screenshot to Pictures/Cosmogon; the Photo tab sets its options.", k(Action::Photo)));
            step(ui, 3, "Viewpoints", "Save the current view with a name and return to it later.");
            step(ui, 4, "Paths", "Author timed camera paths from saved views and play or scrub them.");
            ui.horizontal(|ui| {
                open_button(ui, "Camera & Photo", Open::Camera(0), out);
                open_button(ui, "Sound & Alerts", Open::Alerts, out);
                open_button(ui, "Performance", Open::Performance, out);
            });
        }
        _ => {
            step(ui, 1, "Yours", "Sandboxes, the research workspace (favourites, plot choices) and the guidance level belong to the profile.");
            step(ui, 2, "Shared on this computer", "Graphics, sound, interface scale and key bindings apply to every profile.");
            step(ui, 3, "Switching", "Open the menu (top left, or Esc), choose Home, then click your name in the top-right corner.");
            step(ui, 4, "Files", "Exports, recordings and reports are written under the data folder below. Nothing is uploaded.");
            ui.label(egui::RichText::new(crate::persistence::data_dir().display().to_string()).font(brand::mono(10.5)).color(INK_DIM));
        }
    }
}

pub fn panel(mut contexts: EguiContexts, mut ui_state: ResMut<UiState>, bindings: Res<Bindings>) -> Result {
    if ui_state.hidden || ui_state.photo_mode {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    // Arrives like a workspace: fades and rises into place; drawn inert while it leaves.
    let k = brand::presence(ctx, "guide", ui_state.guide_open, 0.2);
    if k <= 0.0 {
        return Ok(());
    }
    let live = ui_state.guide_open;
    let level = ui_state.profile.as_ref().map(|p| p.level).unwrap_or_default();
    let mut open = live;
    let mut go = None;
    let screen = ctx.content_rect();
    // Between the top bar and the tool dock, so the dock never sits on the Guide's edge.
    let top = 74.0;
    let h = (screen.height() - top - 190.0).clamp(320.0, 600.0);
    let shadow = ctx.style().visuals.window_shadow;
    egui::Window::new("guide").collapsible(false)
        .title_bar(false)
        .fade_in(false)
        .fade_out(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, top + 12.0 * (1.0 - k)])
        .fixed_size([840.0, h])
        .frame(egui::Frame::new().fill(GRAPHITE.gamma_multiply(k)).stroke(egui::Stroke::new(1.0_f32, LINE.gamma_multiply(k))).corner_radius(10).inner_margin(0)
            .shadow(egui::epaint::Shadow { color: shadow.color.gamma_multiply(k), ..shadow }))
        .show(ctx, |ui| {
            ui.set_opacity(k);
            if !live {
                ui.disable();
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                egui::Frame::new().fill(brand::VOID.gamma_multiply(0.6)).corner_radius(egui::CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }).inner_margin(egui::Margin::symmetric(18, 22)).show(ui, |ui| {
                    ui.set_width(210.0);
                    ui.set_min_height(h - 44.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(brand::caption("guide", EMBER));
                    ui.add_space(12.0);
                    let origin = ui.cursor().min;
                    let mut active = None;
                    for (i, t) in TOPICS.iter().enumerate() {
                        let on = ui_state.guide_topic == i;
                        // Labels unselectable so they don't take the click from the row.
                        let row = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.add(egui::Label::new(egui::RichText::new(format!("{:02}", i + 1)).font(brand::mono(11.0)).color(if on { EMBER } else { INK_DIM })).selectable(false));
                            ui.add(egui::Label::new(egui::RichText::new(t.title).size(13.0).color(if on { INK } else { INK_DIM })).selectable(false)).rect
                        });
                        if on {
                            active = Some(row.inner);
                        }
                        if row.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            ui_state.guide_topic = i;
                        }
                        ui.add_space(6.0);
                    }
                    // The underline glides between topics, like the workspace tabs.
                    if let Some(r) = active {
                        let ctx = ui.ctx().clone();
                        let x0 = ctx.animate_value_with_time(egui::Id::new("guide_nav_u0"), r.left() - origin.x, 0.18);
                        let x1 = ctx.animate_value_with_time(egui::Id::new("guide_nav_u1"), r.right() - origin.x, 0.18);
                        let y = ctx.animate_value_with_time(egui::Id::new("guide_nav_uy"), r.bottom() - origin.y, 0.18) + 2.0;
                        ui.painter().line_segment([origin + egui::vec2(x0, y), origin + egui::vec2(x1, y)], egui::Stroke::new(1.5_f32, EMBER));
                    }
                    });
                });
                egui::Frame::new().inner_margin(egui::Margin { left: 30, right: 26, top: 22, bottom: 22 }).show(ui, |ui| {
                    ui.set_width(840.0 - 246.0 - 56.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    super::brand::settle(ui, "guide_topic", ui_state.guide_topic);
                    let t = &TOPICS[ui_state.guide_topic.min(TOPICS.len() - 1)];
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(t.title).size(24.0).color(INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if brand::close_button(ui).clicked() {
                                open = false;
                            }
                        });
                    });
                    ui.label(egui::RichText::new(t.lede).size(13.0).color(INK_DIM));
                    ui.add_space(14.0);
                    egui::ScrollArea::vertical().max_height(h - 130.0).show(ui, |ui| body(ui, ui_state.guide_topic, &bindings, level, &mut go));
                    });
                });
            });
        });
    // Esc is handled in hud::keyboard so it closes the guide without also opening the pause menu.
    if let Some(target) = go {
        open = false;
        match target {
            Open::Research(tab) => ui_state.research_requested = Some(tab),
            Open::Habitat => ui_state.habitat_open = true,
            Open::Vehicles => ui_state.vehicle_open = true,
            Open::Camera(tab) => {
                ui_state.camera_open = true;
                ui_state.camera_tab = tab;
            }
            Open::Alerts => ui_state.alerts_open = true,
            Open::Performance => ui_state.performance_open = true,
            Open::Palette => ui_state.palette_open = true,
            Open::Create => ui_state.create_open = true,
            Open::Physics => ui_state.physics_open = true,
        }
    }
    if live {
        ui_state.guide_open = open;
    }
    Ok(())
}

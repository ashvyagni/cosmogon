//! The application shell: cinematic intro, HOME, the new-sandbox workflow, the sandbox
//! library (load, duplicate, rename, delete, checkpoints), the real-universe view,
//! curated scenarios, settings and credits. See docs/UI_SYSTEM.md.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy_egui::{egui, EguiContexts, EguiTextureHandle};
use cosmogon_sim::astro::dynamics::PhysicsPreset;
use cosmogon_sim::sandbox::WHAT_IFS;
use cosmogon_sim::universe::{EnabledSystems, LIFE_PRESETS};
use cosmogon_sim::{Scenario, UniverseSettings};

use super::{brand, UiState, ACCENT, ACCENT_DIM, DANGER, MUTED, TEXT};
use crate::persistence::{self, list_saves, list_sandboxes, GraphicsPreset, Manifest, SandboxEntry, UserSettings};
use crate::sim::{begin_load_legacy, begin_new, begin_open_sandbox, begin_reference, MenuMessage, NewSandbox, PendingUniverse};
use crate::state::AppState;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum MenuScreen {
    #[default]
    Home,
    NewSandbox,
    Load,
    Scenarios,
    Settings,
    Credits,
    Profiles,
}

/// Sandbox templates (docs/SANDBOX_VISION.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Template {
    #[default]
    SolarSystemLab,
    DawnOfHumanity,
    HabitableWorld,
    ProceduralSystem,
    ProceduralNeighbourhood,
    EmptySystem,
    Custom,
}

impl Template {
    pub const ALL: [Template; 7] = [Self::SolarSystemLab, Self::DawnOfHumanity, Self::HabitableWorld, Self::ProceduralSystem, Self::ProceduralNeighbourhood, Self::EmptySystem, Self::Custom];
    fn title(self) -> &'static str {
        match self {
            Self::SolarSystemLab => "Solar System Lab",
            Self::DawnOfHumanity => "Dawn of Humanity",
            Self::HabitableWorld => "Habitable World Experiment",
            Self::ProceduralSystem => "Procedural Star System",
            Self::ProceduralNeighbourhood => "Stellar Neighbourhood",
            Self::EmptySystem => "Empty System",
            Self::Custom => "Custom",
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Self::SolarSystemLab => "REAL DATA · N-BODY",
            Self::DawnOfHumanity => "REAL SOLAR SYSTEM · CIVILIZATION",
            Self::HabitableWorld => "LIFE · CIVILIZATION",
            Self::ProceduralSystem => "PROCEDURAL",
            Self::ProceduralNeighbourhood => "PROCEDURAL · MANY STARS",
            Self::EmptySystem => "BUILD YOUR OWN",
            Self::Custom => "EXPERT",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::SolarSystemLab => "Today's Solar System from NASA/JPL Horizons state vectors (1 Jan 2026), with dynamic N-body gravity. Earth has its present biosphere.",
            Self::DawnOfHumanity => "The real Solar System 200,000 years ago with early humans. Their history — technology, nations, wars — unfolds from here.",
            Self::HabitableWorld => "A star with an Earth-like world already rich in complex life. Will intelligence emerge?",
            Self::ProceduralSystem => "One physically plausible star system generated from a seed.",
            Self::ProceduralNeighbourhood => "Dozens of procedurally generated star systems with realistic statistics. (A full galaxy arrives in milestone S5.)",
            Self::EmptySystem => "A Sun-like star alone. Add planets, moons and asteroids yourself.",
            Self::Custom => "Every option: scenario, seed, number of stars, life and technology rates, physics.",
        }
    }
    fn scenario(self) -> Scenario {
        match self {
            Self::SolarSystemLab => Scenario::SolarSystemLab,
            Self::DawnOfHumanity => Scenario::Sol,
            Self::HabitableWorld => Scenario::GardenWorld,
            Self::ProceduralSystem => Scenario::StarSystem,
            Self::ProceduralNeighbourhood | Self::Custom => Scenario::Neighbourhood,
            Self::EmptySystem => Scenario::EmptySystem,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::SolarSystemLab => "solar_system_lab",
            Self::DawnOfHumanity => "dawn_of_humanity",
            Self::HabitableWorld => "habitable_world",
            Self::ProceduralSystem => "procedural_system",
            Self::ProceduralNeighbourhood => "procedural_neighbourhood",
            Self::EmptySystem => "empty_system",
            Self::Custom => "custom",
        }
    }
    /// Dynamic gravity on by default where users are expected to edit right away.
    fn default_nbody(self) -> bool {
        matches!(self, Self::SolarSystemLab | Self::ProceduralSystem | Self::EmptySystem)
    }
    fn uses_seed(self) -> bool {
        !matches!(self, Self::SolarSystemLab | Self::EmptySystem)
    }
}

/// The new-sandbox form.
#[derive(Clone, Debug)]
pub struct NewForm {
    pub template: Template,
    pub name: String,
    pub description: String,
    pub seed: u64,
    pub nbody: bool,
    pub preset: PhysicsPreset,
    pub life: bool,
    pub civilization: bool,
    pub life_preset: usize,
    pub tech_rate: f64,
    pub resources: f64,
    pub systems: u32,
    pub scenario: Scenario,
}

impl Default for NewForm {
    fn default() -> Self {
        let mut f = Self {
            template: Template::SolarSystemLab,
            name: String::new(),
            description: String::new(),
            seed: 2026,
            nbody: true,
            preset: PhysicsPreset::Balanced,
            life: true,
            civilization: true,
            life_preset: 0,
            tech_rate: 1.0,
            resources: 1.0,
            systems: 24,
            scenario: Scenario::SolarSystemLab,
        };
        f.pick(Template::SolarSystemLab);
        f
    }
}

impl NewForm {
    fn pick(&mut self, t: Template) {
        self.template = t;
        self.name = t.title().to_string();
        self.nbody = t.default_nbody();
        self.scenario = t.scenario();
    }
}

/// Thumbnails loaded into egui, by sandbox id.
#[derive(Default)]
pub struct Thumbs(pub HashMap<String, Option<(Handle<Image>, egui::TextureId)>>);

fn card(ui: &mut egui::Ui, selected: bool, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let stroke = if selected { egui::Stroke::new(1.5_f32, ACCENT) } else { egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(34, 37, 46)) };
    egui::Frame::new()
        .fill(if selected { egui::Color32::from_rgb(26, 22, 14) } else { egui::Color32::from_rgb(15, 17, 22) })
        .stroke(stroke)
        .corner_radius(8)
        .inner_margin(14)
        .show(ui, |ui| ui.vertical(add))
        .response
        .interact(egui::Sense::click())
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).strong().size(15.0).color(egui::Color32::from_rgb(20, 14, 4))).fill(ACCENT).min_size(egui::vec2(180.0, 36.0)))
}

fn ago(unix: u64) -> String {
    let d = persistence::now_unix().saturating_sub(unix);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86_399 => format!("{} h ago", d / 3600),
        _ => format!("{} days ago", d / 86_400),
    }
}

enum HomeAction {
    Screen(MenuScreen),
    Continue,
    Reference,
    Tour,
    Quit,
}

/// One HOME row: mono index, label, and a plain sentence saying what it does.
fn home_row(ui: &mut egui::Ui, index: usize, label: &str, desc: &str, selected: bool, enabled: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(470.0, 54.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let hot = ui.ctx().animate_bool_with_time(r.id, enabled && (r.hovered() || selected), 0.16);
    let p = ui.painter();
    let x = rect.left() + 34.0 + 8.0 * hot;
    let dim = if enabled { 1.0 } else { 0.4 };
    p.text(egui::pos2(rect.left(), rect.top() + 9.0), egui::Align2::LEFT_TOP, format!("{index:02}"), brand::mono(11.0), brand::lerp(brand::INK_DIM, brand::EMBER, hot).gamma_multiply(dim));
    let title = p.layout_no_wrap(label.to_uppercase(), egui::FontId::proportional(18.0), if selected { brand::EMBER } else { brand::INK.gamma_multiply(dim) });
    let title_w = title.size().x;
    p.galley(egui::pos2(x, rect.top() + 4.0), title, brand::INK);
    p.text(egui::pos2(x, rect.top() + 30.0), egui::Align2::LEFT_TOP, desc, egui::FontId::proportional(12.0), brand::INK_DIM.gamma_multiply(if enabled { 0.75 + 0.25 * hot } else { 0.7 }));
    if hot > 0.01 {
        let y = rect.top() + 26.0;
        p.line_segment([egui::pos2(x, y), egui::pos2(x + title_w * hot, y)], egui::Stroke::new(1.5_f32, brand::EMBER));
    }
    if enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r }
}

#[allow(clippy::too_many_arguments)]
pub fn main_menu(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    mut settings: ResMut<UserSettings>,
    mut msg: ResMut<MenuMessage>,
    mut exit: MessageWriter<AppExit>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
    mut thumbs: Local<Thumbs>,
    mut fluid: ResMut<super::fluid::Fluid>,
    mut workspace: ResMut<crate::research_workspace::ResearchWorkspace>,
) -> Result {
    // Thumbnails need the egui texture registry before the context is borrowed.
    if ui_state.menu == MenuScreen::Load {
        let wanted: Vec<SandboxEntry> = ui_state.sandboxes.iter().filter(|e| e.has_thumbnail && !thumbs.0.contains_key(&e.manifest.id)).cloned().collect();
        for e in wanted {
            let tex = std::fs::read(e.manifest.thumbnail_path()).ok().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|img| {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let image = Image::new(
                    bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    bevy::render::render_resource::TextureDimension::D2,
                    rgba.into_raw(),
                    TextureFormat::Rgba8UnormSrgb,
                    bevy::asset::RenderAssetUsages::RENDER_WORLD | bevy::asset::RenderAssetUsages::MAIN_WORLD,
                );
                let handle = images.add(image);
                let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
                (handle, id)
            });
            thumbs.0.insert(e.manifest.id.clone(), tex);
        }
    }
    let now = time.elapsed_secs_f64();
    let t = now as f32;
    let ctx = contexts.ctx_mut()?;
    let s = &mut *ui_state;
    fluid.run(ctx, time.delta_secs(), 1.0);
    // Scrim under the menu column so the text stays readable over dense dye.
    {
        let r = ctx.content_rect();
        let mut mesh = egui::Mesh::default();
        // Solid behind the text column, then a long fade so the dye still reads as one field.
        let hold = r.left() + r.width() * 0.36;
        let edge = r.left() + r.width() * 0.62;
        // Bright dye shows through far more than the alpha suggests, so the scrim is dense.
        let dark = brand::VOID.gamma_multiply(0.94);
        for (x, c) in [(r.left(), dark), (hold, dark), (edge, egui::Color32::TRANSPARENT)] {
            mesh.colored_vertex(egui::pos2(x, r.top()), c);
            mesh.colored_vertex(egui::pos2(x, r.bottom()), c);
        }
        for i in 0..2u32 {
            let a = i * 2;
            mesh.add_triangle(a, a + 2, a + 3);
            mesh.add_triangle(a, a + 3, a + 1);
        }
        ctx.layer_painter(egui::LayerId::background()).add(egui::Shape::mesh(mesh));
    }

    // Intro: the mark draws itself out of the void while the fluid wakes up behind it.
    let intro_len = 2.8;
    let start = *s.intro_started.get_or_insert(now);
    let in_intro = settings.intro && now - start < intro_len && !s.intro_skipped;
    if in_intro {
        if ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
            s.intro_skipped = true;
        }
        let k = ((now - start) / intro_len) as f32;
        brand::curtain(ctx, 1.0 - k * 0.9);
        let alpha = (k / 0.4).min(1.0) * (1.0 - ((k - 0.82) / 0.18).clamp(0.0, 1.0));
        egui::Area::new(egui::Id::new("intro")).order(egui::Order::Debug).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                brand::wordmark(ui, 54.0, t, alpha);
                ui.add_space(14.0);
                ui.label(egui::RichText::new("a universe that remembers").size(16.0).italics().color(brand::EMBER.gamma_multiply(alpha)));
            });
        });
        ctx.request_repaint();
        return Ok(());
    }

    if s.menu == MenuScreen::Profiles {
        super::profile_screen::screen(ctx, s, &mut workspace, now, t);
        return Ok(());
    }

    let latest = list_sandboxes().into_iter().next();
    egui::Area::new(egui::Id::new("home_head")).anchor(egui::Align2::LEFT_TOP, [56.0, 44.0]).show(ctx, |ui| {
        brand::wordmark(ui, 30.0, t, 1.0);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(52.0);
            ui.label(egui::RichText::new("a universe that remembers").size(13.0).italics().color(brand::EMBER));
        });
    });

    // The content sheet covers this corner (its close button lands on the avatar), so the
    // profile fades out as the sheet slides in.
    let sheet_k = ctx.animate_bool_with_time(egui::Id::new("home_sheet"), s.menu != MenuScreen::Home, 0.28);
    if let Some(p) = s.profile.clone().filter(|_| sheet_k < 1.0) {
        egui::Area::new(egui::Id::new("home_profile")).anchor(egui::Align2::RIGHT_TOP, [-48.0, 44.0]).show(ctx, |ui| {
            ui.set_opacity(1.0 - sheet_k);
            let r = ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = brand::avatar(ui, &p.initial(), p.color32(), 38.0);
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        ui.label(egui::RichText::new(&p.display_name).size(14.0).color(brand::INK));
                        ui.label(brand::caption(super::profile_screen::level_name(p.level), brand::INK_DIM));
                    });
                    r
                })
                .inner;
            if r.on_hover_text("Switch profile, create a new one, or change your name, guidance level and PIN").clicked() {
                s.menu = MenuScreen::Profiles;
            }
        });
    }

    let items: [(&str, String, Option<HomeAction>, Option<MenuScreen>); 8] = [
        ("Continue", latest.as_ref().map(|l| format!("Reopen {} at {}.", l.manifest.name, l.manifest.sim_date)).unwrap_or_else(|| "Nothing saved yet. Start a new sandbox first.".into()), latest.as_ref().map(|_| HomeAction::Continue), None),
        ("New sandbox", "Start from a template: our Solar System, a habitable world, or a procedural system.".into(), Some(HomeAction::Screen(MenuScreen::NewSandbox)), Some(MenuScreen::NewSandbox)),
        ("Library", "Open, duplicate, rename, delete or roll back your saved sandboxes.".into(), Some(HomeAction::Screen(MenuScreen::Load)), Some(MenuScreen::Load)),
        ("Real universe", "Read-only observed data: JPL ephemerides, nearby Gaia stars, known exoplanets.".into(), Some(HomeAction::Reference), None),
        ("Scenarios", "Guided tours and curated experiments, set up with the same tools you have.".into(), Some(HomeAction::Screen(MenuScreen::Scenarios)), Some(MenuScreen::Scenarios)),
        ("Guided tour", "Three minutes: the real Solar System, then out past the Milky Way.".into(), Some(HomeAction::Tour), None),
        ("Settings", "Graphics quality, interface scale, sound, units and the intro.".into(), Some(HomeAction::Screen(MenuScreen::Settings)), Some(MenuScreen::Settings)),
        ("Credits", "Data sources, fonts and licences.".into(), Some(HomeAction::Screen(MenuScreen::Credits)), Some(MenuScreen::Credits)),
    ];
    let mut action = None;
    egui::Area::new(egui::Id::new("home_menu")).anchor(egui::Align2::LEFT_TOP, [56.0, 170.0]).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for (i, (label, desc, act, screen)) in items.into_iter().enumerate() {
            let selected = screen.is_some_and(|sc| sc == s.menu);
            if home_row(ui, i + 1, label, &desc, selected, act.is_some()).clicked() {
                action = act;
            }
        }
        ui.add_space(14.0);
        if ui.add(egui::Label::new(egui::RichText::new("QUIT").font(brand::mono(11.0)).color(brand::INK_DIM).extra_letter_spacing(2.0)).sense(egui::Sense::click())).on_hover_text("Close Cosmogon").clicked() {
            action = Some(HomeAction::Quit);
        }
        if let Some(m) = &msg.0 {
            ui.add_space(12.0);
            ui.colored_label(brand::SIGNAL, m);
        }
    });
    egui::Area::new(egui::Id::new("home_foot")).anchor(egui::Align2::LEFT_BOTTOM, [56.0, -30.0]).show(ctx, |ui| {
        let last = latest.as_ref().map(|l| format!("  ·  last opened {} {}", l.manifest.name, ago(l.manifest.modified_unix))).unwrap_or_default();
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.label(brand::caption(&format!("v{}  ·  move the cursor to stir the fluid{last}", env!("CARGO_PKG_VERSION")), brand::INK_DIM.gamma_multiply(0.7)));
    });

    if let Some(a) = action {
        msg.0 = None;
        match a {
            HomeAction::Continue => {
                if let Some(l) = &latest {
                    begin_open_sandbox(&mut commands, &mut next, l.manifest.clone(), None);
                }
            }
            HomeAction::Reference => begin_reference(&mut commands, &mut next),
            HomeAction::Tour => start_tour(&mut commands, &mut next, 0),
            HomeAction::Quit => {
                exit.write(AppExit::Success);
            }
            HomeAction::Screen(sc) => {
                s.menu = if s.menu == sc { MenuScreen::Home } else { sc };
                if sc == MenuScreen::Load {
                    s.sandboxes = list_sandboxes();
                    s.saves = list_saves();
                }
            }
        }
    }

    // ── Content sheet: slides in from the right over the fluid ──
    let open = s.menu != MenuScreen::Home;
    let k = ctx.animate_bool_with_time(egui::Id::new("home_sheet"), open, 0.28);
    if k <= 0.001 {
        return Ok(());
    }
    if open {
        s.last_sheet = s.menu;
    }
    let shown = s.last_sheet;
    let screen = ctx.content_rect();
    let width = 720.0_f32.min(screen.width() - 560.0).max(480.0);
    let ease = 1.0 - (1.0 - k).powi(3);
    let left = screen.right() - width * ease;
    egui::Area::new(egui::Id::new("home_sheet_area")).fixed_pos(egui::pos2(left, screen.top())).constrain(false).order(egui::Order::Foreground).show(ctx, |ui| {
        let rect = egui::Rect::from_min_size(egui::pos2(left, screen.top()), egui::vec2(width, screen.height()));
        ui.painter().rect_filled(rect, 0.0, brand::GRAPHITE.gamma_multiply(0.97 * ease));
        ui.painter().line_segment([rect.left_top(), rect.left_bottom()], egui::Stroke::new(1.0_f32, brand::EMBER.gamma_multiply(0.5 * ease)));
        let inner = egui::Rect::from_min_max(rect.min + egui::vec2(40.0, 36.0), rect.max - egui::vec2(36.0, 24.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.set_clip_rect(rect);
            let (n, crumb) = match shown {
                MenuScreen::NewSandbox => (2, "new sandbox"),
                MenuScreen::Load => (3, "library"),
                MenuScreen::Scenarios => (5, "scenarios"),
                MenuScreen::Settings => (7, "settings"),
                MenuScreen::Credits => (8, "credits"),
                _ => (0, ""),
            };
            ui.horizontal(|ui| {
                ui.label(brand::caption(&format!("{n:02} / {crumb}"), brand::EMBER));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Label::new(egui::RichText::new(super::icon::X).size(16.0).color(brand::INK_DIM)).sense(egui::Sense::click())).on_hover_text("Close (Esc)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        s.menu = MenuScreen::Home;
                    }
                });
            });
            ui.add_space(14.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match shown {
                MenuScreen::NewSandbox => new_sandbox(ui, s, &mut commands, &mut next),
                MenuScreen::Load => load_screen(ui, s, &thumbs, &mut commands, &mut next),
                MenuScreen::Scenarios => scenarios(ui, s, &mut commands, &mut next),
                MenuScreen::Settings => {
                    settings_ui(ui, &mut settings);
                    ui.add_space(12.0);
                    if ui.button("Save settings").clicked() {
                        settings.save();
                    }
                }
                MenuScreen::Credits => credits(ui),
                MenuScreen::Home | MenuScreen::Profiles => {}
            });
        });
    });
    Ok(())
}

fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(egui::RichText::new(title).size(26.0).strong().color(TEXT));
    ui.label(egui::RichText::new(sub).size(13.0).color(MUTED));
    ui.add_space(16.0);
}

fn new_sandbox(ui: &mut egui::Ui, s: &mut UiState, commands: &mut Commands, next: &mut NextState<AppState>) {
    heading(ui, "New sandbox", "Choose where your experiment begins. Everything can be changed once it is running.");
    egui::Grid::new("templates").num_columns(2).spacing([12.0, 12.0]).show(ui, |ui| {
        for (i, t) in Template::ALL.iter().enumerate() {
            let selected = s.form.template == *t;
            let r = card(ui, selected, |ui| {
                ui.set_width(286.0);
                ui.set_height(92.0);
                ui.label(egui::RichText::new(t.tag()).size(9.5).color(if selected { ACCENT } else { ACCENT_DIM }).strong().extra_letter_spacing(1.5));
                ui.label(egui::RichText::new(t.title()).size(16.0).strong().color(TEXT));
                ui.label(egui::RichText::new(t.description()).size(11.5).color(MUTED));
            });
            if r.clicked() {
                s.form.pick(*t);
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
    ui.add_space(18.0);
    ui.separator();
    ui.add_space(10.0);
    let f = &mut s.form;
    egui::Grid::new("form").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
        ui.label(egui::RichText::new("Name").color(MUTED));
        ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(420.0));
        ui.end_row();
        ui.label(egui::RichText::new("Description").color(MUTED));
        ui.add(egui::TextEdit::multiline(&mut f.description).desired_rows(2).desired_width(420.0).hint_text("What are you testing?"));
        ui.end_row();
        if f.template.uses_seed() {
            ui.label(egui::RichText::new("Seed").color(MUTED));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut f.seed).speed(1.0));
                if ui.button("Random").clicked() {
                    f.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64 % 1_000_000).unwrap_or(1);
                }
            });
            ui.end_row();
        }
        ui.label(egui::RichText::new("Gravity").color(MUTED));
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut f.nbody, false, "Fixed orbits (Kepler)");
                ui.selectable_value(&mut f.nbody, true, "Dynamic (N-body)");
            });
            if f.nbody {
                egui::ComboBox::from_id_salt("preset").selected_text(f.preset.label()).show_ui(ui, |ui| {
                    for p in PhysicsPreset::ALL {
                        ui.selectable_value(&mut f.preset, p, p.label()).on_hover_text(p.description());
                    }
                });
                ui.label(egui::RichText::new(f.preset.description()).size(11.0).color(MUTED));
            } else {
                ui.label(egui::RichText::new("Analytic orbits: exact and fast at any speed, but bodies do not pull on each other. Editing anything switches that system to N-body.").size(11.0).color(MUTED));
            }
        });
        ui.end_row();
        ui.label(egui::RichText::new("Simulate").color(MUTED));
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.life, "Life");
            ui.add_enabled(f.life, egui::Checkbox::new(&mut f.civilization, "Civilizations"));
        });
        ui.end_row();
        if f.template == Template::Custom {
            ui.label(egui::RichText::new("Scenario").color(MUTED));
            egui::ComboBox::from_id_salt("scn").selected_text(f.scenario.label()).show_ui(ui, |ui| {
                for sc in Scenario::ALL {
                    ui.selectable_value(&mut f.scenario, sc, sc.label());
                }
            });
            ui.end_row();
            ui.label(egui::RichText::new("Star systems").color(MUTED));
            ui.add(egui::Slider::new(&mut f.systems, 4..=64));
            ui.end_row();
            ui.label(egui::RichText::new("Life").color(MUTED));
            egui::ComboBox::from_id_salt("life").selected_text(LIFE_PRESETS[f.life_preset].0).show_ui(ui, |ui| {
                for (i, p) in LIFE_PRESETS.iter().enumerate() {
                    ui.selectable_value(&mut f.life_preset, i, p.0).on_hover_text(p.3);
                }
            });
            ui.end_row();
            ui.label(egui::RichText::new("Technology pace").color(MUTED));
            ui.add(egui::Slider::new(&mut f.tech_rate, 0.25..=4.0).logarithmic(true));
            ui.end_row();
            ui.label(egui::RichText::new("Resources").color(MUTED));
            ui.add(egui::Slider::new(&mut f.resources, 0.25..=4.0).logarithmic(true));
            ui.end_row();
        }
    });
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if primary_button(ui, "Create sandbox").clicked() {
            let f = s.form.clone();
            let (_, life, intel, _) = LIFE_PRESETS[f.life_preset];
            let settings = UniverseSettings {
                seed: f.seed,
                scenario: f.scenario,
                system_count: f.systems,
                life_rate: life,
                intelligence_rate: intel,
                tech_rate: f.tech_rate,
                resource_abundance: f.resources,
                physics: f.nbody.then(|| f.preset.settings()),
                systems: EnabledSystems { life: f.life, civilization: f.life && f.civilization },
            };
            let name = if f.name.trim().is_empty() { f.template.title().to_string() } else { f.name.trim().to_string() };
            begin_new(commands, next, NewSandbox { settings, advance_years: 0.0, name, description: f.description.clone(), template: f.template.id().into(), what_if: None, persist: true });
        }
        if ui.button("Cancel").clicked() {
            s.menu = MenuScreen::Home;
        }
    });
}

fn load_screen(ui: &mut egui::Ui, s: &mut UiState, thumbs: &Thumbs, commands: &mut Commands, next: &mut NextState<AppState>) {
    heading(ui, "Your sandboxes", "Every experiment is saved in its own folder with autosaves and checkpoints.");
    if s.sandboxes.is_empty() {
        ui.label(egui::RichText::new("No sandboxes yet. Create one with NEW SANDBOX.").color(MUTED));
    }
    let mut refresh = false;
    for e in s.sandboxes.clone() {
        let m = &e.manifest;
        egui::Frame::new().fill(egui::Color32::from_rgb(15, 17, 22)).stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(34, 37, 46))).corner_radius(8).inner_margin(12).show(ui, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                let size = egui::vec2(176.0, 99.0);
                match thumbs.0.get(&m.id).and_then(|t| t.as_ref()) {
                    Some((_, id)) => {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(*id, size)).corner_radius(4));
                    }
                    None => {
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.painter().rect_filled(rect, 4.0, egui::Color32::from_rgb(24, 27, 34));
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "no preview", egui::FontId::proportional(11.0), MUTED);
                    }
                }
                ui.vertical(|ui| {
                    if s.rename.as_ref().is_some_and(|(id, _)| id == &m.id) {
                        let (_, buf) = s.rename.as_mut().unwrap();
                        let r = ui.add(egui::TextEdit::singleline(buf).desired_width(300.0));
                        if r.lost_focus() {
                            let mut mm = m.clone();
                            let name = buf.trim().to_string();
                            if !name.is_empty() {
                                let _ = persistence::rename_sandbox(&mut mm, &name);
                            }
                            s.rename = None;
                            refresh = true;
                        }
                    } else {
                        ui.label(egui::RichText::new(&m.name).size(16.0).strong().color(TEXT));
                    }
                    if !m.description.is_empty() {
                        ui.label(egui::RichText::new(&m.description).size(11.5).color(MUTED));
                    }
                    ui.label(egui::RichText::new(format!("{} · {} · {} gravity{} · edited {}", m.sim_date, m.template.replace('_', " "), m.physics.model, if m.edits > 0 { format!(" · {} changes", m.edits) } else { String::new() }, ago(m.modified_unix))).size(11.0).color(MUTED));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Open").strong()).fill(egui::Color32::from_rgb(70, 54, 24))).clicked() {
                            begin_open_sandbox(commands, next, m.clone(), None);
                        }
                        if ui.button("Duplicate").on_hover_text("A separate copy you can take in another direction (a branch).").clicked() {
                            let _ = persistence::duplicate_sandbox(m, &format!("{} (copy)", m.name));
                            refresh = true;
                        }
                        if ui.button("Rename").clicked() {
                            s.rename = Some((m.id.clone(), m.name.clone()));
                        }
                        if !m.checkpoints.is_empty() && ui.button(format!("Checkpoints ({})", m.checkpoints.len())).clicked() {
                            s.open_checkpoints = if s.open_checkpoints.as_deref() == Some(&m.id) { None } else { Some(m.id.clone()) };
                        }
                        if s.confirm_delete.as_deref() == Some(&m.id) {
                            if ui.add(egui::Button::new(egui::RichText::new("Delete permanently").color(DANGER))).clicked() {
                                let _ = persistence::delete_sandbox(m);
                                s.confirm_delete = None;
                                refresh = true;
                            }
                            if ui.button("Keep").clicked() {
                                s.confirm_delete = None;
                            }
                        } else if ui.button("Delete…").clicked() {
                            s.confirm_delete = Some(m.id.clone());
                        }
                    });
                    if s.open_checkpoints.as_deref() == Some(&m.id) {
                        for c in m.checkpoints.iter().rev() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("· {} — {}", c.label, c.sim_date)).size(11.5));
                                if ui.small_button("Open").clicked() {
                                    begin_open_sandbox(commands, next, m.clone(), Some(m.dir().join(&c.file)));
                                }
                            });
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
    if !s.saves.is_empty() {
        ui.add_space(14.0);
        ui.label(egui::RichText::new("FROM EARLIER VERSIONS").size(11.0).color(ACCENT).strong());
        for sv in s.saves.clone() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{} — {} · {}", sv.header.name, sv.header.scenario, sv.header.date)).size(12.0));
                if ui.small_button("Import").on_hover_text("Opens it; it becomes a sandbox the first time you save.").clicked() {
                    begin_load_legacy(commands, next, sv.path.clone());
                }
            });
        }
    }
    if refresh {
        s.sandboxes = list_sandboxes();
    }
}

/// Open a tour's sandbox (not saved to the library) and start narrating.
pub fn start_tour(commands: &mut Commands, next: &mut NextState<AppState>, index: usize) {
    let t = &super::tour::TOURS[index];
    let settings = UniverseSettings { seed: 1, scenario: Scenario::SolarSystemLab, physics: Some(PhysicsPreset::Balanced.settings()), ..Default::default() };
    begin_new(commands, next, NewSandbox { settings, advance_years: 0.0, name: t.title.into(), description: t.blurb.into(), template: "solar_system_lab".into(), what_if: t.what_if.map(Into::into), persist: false });
    commands.insert_resource(super::tour::ActiveTour { tour: index, step: 0, applied: None });
}

fn scenarios(ui: &mut egui::Ui, s: &mut UiState, commands: &mut Commands, next: &mut NextState<AppState>) {
    heading(ui, "Scenarios", "Guided tours for a first look, and curated experiments — ordinary sandboxes set up with the same tools you have. Nothing is scripted.");
    ui.label(egui::RichText::new("GUIDED TOURS").size(11.0).color(ACCENT).strong());
    for (i, t) in super::tour::TOURS.iter().enumerate() {
        let r = card(ui, false, |ui| {
            ui.set_width(610.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(super::icon::COMPASS).size(18.0).color(ACCENT));
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(t.title).size(15.0).strong().color(TEXT));
                    ui.label(egui::RichText::new(format!("{} · {} steps", t.blurb, t.steps.len())).size(11.5).color(MUTED));
                });
            });
        });
        if r.on_hover_text("Start this tour").clicked() {
            start_tour(commands, next, i);
        }
        ui.add_space(6.0);
    }
    ui.add_space(10.0);
    ui.label(egui::RichText::new("EXPERIMENTS").size(11.0).color(ACCENT).strong());
    for w in WHAT_IFS {
        let r = card(ui, false, |ui| {
            ui.set_width(610.0);
            ui.label(egui::RichText::new(w.title).size(15.0).strong().color(TEXT));
            ui.label(egui::RichText::new(w.description).size(11.5).color(MUTED));
        });
        if r.on_hover_text("Click to create this sandbox").clicked() {
            let settings = UniverseSettings { seed: 1, scenario: Scenario::SolarSystemLab, physics: Some(PhysicsPreset::Balanced.settings()), ..Default::default() };
            begin_new(commands, next, NewSandbox { settings, advance_years: 0.0, name: w.title.trim_end_matches('?').to_string(), description: w.description.into(), template: "solar_system_lab".into(), what_if: Some(w.id.into()), persist: true });
        }
        ui.add_space(6.0);
    }
    ui.add_space(10.0);
    ui.label(egui::RichText::new("STORY STARTS").size(11.0).color(ACCENT).strong());
    for t in [Template::DawnOfHumanity, Template::HabitableWorld, Template::ProceduralNeighbourhood] {
        let r = card(ui, false, |ui| {
            ui.set_width(610.0);
            ui.label(egui::RichText::new(t.title()).size(15.0).strong().color(TEXT));
            ui.label(egui::RichText::new(t.description()).size(11.5).color(MUTED));
        });
        if r.clicked() {
            s.form.pick(t);
            s.menu = MenuScreen::NewSandbox;
        }
        ui.add_space(6.0);
    }
}

fn credits(ui: &mut egui::Ui) {
    heading(ui, "Credits", "Cosmogon is free software (MIT or Apache-2.0).");
    for (title, body) in [
        ("Solar System data", "NASA/JPL Horizons On-Line Ephemeris System — planetary ephemeris DE441 and JPL satellite solutions. Physical parameters: NASA Goddard planetary fact sheets."),
        ("Earth relief", "NOAA National Centers for Environmental Information — ETOPO5 global relief (public domain)."),
        ("Physical constants", "IAU 2012/2015 resolutions; CODATA 2018."),
        ("Science", "Impact scaling after Collins, Melosh & Marcus (2005); climate effects after Toon et al. (1997) and Brugger et al. (2017); integrator after Yoshida (1990). Full references in docs/PHYSICS_ENGINE.md."),
        ("Engine", "Built with Rust, Bevy, wgpu and egui."),
    ] {
        ui.label(egui::RichText::new(title.to_uppercase()).size(11.0).color(ACCENT).strong());
        ui.label(egui::RichText::new(body).size(12.5).color(TEXT));
        ui.add_space(10.0);
    }
}

pub fn settings_ui(ui: &mut egui::Ui, settings: &mut UserSettings) {
    ui.label(egui::RichText::new("Settings").size(19.0).color(brand::INK));
    ui.add_space(8.0);
    egui::Grid::new("settings").num_columns(2).spacing([14.0, 9.0]).show(ui, |ui| {
        ui.label("Sound");
        ui.add(egui::Slider::new(&mut settings.sound_volume, 0.0..=1.0).show_value(false));
        ui.end_row();
        ui.label("Graphics");
        ui.horizontal(|ui| {
            for g in GraphicsPreset::ALL {
                ui.selectable_value(&mut settings.graphics, g, g.label());
            }
        });
        ui.end_row();
        ui.label("Interface scale");
        ui.add(egui::Slider::new(&mut settings.ui_scale, 0.75..=1.75));
        ui.end_row();
        ui.label("Interface mode");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut settings.advanced, false, "Simple");
            ui.selectable_value(&mut settings.advanced, true, "Advanced");
        });
        ui.end_row();
        use super::units::{units, Quantity};
        for (label, q, value) in [("Mass unit", Quantity::Mass, &mut settings.mass_unit), ("Distance unit", Quantity::Length, &mut settings.distance_unit), ("Speed unit", Quantity::Speed, &mut settings.speed_unit), ("Temperature unit", Quantity::Temperature, &mut settings.temperature_unit)] {
            ui.label(label);
            egui::ComboBox::from_id_salt(label).selected_text(units(q)[(*value).min(units(q).len() - 1)].label).show_ui(ui, |ui| {
                for (i, u) in units(q).iter().enumerate() {
                    ui.selectable_value(value, i, u.label);
                }
            });
            ui.end_row();
        }
        ui.label("Autosave (minutes)");
        ui.add(egui::Slider::new(&mut settings.autosave_minutes, 0.0..=30.0));
        ui.end_row();
        ui.label("Slow down for milestones");
        ui.checkbox(&mut settings.auto_slow, "");
        ui.end_row();
        ui.label("Intro animation");
        ui.checkbox(&mut settings.intro, "");
        ui.end_row();
        ui.label("Detailed performance measurements");
        ui.checkbox(&mut settings.detailed_profiling, "Enable at next launch").on_hover_text("Adds process memory, CPU usage and supported render-pass timings. Basic frame measurements are always available from View → Performance.");
        ui.end_row();
    });
    ui.collapsing("Audio mix and quiet controls", |ui| { super::alerts::sound_settings(ui, settings); });
    ui.label(egui::RichText::new("Graphics quality never changes simulation results.").size(11.0).color(MUTED));
}

/// Loading: the fluid keeps moving, the mark orbits, an indeterminate ember bar sweeps (work
/// on the generation thread reports no fraction, so we show none) and a real control tip rotates.
pub fn generating(mut contexts: EguiContexts, pending: Option<Res<PendingUniverse>>, time: Res<Time>, mut fluid: ResMut<super::fluid::Fluid>, bindings: Res<crate::input::Bindings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let (label, elapsed) = pending.map(|p| (p.label.clone(), p.started.elapsed().as_secs_f32())).unwrap_or_default();
    loading_screen(ctx, &mut fluid, &time, &bindings, &label, elapsed);
    // Rise out of the void instead of cutting from the menu.
    brand::curtain(ctx, 1.0 - (elapsed / 0.45).min(1.0));
    Ok(())
}

/// `--menu loading`: the loading screen drawn over the menu state, so `--capture` can see it.
pub fn loading_preview(mut contexts: EguiContexts, time: Res<Time>, mut fluid: ResMut<super::fluid::Fluid>, bindings: Res<crate::input::Bindings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let elapsed = time.elapsed_secs();
    loading_screen(ctx, &mut fluid, &time, &bindings, "Generating universe", elapsed);
    Ok(())
}

fn loading_screen(ctx: &egui::Context, fluid: &mut super::fluid::Fluid, time: &Time, bindings: &crate::input::Bindings, label: &str, elapsed: f32) {
    use crate::input::Action;
    fluid.run(ctx, time.delta_secs(), 0.7);
    let t = time.elapsed_secs();
    let palette = if cfg!(target_os = "macos") { "\u{2318}K" } else { "Ctrl K" };
    // Bracketed so single-character keys such as "." and "," read as keys, not punctuation.
    let key = |a: Action| format!("[{}]", bindings.label(a));
    let tips = [
        format!("{} pauses time; {} and {} change its speed.", key(Action::Pause), key(Action::SpeedUp), key(Action::SpeedDown)),
        format!("{} detaches the camera for free flight; {} flies back to what you selected.", key(Action::ToggleFlight), key(Action::OrbitSelection)),
        format!("[{palette}] opens the command palette: every panel and action, by name."),
        "The coloured tag beside a value says where it came from: measured, derived, modelled or procedural.".to_string(),
        "The Guide tab in the top bar explains every workspace and opens it for you.".to_string(),
        format!("{} saves a clean screenshot to Pictures/Cosmogon.", key(Action::Photo)),
        format!("{} hides the interface so only the universe is left.", key(Action::HideInterface)),
    ];
    let tip = &tips[(t / 4.5) as usize % tips.len()];
    let fade = { let k = (t / 4.5).fract(); (k / 0.12).min(1.0) * ((1.0 - k) / 0.12).min(1.0) };
    egui::Area::new(egui::Id::new("loading")).anchor(egui::Align2::CENTER_CENTER, [0.0, -20.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            brand::wordmark(ui, 34.0, t * 2.2, 1.0);
            ui.add_space(30.0);
            ui.label(brand::caption(if label.is_empty() { "preparing" } else { label }, brand::INK));
            ui.add_space(12.0);
            brand::progress(ui, 380.0, None, t);
            ui.add_space(10.0);
            ui.label(egui::RichText::new(format!("stars ignite, planets cool, chemistry begins  \u{00b7}  {elapsed:.1} s")).font(brand::mono(10.5)).color(brand::INK_DIM));
        });
    });
    egui::Area::new(egui::Id::new("loading_tip")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -54.0]).show(ctx, |ui| {
        ui.set_width(720.0);
        ui.vertical_centered(|ui| {
            ui.label(brand::caption("tip", brand::EMBER.gamma_multiply(fade)));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tip).size(13.0).color(brand::INK.gamma_multiply(0.85 * fade)));
        });
    });
}

/// Manifest helper for the pause menu's "Save as" (a new sandbox from the current state).
pub fn save_as(m: &Manifest, name: &str) -> Manifest {
    let mut copy = Manifest::new(name, &m.description, &m.template, m.origin.clone());
    copy.origin.parent_sandbox = Some(m.id.clone());
    copy
}

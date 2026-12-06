//! User interface (egui). The UI only *reads* simulation state and issues commands
//! (select, focus, speed, save…); it never mutates the simulation model directly.

pub mod alerts;
pub mod brand;
mod charts;
pub mod fluid;
mod guide;
mod profile_screen;
mod dock;
pub mod home;
mod hud;
mod inspect;
mod markers;
mod performance;
mod research;
mod research_chart;
mod surface_study;
mod habitat;
pub(crate) mod vehicle;
pub(crate) mod vehicle_cargo;
pub(crate) mod world_vehicle;
pub use vehicle::VehicleUi;
mod habitat_oxygen;
mod habitat_water;
mod habitat_humidity;
mod habitat_breach;
mod habitat_maintenance;
mod habitat_calibration;
mod habitat_radiation;
mod habitat_settlement;
mod habitat_crop;
mod habitat_why;
pub(crate) mod habitat_recordings;
pub(crate) mod habitat_pressure;
mod habitat_replay;
mod habitat_figure;
mod habitat_balance;
pub(crate) mod habitat_graph;
mod greenhouse;
mod greenhouse_supplies;
mod crop_chemistry;
pub use habitat::HabitatUi;
pub(crate) use surface_study::Study;
mod navigation;
pub(crate) mod cinematic;
mod input;
mod tools;
pub mod tour;
pub mod units;

pub use home::MenuScreen;

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPrimaryContextPass};

use crate::sim::Sim;
use crate::state::AppState;

pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(232, 176, 75);
pub const ACCENT_DIM: egui::Color32 = egui::Color32::from_rgb(150, 112, 50);
pub const TEXT: egui::Color32 = brand::INK;
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(150, 147, 139);
pub const LIFE: egui::Color32 = egui::Color32::from_rgb(110, 210, 140);
pub const CIV: egui::Color32 = egui::Color32::from_rgb(255, 196, 92);
pub const DANGER: egui::Color32 = brand::SIGNAL;
pub const PANEL: egui::Color32 = brand::GRAPHITE;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftTab {
    #[default]
    Systems,
    Chronicle,
    Civilizations,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BodyTab {
    #[default]
    Overview,
    Orbit,
    Physics,
    Environment,
    Surface,
    Life,
    Civilization,
    History,
    Data,
}

#[derive(Resource)]
pub struct UiState {
    pub show_left: bool,
    pub show_right: bool,
    pub hidden: bool,
    pub debug: bool,
    pub performance_open: bool,
    pub research_requested: Option<usize>,
    pub alerts_open: bool,
    pub alerts_tab: usize,
    pub notification_query: String,
    pub notice_severity: crate::notifications::Severity,
    pub notice_category: Option<cosmogon_sim::history::Category>,
    pub notice_unread: bool,
    pub camera_open: bool,
    pub camera_tab: usize,
    pub viewpoint_name: String,
    pub remove_viewpoint: Option<usize>,
    pub help: bool,
    pub pause_menu: bool,
    pub left_tab: LeftTab,
    pub body_tab: BodyTab,
    pub surface_study_open: bool,
    pub habitat_open: bool,
    pub vehicle_open: bool,
    pub habitat_requested: Option<u64>,
    pub surface_latitude: f64,
    pub surface_longitude: f64,
    pub surface_site: Option<String>,
    pub surface_altitude: f64,
    pub surface_tracked: bool,
    pub surface_horizon: bool,
    pub surface_export_path: String,
    pub surface_export_status: Option<String>,
    pub search: String,
    pub chronicle_min_importance: u8,
    /// Eight category toggles indexed by `Category::index()`; all on by default.
    pub chronicle_categories: [bool; 8],
    /// Case-insensitive substring search over title + detail (build 62).
    pub chronicle_search: String,
    /// Scope the Timeline list to `sim.selected` (build 62).
    pub chronicle_scope: bool,
    /// false = Timeline (newest first), true = Legends (era-grouped narrative).
    pub chronicle_mode: bool,
    pub chronicle_export_path: String,
    pub chronicle_export_status: Option<String>,
    pub menu: MenuScreen,
    pub form: home::NewForm,
    pub saves: Vec<crate::persistence::SaveEntry>,
    pub sandboxes: Vec<crate::persistence::SandboxEntry>,
    pub rename: Option<(String, String)>,
    pub confirm_delete: Option<String>,
    pub open_checkpoints: Option<String>,
    pub intro_started: Option<f64>,
    pub intro_skipped: bool,
    pub tech_filter_blocked: bool,
    pub share_domain: u8,
    /// Sandbox tool windows.
    pub create_open: bool,
    pub create: tools::CreateForm,
    pub physics_open: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_index: usize,
    pub clone_dialog: Option<String>,
    pub save_as_dialog: Option<String>,
    pub checkpoint_label: String,
    pub impulse: [f64; 3],
    /// Set by the photo button / P; forwarded to `capture::Photo`.
    pub photo_requested: bool,
    /// A photo is being taken: draw nothing but the universe.
    pub photo_mode: bool,
    /// The active local profile and every profile on this machine.
    pub profile: Option<crate::profiles::Profile>,
    pub profiles: Vec<crate::profiles::Profile>,
    pub profile_ui: profile_screen::ProfileUi,
    /// The HOME sheet keeps drawing its last screen while it slides out.
    pub last_sheet: MenuScreen,
    /// When the universe first appeared, for the arrival curtain.
    pub arrived: Option<f64>,
    pub guide_open: bool,
    pub guide_topic: usize,
}

impl UiState {
    pub fn show_surface_anchor(&mut self, a: &crate::surface::SurfaceAnchor) {
        self.surface_site=a.site_id.clone();self.surface_latitude=a.latitude_deg;self.surface_longitude=a.longitude_east_deg;
        self.surface_altitude=a.altitude_m;self.surface_tracked=a.tracked;
        let radial=bevy::math::DVec3::from_array(cosmogon_sim::planet::terrain::dir_from_lat_lon(a.latitude_deg.to_radians(),a.longitude_east_deg.to_radians()));
        let forward=bevy::math::DQuat::from_array(a.local_orientation_xyzw)*bevy::math::DVec3::NEG_Z;
        self.surface_horizon=forward.dot(-radial)<0.7;
        self.surface_export_status=None;self.body_tab=BodyTab::Surface;self.show_right=true;
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_left: true,
            show_right: true,
            hidden: false,
            debug: false,
            performance_open: false,
            research_requested: None,
            alerts_open: false,
            alerts_tab: 0,
            notification_query: String::new(),
            notice_severity: crate::notifications::Severity::Information,
            notice_category: None,
            notice_unread: false,
            camera_open: false,
            camera_tab: 0,
            viewpoint_name: String::new(),
            remove_viewpoint: None,
            help: false,
            pause_menu: false,
            left_tab: LeftTab::Systems,
            body_tab: BodyTab::Overview,
            surface_study_open: false,
            habitat_open: false,
            vehicle_open: false,
            habitat_requested: None,
            surface_latitude: 18.65,
            surface_longitude: 226.2,
            surface_site: None,
            surface_altitude: 100_000.0,
            surface_tracked: true,
            surface_horizon: false,
            surface_export_path: String::new(),
            surface_export_status: None,
            search: String::new(),
            chronicle_min_importance: 4,
            chronicle_categories: [true; 8],
            chronicle_search: String::new(),
            chronicle_scope: false,
            chronicle_mode: false,
            chronicle_export_path: String::new(),
            chronicle_export_status: None,
            menu: MenuScreen::Home,
            form: home::NewForm::default(),
            saves: Vec::new(),
            sandboxes: Vec::new(),
            rename: None,
            confirm_delete: None,
            open_checkpoints: None,
            intro_started: None,
            intro_skipped: false,
            tech_filter_blocked: false,
            share_domain: 0,
            create_open: false,
            create: tools::CreateForm::default(),
            physics_open: false,
            palette_open: false,
            palette_query: String::new(),
            palette_index: 0,
            clone_dialog: None,
            save_as_dialog: None,
            checkpoint_label: String::new(),
            impulse: [0.0; 3],
            photo_requested: false,
            photo_mode: false,
            profile: None,
            profiles: Vec::new(),
            profile_ui: profile_screen::ProfileUi::default(),
            last_sheet: MenuScreen::Home,
            arrived: None,
            guide_open: false,
            guide_topic: 0,
        }
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiState>()
            .init_resource::<surface_study::Study>()
            .init_resource::<habitat::HabitatUi>()
            .init_resource::<VehicleUi>()
            .init_resource::<fluid::Fluid>()
            .add_systems(Startup, (init_ui_state,habitat::init,vehicle::init))
            .add_systems(EguiPrimaryContextPass, apply_theme)
            .add_systems(EguiPrimaryContextPass, (home::main_menu).after(apply_theme).run_if(in_state(AppState::MainMenu).and(not(loading_preview))))
            .add_systems(EguiPrimaryContextPass, (home::loading_preview).after(apply_theme).run_if(in_state(AppState::MainMenu).and(loading_preview)))
            .add_systems(EguiPrimaryContextPass, (home::generating).after(apply_theme).run_if(in_state(AppState::Generating)))
            .add_systems(
                EguiPrimaryContextPass,
                (markers::draw_markers, hud::keyboard, hud::top_bar, hud::bottom_bar, crate::timeline::timeline_strip, dock::tool_dock, inspect::left_panel, inspect::right_panel, tools::tool_windows, hud::toasts, hud::overlays_windows, performance::panel, navigation::panel, alerts::panel, research::panel, tour::tour_card, guide::panel)
                    .chain()
                    .after(apply_theme)
                    .run_if(in_state(AppState::Observing).and(resource_exists::<Sim>)),
            )
            .add_systems(EguiPrimaryContextPass,surface_study::panel.after(research::panel).run_if(in_state(AppState::Observing).and(resource_exists::<Sim>)))
            .add_systems(EguiPrimaryContextPass,habitat::panel.after(surface_study::panel).run_if(in_state(AppState::Observing).and(resource_exists::<Sim>)))
            .add_systems(EguiPrimaryContextPass,vehicle::panel.after(habitat::panel).run_if(in_state(AppState::Observing).and(resource_exists::<Sim>)))
            .add_systems(EguiPrimaryContextPass, arrival_curtain.after(vehicle::panel).run_if(in_state(AppState::Observing)))
            .add_systems(Update, sync_guidance)
            .add_systems(OnEnter(AppState::Observing), |mut ui: ResMut<UiState>| ui.arrived = None);
    }
}

fn init_ui_state(mut ui: ResMut<UiState>, args: Res<crate::args::Args>, mut workspace: ResMut<crate::research_workspace::ResearchWorkspace>) {
    ui.hidden = args.hide_ui;
    ui.debug = args.debug;
    if args.select_civ {
        ui.body_tab = BodyTab::Civilization;
    }
    ui.menu = match args.menu.as_deref() {
        Some("new") => MenuScreen::NewSandbox,
        Some("load") => MenuScreen::Load,
        Some("scenarios") => MenuScreen::Scenarios,
        Some("settings") => MenuScreen::Settings,
        Some("credits") => MenuScreen::Credits,
        Some("profiles") => MenuScreen::Profiles,
        _ => MenuScreen::Home,
    };
    if ui.menu == MenuScreen::Load {
        ui.sandboxes = crate::persistence::list_sandboxes();
        ui.saves = crate::persistence::list_saves();
    }
    if args.menu.is_some() && args.menu.as_deref() != Some("intro") {
        ui.intro_skipped = true;
    }
    if let Some(site) = args.surface_site.as_deref().and_then(cosmogon_sim::planet::landing::find) {
        ui.surface_site = Some(site.id.into()); ui.surface_latitude = site.latitude_north_deg; ui.surface_longitude = site.longitude_east_deg;
        ui.surface_altitude = args.surface_altitude; ui.surface_tracked = !args.surface_snapshot;
        ui.surface_horizon = args.surface_horizon;
        ui.body_tab = BodyTab::Surface;
    }
    if args.habitat_definition.is_some() || args.greenhouse_definition.is_some() || args.crop_chemistry.is_some() || args.greenhouse_supplies.is_some() || args.habitat_sweep.is_some() || args.habitat_recording.is_some() {ui.habitat_open=true;}
    if args.flight_definition.is_some() || args.flight_recording.is_some() || args.vehicle_plan.is_some() || args.vehicle_recording.is_some() || args.cargo_plan.is_some() || args.cargo_recording.is_some() {ui.vehicle_open=true;}
    if args.support_recording.is_some() || args.support_output.is_some() {ui.vehicle_open=true;}
    match args.panel.as_deref() {
        Some("vehicle"|"vehicle-design"|"vehicle-burns"|"vehicle-results"|"vehicle-model"|"vehicle-files"|"vehicle-flight"|"vehicle-flight-results"|"vehicle-flight-files"|"vehicle-arrival"|"vehicle-support"|"cargo-epochs") => ui.vehicle_open=true,
        Some("create") => ui.create_open = true,
        Some("physics") => ui.physics_open = true,
        Some("surface") => ui.body_tab = BodyTab::Surface,
        Some("civilization") => ui.body_tab = BodyTab::Civilization,
        Some("habitat-crop"|"habitat-crop-settings"|"habitat-crop-model"|"habitat-crop-build"|"habitat-recording-balance-heat"|"habitat-recording-balance"|"habitat-recording-balance-electricity"|"habitat-recording-balance-temperature"|"habitat-recording-balance-counters"|"habitat-recording-balance-files"|"habitat-figure" | "habitat" | "habitat-controls" | "habitat-build" | "habitat-model" | "habitat-oxygen" | "habitat-water" | "habitat-humidity" | "habitat-humidity-settings" | "habitat-humidity-model" | "habitat-breach" | "habitat-breach-settings" | "habitat-breach-model" | "habitat-maintenance" | "habitat-maintenance-settings" | "habitat-maintenance-model" | "habitat-settlement" | "habitat-settlement-settings" | "habitat-settlement-model" | "habitat-paired" | "habitat-paired-table" | "habitat-paired-files" | "habitat-paired-replay"|"habitat-graph-layout" | "habitat-recordings" | "habitat-recording-pressure" | "habitat-recording-pressure-change" | "habitat-recording-pressure-breach" | "habitat-recording-pressure-files" | "habitat-recording-why" | "habitat-recording-why-water" | "habitat-recording-why-heat" | "habitat-recording-why-air" | "habitat-recording-why-evidence" | "habitat-experiments" | "habitat-why" | "habitat-why-water" | "habitat-why-heat" | "habitat-why-air" | "habitat-why-evidence" | "greenhouse-chemistry" | "greenhouse-chemistry-model" | "greenhouse-chemistry-files" | "greenhouse-supplies" | "greenhouse-supply-inputs" | "greenhouse-supply-model" | "greenhouse-supply-files" | "greenhouse" | "greenhouse-water" | "greenhouse-daily-water" | "greenhouse-inputs" | "greenhouse-compare" | "greenhouse-model" | "greenhouse-files") => ui.habitat_open = true,
        Some("section" | "section-map") => ui.surface_study_open = true,
        Some("chronicle") => { ui.left_tab = LeftTab::Chronicle; ui.chronicle_mode = false; },
        Some("chronicle-legends") => { ui.left_tab = LeftTab::Chronicle; ui.chronicle_mode = true; },
        Some("alerts") => ui.alerts_open = true,
        Some("sound"|"habitat-sound"|"habitat-sound-export") => { ui.alerts_open = true; ui.alerts_tab = 1; }
        Some("routing") => { ui.alerts_open = true; ui.alerts_tab = 2; }
        Some("performance") => ui.performance_open = true,
        Some("camera") => ui.camera_open = true,
        Some("photo") => { ui.camera_open = true; ui.camera_tab = 1; }
        Some("paths"|"paths-keys"|"paths-files") => {ui.camera_open=true;ui.camera_tab=3;}
        Some("controls"|"controls-everyday"|"controls-files") => {ui.camera_open=true;ui.camera_tab=4;}
        Some("help") => ui.help=true,
        Some("guide") => ui.guide_open = true,
        Some("bookmarks") => { ui.camera_open = true; ui.camera_tab = 2; }
        Some("palette") => ui.palette_open = true,
        Some("pause") => ui.pause_menu = true,
        Some("clone") => ui.clone_dialog = Some("My Solar System experiment".into()),
        Some("save-as") => ui.save_as_dialog = Some("My experiment (branch)".into()),
        _ => {}
    }
    // Automated captures and dev starts skip the intro.
    if (args.capture.is_some() || args.new.is_some() || args.load.is_some()) && args.menu.as_deref() != Some("intro") {
        ui.intro_skipped = true;
    }
    // Profiles: ask who is here unless automation or a dev flag already chose where to go.
    let data = crate::persistence::data_dir();
    ui.profiles = crate::profiles::list(&data);
    let scripted = args.capture.is_some() || args.new.is_some() || args.load.is_some() || args.continue_latest || args.menu.is_some();
    if args.menu.as_deref() == Some("profiles") || (!scripted && crate::profiles::needs_picker(&ui.profiles)) {
        // Nobody is signed in until the picker's enter() runs; a profile set here would let
        // "Back to HOME" or "Edit" skip a PIN.
        ui.menu = MenuScreen::Profiles;
        return;
    }
    if !scripted {
        if let Some(p) = ui.profiles.first().cloned() {
            ui.profile = Some(crate::profiles::activate(&data, &p));
        }
    }
    if ui.profile.is_none() {
        let id = crate::profiles::active_id();
        ui.profile = ui.profiles.iter().find(|p| p.id == id).cloned();
    }
    // The profile's level wins at boot; sync_guidance then follows the panel's toggle.
    if let Some(p) = &ui.profile {
        workspace.choices.guidance = p.level;
    }
}

fn loading_preview(args: Res<crate::args::Args>) -> bool {
    args.menu.as_deref() == Some("loading")
}

/// The research panel's guidance toggle is the profile's level: keep the two equal so HOME
/// and the Guide never report a level the panel is not using.
fn sync_guidance(mut ui: ResMut<UiState>, workspace: Res<crate::research_workspace::ResearchWorkspace>) {
    let level = workspace.choices.guidance;
    let Some(p) = ui.profile.clone() else { return };
    if p.level == level {
        return;
    }
    let data = crate::persistence::data_dir();
    match crate::profiles::update(&data, &p, &p.display_name, level, p.color, crate::profiles::PinChange::Keep) {
        Ok(next) => {
            if let Some(slot) = ui.profiles.iter_mut().find(|q| q.id == next.id) {
                *slot = next.clone();
            }
            ui.profile = Some(next);
        }
        Err(e) => warn!("could not save guidance level to profile: {e}"),
    }
}

/// The universe fades in from the void when it first appears.
fn arrival_curtain(mut contexts: EguiContexts, mut ui: ResMut<UiState>, time: Res<Time<Real>>) -> Result {
    let now = time.elapsed_secs_f64();
    let start = *ui.arrived.get_or_insert(now);
    let k = ((now - start) / 0.9) as f32;
    if k < 1.0 {
        let ctx = contexts.ctx_mut()?;
        brand::curtain(ctx, 1.0 - k * k * (3.0 - 2.0 * k));
        ctx.request_repaint();
    }
    Ok(())
}

/// Icon glyphs (Phosphor, MIT) — use inside any text.
pub use egui_phosphor::regular as icon;

/// Inter for text (SIL Open Font License), Phosphor for icons, egui's fonts as fallbacks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf"))));
    if let Some(f) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        f.insert(0, "inter".into());
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

fn apply_theme(mut contexts: EguiContexts, mut done: Local<Option<f32>>, settings: Res<crate::persistence::UserSettings>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if *done == Some(settings.ui_scale) {
        return Ok(());
    }
    if done.is_none() {
        install_fonts(ctx);
    }
    *done = Some(settings.ui_scale);
    ctx.set_zoom_factor(settings.ui_scale);
    let mut style = (*ctx.style()).clone();
    use egui::{FontFamily::*, FontId, TextStyle};
    use brand::*;
    style.text_styles = [
        (TextStyle::Heading, FontId::new(16.5, Proportional)),
        (TextStyle::Body, FontId::new(13.0, Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, Monospace)),
        (TextStyle::Button, FontId::new(13.0, Proportional)),
        (TextStyle::Small, FontId::new(11.0, Proportional)),
    ]
    .into();
    // Airier rhythm than egui's defaults: the shell reads as a tool, not a form.
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(11.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.interact_size.y = 24.0;
    style.spacing.slider_rail_height = 3.0;
    style.spacing.indent = 16.0;
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.bar_width = 6.0;
    style.animation_time = 0.16;
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    // Opaque: a planet shows through GLASS far more than its alpha suggests and muddies the
    // forms and readouts windows carry. Islands keep GLASS.
    v.window_fill = GRAPHITE;
    v.window_stroke = egui::Stroke::new(1.0_f32, LINE);
    v.window_highlight_topmost = false;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 14], blur: 40, spread: 0, color: egui::Color32::from_black_alpha(150) };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(130) };
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.extreme_bg_color = VOID;
    // Inputs sit recessed below the glass (darker than it, firmer edge); buttons sit raised
    // above it. Focus draws `selection.stroke`, the ember edge.
    v.text_edit_bg_color = Some(egui::Color32::from_rgb(8, 9, 12));
    v.faint_bg_color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 5);
    v.code_bg_color = GRAPHITE_UP;
    v.selection.bg_fill = EMBER.gamma_multiply(0.22);
    v.selection.stroke = egui::Stroke::new(1.0_f32, EMBER);
    v.hyperlink_color = EMBER;
    v.warn_fg_color = EMBER;
    v.error_fg_color = SIGNAL;
    v.override_text_color = Some(TEXT);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.5 };
    v.striped = false;
    v.indent_has_left_vline = true;
    v.collapsing_header_frame = false;
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    // Ghost controls: hairline at rest, lift on hover, ember when pressed.
    let r = egui::CornerRadius::same(6);
    let ws = &mut v.widgets;
    ws.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
    ws.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    ws.noninteractive.bg_fill = GRAPHITE;
    ws.noninteractive.weak_bg_fill = GRAPHITE;
    // Also the slider rail and checkbox well, so both read against the glass.
    ws.inactive.bg_fill = egui::Color32::from_rgb(52, 56, 68);
    ws.inactive.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 6);
    ws.inactive.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(58, 62, 73));
    ws.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    ws.hovered.bg_fill = egui::Color32::from_rgb(34, 37, 46);
    ws.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 14);
    ws.hovered.bg_stroke = egui::Stroke::new(1.0_f32, EMBER.gamma_multiply(0.55));
    ws.hovered.fg_stroke = egui::Stroke::new(1.5_f32, INK);
    ws.hovered.expansion = 0.0;
    ws.active.bg_fill = EMBER.gamma_multiply(0.30);
    ws.active.weak_bg_fill = EMBER.gamma_multiply(0.22);
    ws.active.bg_stroke = egui::Stroke::new(1.0_f32, EMBER);
    ws.active.fg_stroke = egui::Stroke::new(1.5_f32, INK);
    ws.active.expansion = 0.0;
    ws.open.weak_bg_fill = GRAPHITE_UP;
    ws.open.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
    for w in [&mut ws.noninteractive, &mut ws.inactive, &mut ws.hovered, &mut ws.active, &mut ws.open] {
        w.corner_radius = r;
    }
    ctx.set_style(style);
    Ok(())
}

/// Section heading in the house style.
pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], egui::Stroke::new(2.0_f32, ACCENT));
        ui.label(brand::caption(text, MUTED));
    });
}

pub fn kv(ui: &mut egui::Ui, k: &str, v: impl Into<egui::WidgetText>) {
    ui.label(egui::RichText::new(k).color(MUTED));
    ui.label(v);
    ui.end_row();
}

/// Format a large count compactly: 1.2 M, 3.4 bn.
pub fn compact(n: f64) -> String {
    let a = n.abs();
    if a >= 1e12 {
        format!("{:.2} tn", n / 1e12)
    } else if a >= 1e9 {
        format!("{:.2} bn", n / 1e9)
    } else if a >= 1e6 {
        format!("{:.2} M", n / 1e6)
    } else if a >= 1e4 {
        format!("{:.1} k", n / 1e3)
    } else {
        format!("{n:.0}")
    }
}

pub fn power(w: f64) -> String {
    let a = w.abs();
    if a >= 1e15 {
        format!("{:.1} PW", w / 1e15)
    } else if a >= 1e12 {
        format!("{:.1} TW", w / 1e12)
    } else if a >= 1e9 {
        format!("{:.1} GW", w / 1e9)
    } else if a >= 1e6 {
        format!("{:.1} MW", w / 1e6)
    } else {
        format!("{:.0} kW", w / 1e3)
    }
}

pub fn distance(m: f64) -> String {
    use cosmogon_sim::astro::{AU, LIGHT_YEAR};
    if m >= 0.05 * LIGHT_YEAR {
        format!("{:.2} ly", m / LIGHT_YEAR)
    } else if m >= 0.01 * AU {
        format!("{:.3} AU", m / AU)
    } else if m >= 1e4 {
        format!("{} km", cosmogon_sim::time::group_digits(m / 1000.0))
    } else {
        format!("{m:.0} m")
    }
}

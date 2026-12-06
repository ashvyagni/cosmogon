//! Screenshots.
//!
//! * Photo mode (camera button / P): hides the interface for a moment and saves a clean,
//!   full-resolution PNG to `~/Pictures/Cosmogon`.
//! * Developer capture: `--capture out.png [--capture-after N] [--quit]` saves a screenshot
//!   from the GPU (no OS screen-recording permission needed). Used for visual regression
//!   checks and documentation images.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

use crate::args::Args;
use crate::state::AppState;

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Photo>()
            .init_resource::<CaptureOutcome>()
            .add_systems(Update, capture.after(crate::state::Frame::Camera).run_if(in_state(AppState::Observing).or(in_state(AppState::MainMenu))))
            .add_systems(Update, take_photo.after(crate::state::Frame::Camera).run_if(in_state(AppState::Observing)));
        // Scripted runs (`--quit`) must not take focus from whatever the person is doing. winit
        // activates the app at launch, so note who is in front now and hand focus straight back.
        #[cfg(target_os = "macos")]
        if app.world().get_resource::<Args>().is_some_and(|a| a.quit_after_capture) {
            if let Some(front) = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication() {
                app.insert_resource(ReturnFocus { pid: front.processIdentifier(), frames: 600 }).add_systems(First, return_focus);
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[derive(Resource)]
struct ReturnFocus {
    pid: i32,
    frames: u32,
}

/// Watches the first frames (the window can appear a few frames in) and yields activation back.
#[cfg(target_os = "macos")]
fn return_focus(_main_thread: bevy::ecs::system::NonSendMarker, mut focus: ResMut<ReturnFocus>) {
    use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};
    if focus.frames == 0 {
        return;
    }
    focus.frames -= 1;
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    if !app.isActive() {
        return;
    }
    if let Some(prev) = NSRunningApplication::runningApplicationWithProcessIdentifier(focus.pid) {
        app.yieldActivationToApplication(&prev);
        prev.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

/// A pending photo: the interface is hidden for a couple of frames, then the frame is saved.
#[derive(Resource, Default)]
pub struct Photo {
    pub requested: bool,
    frames: u32,
    restore_hidden: Option<bool>,
    restore_gizmos: bool,
}

/// Where photos go: `~/Pictures/Cosmogon/cosmogon-<unix time>.png`.
pub fn photo_path() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from).unwrap_or_else(|| ".".into());
    let dir = home.join("Pictures").join("Cosmogon");
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    dir.join(format!("cosmogon-{secs}.png"))
}

#[allow(clippy::too_many_arguments)]
fn take_photo(mut commands: Commands, mut photo: ResMut<Photo>, mut ui: ResMut<crate::ui::UiState>, mut sim: ResMut<crate::sim::Sim>, time: Res<Time>, mut gizmos: ResMut<GizmoConfigStore>, rig: Res<crate::camera::CameraRig>, settings: Res<crate::persistence::UserSettings>, study: Res<crate::ui::Study>, habitat: Res<crate::ui::HabitatUi>, presentation_context:(Res<crate::habitat_audio::Listener>,Res<crate::cinematic::Player>,Res<crate::input::Bindings>,Res<crate::ui::VehicleUi>)) {
    let (environment,paths,bindings,vehicle)=presentation_context;
    if !photo.requested {
        if !ui.photo_requested {
            return;
        }
        ui.photo_requested = false;
        photo.requested = true;
    }
    if photo.restore_hidden.is_none() {
        photo.restore_hidden = Some(ui.hidden);
        ui.hidden = true;
        ui.photo_mode = true;
        // Orbits, trails and predictions are gizmos: switch them off for the shot.
        photo.restore_gizmos = gizmos.config_mut::<DefaultGizmoConfigGroup>().0.enabled;
        gizmos.config_mut::<DefaultGizmoConfigGroup>().0.enabled = false;
        photo.frames = 0;
        return;
    }
    photo.frames += 1;
    // Two frames for the interface to disappear from the swap chain.
    if photo.frames == 2 {
        let path = photo_path();
        let ok = path.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok());
        if ok {
            let metadata = settings.photo_metadata.then(|| photo_metadata(&sim, &rig, &settings, &study, &habitat, &environment, &paths, &bindings, &vehicle));
            commands.spawn(Screenshot::primary_window()).observe(save_photo(path, metadata, false));
            sim.status = Some(("Saving photo…".into(), time.elapsed_secs_f64()));
        } else {
            sim.status = Some(("Couldn't create the Pictures/Cosmogon folder".into(), time.elapsed_secs_f64()));
        }
    }
    if photo.frames >= 4 {
        ui.hidden = photo.restore_hidden.take().unwrap_or(false);
        ui.photo_mode = false;
        gizmos.config_mut::<DefaultGizmoConfigGroup>().0.enabled = photo.restore_gizmos;
        photo.requested = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn capture(mut commands: Commands, args: Res<Args>, mut frames: Local<u32>, mut done: Local<bool>, mut exit: MessageWriter<AppExit>, state: Res<State<AppState>>, perf: Res<crate::performance::Performance>, research: Res<crate::research::Research>, batch: Res<crate::research_batch::ResearchBatch>, outcome: Res<CaptureOutcome>, sim: Option<Res<crate::sim::Sim>>, rig: Res<crate::camera::CameraRig>, settings: Res<crate::persistence::UserSettings>, study: Res<crate::ui::Study>, habitat: Res<crate::ui::HabitatUi>, presentation_context:(Res<crate::habitat_audio::Listener>,Res<crate::cinematic::Player>,Res<crate::input::Bindings>,Res<crate::ui::VehicleUi>)) {
    let (environment,paths,bindings,vehicle)=presentation_context;
    let Some(path) = &args.capture else { return };
    // Wait for the requested universe rather than capturing the menu.
    if (args.new.is_some() || args.load.is_some() || args.continue_latest) && *state.get() != AppState::Observing {
        return;
    }
    if vehicle.pending(){return;}
    if args.camera_path.is_some() && !paths.automatic_done {return;}
    if (args.habitat_recording.is_some() || args.habitat_sweep.is_some()) && habitat.recording.pending() {return;}
    if args.research_recording.is_some() && !research.import_automatic_done { return; }
    if args.research_batch.is_some() && !batch.automatic_done { return; }
    *frames += 1;
    if !*done && *frames == args.capture_after {
        *done = true;
        info!("capturing screenshot to {path}");
        let metadata = args.capture_metadata.then(|| sim.as_ref().map(|sim| photo_metadata(sim, &rig, &settings, &study, &habitat, &environment, &paths, &bindings, &vehicle))).flatten();
        commands.spawn(Screenshot::primary_window()).observe(save_photo(path.into(), metadata, true));
    }
    if *done && args.quit_after_capture && outcome.0.is_none() && *frames > args.capture_after.saturating_add(2000) { error!("Screenshot capture timed out"); exit.write(AppExit::error()); return; }
    if *done && args.quit_after_capture && outcome.0 == Some(false) { exit.write(AppExit::error()); return; }
    if *done && args.quit_after_capture && (args.profile.is_none() || perf.automatic_done) && (args.research_export.is_none() || research.automatic_done) && (args.research_batch.is_none() || batch.automatic_done) && *frames > args.capture_after + 20 && outcome.0 == Some(true) {
        exit.write(AppExit::Success);
    }
}


#[derive(Resource, Default)]
struct CaptureOutcome(Option<bool>);

#[allow(clippy::too_many_arguments)]
fn photo_metadata(sim: &crate::sim::Sim, rig: &crate::camera::CameraRig, settings: &crate::persistence::UserSettings, study: &crate::ui::Study, habitat: &crate::ui::HabitatUi, environment: &crate::habitat_audio::Listener, paths:&crate::cinematic::Player, bindings:&crate::input::Bindings, vehicle:&crate::ui::VehicleUi) -> serde_json::Value {
    serde_json::json!({
        "format": "cosmogon-photo", "schema_version": 1,
        "app_version": env!("CARGO_PKG_VERSION"),
        "capture_request_simulation_time_s": sim.universe.time,
        "seed": sim.universe.settings.seed,
        "dataset_versions": cosmogon_sim::save::data_versions(&sim.universe),
        "camera_mode": if rig.surface_anchor.as_ref().is_some_and(|a|a.tracked) { "surface_tracked" } else if rig.free.is_some() { "free" } else { "orbit" },
        "surface_anchor": rig.surface_anchor,
        "landing_reference": rig.surface_anchor.as_ref().and_then(|a|a.site_id.as_deref()).and_then(cosmogon_sim::planet::landing::find),
        "surface_height_reference": "Radial altitude above shared MOLA height on spherical base; not landing safety",
        "coordinate_registration": cosmogon_sim::planet::landing::REGISTRATION,
        "terrain_study": study.metadata(),
        "greenhouse_planner": habitat.crop.metadata(),
        "habitat_crop":habitat.crop_metadata(&sim.universe),
        "habitat_breach": habitat.breach_metadata(&sim.universe),
        "habitat_moisture": habitat.moisture_metadata(&sim.universe),
        "habitat_recording": habitat.recording.metadata(),
        "supply_vehicle":vehicle.metadata(),
        "habitat_audio": environment.metadata(&sim.universe),
        "camera_path": paths.metadata(sim,rig),
        "input_bindings": bindings.metadata(),
        "habitat_why": habitat.diagnostic_metadata(&sim.universe),
        "habitat_reports": sim.universe.habitats.iter().map(|h|h.report()).collect::<Vec<_>>(),
        "landing_registry": cosmogon_sim::planet::landing::VERSION,
        "camera_position_render_m": rig.eye().to_array(), "orientation_xyzw": rig.rotation.to_array(),
        "presentation": settings.presentation,
        "graphics": settings.graphics.label(),
        "note": "View state at capture request; does not change simulation physics."
    })
}

// Bevy supplies these observer parameters; keep the callback's ownership explicit.
#[allow(clippy::type_complexity)]
fn save_photo(path: std::path::PathBuf, metadata: Option<serde_json::Value>, developer: bool) -> impl FnMut(On<ScreenshotCaptured>, Option<ResMut<crate::sim::Sim>>, Res<Time>, ResMut<CaptureOutcome>) {
    move |event, sim, time, mut outcome| {
        let result = (|| -> Result<(), String> {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            let img = event.image.clone().try_into_dynamic().map_err(|e| e.to_string())?.to_rgb8();
            img.save_with_format(&path, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            if let Some(mut data) = metadata.clone() {
                data["resolution_pixels"] = serde_json::json!([img.width(), img.height()]);
                data["habitat_audio"]["playback_suppressed_for_photo_or_capture"] = serde_json::json!(true);
                let bytes = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
                std::fs::write(path.with_extension("png.json"), bytes).map_err(|e| format!("PNG saved, but metadata failed: {e}"))?;
            }
            Ok(())
        })();
        if developer { outcome.0 = Some(result.is_ok()); }
        let message = match result {
            Ok(()) => { info!("Photo saved to {}", path.display()); format!("Photo saved to {}", path.display()) }
            Err(e) => { error!("Photo failed: {e}"); format!("Photo failed: {e}") }
        };
        if let Some(mut sim) = sim { sim.status = Some((message, time.elapsed_secs_f64())); }
    }
}

//! "Who's exploring?": pick, unlock, create and edit local profiles (see `crate::profiles`).

use bevy_egui::egui::{self, Color32, Stroke, Vec2};

use super::brand::{self, EMBER, GRAPHITE, GRAPHITE_UP, INK, INK_DIM, LINE, SIGNAL};
use super::home::MenuScreen;
use super::{icon, UiState};
use crate::persistence::{data_dir, list_sandboxes, list_saves};
use crate::profiles::{self, PinChange, Profile};
use crate::research_workspace::{Guidance, ResearchWorkspace};

pub const LEVELS: [(Guidance, &str, &str); 3] = [
    (Guidance::Explore, "Explorer", "Simpler research controls: solver, diagnostics and raw state-vector sections stay hidden until you search for them."),
    (Guidance::Learn, "Learner", "Every value shows how it is calculated from its inputs, and each research tab starts with a short how-to."),
    (Guidance::Research, "Researcher", "Every section and export, no walkthrough text. Explanations stay one hover away."),
];

pub fn level_name(g: Guidance) -> &'static str {
    LEVELS.iter().find(|l| l.0 == g).map(|l| l.1).unwrap_or("Learner")
}

#[derive(Default)]
pub struct ProfileUi {
    pub form: Option<Form>,
    pub unlock: Option<String>,
    pub pin: String,
    pub failures: u32,
    pub wait_until: f64,
    pub error: Option<String>,
}

pub struct Form {
    /// None = create; Some(id) = edit that profile.
    pub editing: Option<String>,
    pub name: String,
    pub level: Guidance,
    pub color: u8,
    pub pin: String,
    pub pin_again: String,
    pub clear_pin: bool,
    pub welcome: bool,
}

impl Form {
    fn create(color: u8) -> Self {
        Self { editing: None, name: String::new(), level: Guidance::Learn, color, pin: String::new(), pin_again: String::new(), clear_pin: false, welcome: false }
    }
    fn edit(p: &Profile, welcome: bool) -> Self {
        let name = if welcome { String::new() } else { p.display_name.clone() };
        Self { editing: Some(p.id.clone()), name, level: p.level, color: p.color, pin: String::new(), pin_again: String::new(), clear_pin: false, welcome }
    }
}

/// Make `p` current: sandboxes, research workspace and guidance level all switch to it.
pub fn enter(s: &mut UiState, workspace: &mut ResearchWorkspace, p: &Profile) {
    let p = profiles::activate(&data_dir(), p);
    *workspace = ResearchWorkspace::default();
    workspace.choices.guidance = p.level;
    s.profiles = profiles::list(&data_dir());
    s.profile = Some(p);
    s.sandboxes = list_sandboxes();
    s.saves = list_saves();
    s.profile_ui = ProfileUi::default();
    s.menu = MenuScreen::Home;
}

pub fn screen(ctx: &egui::Context, s: &mut UiState, workspace: &mut ResearchWorkspace, now: f64, t: f32) {
    if s.profiles.is_empty() {
        s.profiles = profiles::list(&data_dir());
    }
    // First run: the untouched legacy profile is the only one; offer to name it.
    if s.profile_ui.form.is_none() && s.profiles.len() == 1 && !s.profiles[0].onboarded {
        s.profile_ui.form = Some(Form::edit(&s.profiles[0], true));
    }
    egui::Area::new(egui::Id::new("profiles_head")).anchor(egui::Align2::LEFT_TOP, [56.0, 48.0]).show(ctx, |ui| {
        brand::wordmark(ui, 22.0, t, 1.0);
    });
    let welcome = s.profile_ui.form.as_ref().is_some_and(|f| f.welcome);
    egui::Area::new(egui::Id::new("profiles_body")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(860.0);
        ui.vertical_centered(|ui| {
            ui.label(brand::caption(if welcome { "first launch" } else { "profiles" }, EMBER));
            ui.add_space(6.0);
            let title = if welcome { "Welcome. Who's exploring?" } else if s.profile_ui.form.is_some() { "Your profile" } else { "Who's exploring?" };
            ui.label(egui::RichText::new(title).size(34.0).color(INK));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Each profile keeps its own sandboxes, research workspace and guidance level on this computer. Nothing leaves the machine.").size(13.0).color(INK_DIM));
            ui.add_space(28.0);
        });
        if s.profile_ui.form.is_some() {
            form(ui, s, workspace);
        } else {
            picker(ui, s, workspace, now);
        }
        if let Some(e) = &s.profile_ui.error {
            ui.add_space(10.0);
            ui.vertical_centered(|ui| ui.colored_label(SIGNAL, e));
        }
    });
}

fn picker(ui: &mut egui::Ui, s: &mut UiState, workspace: &mut ResearchWorkspace, now: f64) {
    let all = s.profiles.clone();
    let card_w = 168.0;
    let n = all.len() + 1;
    let gap = 16.0;
    let row_w = (n as f32 * (card_w + gap) - gap).min(860.0);
    ui.horizontal(|ui| {
        ui.add_space(((860.0 - row_w) * 0.5).max(0.0));
        ui.spacing_mut().item_spacing.x = gap;
        for p in &all {
            let current = s.profile.as_ref().is_some_and(|c| c.id == p.id);
            let r = card(ui, &p.id, card_w, current, |ui| {
                ui.vertical_centered(|ui| {
                    brand::avatar(ui, &p.initial(), p.color32(), 58.0);
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(&p.display_name).size(15.0).color(INK));
                    ui.label(brand::caption(level_name(p.level), INK_DIM));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(if p.locked() { format!("{} PIN", icon::LOCK_SIMPLE) } else { " ".into() }).size(11.0).color(INK_DIM));
                });
            });
            if r.on_hover_text(if p.locked() { "Enter this profile's PIN to open it" } else { "Open this profile" }).clicked() {
                s.profile_ui.error = None;
                if p.locked() {
                    s.profile_ui.unlock = Some(p.id.clone());
                    s.profile_ui.pin.clear();
                } else {
                    enter(s, workspace, p);
                    return;
                }
            }
        }
        let colour = (all.len() % profiles::COLORS.len()) as u8;
        let r = card(ui, "new", card_w, false, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(14.0);
                ui.label(egui::RichText::new(icon::PLUS).size(30.0).color(EMBER));
                ui.add_space(14.0);
                ui.label(egui::RichText::new("New profile").size(15.0).color(INK));
                ui.label(brand::caption("local · free", INK_DIM));
                ui.add_space(4.0);
                ui.label(" ");
            });
        });
        if r.on_hover_text("Create a profile for someone else, or a second one for a different role").clicked() {
            s.profile_ui.form = Some(Form::create(colour));
            s.profile_ui.error = None;
        }
    });

    if let Some(id) = s.profile_ui.unlock.clone() {
        let Some(p) = all.iter().find(|p| p.id == id).cloned() else { return };
        ui.add_space(22.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(format!("PIN for {}", p.display_name)).color(INK));
            let waiting = now < s.profile_ui.wait_until;
            let field = ui.add_enabled(!waiting, egui::TextEdit::singleline(&mut s.profile_ui.pin).password(true).desired_width(160.0).hint_text("4–8 digits"));
            if s.profile_ui.unlock.is_some() && !waiting {
                field.request_focus();
            }
            if waiting {
                ui.label(egui::RichText::new(format!("Too many attempts. Try again in {:.0} s.", s.profile_ui.wait_until - now)).small().color(SIGNAL));
                ui.ctx().request_repaint();
            }
            let submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                ui.add_space(ui.available_width() * 0.5 - 90.0);
                let go = ui.add_enabled(!waiting, egui::Button::new(egui::RichText::new("Unlock").color(Color32::from_rgb(20, 14, 4))).fill(EMBER)).clicked();
                if ui.button("Cancel").clicked() {
                    s.profile_ui.unlock = None;
                    s.profile_ui.pin.clear();
                }
                if (go || submit) && !waiting && s.profile_ui.unlock.is_some() {
                    if profiles::verify_pin(&p, &s.profile_ui.pin) {
                        enter(s, workspace, &p);
                    } else {
                        s.profile_ui.failures += 1;
                        s.profile_ui.pin.clear();
                        // Backoff after the third miss: 5 s, 10 s, 15 s…
                        if s.profile_ui.failures >= 3 {
                            s.profile_ui.wait_until = now + 5.0 * (s.profile_ui.failures - 2) as f64;
                        }
                        s.profile_ui.error = Some("That PIN doesn't match.".into());
                    }
                }
            });
        });
    }

    if let Some(current) = s.profile.clone() {
        ui.add_space(26.0);
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                ui.add_space(ui.available_width() * 0.5 - 150.0);
                if ui.link(egui::RichText::new(format!("Edit {}", current.display_name)).color(INK_DIM)).clicked() {
                    s.profile_ui.form = Some(Form::edit(&current, false));
                }
                ui.label(egui::RichText::new("·").color(INK_DIM));
                if ui.link(egui::RichText::new("Back to HOME").color(INK_DIM)).clicked() {
                    s.menu = MenuScreen::Home;
                }
            });
        });
    }
}

fn form(ui: &mut egui::Ui, s: &mut UiState, workspace: &mut ResearchWorkspace) {
    let Some(mut form) = s.profile_ui.form.take() else { return };
    let f = &mut form;
    let editing = f.editing.clone().and_then(|id| s.profiles.iter().find(|p| p.id == id).cloned());
    let was_locked = editing.as_ref().is_some_and(|p| p.locked());
    let mut action = FormAction::None;
    egui::Frame::new().fill(GRAPHITE.gamma_multiply(0.94)).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(4).inner_margin(28).show(ui, |ui| {
        ui.set_width(780.0);
        ui.horizontal(|ui| {
            brand::avatar(ui, &f.name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()), profiles::COLORS[f.color as usize % profiles::COLORS.len()], 52.0);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(brand::caption("name", INK_DIM));
                ui.add(egui::TextEdit::singleline(&mut f.name).hint_text("What should we call you?").desired_width(320.0).char_limit(32));
            });
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(brand::caption("colour", INK_DIM));
                ui.horizontal(|ui| {
                    for (i, c) in profiles::COLORS.iter().enumerate() {
                        let (rect, r) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
                        let col = Color32::from_rgb(c[0], c[1], c[2]);
                        ui.painter().circle_filled(rect.center(), 8.0, col);
                        if f.color as usize == i {
                            ui.painter().circle_stroke(rect.center(), 10.5, Stroke::new(1.5_f32, INK));
                        }
                        if r.clicked() {
                            f.color = i as u8;
                        }
                    }
                });
            });
        });
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.label(brand::caption("guidance level", INK_DIM));
            brand::help(ui, "Changes how much the research workspace explains and which advanced sections it shows. The simulation is identical at every level. You can switch any time from the research workspace or here.");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (g, name, desc) in LEVELS {
                let on = f.level == g;
                let r = egui::Frame::new()
                    .fill(if on { Color32::from_rgb(34, 28, 18) } else { GRAPHITE_UP })
                    .stroke(Stroke::new(1.0_f32, if on { EMBER } else { LINE }))
                    .corner_radius(4)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(218.0);
                        ui.set_min_height(92.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(name).size(15.0).color(if on { EMBER } else { INK }));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(desc).size(11.5).color(INK_DIM));
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    f.level = g;
                }
            }
        });
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.label(brand::caption(if was_locked { "change pin (optional)" } else { "pin (optional)" }, INK_DIM));
            brand::help(ui, "A 4–8 digit PIN stops other people using this computer from opening your profile inside Cosmogon. It is stored only as an Argon2 hash. It does not encrypt your files: anyone with access to your user folder can still read them.");
        });
        ui.horizontal(|ui| {
            ui.add_enabled(!f.clear_pin, egui::TextEdit::singleline(&mut f.pin).password(true).hint_text("PIN").desired_width(120.0).char_limit(8));
            ui.add_enabled(!f.clear_pin, egui::TextEdit::singleline(&mut f.pin_again).password(true).hint_text("Repeat PIN").desired_width(120.0).char_limit(8));
            if was_locked {
                ui.checkbox(&mut f.clear_pin, "Remove PIN");
            }
        });
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            let label = if f.editing.is_none() { "Create profile" } else if f.welcome { "Start exploring" } else { "Save changes" };
            let go = ui.add(egui::Button::new(egui::RichText::new(label).size(14.0).color(Color32::from_rgb(20, 14, 4))).fill(EMBER).min_size(Vec2::new(170.0, 34.0))).clicked();
            let cancel_label = if f.welcome { "Skip for now" } else { "Cancel" };
            if ui.add(egui::Button::new(cancel_label).min_size(Vec2::new(110.0, 34.0))).clicked() {
                action = FormAction::Cancel;
            }
            if go {
                action = FormAction::Submit;
            }
        });
    });
    match action {
        FormAction::None => s.profile_ui.form = Some(form),
        FormAction::Cancel => {
            s.profile_ui.error = None;
            // Skipping the welcome keeps the legacy name but stops asking on every launch.
            if let (true, Some(p)) = (form.welcome, editing) {
                match profiles::update(&data_dir(), &p, &p.display_name, p.level, p.color, PinChange::Keep) {
                    Ok(p) => enter(s, workspace, &p),
                    Err(e) => s.profile_ui.error = Some(e),
                }
            }
        }
        FormAction::Submit => {
            let pin = if form.clear_pin { None } else { Some(form.pin.trim().to_string()).filter(|p| !p.is_empty()) };
            if pin.is_some() && form.pin.trim() != form.pin_again.trim() {
                s.profile_ui.error = Some("The two PINs don't match.".into());
                s.profile_ui.form = Some(form);
                return;
            }
            let result = match &editing {
                None => profiles::create(&data_dir(), &form.name, form.level, form.color, pin.as_deref()),
                Some(p) => {
                    let change = if form.clear_pin { PinChange::Clear } else { pin.map(PinChange::Set).unwrap_or(PinChange::Keep) };
                    profiles::update(&data_dir(), p, &form.name, form.level, form.color, change)
                }
            };
            match result {
                Ok(p) => enter(s, workspace, &p),
                Err(e) => {
                    s.profile_ui.error = Some(e);
                    s.profile_ui.form = Some(form);
                }
            }
        }
    }
}

enum FormAction {
    None,
    Cancel,
    Submit,
}

fn card(ui: &mut egui::Ui, salt: &str, width: f32, current: bool, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let id = egui::Id::new(("profile_card", salt));
    let was_hot = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let hot = ui.ctx().animate_bool_with_time(id.with("a"), was_hot, 0.15);
    let r = egui::Frame::new()
        .fill(brand::lerp(GRAPHITE.gamma_multiply(0.92), GRAPHITE_UP, hot))
        .stroke(Stroke::new(1.0_f32, if current { EMBER } else { brand::lerp(LINE, EMBER.gamma_multiply(0.6), hot) }))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(12, 22))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.vertical(add);
        })
        .response
        .interact(egui::Sense::click());
    ui.data_mut(|d| d.insert_temp(id, r.hovered()));
    r
}

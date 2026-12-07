//! Cosmogon's brand layer: palette, the orbit mark, underline tabs, ember progress bars, help
//! chips and the screen curtain used for transitions. Shell screens (boot, HOME, profiles,
//! loading, guide, workspace tabs) draw through here so the identity stays in one place.

use bevy_egui::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// Background void behind everything.
pub const VOID: Color32 = Color32::from_rgb(7, 8, 11);
/// Panels on the void.
pub const GRAPHITE: Color32 = Color32::from_rgb(15, 17, 22);
/// Raised surfaces: cards, inputs.
pub const GRAPHITE_UP: Color32 = Color32::from_rgb(24, 27, 34);
/// Floating shell surfaces over the universe: graphite that lets a little of the scene through.
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(14, 16, 20, 238);
/// Hairlines and dividers.
pub const LINE: Color32 = Color32::from_rgb(44, 47, 56);
/// Primary text: warm off-white so amber sits naturally beside it.
pub const INK: Color32 = Color32::from_rgb(234, 229, 218);
/// Secondary text.
pub const INK_DIM: Color32 = Color32::from_rgb(142, 140, 134);
/// Brand accent: selection, progress, the active thing.
pub const EMBER: Color32 = Color32::from_rgb(232, 176, 75);
/// Hot end of the ember gradient; used only inside progress/marks, never for text.
pub const EMBER_HOT: Color32 = Color32::from_rgb(255, 118, 58);
/// Errors and destructive actions.
pub const SIGNAL: Color32 = Color32::from_rgb(226, 78, 60);

pub fn mono(size: f32) -> egui::FontId {
    egui::FontId::monospace(size)
}

/// The orbit mark: a ring, a planet and an ember moon on its orbit. `t` animates the moon;
/// `alpha` also sweeps the ring in, so fading the mark in draws it.
pub fn mark(p: &egui::Painter, center: Pos2, r: f32, t: f32, alpha: f32) {
    let a = |c: Color32| c.gamma_multiply(alpha);
    let sweep = (alpha * 1.25).min(1.0);
    let n = 64;
    let pts: Vec<Pos2> = (0..=((n as f32 * sweep) as usize))
        .map(|i| {
            let th = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
            center + Vec2::new(th.cos() * r, th.sin() * r * 0.42)
        })
        .collect();
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new((r * 0.06).max(1.2), a(INK.gamma_multiply(0.75)))));
    }
    p.circle_filled(center, r * 0.34, a(INK));
    // Shadowed limb, so the planet reads as lit.
    p.circle_filled(center + Vec2::new(r * 0.09, r * 0.07), r * 0.27, a(GRAPHITE.gamma_multiply(0.55)));
    let th = t * 0.9;
    let moon = center + Vec2::new(th.cos() * r, th.sin() * r * 0.42);
    // Hidden while it passes behind the planet.
    if th.sin() > 0.0 || moon.distance(center) > r * 0.34 {
        p.circle_filled(moon, r * 0.16, a(EMBER.gamma_multiply(0.25)));
        p.circle_filled(moon, r * 0.09, a(EMBER));
    }
}

/// COSMOGON set in wide caps with the mark to its left. Returns the occupied rect.
pub fn wordmark(ui: &mut egui::Ui, size: f32, t: f32, alpha: f32) -> Rect {
    let font = egui::FontId::proportional(size);
    let spacing = size * 0.32;
    let widths: Vec<f32> = "COSMOGON".chars().map(|c| ui.painter().layout_no_wrap(c.to_string(), font.clone(), INK).size().x).collect();
    let text_w: f32 = widths.iter().sum::<f32>() + spacing * (widths.len() as f32 - 1.0);
    let mark_w = size * 1.5;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(mark_w + size * 0.5 + text_w, size * 1.2), egui::Sense::hover());
    let p = ui.painter();
    mark(p, Pos2::new(rect.left() + mark_w * 0.5, rect.center().y), size * 0.62, t, alpha);
    let mut x = rect.left() + mark_w + size * 0.5;
    for (c, w) in "COSMOGON".chars().zip(widths) {
        let g = p.layout_no_wrap(c.to_string(), font.clone(), INK.gamma_multiply(alpha));
        p.galley(Pos2::new(x, rect.center().y - g.size().y * 0.5), g, INK);
        x += w + spacing;
    }
    rect
}

/// Ember progress bar. `progress = None` draws the indeterminate sweep used while the
/// amount of remaining work is unknown: we never invent a percentage.
pub fn progress(ui: &mut egui::Ui, width: f32, progress: Option<f32>, t: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 3.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, LINE);
    let (x0, x1) = match progress {
        Some(f) => (rect.left(), rect.left() + rect.width() * f.clamp(0.0, 1.0)),
        None => {
            let k = (t * 0.55).fract();
            let ease = |x: f32| x * x * (3.0 - 2.0 * x);
            let head = ease(k);
            let tail = ease((k - 0.28).max(0.0) / 0.72);
            (rect.left() + rect.width() * tail, rect.left() + rect.width() * head)
        }
    };
    if x1 > x0 {
        let fill = Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom()));
        p.rect_filled(fill.expand2(Vec2::new(0.0, 3.0)), 4.0, EMBER.gamma_multiply(0.12));
        let steps = 12;
        for i in 0..steps {
            let a = i as f32 / steps as f32;
            let b = (i + 1) as f32 / steps as f32;
            let seg = Rect::from_min_max(Pos2::new(x0 + (x1 - x0) * a, rect.top()), Pos2::new(x0 + (x1 - x0) * b + 0.5, rect.bottom()));
            p.rect_filled(seg, 0.0, lerp(EMBER.gamma_multiply(0.7), EMBER_HOT, b));
        }
        p.circle_filled(Pos2::new(x1, rect.center().y), 2.6, EMBER_HOT);
    }
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// Underlined text tabs; the underline glides to the active tab. Returns true when changed.
pub fn tabs<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, current: &mut T, items: &[(T, &str, &str)], size: f32) -> bool {
    let mut changed = false;
    let mut active_rect = None;
    let origin = ui.cursor().min;
    ui.horizontal_wrapped(|ui| {
        // Row gap leaves room for the underline when a narrow window wraps the tabs.
        ui.spacing_mut().item_spacing = Vec2::new(size * 1.3, 4.0);
        for (value, label, hint) in items {
            let on = *current == *value;
            // Fixed-height cell: the underline lives in its lower margin, so wrapped rows never touch it.
            let galley = egui::WidgetText::from(egui::RichText::new(*label).size(size).extra_letter_spacing(0.6)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
            let (cell, r) = ui.allocate_exact_size(Vec2::new(galley.size().x, galley.size().y + 9.0), egui::Sense::click());
            ui.painter().galley(cell.min + Vec2::new(0.0, 3.0), galley, if on { INK } else { INK_DIM });
            let r = egui::Response { rect: Rect::from_min_size(cell.min + Vec2::new(0.0, 3.0), Vec2::new(cell.width(), cell.height() - 9.0)), ..r };
            let r = if hint.is_empty() { r } else { r.on_hover_text(*hint) };
            if r.hovered() && !on {
                ui.painter().line_segment([r.rect.left_bottom() + Vec2::new(0.0, 4.0), r.rect.right_bottom() + Vec2::new(0.0, 4.0)], Stroke::new(1.0_f32, LINE));
            }
            if r.clicked() && !on {
                *current = *value;
                changed = true;
            }
            if *current == *value {
                active_rect = Some(r.rect);
            }
        }
    });
    if let Some(r) = active_rect {
        let ctx = ui.ctx().clone();
        // Animate relative to the row, so dragging or scrolling the window doesn't leave it behind.
        let x0 = ctx.animate_value_with_time(egui::Id::new((id, "u0")), r.left() - origin.x, 0.18);
        let x1 = ctx.animate_value_with_time(egui::Id::new((id, "u1")), r.right() - origin.x, 0.18);
        let y = ctx.animate_value_with_time(egui::Id::new((id, "uy")), r.bottom() - origin.y, 0.18) + 4.0;
        ui.painter().line_segment([origin + Vec2::new(x0, y), origin + Vec2::new(x1, y)], Stroke::new(2.0_f32, EMBER));
    }
    changed
}

/// A small "?" that explains the thing beside it on hover.
pub fn help(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
    let hot = r.hovered();
    ui.painter().circle_stroke(rect.center(), 6.5, Stroke::new(1.0_f32, if hot { EMBER } else { INK_DIM }));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "?", mono(9.5), if hot { EMBER } else { INK_DIM });
    r.on_hover_text(text)
}

/// Mono uppercase caption, e.g. section numbers and breadcrumbs.
pub fn caption(text: &str, color: Color32) -> egui::RichText {
    egui::RichText::new(text.to_uppercase()).font(mono(10.5)).color(color).extra_letter_spacing(1.4)
}

/// Fill the whole screen in front of everything with the void, at `alpha` (0 = invisible).
pub fn curtain(ctx: &egui::Context, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("brand_curtain")));
    p.rect_filled(ctx.content_rect(), 0.0, VOID.gamma_multiply(alpha.min(1.0)));
}

/// Profile avatar: a ringed disc in the profile's colour with its initial.
pub fn avatar(ui: &mut egui::Ui, initial: &str, rgb: [u8; 3], size: f32) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let p = ui.painter();
    p.circle_filled(rect.center(), size * 0.5, c.gamma_multiply(0.16));
    p.circle_stroke(rect.center(), size * 0.5 - 1.0, Stroke::new(1.5_f32, c));
    p.text(rect.center(), egui::Align2::CENTER_CENTER, initial, egui::FontId::proportional(size * 0.42), c);
    r
}

/// A floating shell island: inset from the window edge by `outer`, rounded, hairline, soft shadow.
pub fn island(outer: egui::Margin, inner: egui::Margin) -> egui::Frame {
    egui::Frame::new()
        .fill(GLASS)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(10)
        .outer_margin(outer)
        .inner_margin(inner)
        .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(110) })
}

/// Cross-fade and rise content in when `value` changes (a tab, a topic). Call at the top of the
/// content it governs; it sets that `ui`'s opacity and nudges it up for ~0.24 s.
pub fn settle(ui: &mut egui::Ui, id: &str, value: impl std::hash::Hash) {
    let key = egui::Id::new((id, "settle"));
    let hash = egui::Id::new(&value).value();
    let now = ui.input(|i| i.time);
    let (seen, at) = ui.ctx().data(|d| d.get_temp::<(u64, f64)>(key)).unwrap_or((hash, f64::NEG_INFINITY));
    let at = if seen != hash { now } else { at };
    ui.ctx().data_mut(|d| d.insert_temp(key, (hash, at)));
    let k = ((now - at) / 0.24).clamp(0.0, 1.0) as f32;
    if k < 1.0 {
        let e = 1.0 - (1.0 - k).powi(3);
        ui.set_opacity(e);
        ui.add_space(6.0 * (1.0 - e));
        ui.ctx().request_repaint();
    }
}

/// Eased 0..1 presence of something that opens and closes. Call it every frame, open or not:
/// egui only animates a bool it has seen before, so a first open would otherwise pop.
pub fn presence(ctx: &egui::Context, id: &str, open: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(egui::Id::new((id, "presence")), open, secs, egui::emath::easing::cubic_out)
}

/// A modal card over a void scrim (blocks input behind it). `k` is its `presence`: the scrim
/// and card fade with it and the card rises 14 px into place. Returns the content's result and
/// whether the scrim was clicked (callers treat that as "close").
pub fn dialog<R>(ctx: &egui::Context, id: &str, k: f32, anchor: egui::Align2, offset: Vec2, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (R, bool) {
    let area = egui::Modal::default_area(egui::Id::new((id, "dialog"))).anchor(anchor, offset + Vec2::new(0.0, 14.0 * (1.0 - k)));
    let frame = egui::Frame::new()
        .fill(GRAPHITE.gamma_multiply(k))
        .stroke(Stroke::new(1.0_f32, LINE.gamma_multiply(k)))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(22))
        .shadow(egui::epaint::Shadow { offset: [0, 18], blur: 48, spread: 0, color: Color32::from_black_alpha((150.0 * k) as u8) });
    let r = egui::Modal::new(egui::Id::new(id)).area(area).backdrop_color(VOID.gamma_multiply(0.62 * k)).frame(frame).show(ctx, |ui| {
        ui.set_opacity(k);
        ui.set_width(width);
        add(ui)
    });
    if k < 1.0 {
        ctx.request_repaint();
    }
    let scrim = r.backdrop_response.clicked();
    (r.inner, scrim)
}

/// Dialog header: ember tick, mono caption, title, and a close glyph. Returns true on close.
pub fn dialog_header(ui: &mut egui::Ui, caption_text: &str, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(caption(caption_text, EMBER));
            ui.label(egui::RichText::new(title).size(19.0).color(INK));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            close = close_button(ui).clicked();
        });
    });
    ui.add_space(14.0);
    close
}

/// A key cap, e.g. "⌘K" or "Esc", for shortcut hints. Fixed height, so it never stretches
/// to the row it sits in.
pub fn keycap(ui: &mut egui::Ui, key: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(key.to_string(), mono(10.5), INK_DIM);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(g.size().x + 10.0, 18.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, 4.0, GRAPHITE_UP, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    p.galley(rect.center() - g.size() * 0.5, g, INK_DIM);
    r
}

/// The one filled button in a view: ember with dark ink, for its primary action.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // Grow atoms either side centre the label once min_size widens the button.
    let label = egui::RichText::new(text).strong().color(Color32::from_rgb(20, 14, 4));
    ui.add(egui::Button::new((egui::Atom::grow(), label, egui::Atom::grow())).fill(EMBER).min_size(Vec2::new(120.0, 30.0)))
}

/// A menu row in the HOME family, compact: mono index, label, one plain line on what it does.
/// Hover slides the label and draws an ember underline under it; `danger` turns that SIGNAL.
pub fn menu_row(ui: &mut egui::Ui, index: usize, label: &str, desc: &str, danger: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
    let hot = ui.ctx().animate_bool_with_time(r.id.with("hot"), r.hovered(), 0.16);
    let accent = if danger { SIGNAL } else { EMBER };
    let p = ui.painter();
    if hot > 0.0 {
        p.rect_filled(rect, 8.0, GRAPHITE_UP.gamma_multiply(hot * 0.8));
    }
    let x = rect.left() + 40.0 + 6.0 * hot;
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 9.0), egui::Align2::LEFT_TOP, format!("{index:02}"), mono(10.5), lerp(INK_DIM, accent, hot));
    let title = p.layout_no_wrap(label.to_uppercase(), egui::FontId::proportional(14.5), INK);
    let title_w = title.size().x;
    p.galley(Pos2::new(x, rect.top() + 6.0), title, INK);
    p.text(Pos2::new(x, rect.top() + 25.0), egui::Align2::LEFT_TOP, desc, egui::FontId::proportional(11.5), INK_DIM);
    if hot > 0.01 {
        let y = rect.top() + 23.0;
        p.line_segment([Pos2::new(x, y), Pos2::new(x + title_w * hot, y)], Stroke::new(1.5_f32, accent));
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A quiet close glyph: dim until hovered, then an ember X on a pill.
pub fn close_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
    let hot = ui.ctx().animate_bool_with_time(r.id.with("hot"), r.hovered(), 0.14);
    let p = ui.painter();
    if hot > 0.0 {
        p.rect_filled(rect, 6.0, GRAPHITE_UP.gamma_multiply(hot));
    }
    p.text(rect.center(), egui::Align2::CENTER_CENTER, egui_phosphor::regular::X, egui::FontId::proportional(14.0), lerp(INK_DIM, EMBER, hot));
    r.on_hover_text("Close")
}

/// A floating tool window in the shell's language: left-aligned title behind an ember tick and a
/// quiet close button, instead of egui's centred title bar. Keep the `Window::new` title the
/// same as before, since it is the id egui stores the window's position under.
///
/// The close button fades the window out with egui's own fade (the same `animation_time` as the
/// fade-in) and only clears `open` once it is gone. A flag cleared elsewhere still pops: those
/// callers stop drawing the window.
pub fn window<R>(ctx: &egui::Context, win: egui::Window<'_>, title: &str, open: &mut bool, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let key = egui::Id::new((title, "closing"));
    let frame = ctx.cumulative_pass_nr();
    // Live only if refreshed last pass (bevy_egui never advances the frame counter): a flag cleared elsewhere mid-fade can't close the next opening.
    let closing = ctx.data(|d| d.get_temp::<u64>(key)).is_some_and(|f| f + 1 >= frame);
    let mut shown = *open && !closing;
    let mut close = false;
    let r = win.collapsible(false).title_bar(false).interactable(!closing).open(&mut shown).show(ctx, |ui| {
        if closing {
            // Dead to input while it fades, without disable()'s dimming.
            let o = ui.opacity();
            ui.disable();
            ui.set_opacity(o);
        }
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 16.0), egui::Sense::hover());
            ui.painter().line_segment([r.left_center(), r.left_center() + Vec2::new(9.0, 0.0)], Stroke::new(2.0_f32, EMBER));
            ui.label(egui::RichText::new(title).size(15.0).color(INK));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if close_button(ui).clicked() {
                    close = true;
                }
            });
        });
        ui.add_space(8.0);
        add(ui)
    });
    if closing && r.is_none() {
        *open = false;
        ctx.data_mut(|d| d.remove::<u64>(key));
    } else if closing || close {
        ctx.data_mut(|d| d.insert_temp(key, frame));
        ctx.request_repaint();
    } else {
        ctx.data_mut(|d| d.remove::<u64>(key));
    }
    r.and_then(|r| r.inner)
}

//! The living backdrop of HOME and the loading screen: an incompressible 2-D fluid (Stam's
//! stable fluids: semi-Lagrangian advection, vorticity confinement, Jacobi pressure
//! projection) carrying ember dye. Three slow "stars" orbit the centre stirring it; the
//! cursor stirs it too. Runs on the CPU at 200×112 (≈0.4 M cell updates a frame) and is
//! drawn as one linearly filtered texture, so it costs nothing once a sandbox is open.

use bevy::prelude::Resource;
use bevy_egui::egui::{self, Color32, Pos2, Rect};

use super::brand;

const W: usize = 200;
const H: usize = 112;
const JACOBI: usize = 22;

#[derive(Resource)]
pub struct Fluid {
    u: Vec<f32>,
    v: Vec<f32>,
    tmp_u: Vec<f32>,
    tmp_v: Vec<f32>,
    p: Vec<f32>,
    p2: Vec<f32>,
    div: Vec<f32>,
    curl: Vec<f32>,
    dye: [Vec<f32>; 3],
    tmp_dye: Vec<f32>,
    rgba: Vec<u8>,
    tex: Option<egui::TextureHandle>,
    time: f32,
    last_pointer: Option<Pos2>,
}

impl Default for Fluid {
    fn default() -> Self {
        let n = W * H;
        Self {
            u: vec![0.0; n],
            v: vec![0.0; n],
            tmp_u: vec![0.0; n],
            tmp_v: vec![0.0; n],
            p: vec![0.0; n],
            p2: vec![0.0; n],
            div: vec![0.0; n],
            curl: vec![0.0; n],
            dye: [vec![0.0; n], vec![0.0; n], vec![0.0; n]],
            tmp_dye: vec![0.0; n],
            rgba: vec![0; n * 4],
            tex: None,
            time: 0.0,
            last_pointer: None,
        }
    }
}

#[inline]
fn ix(x: usize, y: usize) -> usize {
    y * W + x
}

fn sample(f: &[f32], x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (W - 1) as f32 - 0.001);
    let y = y.clamp(0.0, (H - 1) as f32 - 0.001);
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let a = f[ix(x0, y0)] * (1.0 - fx) + f[ix(x0 + 1, y0)] * fx;
    let b = f[ix(x0, y0 + 1)] * (1.0 - fx) + f[ix(x0 + 1, y0 + 1)] * fx;
    a * (1.0 - fy) + b * fy
}

fn advect(dst: &mut [f32], src: &[f32], u: &[f32], v: &[f32], dt: f32, keep: f32) {
    for y in 0..H {
        for x in 0..W {
            let i = ix(x, y);
            dst[i] = sample(src, x as f32 - dt * u[i], y as f32 - dt * v[i]) * keep;
        }
    }
}

impl Fluid {
    /// Add velocity `(du, dv)` in cells/s and dye `rgb` in a Gaussian blob around grid point `(cx, cy)`.
    fn splat(&mut self, cx: f32, cy: f32, radius: f32, du: f32, dv: f32, rgb: [f32; 3]) {
        let r = radius.ceil() as i32 * 2;
        let inv = 1.0 / (radius * radius);
        for y in (cy as i32 - r).max(0)..(cy as i32 + r).min(H as i32) {
            for x in (cx as i32 - r).max(0)..(cx as i32 + r).min(W as i32) {
                let d2 = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
                let g = (-d2 * inv).exp();
                if g < 0.01 {
                    continue;
                }
                let i = ix(x as usize, y as usize);
                self.u[i] += du * g;
                self.v[i] += dv * g;
                for (d, v) in self.dye.iter_mut().zip(rgb) {
                    d[i] += v * g;
                }
            }
        }
    }

    /// Advance the flow. `pointer` is the cursor in 0..1 screen coordinates, if over the window.
    pub fn step(&mut self, dt: f32, pointer: Option<Pos2>) {
        let dt = dt.clamp(1.0 / 240.0, 1.0 / 30.0);
        self.time += dt;
        let t = self.time;

        // Three orbiting stirrers; each pushes along its orbit and sheds dye.
        let ember = [0.91, 0.62, 0.22];
        let hot = [0.95, 0.30, 0.12];
        let pale = [0.42, 0.40, 0.36];
        for (k, rgb) in [ember, hot, pale].into_iter().enumerate() {
            let phase = t * (0.11 + 0.03 * k as f32) + k as f32 * std::f32::consts::TAU / 3.0;
            let rad = 0.26 + 0.06 * (t * 0.17 + k as f32).sin();
            let (s, c) = phase.sin_cos();
            let cx = W as f32 * (0.5 + rad * c * 0.62);
            let cy = H as f32 * (0.5 + rad * s);
            let pulse = 0.55 + 0.45 * (t * 0.7 + k as f32 * 1.9).sin().max(0.0);
            let speed = 26.0 * pulse;
            self.splat(cx, cy, 5.0, -s * speed * dt * 9.0, c * speed * dt * 9.0, rgb.map(|x| x * (0.35 + pulse) * dt * 5.5));
        }

        if let Some(p) = pointer {
            let gp = Pos2::new(p.x * W as f32, p.y * H as f32);
            if let Some(last) = self.last_pointer {
                let d = gp - last;
                if d.length() > 0.05 && d.length() < 30.0 {
                    let steps = (d.length() / 1.5).ceil().max(1.0) as usize;
                    for i in 0..steps {
                        let q = last + d * ((i + 1) as f32 / steps as f32);
                        self.splat(q.x, q.y, 2.6, d.x / dt * 0.35 / steps as f32, d.y / dt * 0.35 / steps as f32, ember.map(|x| x * 0.16 / steps as f32));
                    }
                }
            }
            self.last_pointer = Some(gp);
        } else {
            self.last_pointer = None;
        }

        // Vorticity confinement keeps the swirls from dissolving into mush.
        for y in 1..H - 1 {
            for x in 1..W - 1 {
                self.curl[ix(x, y)] = 0.5 * ((self.v[ix(x + 1, y)] - self.v[ix(x - 1, y)]) - (self.u[ix(x, y + 1)] - self.u[ix(x, y - 1)]));
            }
        }
        let eps = 9.0;
        for y in 2..H - 2 {
            for x in 2..W - 2 {
                let gx = 0.5 * (self.curl[ix(x + 1, y)].abs() - self.curl[ix(x - 1, y)].abs());
                let gy = 0.5 * (self.curl[ix(x, y + 1)].abs() - self.curl[ix(x, y - 1)].abs());
                let len = (gx * gx + gy * gy).sqrt() + 1e-5;
                let w = self.curl[ix(x, y)];
                self.u[ix(x, y)] += eps * (gy / len) * w * dt;
                self.v[ix(x, y)] -= eps * (gx / len) * w * dt;
            }
        }

        advect(&mut self.tmp_u, &self.u, &self.u, &self.v, dt, 0.998);
        advect(&mut self.tmp_v, &self.v, &self.u, &self.v, dt, 0.998);
        std::mem::swap(&mut self.u, &mut self.tmp_u);
        std::mem::swap(&mut self.v, &mut self.tmp_v);
        self.project();

        let keep = 0.992_f32.powf(dt * 60.0);
        for c in 0..3 {
            advect(&mut self.tmp_dye, &self.dye[c], &self.u, &self.v, dt, keep);
            std::mem::swap(&mut self.dye[c], &mut self.tmp_dye);
        }
    }

    /// Make the velocity field divergence-free; the walls are solid.
    fn project(&mut self) {
        for x in 0..W {
            self.v[ix(x, 0)] = 0.0;
            self.v[ix(x, H - 1)] = 0.0;
        }
        for y in 0..H {
            self.u[ix(0, y)] = 0.0;
            self.u[ix(W - 1, y)] = 0.0;
        }
        for y in 1..H - 1 {
            for x in 1..W - 1 {
                self.div[ix(x, y)] = -0.5 * (self.u[ix(x + 1, y)] - self.u[ix(x - 1, y)] + self.v[ix(x, y + 1)] - self.v[ix(x, y - 1)]);
            }
        }
        // Warm-start from last frame's pressure; it changes slowly.
        for _ in 0..JACOBI {
            for y in 1..H - 1 {
                for x in 1..W - 1 {
                    self.p2[ix(x, y)] = (self.div[ix(x, y)] + self.p[ix(x - 1, y)] + self.p[ix(x + 1, y)] + self.p[ix(x, y - 1)] + self.p[ix(x, y + 1)]) * 0.25;
                }
            }
            std::mem::swap(&mut self.p, &mut self.p2);
        }
        for y in 1..H - 1 {
            for x in 1..W - 1 {
                self.u[ix(x, y)] -= 0.5 * (self.p[ix(x + 1, y)] - self.p[ix(x - 1, y)]);
                self.v[ix(x, y)] -= 0.5 * (self.p[ix(x, y + 1)] - self.p[ix(x, y - 1)]);
            }
        }
    }

    /// Step with this frame's time and cursor, then paint behind every egui layer.
    pub fn run(&mut self, ctx: &egui::Context, dt: f32, brightness: f32) {
        let screen = ctx.content_rect();
        let pointer = ctx.input(|i| i.pointer.hover_pos()).filter(|p| screen.contains(*p)).map(|p| {
            let q = (p - screen.min) / screen.size();
            Pos2::new(q.x, q.y)
        });
        self.step(dt, pointer);
        self.paint(ctx, screen, brightness);
        ctx.request_repaint();
    }

    fn paint(&mut self, ctx: &egui::Context, rect: Rect, brightness: f32) {
        let base = [brand::VOID.r() as f32, brand::VOID.g() as f32, brand::VOID.b() as f32];
        for y in 0..H {
            let vy = (y as f32 / H as f32 - 0.5) * 2.0;
            for x in 0..W {
                let vx = (x as f32 / W as f32 - 0.5) * 2.0;
                let vignette = (1.0 - 0.32 * (vx * vx * 0.6 + vy * vy)).max(0.0);
                let i = ix(x, y);
                for (c, b) in base.iter().enumerate() {
                    // Exposure curve: dense dye saturates to the colour, thin dye fades to the void.
                    let lit = (1.0 - (-self.dye[c][i] * 2.2).exp()) * 255.0 * brightness * vignette;
                    self.rgba[i * 4 + c] = (b + lit).min(255.0) as u8;
                }
                self.rgba[i * 4 + 3] = 255;
            }
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([W, H], &self.rgba);
        let tex = self.tex.get_or_insert_with(|| ctx.load_texture("cosmogon_fluid", image.clone(), egui::TextureOptions::LINEAR));
        tex.set(image, egui::TextureOptions::LINEAR);
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        // Fine scanline grain so the upscaled texture doesn't read as blurry.
        let step = 3.0;
        let mut yy = rect.top();
        while yy < rect.bottom() {
            painter.line_segment([Pos2::new(rect.left(), yy), Pos2::new(rect.right(), yy)], egui::Stroke::new(1.0_f32, Color32::from_black_alpha(18)));
            yy += step;
        }
    }

    #[cfg(test)]
    fn max_divergence(&self) -> f32 {
        let mut m = 0.0_f32;
        for y in 2..H - 2 {
            for x in 2..W - 2 {
                let d = 0.5 * (self.u[ix(x + 1, y)] - self.u[ix(x - 1, y)] + self.v[ix(x, y + 1)] - self.v[ix(x, y - 1)]);
                m = m.max(d.abs());
            }
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_stays_finite_bounded_and_nearly_incompressible() {
        let mut f = Fluid::default();
        for i in 0..600 {
            let p = Pos2::new(0.3 + 0.4 * (i as f32 * 0.03).sin().abs(), 0.5);
            f.step(1.0 / 60.0, Some(p));
        }
        assert!(f.u.iter().chain(&f.v).all(|x| x.is_finite()));
        assert!(f.dye.iter().flatten().all(|x| x.is_finite() && *x >= 0.0));
        let speed = f.u.iter().zip(&f.v).map(|(u, v)| (u * u + v * v).sqrt()).fold(0.0, f32::max);
        assert!(speed < 500.0, "velocity blew up: {speed}");
        let total: f32 = f.dye[0].iter().sum();
        assert!(total > 1.0, "emitters should leave visible dye");
        let speed_scale = speed.max(1.0);
        assert!(f.max_divergence() / speed_scale < 0.2, "projection left divergence {}", f.max_divergence());
    }
}

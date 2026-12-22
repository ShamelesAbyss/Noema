//! Presentation only; the Frontier surface continues to own regions and movement.
pub(crate) mod bake;

use crate::{
    frontier_preview::surface::{Surface, PITCH, SIZE},
    visual::View,
};
use macroquad::prelude::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};

const MOTE_CAP: usize = 120;
const MOTE_STRIDE: usize = 4;
const HALO_EDGE: u16 = 24;

struct Mote {
    anchor: Vec2,
    phase: f32,
    color: Color,
    radius: f32,
}

struct Baked {
    epoch: u64,
    rgba: Vec<u8>,
}

#[derive(Default)]
struct BakeQueue {
    active: Option<Receiver<Baked>>,
    pending: Option<(u64, u64, Vec<bake::Cell>)>,
}

impl BakeQueue {
    fn queue(&mut self, seed: u64, epoch: u64, cells: Vec<bake::Cell>) {
        self.pending = Some((seed, epoch, cells));
        self.start_if_idle();
    }

    fn start_if_idle(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some((seed, epoch, cells)) = self.pending.take() else {
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        if std::thread::Builder::new()
            .name("noema-frontier-art".into())
            .spawn(move || {
                let rgba = bake::rgba(&cells, SIZE, seed);
                let _ = tx.send(Baked { epoch, rgba });
            })
            .is_ok()
        {
            self.active = Some(rx);
        }
    }

    fn take(&mut self, epoch: u64) -> Option<Baked> {
        let result = self.active.as_ref()?.try_recv();
        if matches!(&result, Err(TryRecvError::Empty)) {
            return None;
        }
        self.active = None;
        self.start_if_idle();
        result.ok().filter(|frame| frame.epoch == epoch)
    }
}

pub(crate) struct FrontierArt {
    surface: Texture2D,
    halo: Texture2D,
    motes: Vec<Mote>,
    bounds: Vec2,
    queue: BakeQueue,
    epoch: u64,
    ready: bool,
}

impl FrontierArt {
    /// Rebuild only at world entry/travel; camera movement does not regenerate art.
    pub(crate) fn new(surface: &Surface, seed: u64) -> Self {
        let mut halo_rgba = Vec::with_capacity(usize::from(HALO_EDGE).pow(2) * 4);
        for y in 0..HALO_EDGE {
            for x in 0..HALO_EDGE {
                let point = vec2(f32::from(x) + 0.5, f32::from(y) + 0.5)
                    / (f32::from(HALO_EDGE) * 0.5)
                    - Vec2::ONE;
                let alpha = (1. - point.length_squared()).max(0.).powi(3);
                halo_rgba.extend_from_slice(&[255, 255, 255, (alpha * 255.) as u8]);
            }
        }
        let halo = Texture2D::from_rgba8(HALO_EDGE, HALO_EDGE, &halo_rgba);
        halo.set_filter(FilterMode::Linear);
        let mut art = Self {
            surface: halo.clone(),
            halo,
            motes: Vec::new(),
            queue: BakeQueue::default(),
            epoch: 0,
            ready: false,
            bounds: vec2(SIZE[0] as f32, SIZE[1] as f32) * PITCH,
        };
        art.replace(surface, seed);
        art
    }

    /// Switch to a coarse view of the new world immediately. The worker always
    /// finishes its current atlas before starting the most recent queued one.
    pub(crate) fn replace(&mut self, surface: &Surface, seed: u64) {
        let cells = surface.art_cells();
        self.surface = coarse_texture(&cells);
        self.motes = make_motes(surface, seed);
        self.epoch = self.epoch.wrapping_add(1);
        self.ready = false;
        self.queue.queue(seed, self.epoch, cells);
    }

    pub(crate) fn refresh(&mut self) -> bool {
        if let Some(frame) = self.queue.take(self.epoch) {
            self.surface = Texture2D::from_rgba8(
                (SIZE[0] * bake::TEXELS) as u16,
                (SIZE[1] * bake::TEXELS) as u16,
                &frame.rgba,
            );
            self.surface.set_filter(FilterMode::Linear);
            self.ready = true;
        }
        self.ready
    }

    pub(crate) fn detailed_extent(&self) -> Option<[u16; 2]> {
        self.ready
            .then(|| [self.surface.width() as u16, self.surface.height() as u16])
    }

    /// One terrain quad. Decorative motion is bounded and is never used by physics.
    pub(crate) fn draw(&self, view: &View, time: f32) {
        draw_texture_ex(
            &self.surface,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(self.bounds),
                ..Default::default()
            },
        );
        let t = time * std::f32::consts::TAU / 40.;
        let mut drawn = 0;
        for (i, m) in self.motes.iter().enumerate() {
            if (view.scale < 0.50 && i % 2 != 0) || !view.around(m.anchor, m.radius + 24.) {
                continue;
            }
            let phase = m.phase + t;
            let p = m.anchor + vec2((2. * phase).sin() * 14., (3. * phase).cos() * 12.);
            if p.x < m.radius
                || p.y < m.radius
                || p.x > self.bounds.x - m.radius
                || p.y > self.bounds.y - m.radius
            {
                continue;
            }
            let color = Color {
                a: (0.075 + 0.10 * (0.5 + 0.5 * (4. * phase).sin()))
                    * (view.scale * 1.4).clamp(0.36, 1.),
                ..m.color
            };
            draw_texture_ex(
                &self.halo,
                p.x - m.radius,
                p.y - m.radius,
                color,
                DrawTextureParams {
                    dest_size: Some(Vec2::splat(m.radius * 2.)),
                    ..Default::default()
                },
            );
            drawn += 1;
            if drawn >= MOTE_CAP {
                break;
            }
        }
    }
}

fn coarse_texture(cells: &[bake::Cell]) -> Texture2D {
    let texture = Texture2D::from_rgba8(SIZE[0] as u16, SIZE[1] as u16, &bake::overview(cells));
    texture.set_filter(FilterMode::Nearest);
    texture
}

fn make_motes(surface: &Surface, seed: u64) -> Vec<Mote> {
    let mut motes =
        Vec::with_capacity(SIZE[0].div_ceil(MOTE_STRIDE) * SIZE[1].div_ceil(MOTE_STRIDE));
    for y in (0..SIZE[1]).step_by(MOTE_STRIDE) {
        for x in (0..SIZE[0]).step_by(MOTE_STRIDE) {
            let hx = bake::noise(seed, x + 317, y + 821) as f32 / 256.;
            let hy = bake::noise(seed, x + 723, y + 601) as f32 / 256.;
            let room_x = MOTE_STRIDE.min(SIZE[0] - x) as f32;
            let room_y = MOTE_STRIDE.min(SIZE[1] - y) as f32;
            let p = vec2(x as f32 + hx * room_x, y as f32 + hy * room_y) * PITCH;
            let Some(site) = surface.sample(p.x, p.y) else {
                continue;
            };
            let (color, size) = match site.name {
                "midnight-ocean" | "closed-basin" => (Color::new(0.42, 0.63, 0.96, 1.), 22.),
                "river-lace" | "silver-shore" => (Color::new(0.50, 0.95, 0.88, 1.), 11.),
                "bioluminescent-forest" => (Color::new(0.60, 0.92, 0.54, 1.), 13.),
                "crystal-field" => (Color::new(0.82, 0.62, 1., 1.), 16.),
                "thermal-vent" => (Color::new(1., 0.69, 0.53, 1.), 18.),
                _ => (Color::new(0.66, 0.77, 0.93, 1.), 10.),
            };
            motes.push(Mote {
                anchor: p,
                phase: (hx + hy * 2.) * std::f32::consts::TAU,
                color,
                radius: size * (0.75 + hy * 0.52),
            });
        }
    }
    motes
}

fn fit_text(text: &str, x: f32, y: f32, room: f32, font: u16, ink: Color) {
    if room <= 0. {
        return;
    }
    let measured = measure_text(text, None, font, 1.).width.max(1.);
    draw_text(text, x, y, f32::from(font) * (room / measured).min(1.), ink);
}

/// Keep the map visible and keep all key bindings available at narrow widths.
pub(crate) fn draw_hud(width: f32, height: f32, zone: &str, visits: usize, notice: Option<&str>) {
    let w = (width - 28.).clamp(0., 444.);
    if w < 72. || height < 98. {
        return;
    }
    let (x, y) = (14., 13.);
    let surface = Color::new(0.025, 0.039, 0.077, 0.94);
    let ink = Color::new(0.88, 0.94, 1., 1.);
    let quiet = Color::new(0.70, 0.78, 0.89, 1.);
    let mint = Color::new(0.47, 0.86, 0.84, 1.);
    let title = zone.replace('-', " ");
    let (panel_height, desktop_commands) = if w < 300. {
        (
            if notice.is_some() { 110. } else { 94. },
            "Click guide · WASD pan",
        )
    } else {
        (
            if notice.is_some() { 98. } else { 80. },
            "Click guide  ·  WASD pan  ·  Wheel zoom  ·  F follow  ·  Esc",
        )
    };
    let commands = if cfg!(target_os = "android") {
        "Tap to guide · Two fingers to pan and zoom"
    } else {
        desktop_commands
    };
    let compact_height = y + panel_height > height - 5.;
    let panel_height = if compact_height { 62. } else { panel_height };
    draw_rectangle(x, y, w, panel_height, surface);
    draw_rectangle_lines(
        x,
        y,
        w,
        panel_height,
        1.,
        Color::new(0.43, 0.67, 0.77, 0.42),
    );
    draw_rectangle(x, y, 2., panel_height, mint);
    fit_text("NOEMA  /  FRONTIER", x + 12., y + 17., w - 24., 13, mint);
    fit_text(&title, x + 12., y + 39., w - 24., 22, ink);
    fit_text(
        &format!("{visits} districts surveyed"),
        x + 12.,
        y + 56.,
        w - 24.,
        14,
        quiet,
    );
    if compact_height {
        return;
    }
    fit_text(commands, x + 12., y + 72., w - 24., 14, quiet);
    if w < 300. && cfg!(not(target_os = "android")) {
        fit_text(
            "Wheel zoom · F follow · Esc",
            x + 12.,
            y + 87.,
            w - 24.,
            14,
            quiet,
        );
    }
    if let Some(label) = notice {
        fit_text(label, x + 12., y + panel_height - 5., w - 24., 13, mint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_and_disconnected_bakes_leave_the_coarse_view_available() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut queue = BakeQueue {
            active: Some(rx),
            pending: None,
        };
        assert!(queue.take(2).is_none());
        assert!(queue.active.is_some());
        tx.send(Baked {
            epoch: 1,
            rgba: vec![1],
        })
        .unwrap();
        assert!(queue.take(2).is_none());
        assert!(queue.active.is_none());
        let (tx, rx) = mpsc::sync_channel(1);
        queue.active = Some(rx);
        drop(tx);
        assert!(queue.take(2).is_none());
        assert!(queue.active.is_none());
        let (tx, rx) = mpsc::sync_channel(1);
        queue.active = Some(rx);
        tx.send(Baked {
            epoch: 2,
            rgba: vec![42],
        })
        .unwrap();
        assert_eq!(queue.take(2).unwrap().rgba, [42]);
    }
}

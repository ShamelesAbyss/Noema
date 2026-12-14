//! An optional, data-independent memorial garden. None of its imagery is
//! sourced from a user's private records or used as a substitute for them.
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const SILVER: Color = Color::new(0.91, 0.88, 0.98, 1.0);
const LAVENDER: Color = Color::new(0.71, 0.60, 0.83, 1.0);
const STAR_SAMPLES: u32 = 196;
const FLOWER_SAMPLES: u32 = 52;

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct GardenSettings {
    pub reduced_motion: bool,
    pub intensity: f32,
    pub playing: bool,
    pub cue: u8,
    pub nature: bool,
    pub(crate) weather: crate::aeterna_audio::Weather,
    pub weather_only: bool,
    pub volume: f32,
    pub region_music: bool,
    pub region_volume: f32,
    pub region_music_nature: bool,
}

impl Default for GardenSettings {
    fn default() -> Self {
        Self {
            reduced_motion: false,
            intensity: 0.72,
            playing: false,
            cue: 0,
            nature: false,
            weather: Default::default(),
            weather_only: false,
            volume: 0.55,
            region_music: false,
            region_volume: 1.,
            region_music_nature: true,
        }
    }
}

impl GardenSettings {
    pub fn intensity(self) -> f32 {
        if self.intensity.is_finite() {
            self.intensity.clamp(0.0, 1.0)
        } else {
            Self::default().intensity
        }
    }

    pub fn volume(self) -> f32 {
        if self.volume.is_finite() {
            self.volume.clamp(0., 1.)
        } else {
            Self::default().volume
        }
    }

    pub fn region_volume(self) -> f32 {
        if self.region_volume.is_finite() {
            self.region_volume.clamp(0., 1.)
        } else {
            Self::default().region_volume
        }
    }

    pub fn cue(self) -> u8 {
        self.cue.min(2)
    }

    pub fn cue_name(self) -> &'static str {
        ["Moonlit piano", "Celestial veil", "Quiet garden"][usize::from(self.cue())]
    }

    pub fn tune(&mut self, delta: f32) {
        self.intensity = (self.intensity() + delta).clamp(0.0, 1.0);
    }
}

/// The reference panel and ordinary Garden controls share this dispatch table.
pub enum ListeningAction {
    Playback,
    Solo,
    Piece,
    Nature,
    Weather,
    Motion,
    Softer,
    Louder,
}

impl ListeningAction {
    const ALL: [Self; 8] = [
        Self::Playback,
        Self::Solo,
        Self::Piece,
        Self::Nature,
        Self::Weather,
        Self::Motion,
        Self::Softer,
        Self::Louder,
    ];

    pub fn apply(&self, settings: &mut GardenSettings) {
        match self {
            Self::Playback => settings.playing = !settings.playing,
            Self::Solo => {
                settings.weather_only = !settings.weather_only;
                if settings.weather_only {
                    settings.nature = true;
                    settings.playing = true;
                }
            }
            Self::Piece => settings.cue = (settings.cue() + 1) % 3,
            Self::Nature => settings.nature = !settings.nature,
            Self::Weather => {
                settings.weather = settings.weather.next();
                settings.nature = true;
            }
            Self::Motion => settings.reduced_motion = !settings.reduced_motion,
            Self::Softer => settings.volume = (settings.volume() - 0.1).max(0.),
            Self::Louder => settings.volume = (settings.volume() + 0.1).min(1.),
        }
    }

    pub fn pressed() -> Option<&'static Self> {
        let keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
        ];
        keys.iter()
            .position(|key| is_key_pressed(*key))
            .map(|i| &Self::ALL[i])
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Playback => "Play / pause",
            Self::Solo => "Change listening mix",
            Self::Piece => "Choose next piece",
            Self::Nature => "Toggle weather",
            Self::Weather => "Choose next weather",
            Self::Motion => "Toggle reduced motion",
            Self::Softer => "Lower volume",
            Self::Louder => "Raise volume",
        }
    }

    fn value(&self, config: GardenSettings) -> String {
        match self {
            Self::Playback => if !config.playing {
                "Paused"
            } else if config.weather_only && !config.nature {
                "Silent (weather off)"
            } else if config.volume() == 0. {
                "Muted"
            } else {
                "Playing"
            }
            .into(),
            Self::Solo => if config.weather_only {
                "Weather only"
            } else {
                "Music mix"
            }
            .into(),
            Self::Piece => config.cue_name().into(),
            Self::Nature => if config.nature { "On" } else { "Off" }.into(),
            Self::Weather => config.weather.name().into(),
            Self::Motion => if config.reduced_motion {
                "Still"
            } else {
                "Animated"
            }
            .into(),
            Self::Softer | Self::Louder => format!("{:.0}%", config.volume() * 100.),
        }
    }
}

// A small atlas-free lettering pass for the listening controls. All UI text
// here is controlled ASCII; the rest of NOEMA keeps its existing font.
fn listening_glyph(ch: u8) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        b'0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        b'1' => [0x04, 0x0c, 0x14, 0x04, 0x04, 0x04, 0x0e],
        b'2' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f],
        b'3' => [0x1e, 0x01, 0x01, 0x06, 0x01, 0x01, 0x1e],
        b'4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        b'5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        b'6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        b'7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        b'9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        b'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        b'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        b'C' => [0x0f, 0x10, 0x10, 0x10, 0x10, 0x10, 0x0f],
        b'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        b'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        b'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        b'G' => [0x0f, 0x10, 0x10, 0x17, 0x11, 0x11, 0x0f],
        b'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        b'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        b'J' => [0x01, 0x01, 0x01, 0x01, 0x11, 0x11, 0x0e],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        b'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x19, 0x19, 0x15, 0x13, 0x13, 0x11],
        b'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        b'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        b'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        b'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        b'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        b'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11],
        b'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        b'/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        b'-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        b'%' => [0x19, 0x1a, 0x02, 0x04, 0x08, 0x0b, 0x13],
        b'?' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        b' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => listening_glyph(b'?'),
    }
}

fn listening_letters(label: &str, x: f32, baseline: f32, unit: f32, color: Color) {
    for (index, ch) in label.bytes().enumerate() {
        let left = x + index as f32 * unit * 6.;
        for (row, bits) in listening_glyph(ch).into_iter().enumerate() {
            let y = baseline + (row as f32 - 7.) * unit;
            let mut col = 0;
            while col < 5 {
                if bits & (16 >> col) == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < 5 && bits & (16 >> col) != 0 {
                    col += 1;
                }
                draw_rectangle(
                    left + start as f32 * unit,
                    y,
                    (col - start) as f32 * unit,
                    unit,
                    color,
                );
            }
        }
    }
}

pub fn listening_hint(viewport: Vec2) {
    let label = "F2 Listening controls";
    let unit = (viewport.x * 0.32 / (6. * label.len() as f32)).clamp(0.7, 1.65);
    let width = label.len() as f32 * 6. * unit;
    listening_letters(label, (viewport.x - width - 16.).max(5.), 26., unit, SILVER);
}

fn listening_layout(viewport: Vec2) -> (Vec2, Vec2, f32) {
    let size = vec2(
        (viewport.x * 0.92).clamp(1., 610.),
        (viewport.y * 0.85).clamp(1., 454.),
    );
    let origin = (viewport - size) * 0.5;
    (origin, size, (size.y / 18.).min(24.))
}

pub fn listening_panel(viewport: Vec2, settings: GardenSettings) {
    let (origin, size, line) = listening_layout(viewport);
    let left = origin.x + size.x * 0.06;
    let right = origin.x + size.x * 0.94;
    let draw = |text: &str, y: f32, width: f32, nominal: f32, color: Color, align_right: bool| {
        let span = (6. * text.len() as f32 - 1.).max(1.);
        let unit = (nominal / 9.).min(width / span);
        let x = if align_right {
            right - span * unit
        } else {
            left
        };
        listening_letters(text, x, y, unit, color);
    };
    draw_rectangle(
        0.,
        0.,
        viewport.x,
        viewport.y,
        Color::new(0.025, 0.016, 0.04, 0.52),
    );
    draw_rectangle(
        origin.x,
        origin.y,
        size.x,
        size.y,
        Color::from_rgba(24, 16, 42, 255),
    );
    draw_rectangle_lines(origin.x, origin.y, size.x, size.y, 1., LAVENDER);
    for index in (0..ListeningAction::ALL.len()).step_by(2) {
        let y = origin.y + listening_row(line, index);
        draw_rectangle(
            left - 4.,
            y - line,
            right - left + 8.,
            line * 1.4,
            Color::from_rgba(39, 26, 62, 255),
        );
    }
    draw(
        "The Listening Room",
        origin.y + line * 2.,
        right - left,
        line * 1.45,
        SILVER,
        false,
    );
    draw(
        "Use keys 1-8  /  F2 or Esc closes",
        origin.y + line * 3.4,
        right - left,
        line,
        LAVENDER,
        false,
    );
    for (index, action) in ListeningAction::ALL.iter().enumerate() {
        let y = origin.y + listening_row(line, index);
        let label = format!("{}   {}", index + 1, action.label());
        draw(&label, y, size.x * 0.48, line, SILVER, false);
        draw(
            &action.value(settings),
            y,
            size.x * 0.34,
            line,
            SILVER,
            true,
        );
    }
}

fn listening_row(line: f32, index: usize) -> f32 {
    line * (5.2 + index as f32 * 1.55)
}

/// Native evidence must show real readable ink, not merely an opaque panel.
pub fn assert_listening_capture(viewport: Vec2, capture: &Image) {
    let (origin, size, line) = listening_layout(viewport);
    let sx = f32::from(capture.width) / viewport.x.max(1.);
    let sy = f32::from(capture.height) / viewport.y.max(1.);
    let ink = |left: f32, right: f32, baseline: f32| {
        let x0 = ((origin.x + size.x * left) * sx) as u32;
        let x1 = ((origin.x + size.x * right) * sx) as u32;
        let y0 = ((origin.y + baseline - line) * sy) as u32;
        let y1 = ((origin.y + baseline + line * 0.2) * sy) as u32;
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                // Macroquad exports this bottom-up framebuffer with its rows flipped.
                let c = capture.get_pixel(x, u32::from(capture.height) - 1 - y);
                c.r > 0.55 && c.g > 0.48 && c.b > 0.62
            })
            .count()
    };
    assert!(
        ink(0.07, 0.65, line * 2.) > 20,
        "Listening Room title is missing"
    );
    for index in 0..ListeningAction::ALL.len() {
        let baseline = listening_row(line, index);
        assert!(
            ink(0.055, 0.53, baseline) > 8,
            "Listening Room row {index} label is missing"
        );
        assert!(
            ink(0.55, 0.945, baseline) > 8,
            "Listening Room row {index} value is missing"
        );
    }
}

const DISSOLVE_SECONDS: f32 = 0.52;

#[derive(Clone, Copy, Debug)]
pub struct Dissolve {
    reveal: f32,
    returning: bool,
}

impl Dissolve {
    pub fn new() -> Self {
        Self {
            reveal: 0.,
            returning: false,
        }
    }

    pub fn request_return(&mut self) {
        self.returning = true;
    }

    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        let step = if reduced_motion {
            1.
        } else if dt.is_finite() {
            dt.clamp(0., 0.06) / DISSOLVE_SECONDS
        } else {
            0.
        };
        self.reveal = if self.returning {
            (self.reveal - step).max(0.)
        } else {
            (self.reveal + step).min(1.)
        };
        self.returning && self.reveal == 0.
    }

    pub fn veil(self) -> f32 {
        let t = self.reveal;
        1. - t * t * (3. - 2. * t)
    }
}

pub fn veil(viewport: Vec2, alpha: f32) {
    if alpha > 0.002 {
        draw_rectangle(
            0.,
            0.,
            viewport.x,
            viewport.y,
            Color::new(0.025, 0.016, 0.04, alpha),
        );
    }
}

#[derive(Default)]
pub struct Garden {
    clock: f32,
}

impl Garden {
    pub fn advance(&mut self, dt: f32, settings: GardenSettings) {
        if !settings.reduced_motion && dt.is_finite() {
            self.clock = (self.clock + dt.clamp(0., 0.05)) % (TAU * 400.0);
        }
    }

    pub fn draw(&self, viewport: Vec2, settings: GardenSettings, sound_level: f32) {
        set_default_camera();
        self.draw_scene(viewport, settings, sound_level);
        Self::draw_hud(viewport, settings);
    }

    fn draw_scene(&self, viewport: Vec2, settings: GardenSettings, sound_level: f32) {
        self.draw_scene_geometry(viewport, settings, sound_level, None);
    }

    fn draw_scene_geometry(
        &self,
        viewport: Vec2,
        settings: GardenSettings,
        sound_level: f32,
        nebula_mesh: Option<&mut NebulaMesh>,
    ) {
        clear_background(Color::from_rgba(9, 7, 18, 255));
        let (w, h) = (viewport.x.max(1.0), viewport.y.max(1.0));
        let unit = (w / 1120.).min(h / 740.).max(0.25);
        let horizon = h * 0.63;
        let a = settings.intensity();
        let pulse = if sound_level.is_finite() && !settings.reduced_motion {
            (sound_level * 7.).clamp(0., 1.) * a
        } else {
            0.0
        };
        // Reduced-motion mode freezes sky, water, wind and floating pollen,
        // rather than merely disabling one of the background animations.
        let time = if settings.reduced_motion {
            0.0
        } else {
            self.clock
        };
        for band in 0..52 {
            let t = band as f32 / 51.;
            let glow = (-(t - 0.56).powi(2) * 16.).exp();
            draw_rectangle(
                0.,
                t * horizon,
                w,
                horizon / 51. + 1.,
                Color::new(
                    0.036 + glow * 0.045,
                    0.027 + glow * 0.022,
                    0.074 + glow * 0.09,
                    1.,
                ),
            );
        }
        if a > 0.002 {
            if let Some(mesh) = nebula_mesh {
                mesh.draw(w, horizon, a);
            } else {
                nebula(w, horizon, a);
            }
        }
        for i in 0..STAR_SAMPLES {
            let x = sample(i, 1) * w;
            let y = sample(i, 2) * horizon;
            let p = sample(i, 3);
            let glimmer = 0.82 + 0.18 * (time * 0.6 + p * TAU).sin();
            let r = (0.35 + 1.25 * p.powi(5)) * unit;
            let c = Color::new(0.77, 0.70 + p * 0.2, 0.98, (0.11 + p * 0.66) * glimmer);
            draw_circle(x, y, r, c);
            if i.is_multiple_of(23) && a > 0.1 {
                draw_line(x - 4. * unit, y, x + 4. * unit, y, 0.7, fade(c, a * 0.49));
                draw_line(x, y - 5. * unit, x, y + 5. * unit, 0.7, fade(c, a * 0.62));
            }
        }
        let moon = vec2(w * 0.72, h * 0.29);
        let moon_r = 64. * unit;
        for i in (1..=16).rev() {
            let f = i as f32 / 16.;
            draw_circle(
                moon.x,
                moon.y,
                moon_r * (1.0 + f * 2.4),
                Color::new(0.56, 0.31, 0.88, (1. - f) * a * 0.016),
            );
        }
        draw_circle(moon.x, moon.y, moon_r, Color::from_rgba(221, 205, 244, 255));
        draw_circle(
            moon.x + moon_r * 0.44,
            moon.y - moon_r * 0.23,
            moon_r * 0.91,
            Color::from_rgba(27, 16, 49, 255),
        );
        draw_circle_lines(
            moon.x,
            moon.y,
            moon_r + 7.0 * unit,
            0.68,
            fade(LAVENDER, 0.28),
        );
        draw_circle_lines(
            moon.x,
            moon.y,
            moon_r + 19.0 * unit,
            0.56,
            fade(LAVENDER, 0.16),
        );
        if pulse > 0.01 {
            for ring in 0..3 {
                draw_circle_lines(
                    moon.x,
                    moon.y,
                    moon_r * (1.34 + ring as f32 * 0.24),
                    0.65 * unit,
                    fade(LAVENDER, pulse * (0.50 - ring as f32 * 0.12)),
                );
            }
        }
        for i in 0..48 {
            let t = i as f32 / 47.;
            let y = horizon + t * h * 0.26;
            let x = moon.x + (time * 0.23 + i as f32 * 0.79).sin() * (4. + t * 31.) * unit;
            let width = (8. + 91. * t) * unit * (0.28 + sample(i, 7) * 0.72);
            draw_line(
                x - width,
                y,
                x + width,
                y,
                (0.5 + t) * unit,
                fade(LAVENDER, (1. - t) * a * 0.18),
            );
        }
        let soil = Color::from_rgba(17, 12, 29, 255);
        for i in 0..60 {
            let profile = |x: f32| {
                let hills = 0.13 * (-(x - 0.15).powi(2) * 27.).exp()
                    + 0.17 * (-(x - 0.94).powi(2) * 34.).exp();
                vec2(x * w, h * (0.89 - hills - 0.008 * (x * 38.).sin()))
            };
            let (p, q) = (profile(i as f32 / 60.), profile((i + 1) as f32 / 60.));
            draw_triangle(p, q, vec2(q.x, h), soil);
            draw_triangle(p, vec2(q.x, h), vec2(p.x, h), soil);
            draw_line(p.x, p.y, q.x, q.y, 0.65, fade(LAVENDER, a * 0.22));
        }
        for i in 0..FLOWER_SAMPLES {
            let lateral = sample(i, 12);
            let depth = 0.12 + 0.88 * i as f32 / FLOWER_SAMPLES as f32;
            let edge = if i.is_multiple_of(2) {
                lateral * 0.47
            } else {
                1. - lateral * 0.36
            };
            let x = edge * w;
            let y = h * (0.84 + depth * 0.145);
            let scale = (0.22 + depth.powi(2) * 1.4) * unit * (0.68 + sample(i, 14) * 0.5);
            let sway = (time * (0.54 + sample(i, 15) * 0.21) + lateral * TAU).sin();
            flower(vec2(x, y), scale, sway, i.is_multiple_of(3), a);
        }
        if a > 0.02 {
            for i in 0..24 {
                let x = ((sample(i, 18) + time * 0.002) % 1.) * w;
                let y =
                    h * (0.56 + 0.34 * sample(i, 19)) + (time * 0.6 + i as f32).sin() * unit * 12.;
                draw_circle(x, y, unit * (0.5 + sample(i, 20)), fade(LAVENDER, a * 0.32));
            }
        }
        if settings.nature && a > 0.01 {
            weather_layer(vec2(w, h), unit, a, time, settings.weather);
        }
    }

    fn draw_hud(viewport: Vec2, settings: GardenSettings) {
        let (w, h) = (viewport.x.max(1.0), viewport.y.max(1.0));
        let unit = (w / 1120.).min(h / 740.).max(0.25);
        let a = settings.intensity();
        let left = w * 0.075;
        draw_text(
            "N O E M A   /   A E T E R N A",
            left,
            h * 0.14,
            16. * unit,
            LAVENDER,
        );
        draw_text(
            "The Moonlit Garden",
            left,
            h * 0.14 + 57. * unit,
            52. * unit,
            SILVER,
        );
        draw_line(
            left,
            h * 0.14 + 73. * unit,
            left + 130. * unit,
            h * 0.14 + 73. * unit,
            unit,
            fade(LAVENDER, 0.68),
        );
        draw_text(
            "In loving memory of Ashlan Haley Rapponotti",
            left,
            h * 0.14 + 106. * unit,
            21. * unit,
            SILVER,
        );
        draw_text(
            "June 21, 2003  /  November 13, 2026",
            left,
            h * 0.14 + 132. * unit,
            16. * unit,
            LAVENDER,
        );

        let band = 70. * unit;
        draw_rectangle(0., h - band, w, band, Color::new(0.037, 0.026, 0.058, 0.95));
        draw_line(0., h - band, w, h - band, 1., fade(LAVENDER, 0.29));
        let movement = if settings.reduced_motion {
            "still"
        } else {
            "on"
        };
        let motion = format!("ESC / Z  Return      R  Motion: {movement}      [ / ]  Atmosphere: {:.0}%      I  Private memories", a * 100.);
        draw_text(&motion, left, h - 43. * unit, 18. * unit, SILVER);
        let playing = if settings.playing { "on" } else { "off" };
        let nature = if settings.nature { "on" } else { "off" };
        let sound = format!("SPACE  Music: {playing}      C  {}      N  Nature: {nature}      - / +  Volume: {:.0}%", settings.cue_name(), settings.volume() * 100.);
        if settings.weather_only {
            let sound = format!(
                "SHIFT+SPACE  Weather only: {}   SHIFT+N  {}   N  Nature: {nature}   - / +  {:.0}%",
                if settings.playing { "on" } else { "off" },
                settings.weather.name(),
                settings.volume() * 100.
            );
            let bounds = measure_text(&sound, None, 18, unit);
            let fit = ((w - 2. * left) / bounds.width.max(1.)).clamp(0.1, 1.);
            draw_text(&sound, left, h - 20. * unit, 18. * unit * fit, SILVER);
        } else if settings.nature || settings.weather != crate::aeterna_audio::Weather::Garden {
            let sound = format!("SPACE  Music: {playing}   C  {}   N  Nature: {nature}   SHIFT+N  {}   - / +  {:.0}%", settings.cue_name(), settings.weather.name(), settings.volume() * 100.);
            let bounds = measure_text(&sound, None, 18, unit);
            let fit = ((w - 2. * left) / bounds.width.max(1.)).clamp(0.1, 1.);
            draw_text(&sound, left, h - 20. * unit, 18. * unit * fit, SILVER);
        } else {
            draw_text(&sound, left, h - 20. * unit, 18. * unit, SILVER);
        }
    }
}

fn weather_layer(
    viewport: Vec2,
    unit: f32,
    intensity: f32,
    time: f32,
    mode: crate::aeterna_audio::Weather,
) {
    use crate::aeterna_audio::Weather;
    let (w, h) = (viewport.x, viewport.y);
    match mode {
        Weather::Garden => (),
        Weather::Rain => {
            for i in 0..82 {
                let depth = sample(i, 43);
                let phase = (sample(i, 42) + time * (0.14 + depth * 0.15)).fract();
                let x = (sample(i, 41) * w - phase * 30. * unit).rem_euclid(w);
                let y = phase * h * 0.9;
                let length = (6. + depth * 19.) * unit;
                let tint = Color::new(0.69, 0.71, 0.99, intensity * (0.10 + depth * 0.18));
                draw_line(x, y, x - length * 0.29, y + length, 0.7 * unit, tint);
            }
            for i in 0..22 {
                let phase = (sample(i, 53) + time * 0.36).fract();
                let x = w * (0.33 + 0.50 * sample(i, 51));
                let y = h * (0.65 + 0.13 * sample(i, 52));
                let width = (3. + 24. * phase) * unit;
                let c = fade(LAVENDER, (1. - phase) * intensity * 0.27);
                let point = |j: u32| {
                    let (dy, dx) = (j as f32 / 12. * TAU).sin_cos();
                    vec2(x + width * dx, y + width * 0.2 * dy)
                };
                for j in 0..12 {
                    let p = point(j);
                    let q = point(j + 1);
                    draw_line(p.x, p.y, q.x, q.y, 0.7 * unit, c);
                }
            }
        }
        Weather::Wind => {
            for i in 0..10 {
                let center = sample(i, 61);
                let phase = (sample(i, 62) + time * 0.017).fract();
                let y = h * (0.24 + 0.48 * center);
                let shape = |j: u32| {
                    let t = j as f32 / 18.;
                    vec2(
                        w * (phase - 0.15 + 0.30 * t),
                        y + (t * TAU + center * PI + time * 0.25).sin() * 12. * unit,
                    )
                };
                for j in 0..18 {
                    let a = shape(j);
                    let b = shape(j + 1);
                    let opacity = (PI * (j as f32 + 0.5) / 18.).sin() * 0.18 * intensity;
                    draw_line(a.x, a.y, b.x, b.y, 0.8 * unit, fade(LAVENDER, opacity));
                }
            }
        }
        Weather::Night => {
            for i in 0..24 {
                let p = sample(i, 73);
                let x = w * sample(i, 71) + (p * TAU + time * 0.21).sin() * 13. * unit;
                let y =
                    h * (0.45 + 0.32 * sample(i, 72)) + (p * TAU + time * 0.17).cos() * 10. * unit;
                let light = (0.5 + 0.5 * (time * 0.8 + p * TAU).sin()).powi(2) * intensity;
                let c = Color::new(0.86, 0.70, 1.0, light * 0.55);
                draw_circle(x, y, (0.65 + light) * unit, c);
                draw_circle(x, y, (4. + 4. * light) * unit, fade(c, 0.10));
            }
        }
    }
}

/// Soft ribbons use overlapping transverse bands, not a texture or a
/// fullscreen shader. Alpha vanishes at each end and across the ribbon.
const NEBULA_PLUMES: usize = 3;
const NEBULA_VERTICES_PER_PLUME: usize = 9 * 32 * 6;

fn nebula(w: f32, horizon: f32, intensity: f32) {
    for plume in 0..NEBULA_PLUMES {
        nebula_triangles(plume, w, horizon, intensity, |[p, q, r], c| {
            draw_triangle(p, q, r, c);
        });
    }
}

fn nebula_triangles(
    plume: usize,
    w: f32,
    horizon: f32,
    intensity: f32,
    mut emit: impl FnMut([Vec2; 3], Color),
) {
    let arc = |t: f32| {
        let x = 0.26 + 0.78 * t;
        let y =
            0.88 - (0.43 + 0.075 * plume as f32) * t + 0.085 * (t * TAU + plume as f32 * 0.8).sin();
        vec2(x * w, y * horizon)
    };
    for band in -4_i32..=4 {
        let offset = band as f32;
        let alpha = (1.0 - offset.abs() / 5.) * intensity * 0.041;
        let color = if plume == 1 {
            Color::new(0.29, 0.34, 0.69, alpha)
        } else {
            Color::new(0.50, 0.26, 0.75, alpha)
        };
        for i in 0..32 {
            let t = i as f32 / 32.;
            let u = (i + 1) as f32 / 32.;
            let envelope = (PI * (t + u) * 0.5).sin().powi(2);
            let width = horizon * 0.018 * envelope;
            let shift = vec2(0., offset * width);
            let thickness = vec2(0., width * 1.18);
            let p = arc(t) + shift;
            let q = arc(u) + shift;
            let c = fade(color, envelope);
            emit([p, q, q + thickness], c);
            emit([p, q + thickness, p + thickness], c);
        }
    }
}

// CPU-side vertices only. Each plume fits well inside Macroquad 0.4.16's
// 5,000-index submission cap. All triangles share the reference renderer's
// primitive order, blend state, framebuffer and AA; no target texture exists.
struct NebulaMesh {
    key: Option<[u32; 3]>,
    plumes: [Mesh; NEBULA_PLUMES],
    rebuilds: u32,
}

impl Default for NebulaMesh {
    fn default() -> Self {
        Self {
            key: None,
            plumes: std::array::from_fn(|_| Mesh {
                vertices: Vec::with_capacity(NEBULA_VERTICES_PER_PLUME),
                indices: (0..NEBULA_VERTICES_PER_PLUME as u16).collect(),
                texture: None,
            }),
            rebuilds: 0,
        }
    }
}

impl NebulaMesh {
    fn prepare(&mut self, w: f32, horizon: f32, intensity: f32) {
        let key = [w.to_bits(), horizon.to_bits(), intensity.to_bits()];
        if self.key == Some(key) {
            return;
        }
        for (plume, mesh) in self.plumes.iter_mut().enumerate() {
            mesh.vertices.clear();
            nebula_triangles(plume, w, horizon, intensity, |points, color| {
                mesh.vertices
                    .extend(points.map(|p| Vertex::new(p.x, p.y, 0., 0., 0., color)));
            });
            debug_assert_eq!(mesh.vertices.len(), NEBULA_VERTICES_PER_PLUME);
        }
        self.key = Some(key);
        self.rebuilds += 1;
    }

    fn draw(&mut self, w: f32, horizon: f32, intensity: f32) {
        self.prepare(w, horizon, intensity);
        for mesh in &self.plumes {
            draw_mesh(mesh);
        }
    }
}

fn sample(i: u32, salt: u32) -> f32 {
    let mut v = i.wrapping_add(salt.wrapping_mul(0x9e37_79b9));
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^= v >> 16;
    (v >> 8) as f32 / 16_777_216.
}

fn fade(c: Color, alpha: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * alpha)
}

fn flower(base: Vec2, s: f32, sway: f32, daffodil: bool, atmosphere: f32) {
    let root = base;
    let middle = root + vec2(3. * sway, -30.) * s;
    let bud = root + vec2(9. * sway, if daffodil { -66. } else { -56. }) * s;
    let leaf = Color::new(0.31, 0.48, 0.44, 0.73);
    for (p, q) in [(root, middle), (middle, bud)] {
        draw_line(p.x, p.y, q.x, q.y, (1.6 * s).max(0.6), leaf);
    }
    for sign in [-1., 1.] {
        let start = middle + vec2(0., (sign + 1.) * 8.) * s;
        let tip = start + vec2(sign * 21., -15.) * s;
        draw_triangle(
            start,
            start + vec2(sign * 14., -2.) * s,
            tip,
            fade(leaf, 0.88),
        );
    }
    let petal = if daffodil {
        Color::from_rgba(247, 224, 152, 232)
    } else {
        Color::from_rgba(201, 104, 166, 228)
    };
    draw_circle(bud.x, bud.y, 23. * s, fade(petal, atmosphere * 0.077));
    if daffodil {
        for i in 0..6 {
            let theta = i as f32 * TAU / 6. + sway * 0.12;
            let point = bud + Vec2::from_angle(theta) * 9. * s;
            draw_ellipse(
                point.x,
                point.y,
                10. * s,
                4.9 * s,
                theta.to_degrees(),
                petal,
            );
        }
        draw_circle(bud.x, bud.y, 5.4 * s, Color::from_rgba(237, 178, 98, 255));
        draw_circle_lines(bud.x, bud.y, 5.5 * s, 0.75 * s, SILVER);
    } else {
        for ring in (0..3).rev() {
            let count = 4 + ring;
            for i in 0..count {
                let theta = (i as f32 + ring as f32 * 0.38) * TAU / count as f32 + sway * 0.16;
                let radial = Vec2::from_angle(theta);
                let point = bud + radial * (3.5 + ring as f32 * 3.) * s;
                let c = Color::new(
                    petal.r + (2 - ring) as f32 * 0.06,
                    petal.g + (2 - ring) as f32 * 0.08,
                    petal.b + (2 - ring) as f32 * 0.06,
                    0.92,
                );
                draw_ellipse(
                    point.x,
                    point.y,
                    (5. + ring as f32 * 1.4) * s,
                    (3.5 + ring as f32 * 0.8) * s,
                    (theta + PI * 0.39).to_degrees(),
                    c,
                );
            }
        }
        draw_circle(bud.x, bud.y, 1.65 * s, SILVER);
    }
}

const SCENE_PIXEL_LIMIT: u32 = 4_194_304;
const SCENE_EDGE_LIMIT: u32 = 4096;
// Four RGBA8 samples plus the resolved RGBA8 texture. This bounds the
// estimated color storage of one target, not driver allocations.
const SCENE_COLOR_BYTE_LIMIT: u32 = 32 * 1024 * 1024;

fn allowed_color_bytes(width: u32, height: u32, msaa: bool) -> bool {
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(if msaa { 20 } else { 4 }))
        .is_some_and(|bytes| bytes <= SCENE_COLOR_BYTE_LIMIT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StillSceneKey {
    width: u32,
    height: u32,
    viewport: [u32; 2],
    intensity: u32,
    weather: Option<crate::aeterna_audio::Weather>,
}

impl StillSceneKey {
    fn new(viewport: Vec2, dpi: f32, settings: GardenSettings) -> Option<Self> {
        if !settings.reduced_motion || !viewport.is_finite() || !dpi.is_finite() || dpi <= 0. {
            return None;
        }
        let width = (viewport.x * dpi).round() as u32;
        let height = (viewport.y * dpi).round() as u32;
        if width == 0
            || height == 0
            || width > SCENE_EDGE_LIMIT
            || height > SCENE_EDGE_LIMIT
            || width.checked_mul(height)? > SCENE_PIXEL_LIMIT
        {
            return None;
        }
        Some(Self {
            width,
            height,
            viewport: [viewport.x.to_bits(), viewport.y.to_bits()],
            intensity: settings.intensity().to_bits(),
            weather: settings.nature.then_some(settings.weather),
        })
    }
}

/// A single bounded texture containing procedural scenery only. The live
/// dedication, controls, dialog, private room and fades never enter this target.
#[derive(Default)]
struct StillScene {
    target: Option<(StillSceneKey, RenderTarget)>,
    renders: u32,
    msaa: bool,
}

impl StillScene {
    fn draw(&mut self, garden: &Garden, viewport: Vec2, settings: GardenSettings) -> bool {
        let Some(key) =
            StillSceneKey::new(viewport, macroquad::miniquad::window::dpi_scale(), settings)
        else {
            self.target = None;
            return false;
        };
        if !allowed_color_bytes(key.width, key.height, self.msaa) {
            self.target = None;
            return false;
        }
        if self
            .target
            .as_ref()
            .is_none_or(|(previous, _)| *previous != key)
        {
            let preferred = self.target.take().and_then(|(old, surface)| {
                (old.width == key.width && old.height == key.height).then_some(surface)
            });
            let surface = preferred.unwrap_or_else(|| {
                if self.msaa {
                    render_target_msaa(key.width, key.height)
                } else {
                    render_target(key.width, key.height)
                }
            });
            surface.texture.set_filter(FilterMode::Nearest);
            set_camera(&Camera2D {
                render_target: Some(surface.clone()),
                ..Camera2D::from_display_rect(Rect::new(0., 0., viewport.x, viewport.y))
            });
            garden.draw_scene(viewport, settings, 0.);
            set_default_camera();
            self.renders += 1;
            self.target = Some((key, surface));
        } else {
            set_default_camera();
        }
        let (_, surface) = self.target.as_ref().expect("existing still scene");
        draw_texture_ex(
            &surface.texture,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(viewport),
                flip_y: true,
                ..Default::default()
            },
        );
        Garden::draw_hud(viewport, settings);
        true
    }
}

fn cache_pixel_delta(reference: &Image, trial: &Image) -> serde_json::Value {
    assert_eq!(
        (reference.width, reference.height),
        (trial.width, trial.height)
    );
    let mut pixels = [0_u64; 3];
    let mut sum = 0_u64;
    for (a, b) in reference
        .get_image_data()
        .iter()
        .zip(trial.get_image_data())
    {
        let diffs = [
            a[0].abs_diff(b[0]),
            a[1].abs_diff(b[1]),
            a[2].abs_diff(b[2]),
        ];
        sum += diffs.into_iter().map(u64::from).sum::<u64>();
        let delta = *diffs.iter().max().unwrap();
        pixels[0] += u64::from(delta == 0);
        pixels[1] += u64::from(delta > 8);
        pixels[2] += u64::from(delta > 32);
    }
    let area = u64::from(reference.width) * u64::from(reference.height);
    serde_json::json!({
        "total": area, "exact_rgb": pixels[0], "over_8": pixels[1],
        "over_32": pixels[2], "mean_abs_channel": sum as f64 / (area as f64 * 3.),
    })
}

#[derive(Default)]
struct CacheSamples {
    submit: Vec<f64>,
    wall: Vec<f64>,
}

impl CacheSamples {
    fn push(&mut self, submit_ms: f64, wall_ms: f64) {
        self.submit.push(submit_ms);
        self.wall.push(wall_ms);
    }

    fn report(&mut self) -> serde_json::Value {
        serde_json::json!({
            "submit_ms": percentiles(&mut self.submit), "wall_ms": percentiles(&mut self.wall),
        })
    }
}

struct CacheLane {
    label: &'static str,
    cache: Option<StillScene>,
    steady: CacheSamples,
    fresh: CacheSamples,
    reflow: CacheSamples,
    weather: CacheSamples,
}

impl CacheLane {
    fn draw(&mut self, garden: &Garden, viewport: Vec2, settings: GardenSettings) {
        if !self
            .cache
            .as_mut()
            .is_some_and(|c| c.draw(garden, viewport, settings))
        {
            garden.draw(viewport, settings, 0.08);
        }
    }

    fn rebuilds(&self) -> u32 {
        self.cache.as_ref().map_or(0, |c| c.renders)
    }
}

/// Standalone qualification command; the interactive app is left on the reference path.
pub async fn benchmark_still_cache(out: &std::path::Path) -> std::io::Result<()> {
    use std::time::Instant;
    std::fs::create_dir(out)?;
    let viewport = vec2(screen_width(), screen_height());
    let dpi = macroquad::miniquad::window::dpi_scale();
    let rain = GardenSettings {
        reduced_motion: true,
        nature: true,
        weather: crate::aeterna_audio::Weather::Rain,
        ..GardenSettings::default()
    };
    let wind = GardenSettings {
        weather: crate::aeterna_audio::Weather::Wind,
        ..rain
    };
    let garden = Garden::default();
    let key = StillSceneKey::new(viewport, dpi, rain)
        .ok_or_else(|| std::io::Error::other("viewport exceeds cache texture budget"))?;
    // SAFETY: we are on Macroquad's graphics thread, and only copy a feature bit.
    let resolve = unsafe {
        get_internal_gl()
            .quad_context
            .info()
            .features
            .resolve_attachments
    };
    let msaa = resolve && allowed_color_bytes(key.width, key.height, true);
    let mut lanes = [
        ("reference", None),
        ("cached", Some(false)),
        ("msaa4", Some(true)),
    ]
    .into_iter()
    .take(if msaa { 3 } else { 2 })
    .map(|(label, mode)| CacheLane {
        label,
        cache: mode.map(|msaa| StillScene {
            msaa,
            ..Default::default()
        }),
        steady: CacheSamples::default(),
        fresh: CacheSamples::default(),
        reflow: CacheSamples::default(),
        weather: CacheSamples::default(),
    })
    .collect::<Vec<_>>();

    // Warm the graphics driver using the normal path before measuring fresh
    // cache allocations. These are not process- or driver-cold startup times.
    for _ in 0..8 {
        garden.draw(viewport, rain, 0.08);
        next_frame().await;
    }

    const TRIALS: usize = 9;
    const SAMPLES: usize = 48;
    let n = lanes.len();
    for trial in 0..TRIALS {
        for offset in 0..n {
            let idx = if trial.is_multiple_of(2) {
                trial + offset
            } else {
                trial + n - 1 - offset
            } % n;
            let lane = &mut lanes[idx];
            if let Some(cache) = &mut lane.cache {
                cache.target = None;
            }
            let before = lane.rebuilds();
            for (phase, scene, size) in [
                (0, rain, viewport),
                (1, wind, viewport),
                (2, wind, viewport * 0.9),
            ] {
                let begin = Instant::now();
                lane.draw(&garden, size, scene);
                let submit = begin.elapsed().as_secs_f64() * 1000.;
                next_frame().await;
                let wall = begin.elapsed().as_secs_f64() * 1000.;
                match phase {
                    0 => &mut lane.fresh,
                    1 => &mut lane.weather,
                    _ => &mut lane.reflow,
                }
                .push(submit, wall);
                if lane.cache.is_some() {
                    assert_eq!(
                        lane.rebuilds(),
                        before + phase + 1,
                        "{} invalidation",
                        lane.label
                    );
                }
            }
        }
    }

    for round in 0..8 + SAMPLES {
        for offset in 0..n {
            let idx = if round.is_multiple_of(2) {
                round + offset
            } else {
                round + n - 1 - offset
            } % n;
            let lane = &mut lanes[idx];
            let begin = Instant::now();
            lane.draw(&garden, viewport, rain);
            let submit = begin.elapsed().as_secs_f64() * 1000.;
            next_frame().await;
            if round >= 8 {
                lane.steady
                    .push(submit, begin.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    let mut direct = None;
    let mut results = serde_json::Map::new();
    for mut lane in lanes {
        lane.draw(&garden, viewport, rain);
        let capture = get_screen_data();
        let file = out.join(format!("{}.png", lane.label));
        capture.export_png(
            file.to_str()
                .ok_or_else(|| std::io::Error::other("non-UTF-8 output path"))?,
        );
        next_frame().await;
        let delta = direct
            .as_ref()
            .map(|reference| cache_pixel_delta(reference, &capture));
        direct.get_or_insert(capture);
        let rebuilds = lane.rebuilds();
        if let Some(cache) = &mut lane.cache {
            // Switching out of reduced motion must use the live renderer and release
            // the cached target. Returning to still mode must rebuild it once.
            assert_eq!(
                rebuilds,
                (TRIALS * 3 + 1) as u32,
                "{} steady reuse",
                lane.label
            );
            assert!(!cache.draw(
                &garden,
                viewport,
                GardenSettings {
                    reduced_motion: false,
                    ..rain
                }
            ));
            assert!(cache.target.is_none());
            lane.draw(&garden, viewport, rain);
            next_frame().await;
            assert_eq!(lane.rebuilds(), rebuilds + 1);
        }
        results.insert(
            lane.label.to_owned(),
            serde_json::json!({
                "steady": lane.steady.report(), "fresh_target": lane.fresh.report(),
                "weather_change": lane.weather.report(), "viewport_reflow": lane.reflow.report(),
                "pixels": delta,
            }),
        );
    }
    let report = serde_json::json!({
        "schema": "noema.aeterna.still-cache.v2",
        "fixture": "still rain, matched viewport/settings, rotated order after shared warmup",
        "cache_texture_px": [key.width, key.height],
        "msaa_resolve_supported": resolve, "tested_msaa4": msaa,
        "change_trials_per_lane": TRIALS, "steady_samples_per_lane": SAMPLES,
        "lanes": results,
    });
    std::fs::write(out.join("timing.json"), serde_json::to_vec_pretty(&report)?)
}

/// Direct framebuffer bake-off. The reference is the interactive path.
/// Compare both motion modes and a smaller viewport at a different intensity.
pub async fn benchmark_nebula_mesh(out: &std::path::Path) -> std::io::Result<()> {
    use crate::aeterna_audio::Weather;
    use std::time::Instant;

    std::fs::create_dir(out)?;
    let viewport = vec2(screen_width(), screen_height());
    let rain = GardenSettings {
        reduced_motion: true,
        nature: true,
        weather: Weather::Rain,
        ..Default::default()
    };
    let wind = GardenSettings {
        reduced_motion: false,
        weather: Weather::Wind,
        ..rain
    };
    let reflow = GardenSettings {
        intensity: 0.41,
        ..rain
    };
    let garden = Garden { clock: 9.5 };
    let mut mesh = NebulaMesh::default();
    let mut comparison = serde_json::Map::new();
    const WARMUP: usize = 8;
    const SAMPLES: usize = 40;
    for (label, size, settings) in [
        ("still-rain", viewport, rain),
        ("animated-wind", viewport, wind),
        ("intensity-reflow", viewport * 0.9, reflow),
    ] {
        let mut reference = CacheSamples::default();
        let mut batched = CacheSamples::default();
        let mut rebuild = CacheSamples::default();
        let mut direct_changed = CacheSamples::default();
        // The workload is warm, but the mesh key is invalidated for every
        // matched rebuild sample. Time both lanes in alternating order.
        for pair in 0_usize..(WARMUP + 9 + SAMPLES) {
            let invalidating = (WARMUP..WARMUP + 9).contains(&pair);
            if invalidating {
                mesh.key = None;
            }
            let order = if pair.is_multiple_of(2) {
                [false, true]
            } else {
                [true, false]
            };
            for optimized in order {
                let begin = Instant::now();
                if optimized {
                    set_default_camera();
                    garden.draw_scene_geometry(size, settings, 0.08, Some(&mut mesh));
                    Garden::draw_hud(size, settings);
                } else {
                    garden.draw(size, settings, 0.08);
                }
                let submit = begin.elapsed().as_secs_f64() * 1000.;
                next_frame().await;
                let elapsed = begin.elapsed().as_secs_f64() * 1000.;
                if invalidating {
                    (if optimized {
                        &mut rebuild
                    } else {
                        &mut direct_changed
                    })
                    .push(submit, elapsed);
                } else if pair >= WARMUP {
                    (if optimized {
                        &mut batched
                    } else {
                        &mut reference
                    })
                    .push(submit, elapsed);
                }
            }
        }
        garden.draw(size, settings, 0.08);
        let direct = get_screen_data();
        next_frame().await;
        set_default_camera();
        garden.draw_scene_geometry(size, settings, 0.08, Some(&mut mesh));
        Garden::draw_hud(size, settings);
        let trial = get_screen_data();
        let pixels = cache_pixel_delta(&direct, &trial);
        let rgba_exact = direct.bytes == trial.bytes;
        for (name, image) in [("reference", direct), ("mesh", trial)] {
            let file = out.join(format!("{label}-{name}.png"));
            image.export_png(
                file.to_str()
                    .ok_or_else(|| std::io::Error::other("non-UTF-8 output path"))?,
            );
        }
        comparison.insert(
            label.to_owned(),
            serde_json::json!({
                "reference": reference.report(), "mesh": batched.report(),
                "direct_matched_rebuild": direct_changed.report(), "mesh_rebuild": rebuild.report(),
                "pixels": pixels, "exact_rgba": rgba_exact,
            }),
        );
        next_frame().await;
    }
    // First fixture establishes the key. Weather and motion alone do not change
    // it. Each fixture also runs nine induced rebuilds, then reflow changes it.
    assert_eq!(mesh.rebuilds, 2 + 3 * 9);
    let report = serde_json::json!({
        "schema": "noema.aeterna.nebula-mesh.v1",
        "capture_viewport": [viewport.x, viewport.y],
        "mesh_vertices": NEBULA_PLUMES * NEBULA_VERTICES_PER_PLUME,
        "steady_pairs_per_fixture": SAMPLES, "rebuild_pairs_per_fixture": 9,
        "fixtures": comparison,
    });
    std::fs::write(out.join("timing.json"), serde_json::to_vec_pretty(&report)?)
}

/// Comparison of native frames on the same viewport and process. Raster/driver
/// timing is intentionally not attributed to a physical GPU.
pub async fn benchmark(path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::time::Instant;

    const WARMUP: u32 = 12;
    const SAMPLES: u32 = 40;
    let viewport = vec2(screen_width(), screen_height());
    let mut rows = Vec::with_capacity(4);
    for (name, intensity, reduced_motion) in [
        ("normal", 0.72, false),
        ("still", 0.72, true),
        ("subtle", 0.0, false),
        ("high", 1.0, false),
    ] {
        let config = GardenSettings {
            intensity,
            reduced_motion,
            ..Default::default()
        };
        let mut garden = Garden::default();
        let mut submit = Vec::with_capacity(SAMPLES as usize);
        let mut wall = Vec::with_capacity(SAMPLES as usize);
        for frame in 0..WARMUP + SAMPLES {
            let begin = Instant::now();
            garden.advance(1. / 60., config);
            // Fixed 0.08 envelope input tests the same deterministic visual load.
            garden.draw(viewport, config, 0.08);
            let duration_submit = begin.elapsed();
            next_frame().await;
            if frame >= WARMUP {
                submit.push(duration_submit.as_secs_f64() * 1000.);
                wall.push(begin.elapsed().as_secs_f64() * 1000.);
            }
        }
        rows.push(serde_json::json!({
            "case": name,
            "reduced_motion": reduced_motion,
            "intensity": intensity,
            "submit_ms": percentiles(&mut submit),
            "wall_ms": percentiles(&mut wall),
        }));
    }
    let data = serde_json::json!({
        "schema": "noema.aeterna.native-timing.v1",
        "viewport": [viewport.x, viewport.y],
        "warmup": WARMUP,
        "samples_per_case": SAMPLES,
        "metric_scope": "software/host-specific; submit is CPU geometry and graphics submission, wall includes frame presentation",
        "cases": rows,
    });
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    serde_json::to_writer_pretty(&mut file, &data)?;
    file.write_all(b"\n")
}

fn percentiles(values: &mut [f64]) -> serde_json::Value {
    values.sort_by(f64::total_cmp);
    let rank = |p: usize| (p * values.len()).div_ceil(100).saturating_sub(1);
    serde_json::json!({
        "p50": values[rank(50)],
        "p95": values[rank(95)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nebula_mesh_reuses_allocation_and_preserves_ordered_vertices() {
        let mut mesh = NebulaMesh::default();
        mesh.prepare(1480., 940. * 0.63, 0.84);
        let base = mesh.plumes[0].vertices.as_ptr();
        mesh.prepare(1480., 940. * 0.63, 0.84);
        assert_eq!(mesh.rebuilds, 1);
        mesh.prepare(900., 630., 0.41);
        assert_eq!(mesh.rebuilds, 2);
        assert_eq!(mesh.plumes[0].vertices.as_ptr(), base);
        for (plume, data) in mesh.plumes.iter().enumerate() {
            let mut offset = 0;
            nebula_triangles(plume, 900., 630., 0.41, |points, color| {
                for p in points {
                    let (v, index) = (&data.vertices[offset], data.indices[offset]);
                    assert_eq!(v.position.x.to_bits(), p.x.to_bits());
                    assert_eq!(v.position.y.to_bits(), p.y.to_bits());
                    assert_eq!(v.color, <[u8; 4]>::from(color));
                    assert_eq!(index as usize, offset);
                    offset += 1;
                }
            });
            assert_eq!(offset, NEBULA_VERTICES_PER_PLUME);
        }
    }

    #[test]
    fn old_settings_load_and_invalid_intensity_is_bounded() {
        let old: GardenSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old, GardenSettings::default());
        let mut settings = GardenSettings {
            intensity: f32::NAN,
            ..old
        };
        assert_eq!(settings.intensity(), old.intensity);
        settings.tune(100.);
        assert_eq!(settings.intensity(), 1.);
    }

    #[test]
    fn reduced_motion_freezes_existing_clock_and_invalid_dt_is_ignored() {
        let mut garden = Garden::default();
        garden.advance(100., GardenSettings::default());
        assert_eq!(garden.clock, 0.05);
        let still = GardenSettings {
            reduced_motion: true,
            ..GardenSettings::default()
        };
        garden.advance(0.05, still);
        garden.advance(f32::INFINITY, GardenSettings::default());
        assert_eq!(garden.clock, 0.05);
    }

    #[test]
    fn dissolve_is_bounded_reversible_and_bypassed_in_still_mode() {
        let mut dissolve = Dissolve::new();
        assert_eq!(dissolve.veil(), 1.);
        for _ in 0..15 {
            assert!(!dissolve.tick(0.05, false));
        }
        assert_eq!(dissolve.veil(), 0.);
        dissolve.request_return();
        let mut previous = 0.;
        for _ in 0..4 {
            assert!(!dissolve.tick(0.05, false));
            assert!(dissolve.veil() > previous);
            previous = dissolve.veil();
        }
        assert!(dissolve.tick(0., true));
        assert_eq!(dissolve.veil(), 1.);
        let mut still = Dissolve::new();
        assert!(!still.tick(f32::NAN, true));
        assert_eq!(still.veil(), 0.);
    }

    #[test]
    fn listening_actions_share_controls_and_preserve_choice_when_paused() {
        let mut config = GardenSettings::default();
        ListeningAction::Solo.apply(&mut config);
        assert!(config.playing && config.weather_only && config.nature);
        ListeningAction::Weather.apply(&mut config);
        assert_eq!(config.weather, crate::aeterna_audio::Weather::Rain);
        ListeningAction::Motion.apply(&mut config);
        ListeningAction::Playback.apply(&mut config);
        assert!(config.reduced_motion && !config.playing && config.weather_only);
        for _ in 0..16 {
            ListeningAction::Softer.apply(&mut config);
        }
        assert_eq!(config.volume(), 0.);
        for _ in 0..16 {
            ListeningAction::Louder.apply(&mut config);
        }
        assert_eq!(config.volume(), 1.);
    }

    #[test]
    fn still_scene_budget_and_dependencies_exclude_playback() {
        use crate::aeterna_audio::Weather;
        let size = vec2(1440., 900.);
        let mut config = GardenSettings {
            reduced_motion: true,
            ..Default::default()
        };
        assert!(allowed_color_bytes(1480, 940, true));
        assert!(!allowed_color_bytes(1920, 1080, true));
        assert!(allowed_color_bytes(1920, 1080, false));
        assert!(!allowed_color_bytes(u32::MAX, 2, true));
        let original = StillSceneKey::new(size, 1., config).unwrap();
        config.playing = true;
        config.cue = 2;
        config.weather = Weather::Rain;
        assert_eq!(StillSceneKey::new(size, 1., config), Some(original));
        config.nature = true;
        assert_ne!(StillSceneKey::new(size, 1., config), Some(original));
        assert_ne!(
            StillSceneKey::new(size + vec2(1., 0.), 1., config),
            Some(original)
        );
        assert!(StillSceneKey::new(size, 2., config).is_none());
        assert!(StillSceneKey::new(vec2(4200., 300.), 1., config).is_none());
        config.reduced_motion = false;
        assert!(StillSceneKey::new(size, 1., config).is_none());
    }

    #[test]
    fn listening_capture_checks_screen_coordinates_in_bottom_up_pixels() {
        let viewport = vec2(800., 600.);
        let (origin, size, line) = listening_layout(viewport);
        let mut screen = Image::gen_image_color(800, 600, BLACK);
        let mut put_mark = |fraction: f32, baseline: f32| {
            let x = (origin.x + size.x * fraction) as u32;
            let y = (origin.y + baseline - line * 0.55) as u32;
            for dx in 0..8 {
                for dy in 0..4 {
                    screen.set_pixel(x + dx, 599 - y - dy, SILVER);
                }
            }
        };
        put_mark(0.15, line * 2.);
        for row in 0..ListeningAction::ALL.len() {
            put_mark(0.15, listening_row(line, row));
            put_mark(0.82, listening_row(line, row));
        }
        assert_listening_capture(viewport, &screen);
    }

    #[test]
    fn listening_copy_is_covered_by_the_atlas_free_lettering() {
        let fallback = listening_glyph(b'?');
        let mut config = GardenSettings::default();
        for _ in 0..12 {
            for action in ListeningAction::ALL {
                let value = action.value(config);
                for byte in action.label().bytes().chain(value.bytes()) {
                    assert_ne!(listening_glyph(byte), fallback, "unsupported byte: {byte}");
                }
                action.apply(&mut config);
            }
        }
    }

    #[test]
    fn listening_panel_fits_a_short_narrow_viewport() {
        for viewport in [vec2(360., 320.), vec2(1028., 749.), vec2(2560., 1440.)] {
            let (origin, size, line) = listening_layout(viewport);
            assert!(origin.x > 0. && origin.y > 0.);
            assert!(origin.x + size.x < viewport.x && origin.y + size.y < viewport.y);
            assert!(line * (5.2 + 7. * 1.55 + 0.5) < size.y);
            assert!(line >= 15.);
        }
    }

    #[test]
    fn procedural_placement_is_deterministic_and_finite() {
        for i in 0..STAR_SAMPLES {
            assert!((0. ..1.).contains(&sample(i, 1)));
            assert_eq!(sample(i, 1), sample(i, 1));
        }
        assert_ne!(sample(2, 1), sample(2, 2));
    }
}

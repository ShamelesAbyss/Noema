//! Optional Frontier-only sound. No device is opened until the live M toggle.
//! The synthetic path cannot open a device, even if given the same input.
use crate::{
    aeterna_audio::Weather,
    audio::{NodeSoundKind, SoundEngine},
    frontier_preview::surface::{Sample, Surface, PITCH, SIZE},
};
use eidolith::{
    resonance_acoustics::{trace_acoustic_path, AcousticPath},
    worldforge::cosmogenesis::materials::CosmoMatter,
};
use noema_core::SonicGenome;

const PROBE_INTERVAL: f32 = 0.25;
const ACCENT_INTERVAL: f32 = 2.8;
const CURRENT_RADIUS: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Profile {
    pub(crate) cue: u8,
    pub(crate) texture: Weather,
    pub(crate) gain: f32,
    current: Option<(AcousticPath, f32)>,
}

fn sample_cell(surface: &Surface, x: i32, y: i32) -> Option<Sample> {
    surface.sample((x as f32 + 0.5) * PITCH, (y as f32 + 0.5) * PITCH)
}

fn material(sample: Sample) -> CosmoMatter {
    match sample.name {
        "river-lace" | "closed-basin" | "midnight-ocean" => CosmoMatter::Water,
        "bioluminescent-forest" => CosmoMatter::Timber,
        "crystal-field" => CosmoMatter::CrystalHost,
        "windward-ridge" => CosmoMatter::Stone,
        "thermal-vent" => CosmoMatter::Basalt,
        "dry-terrace" => CosmoMatter::Sand,
        // The remaining walkable surface is mostly acoustically open air.
        _ => CosmoMatter::Air,
    }
}

pub(crate) fn profile(surface: &Surface, at: [f32; 2]) -> Option<Profile> {
    let listener = surface.sample(at[0], at[1])?;
    let [lx, ly] = at.map(|coordinate| (coordinate / PITCH).floor() as i32);
    let (cue, texture, gain) = match listener.name {
        "river-lace" | "midnight-ocean" | "closed-basin" | "silver-shore" => {
            (1, Weather::Rain, 0.16)
        }
        "bioluminescent-forest" => (2, Weather::Garden, 0.12),
        "windward-ridge" | "dry-terrace" => (0, Weather::Wind, 0.10),
        "crystal-field" | "thermal-vent" => (2, Weather::Night, 0.13),
        _ => (0, Weather::Garden, 0.12),
    };

    // Nearest current is selected from the same directed nonzero flow used by
    // locomotion, not from a separately authored water mask or random patch.
    let mut source = None;
    let mut closest = i32::MAX;
    for dx in -CURRENT_RADIUS..=CURRENT_RADIUS {
        for dy in -CURRENT_RADIUS..=CURRENT_RADIUS {
            let distance = dx * dx + dy * dy;
            if distance > CURRENT_RADIUS * CURRENT_RADIUS || distance >= closest {
                continue;
            }
            let [sx, sy] = [lx + dx, ly + dy];
            let Some(cell) = sample_cell(surface, sx, sy) else {
                continue;
            };
            let flow = cell.flow[0].hypot(cell.flow[1]);
            if flow > 0.0 {
                source = Some((sx, sy, (flow / 44.).clamp(0.15, 1.)));
                closest = distance;
            }
        }
    }
    let current = source.map(|(sx, sy, strength)| {
        let acoustic = trace_acoustic_path(sx, sy, lx, ly, |x, y| {
            // Outer survey edge is open; the unavailable map does not become
            // a fictitious reflective barrier.
            if x < 0 || y < 0 || x as usize >= SIZE[0] || y as usize >= SIZE[1] {
                CosmoMatter::Air
            } else {
                sample_cell(surface, x, y).map_or(CosmoMatter::Air, material)
            }
        });
        (acoustic, strength)
    });
    let gain = gain * (1.0 - 0.20 * listener.shade.clamp(0., 1.));
    Some(Profile {
        cue,
        texture,
        gain,
        current,
    })
}

pub(crate) struct FrontierSound {
    engine: SoundEngine,
    may_open: bool,
    enabled: bool,
    seed: Option<u64>,
    cached: Option<Profile>,
    probe_in: f32,
    accent_in: f32,
}

impl FrontierSound {
    pub(crate) fn new(may_open: bool) -> Self {
        Self {
            engine: SoundEngine::disconnected(0., true),
            may_open,
            enabled: false,
            seed: None,
            cached: None,
            probe_in: 0.,
            accent_in: 0.7,
        }
    }

    fn toggle_with(&mut self, open: impl FnOnce() -> SoundEngine) {
        if !self.may_open {
            return;
        }
        if self.enabled {
            self.engine.close_frontier_output();
            self.engine = SoundEngine::disconnected(0., true);
        } else {
            self.engine = open();
        }
        self.enabled = !self.enabled;
        self.seed = None;
    }

    pub(crate) fn toggle(&mut self) {
        self.toggle_with(|| SoundEngine::new(0.52, false));
    }

    pub(crate) fn status_label(&self) -> &'static str {
        if !self.may_open {
            "Fixture silent"
        } else if !self.enabled {
            "M: Sound off"
        } else if self.engine.output_available() {
            "M: Sound on"
        } else {
            "M: Sound pending/unavailable"
        }
    }

    pub(crate) fn device_opened(&self) -> bool {
        self.engine.output_stream_open()
    }

    pub(crate) fn callbacks(&self) -> u32 {
        self.engine.output_probe().0
    }

    pub(crate) fn tick(
        &mut self,
        surface: &Surface,
        seed: u64,
        at: [f32; 2],
        sonic: &SonicGenome,
        dt: f32,
    ) {
        if !self.enabled {
            return;
        }
        if self.seed != Some(seed) {
            // A portal/app restart must not keep the previous world's cached bed.
            self.seed = Some(seed);
            self.cached = None;
            self.probe_in = 0.;
            self.accent_in = 0.7;
        }
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.06)
        } else {
            0.
        };
        self.probe_in -= dt;
        self.accent_in -= dt;
        if self.probe_in <= 0. {
            self.cached = profile(surface, at);
            self.probe_in = PROBE_INTERVAL;
        }
        self.engine.update_frontier_score(self.cached);
        self.engine.update_drone(sonic, 0.42, 0.67);
        if self.accent_in <= 0. {
            self.accent_in = ACCENT_INTERVAL;
            if let Some((acoustic, strength)) = self.cached.and_then(|p| p.current) {
                // The existing genetic instrument supplies the note; the
                // RESONANCE path supplies gain, cutoff, pan, and reflections.
                self.engine.play_spatial_waystone(
                    NodeSoundKind::MembraneTone,
                    sonic,
                    0,
                    acoustic.pan,
                    0.16 + 0.10 * strength,
                    Some(acoustic),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_fixture_cannot_open_native_audio() {
        let mut fixture = FrontierSound::new(false);
        assert_eq!(fixture.status_label(), "Fixture silent");
        fixture.toggle_with(|| panic!("fixture attempted to open a device"));
        assert!(!fixture.enabled);
        assert_eq!(fixture.callbacks(), 0);

        let mut live = FrontierSound::new(true);
        assert_eq!(live.status_label(), "M: Sound off");
        assert_eq!(live.callbacks(), 0);
        live.toggle_with(|| SoundEngine::disconnected(0., true));
        assert!(live.enabled);
        assert_eq!(live.status_label(), "M: Sound pending/unavailable");
        live.toggle_with(|| panic!("disabling attempted to open a device"));
        assert_eq!(live.status_label(), "M: Sound off");
        assert_eq!(live.callbacks(), 0);
    }

    #[test]
    fn actual_fixture_hydraulics_drive_seeded_frontier_sound() {
        let surface = Surface::new(41);
        let (upstream, downstream) = surface.fixture_route().unwrap();
        assert_ne!(
            surface.sample(upstream[0], upstream[1]).unwrap().flow,
            [0.; 2]
        );
        let wet = profile(&surface, upstream).unwrap();
        let near = profile(&surface, downstream).unwrap();
        let far = profile(&surface, [PITCH / 2., PITCH / 2.]).unwrap();
        assert_eq!(wet.texture, Weather::Rain);
        assert_eq!(wet.current.unwrap().0.distance, 0.);
        assert!(near.current.is_some());
        assert!(far.current.is_none());
        assert_eq!(Some(wet), profile(&Surface::new(41), upstream));
        assert!(profile(&surface, [f32::NAN, 2.]).is_none());
    }
}

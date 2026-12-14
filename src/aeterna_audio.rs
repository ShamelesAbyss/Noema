//! Original, procedural Aeterna score. No recording, samples, plugins, or I/O.
//! All voices and filters fit in fixed-size state; oscillator coefficients are
//! calculated only at note onset. Schedules are counted in audio frames.

mod weather;
pub(crate) use weather::Weather;

const VOICE_COUNT: usize = 12;
const CUE_COUNT: usize = 3;
const BED_CAP: f32 = 0.26;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Controls {
    pub active: bool,
    pub underlay: bool,
    pub cue: u8,
    pub nature: bool,
    pub weather: Weather,
    pub nature_only: bool,
    pub gain: f32,
}

#[derive(Clone, Copy, Default)]
struct Oscillator {
    sin: f32,
    cos: f32,
    ds: f32,
    dc: f32,
}

impl Oscillator {
    fn new(hz: f32, sample_rate: f32) -> Self {
        let (ds, dc) = (std::f32::consts::TAU * hz / sample_rate).sin_cos();
        Self {
            sin: 0.0,
            cos: 1.0,
            ds,
            dc,
        }
    }

    fn next(&mut self) -> f32 {
        (self.sin, self.cos) = (
            self.sin * self.dc + self.cos * self.ds,
            self.cos * self.dc - self.sin * self.ds,
        );
        self.sin
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    harmonics: [Oscillator; 3],
    fundamental: f32,
    tail: f32,
    attack: f32,
    attack_step: f32,
    body_decay: f32,
    bright_decay: f32,
    l: f32,
    r: f32,
}

impl Voice {
    fn new(midi: u8, rate: f32, cue: usize, accent: f32, pan: f32) -> Self {
        let hz = 440.0 * 2_f32.powf((f32::from(midi) - 69.0) / 12.0);
        let (attack, decay, bright, ratios) = match cue {
            // Slightly stretched partials and a quickly fading hammer overtone.
            0 => (0.013, 1.45, 0.32, [1.0, 2.003, 3.013]),
            // Slow constellation swells, no sharp attack.
            1 => (0.72, 4.1, 2.9, [1.0, 2.002, 1.501]),
            _ => (0.06, 1.90, 0.55, [1.0, 2.006, 2.997]),
        };
        let (r, l) = ((pan + 1.0) * std::f32::consts::FRAC_PI_4).sin_cos();
        Self {
            harmonics: ratios.map(|r| Oscillator::new(hz * r, rate)),
            fundamental: accent,
            tail: accent,
            attack: 0.0,
            attack_step: 1.0 / (attack * rate),
            body_decay: (-1.0 / (decay * rate)).exp(),
            bright_decay: (-1.0 / (bright * rate)).exp(),
            l,
            r,
        }
    }

    fn sample(&mut self) -> (f32, f32) {
        if self.fundamental < 0.00005 {
            return (0.0, 0.0);
        }
        self.attack = (self.attack + self.attack_step).min(1.0);
        self.fundamental *= self.body_decay;
        self.tail *= self.bright_decay;
        let [a, b, c] = &mut self.harmonics;
        let tone = (a.next() * self.fundamental + (0.30 * b.next() + 0.12 * c.next()) * self.tail)
            * self.attack;
        (tone * self.l, tone * self.r)
    }
}

// Four harmonies per cue; the last phrase releases back into the opening. Each
// cue is an original arrangement with independently clocked pulse and space.
const CHORDS: [[[u8; 5]; 4]; CUE_COUNT] = [
    [
        [45, 52, 57, 60, 64],
        [41, 48, 53, 57, 64],
        [48, 55, 60, 64, 67],
        [43, 50, 55, 59, 62],
    ],
    [
        [38, 45, 50, 53, 57],
        [46, 53, 58, 62, 65],
        [41, 48, 53, 57, 60],
        [43, 50, 55, 57, 62],
    ],
    [
        [48, 55, 60, 64, 67],
        [45, 52, 57, 60, 64],
        [41, 48, 53, 57, 60],
        [43, 50, 55, 59, 62],
    ],
];
const PATTERNS: [[Option<usize>; 8]; CUE_COUNT] = [
    [
        Some(0),
        Some(2),
        Some(4),
        None,
        Some(1),
        Some(3),
        Some(2),
        None,
    ],
    [Some(0), None, Some(4), None, Some(2), None, Some(3), None],
    [
        Some(0),
        None,
        Some(2),
        Some(3),
        None,
        Some(4),
        Some(1),
        None,
    ],
];

struct Cue {
    voices: [Voice; VOICE_COUNT],
    frame: u32,
    step_frames: u32,
    step: usize,
    next_voice: usize,
}

impl Cue {
    fn new(rate: f32, index: usize) -> Self {
        Self {
            voices: [Voice::default(); VOICE_COUNT],
            frame: 0,
            step_frames: (rate * [0.66, 1.04, 0.78][index]) as u32,
            step: 0,
            next_voice: 0,
        }
    }

    fn sample(&mut self, rate: f32, index: usize) -> (f32, f32) {
        if self.frame == 0 {
            let phrase = self.step / 8;
            let pulse = self.step % 8;
            if let Some(tone) = PATTERNS[index][pulse] {
                let midi = CHORDS[index][phrase][tone];
                let (gain, pan) = if tone == 0 {
                    (0.064, -0.17)
                } else {
                    (0.043, [-0.45, 0.1, 0.36, -0.05][self.step % 4])
                };
                self.voices[self.next_voice] = Voice::new(midi, rate, index, gain, pan);
                self.next_voice = (self.next_voice + 1) % self.voices.len();
            }
            self.step = (self.step + 1) % 32;
        }
        self.frame += 1;
        if self.frame == self.step_frames {
            self.frame = 0;
        }
        self.voices.iter_mut().fold((0.0, 0.0), |(l, r), voice| {
            let (vl, vr) = voice.sample();
            (l + vl, r + vr)
        })
    }
}

pub(crate) struct Soundscape {
    rate: f32,
    cues: [Cue; CUE_COUNT],
    weights: [f32; CUE_COUNT],
    nature_weight: f32,
    weather_weights: [f32; 3],
    textures: [weather::Texture; 3],
    blend: f32,
    duck: f32,
    // Independent channels of slow filtered noise simulate wind, water and
    // sparse rain without streaming assets or resembling a voice.
    filters: [f32; 4],
    random: u32,
    breeze: Oscillator,
    mix_rate: f32,
}

impl Soundscape {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = rate.max(1000) as f32;
        Self {
            rate,
            cues: std::array::from_fn(|i| Cue::new(rate, i)),
            weights: [0.0; CUE_COUNT],
            nature_weight: 0.0,
            weather_weights: [0.; 3],
            textures: std::array::from_fn(|i| weather::Texture::new(rate, i)),
            blend: 0.0,
            duck: 0.0,
            filters: [0.0; 4],
            random: 0xa91e_7e12,
            breeze: Oscillator::new(0.08, rate),
            mix_rate: 1.0 - (-1.0 / (0.36 * rate)).exp(),
        }
    }

    fn noise(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / (u32::MAX as f32) * 2.0 - 1.0
    }

    pub(crate) fn next(&mut self, control: Controls) -> (f32, f32, f32) {
        const DEAD: f32 = 0.00004;
        let target = if control.active { 1.0 } else { 0.0 };
        let gain = if control.gain.is_finite() {
            control.gain.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.blend += (target - self.blend) * self.mix_rate;
        let duck_target = if control.underlay { 0. } else { target };
        self.duck += (duck_target - self.duck) * self.mix_rate;
        if !control.active && self.blend < DEAD && self.duck < DEAD {
            return (0.0, 0.0, 0.0);
        }
        let cue = usize::from(control.cue).min(CUE_COUNT - 1);
        let mut l = 0.0;
        let mut r = 0.0;
        for (i, instrument) in self.cues.iter_mut().enumerate() {
            let target = if control.active && !control.nature_only && cue == i {
                gain
            } else {
                0.0
            };
            self.weights[i] += (target - self.weights[i]) * self.mix_rate;
            if self.weights[i] > DEAD {
                let (sl, sr) = instrument.sample(self.rate, i);
                l += sl * self.weights[i];
                r += sr * self.weights[i];
            }
        }
        let texture = control.weather as usize;
        let nature_target = if control.active && control.nature && texture == 0 {
            gain
        } else {
            0.0
        };
        self.nature_weight += (nature_target - self.nature_weight) * self.mix_rate;
        if self.nature_weight > DEAD {
            let drift = 0.50 + 0.50 * self.breeze.next();
            for i in 0..2 {
                let noise = self.noise();
                self.filters[i] += 0.004 * (noise - self.filters[i]);
                self.filters[i + 2] += 0.075 * (noise - self.filters[i + 2]);
            }
            l += (self.filters[0] * (0.08 + 0.11 * drift) + self.filters[2] * 0.025)
                * self.nature_weight;
            r += (self.filters[1] * (0.08 + 0.11 * drift) + self.filters[3] * 0.025)
                * self.nature_weight;
        }
        for (i, layer) in self.textures.iter_mut().enumerate() {
            let target = if control.active && control.nature && texture == i + 1 {
                gain
            } else {
                0.0
            };
            let weight = &mut self.weather_weights[i];
            *weight += (target - *weight) * self.mix_rate;
            if *weight > DEAD {
                let [left, right] = layer.sample(i);
                l += left * *weight;
                r += right * *weight;
            }
        }
        (
            l.clamp(-BED_CAP, BED_CAP),
            r.clamp(-BED_CAP, BED_CAP),
            // A continuous mapping reaches exact unity before the f32
            // smoother plateaus, so outside voices truly fall silent.
            (self.duck / 0.999).min(1.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter(cue: u8, nature: bool) -> Controls {
        Controls {
            active: true,
            underlay: false,
            cue,
            nature,
            weather: Weather::Garden,
            nature_only: false,
            gain: 0.75,
        }
    }

    #[test]
    fn weather_only_does_not_render_any_musical_cue() {
        let mut first = Soundscape::new(44_100);
        let mut second = Soundscape::new(44_100);
        let mut activity = 0.0_f32;
        for _ in 0..44_100 {
            let controls = Controls {
                weather: Weather::Rain,
                nature_only: true,
                ..enter(0, true)
            };
            let a = first.next(controls);
            let b = second.next(Controls { cue: 2, ..controls });
            assert_eq!(a, b);
            activity = activity.max(a.0.abs()).max(a.1.abs());
        }
        assert!(activity > 0.001);
    }

    #[test]
    fn weather_switching_keeps_bounded_stereo_and_identical_duck() {
        let mut wet = Soundscape::new(22_050);
        let mut dry = Soundscape::new(22_050);
        for weather in Weather::ALL {
            let mut contrast = 0.0_f32;
            let mut delta = 0.0_f32;
            let mut prev = (0., 0.);
            for frame in 0..44_100 {
                let (wl, wr, wd) = wet.next(Controls {
                    weather,
                    ..enter(2, true)
                });
                let (dl, dr, dd) = dry.next(Controls {
                    weather,
                    ..enter(2, false)
                });
                assert_eq!(wd, dd);
                assert!(wl.abs() <= BED_CAP && wr.abs() <= BED_CAP);
                contrast += (wl - dl).abs() + (wr - dr).abs();
                if frame > 0 {
                    delta = delta.max((wl - prev.0).abs()).max((wr - prev.1).abs());
                }
                prev = (wl, wr);
            }
            assert!(
                contrast > 5. && delta < 0.1,
                "{weather:?}: {contrast}, {delta}"
            );
        }
    }

    #[test]
    fn world_underlay_never_ducks_creature_track() {
        let mut score = Soundscape::new(44_100);
        let mut heard = false;
        for _ in 0..(44_100 * 3) {
            let (l, r, reduction) = score.next(Controls {
                underlay: true,
                gain: 0.12,
                ..enter(2, true)
            });
            assert_eq!(reduction, 0.);
            heard |= l.abs().max(r.abs()) > 0.001;
        }
        assert!(heard);
    }

    #[test]
    fn stereo_soundscapes_are_reproducible_distinct_and_bounded() {
        let hash = |cue, nature| {
            let mut s = Soundscape::new(44_100);
            let mut has_sound = false;
            let mut distinct = false;
            let mut digest = 0_u64;
            for _ in 0..132_300 {
                let (l, r, _) = s.next(enter(cue, nature));
                assert!(l.is_finite() && r.is_finite() && l.abs() <= BED_CAP && r.abs() <= BED_CAP);
                has_sound |= l.abs() > 0.01;
                distinct |= (l - r).abs() > 0.001;
                digest =
                    digest.rotate_left(5) ^ u64::from(l.to_bits()) ^ (u64::from(r.to_bits()) << 32);
            }
            assert!(has_sound && distinct);
            digest
        };
        assert_eq!(hash(0, false), hash(0, false));
        assert_ne!(hash(0, false), hash(0, true));
        assert_ne!(hash(0, false), hash(1, false));
        assert_ne!(hash(1, false), hash(2, false));
    }

    #[test]
    fn switching_cue_and_exiting_crossfade_without_a_hard_cut() {
        let mut s = Soundscape::new(44_100);
        assert_eq!(s.next(Controls::default()), (0.0, 0.0, 0.0));
        let mut previous = (0.0, 0.0, 0.0);
        for (control, duration) in [
            (enter(0, true), 88_200),
            (enter(1, false), 88_200),
            (Controls::default(), 260_000),
        ] {
            for _ in 0..duration {
                let sample = s.next(control);
                assert!((sample.0 - previous.0).abs() < 0.018);
                assert!((sample.1 - previous.1).abs() < 0.018);
                assert!((sample.2 - previous.2).abs() < 0.0001);
                previous = sample;
            }
        }
        assert_eq!(previous, (0.0, 0.0, 0.0));
    }

    #[test]
    fn invalid_gain_never_generates_an_audible_bed() {
        let mut s = Soundscape::new(44_100);
        for _ in 0..44_100 {
            let (l, r, _) = s.next(Controls {
                gain: f32::NAN,
                ..enter(u8::MAX, true)
            });
            assert_eq!((l, r), (0.0, 0.0));
        }
    }
}

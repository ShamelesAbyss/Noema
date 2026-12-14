//! Quiet, fixed-state procedural weather. No samples and no allocations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Weather {
    #[default]
    Garden,
    Rain,
    Wind,
    Night,
}

impl Weather {
    pub(crate) const ALL: [Self; 4] = [Self::Garden, Self::Rain, Self::Wind, Self::Night];

    pub(crate) fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Garden => "Garden",
            Self::Rain => "Rain",
            Self::Wind => "Wind",
            Self::Night => "Night",
        }
    }
}

pub(super) struct Texture {
    rng: u32,
    rate: f32,
    drifting: super::Oscillator,
    resonator: super::Oscillator,
    slow: [f32; 2],
    fast: [f32; 2],
    time: u32,
    cycle: u32,
    pulse: u32,
}

impl Texture {
    pub(super) fn new(rate: f32, mode: usize) -> Self {
        Self {
            rng: 0x4b3f_0a21 ^ (mode as u32 * 1_027),
            rate,
            drifting: super::Oscillator::new(0.14, rate),
            resonator: super::Oscillator::new(1220., rate),
            slow: [0.; 2],
            fast: [0.; 2],
            time: 0,
            cycle: (2.7 * rate) as u32,
            pulse: (0.13 * rate) as u32,
        }
    }

    fn noise(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f32 / (u32::MAX as f32) * 2. - 1.
    }

    pub(super) fn sample(&mut self, mode: usize) -> [f32; 2] {
        let gust = (0.5 + 0.5 * self.drifting.next()).clamp(0., 1.);
        let mut out = [0.; 2];
        for (channel, sample) in out.iter_mut().enumerate() {
            let noise = self.noise();
            self.slow[channel] += 0.005 * (noise - self.slow[channel]);
            self.fast[channel] += 0.12 * (noise - self.fast[channel]);
            *sample = match mode {
                // Broadband, short-tailed rain with softer far-field droplets.
                0 => {
                    0.13 * (self.fast[channel] - self.slow[channel])
                        + 0.05 * self.slow[channel]
                        + if noise > 0.995 { 0.012 } else { 0. }
                }
                // Slow stereo gusts. Low-pass the same deterministic noise instead
                // of making a near-periodic note that might suggest a voice.
                1 => (0.14 + 0.23 * gust * gust) * self.slow[channel],
                // Quiet, non-vocal pulses above a still air bed.
                _ => 0.055 * self.slow[channel],
            };
        }
        if mode == 2 {
            let pos = self.time;
            if pos < self.pulse {
                let t = pos as f32 / self.pulse.max(1) as f32;
                let attack = (t * 12.).min(1.);
                let envelope = attack * (1. - t).powi(3);
                let pulse = 0.029 * envelope * self.resonator.next();
                let pan = if self.cycle & 1 == 0 { 0.72 } else { 0.28 };
                out[0] += pulse * pan;
                out[1] += pulse * (1. - pan);
            }
            self.time += 1;
            if self.time >= self.cycle {
                self.time = 0;
                let drift = self.noise().abs();
                self.cycle = ((2.7 + 1.5 * drift) * self.rate) as u32;
                self.resonator = super::Oscillator::new(950. + 445. * drift, self.rate);
            }
        }
        out
    }
}

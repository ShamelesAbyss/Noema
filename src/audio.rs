use crate::aeterna_audio::{Controls as AeternaControls, Soundscape};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample, Stream, StreamConfig};
use eidolith::resonance_acoustics::AcousticPath;
use noema_core::aetherium::echo::Strike;
use noema_core::{Genome, SonicGenome, TimbreFamily};
use rodio::Source;
use std::cell::Cell;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub enum NodeSoundKind {
    SpineChamber,
    LegJoint,
    TentacleBead,
    OcularCore,
    Footstep,
    LaserBeam,
    WordShatter,
    ArcZap,
    ResonantKey,
    DigitalTick,
    MembraneTone,
}

#[derive(Clone, Copy, Debug)]
enum AudioEvent {
    TriggerVoice {
        freq: f32,
        freq_end: f32,
        pan: f32,
        amplitude: f32,
        decay_sec: f32,
        fm_index: f32,
        fm_ratio: f32,
        noise_mix: f32,
    },
    Duet([VoiceSignal; 2]),
    Cathedral([Option<VoiceSignal>; 4]),
    SpatialWaystone([Option<VoiceSignal>; 3], f32),
    #[cfg(any(target_os = "android", test))]
    SpatialDuet([([Option<VoiceSignal>; 3], f32); 2]),
    ToneExchange([VoiceSignal; 3], Option<[VoiceSignal; 3]>),
    SetDroneMood {
        root_freq: f32,
        fm_ratio: f32,
        shimmer: f32,
        warmth: f32,
        muted: bool,
        master_volume: f32,
        aeterna: AeternaControls,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct VoiceSignal {
    freq: f32,
    freq_end: f32,
    pan: f32,
    amplitude: f32,
    decay_sec: f32,
    fm_index: f32,
    fm_ratio: f32,
    noise_mix: f32,
    delay_ms: u16,
}

// Calibrated mobile-only makeup gain, ahead of the existing soft limiter
// and application master. Desktop sound and offline captures retain unity.
#[cfg(any(target_os = "android", test))]
const ANDROID_LIVE_GAIN: f32 = 2.75;

fn limited_channel(input: f32, gain: f32, master: f32) -> f32 {
    ((input * gain).tanh() * 0.85 * master).clamp(-0.85, 0.85)
}

const MAX_QUEUED_VOICES: usize = 64;
const VOICE_EVENTS_PER_FRAME: usize = 8;
const PROTECTED_TURN_LIMIT: usize = 18;

fn finite_clamp(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

const SCALES: [[f32; 8]; 12] = [
    [
        1.0,
        9.0 / 8.0,
        5.0 / 4.0,
        45.0 / 32.0,
        3.0 / 2.0,
        5.0 / 3.0,
        15.0 / 8.0,
        2.0,
    ],
    [
        1.0,
        9.0 / 8.0,
        6.0 / 5.0,
        3.0 / 2.0,
        8.0 / 5.0,
        2.0,
        9.0 / 4.0,
        12.0 / 5.0,
    ],
    [
        1.0,
        16.0 / 15.0,
        5.0 / 4.0,
        4.0 / 3.0,
        3.0 / 2.0,
        8.0 / 5.0,
        9.0 / 5.0,
        2.0,
    ],
    [
        1.0,
        9.0 / 8.0,
        5.0 / 4.0,
        45.0 / 32.0,
        8.0 / 5.0,
        9.0 / 5.0,
        2.0,
        9.0 / 4.0,
    ],
    [
        1.0,
        27.0 / 25.0,
        9.0 / 7.0,
        7.0 / 5.0,
        5.0 / 3.0,
        9.0 / 5.0,
        15.0 / 7.0,
        3.0,
    ],
    [
        1.0,
        5.0 / 4.0,
        3.0 / 2.0,
        7.0 / 4.0,
        2.0,
        9.0 / 4.0,
        5.0 / 2.0,
        11.0 / 4.0,
    ],
    [
        1.0,
        6.0 / 5.0,
        4.0 / 3.0,
        3.0 / 2.0,
        9.0 / 5.0,
        2.0,
        12.0 / 5.0,
        8.0 / 3.0,
    ],
    [
        1.0,
        16.0 / 15.0,
        6.0 / 5.0,
        45.0 / 32.0,
        3.0 / 2.0,
        8.0 / 5.0,
        9.0 / 5.0,
        2.0,
    ],
    [
        1.0,
        8.0 / 7.0,
        4.0 / 3.0,
        14.0 / 9.0,
        16.0 / 9.0,
        2.0,
        16.0 / 7.0,
        8.0 / 3.0,
    ],
    [
        1.0,
        9.0 / 8.0,
        4.0 / 3.0,
        3.0 / 2.0,
        27.0 / 16.0,
        2.0,
        9.0 / 4.0,
        8.0 / 3.0,
    ],
    [
        1.0,
        11.0 / 10.0,
        5.0 / 4.0,
        11.0 / 8.0,
        3.0 / 2.0,
        13.0 / 8.0,
        15.0 / 8.0,
        2.0,
    ],
    [
        1.0,
        7.0 / 6.0,
        4.0 / 3.0,
        3.0 / 2.0,
        7.0 / 4.0,
        2.0,
        7.0 / 3.0,
        3.0,
    ],
];

// Quarter-note-like gait cells are voiced by actual limb contacts, not by a timer.
const GAIT_CELLS: [[usize; 4]; 6] = [
    [0, 2, 4, 2],
    [0, 0, 3, 1],
    [0, 4, 6, 4],
    [0, 3, 1, 5],
    [0, 1, 0, 4],
    [0, 5, 3, 2],
];

fn gait_voice(sonic: &SonicGenome, joint: usize, pan: f32, intensity: f32) -> AudioEvent {
    let (instrument, decay, index) = match sonic.timbre {
        TimbreFamily::GlassBell => (0, 0.36, 0.64),
        TimbreFamily::ChitinPercussion => (1, 0.20, 1.45),
        TimbreFamily::HarmonicPad => (2, 0.50, 0.48),
        TimbreFamily::CrystallinePluck => (3, 0.24, 1.10),
        TimbreFamily::SubResonator => (4, 0.38, 0.52),
        TimbreFamily::WindFilament => (5, 0.45, 0.82),
    };
    let scale = &SCALES[usize::from(sonic.scale_id) % SCALES.len()];
    let degree = GAIT_CELLS[instrument][joint % 4];
    let freq = finite_clamp(sonic.root_freq, 65.0, 440.0, 146.83) * scale[degree];
    let velocity = finite_clamp(intensity, 0.15, 1.5, 0.45);
    let density = finite_clamp(sonic.rhythm_density, 0.0, 1.0, 0.5);
    AudioEvent::TriggerVoice {
        freq,
        freq_end: freq,
        pan,
        amplitude: (0.014 + density * 0.009) * velocity,
        decay_sec: decay * (1.10 - 0.30 * density),
        fm_index: index * finite_clamp(sonic.fm_brightness, 0.0, 3.0, 1.0),
        fm_ratio: finite_clamp(sonic.fm_ratio, 0.5, 4.0, 1.5),
        noise_mix: 0.015,
    }
}

/// Each voice keeps its own inherited scale. Choose the pair nearest a
/// low-complexity interval, trading off against a small preferred-degree bias.
fn encounter_voices(a: (&Genome, f32), b: (&Genome, f32), closeness: f32) -> [VoiceSignal; 2] {
    let [leader, answer] = if a.0.seed <= b.0.seed { [a, b] } else { [b, a] };
    let seed = leader.0.seed.rotate_left(19) ^ answer.0.seed.rotate_right(11);
    let tune = |g: &Genome| {
        let sonic = &g.sonic;
        let root = finite_clamp(sonic.root_freq, 65.0, 440.0, 146.83);
        SCALES[usize::from(sonic.scale_id) % SCALES.len()].map(|degree| root * degree)
    };
    let low = tune(leader.0);
    let high = tune(answer.0);
    let target = [5.0_f32 / 4.0, 4.0 / 3.0, 3.0 / 2.0, 5.0 / 3.0][(seed & 3) as usize];
    let preferred = ((seed >> 2) & 7) as usize;
    let mut best = (f32::INFINITY, low[0], high[0]);
    for (i, left) in low.into_iter().enumerate() {
        for right in high {
            let mut ratio = right.max(left) / right.min(left);
            // Compare pitch class without retuning either participant's actual notes.
            while ratio >= 2.0 {
                ratio *= 0.5;
            }
            let distance = (ratio / target).log2().abs();
            let cost = distance + preferred.abs_diff(i) as f32 * 0.012;
            if cost < best.0 {
                best = (cost, left, right);
            }
        }
    }
    let near = finite_clamp(closeness, 0.0, 1.0, 0.0);
    let make = |(g, pan): (&Genome, f32), freq, delay_ms| {
        let sonic = &g.sonic;
        let (length, color, noise): (f32, f32, f32) = match sonic.timbre {
            TimbreFamily::GlassBell => (1.02, 0.72, 0.010),
            TimbreFamily::ChitinPercussion => (0.37, 1.30, 0.065),
            TimbreFamily::HarmonicPad => (1.35, 0.45, 0.015),
            TimbreFamily::CrystallinePluck => (0.62, 0.94, 0.025),
            TimbreFamily::SubResonator => (1.18, 0.54, 0.013),
            TimbreFamily::WindFilament => (1.26, 0.61, 0.056),
        };
        VoiceSignal {
            freq,
            freq_end: freq,
            pan: finite_clamp(pan, -0.90, 0.90, 0.0),
            amplitude: 0.042 + 0.028 * near,
            decay_sec: length,
            fm_index: color * finite_clamp(sonic.fm_brightness, 0.1, 3.0, 1.0),
            fm_ratio: finite_clamp(sonic.fm_ratio, 0.5, 4.0, 1.5),
            noise_mix: noise,
            delay_ms,
        }
    };
    let density = finite_clamp(answer.0.sonic.rhythm_density, 0.0, 1.0, 0.5);
    let delay = (205.0 - 85.0 * density - 35.0 * near) as u16;
    [make(leader, best.1, 0), make(answer, best.2, delay)]
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    protected_turn: bool,
    delay_frames: u32,
    phase: f32,
    mod_phase: f32,
    freq_start: f32,
    freq_end: f32,
    pan: f32,
    amp: f32,
    env: f32,
    attack_inc: f32,
    decay_mul: f32,
    attacking: bool,
    fm_index: f32,
    fm_ratio: f32,
    noise_mix: f32,
    rng_state: u32,
    lowpass_alpha: f32,
    lowpass_sample: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            protected_turn: false,
            delay_frames: 0,
            phase: 0.0,
            mod_phase: 0.0,
            freq_start: 220.0,
            freq_end: 220.0,
            pan: 0.0,
            amp: 0.0,
            env: 0.0,
            attack_inc: 0.02,
            decay_mul: 0.999,
            attacking: false,
            fm_index: 0.5,
            fm_ratio: 2.0,
            noise_mix: 0.0,
            rng_state: 0x9E37_79B9,
            lowpass_alpha: 1.0,
            lowpass_sample: 0.0,
        }
    }
}

impl Voice {
    fn start(&mut self, rate: u32, signal: VoiceSignal) {
        let sr = rate as f32;
        self.active = true;
        self.protected_turn = false;
        self.lowpass_alpha = 1.0;
        self.lowpass_sample = 0.0;
        // Longest legitimate turn = 368 ms call + 225 ms pause + 368 ms reply.
        // Bound scheduling without collapsing separate notes in a slow answer.
        self.delay_frames = rate.saturating_mul(u32::from(signal.delay_ms.min(1000))) / 1000;
        self.phase = 0.0;
        self.mod_phase = 0.0;
        self.freq_start = finite_clamp(signal.freq, 38.0, 5200.0, 220.0);
        self.freq_end = finite_clamp(signal.freq_end, 32.0, 5200.0, self.freq_start);
        self.pan = finite_clamp(signal.pan, -0.95, 0.95, 0.0);
        self.amp = finite_clamp(signal.amplitude, 0.0, 0.28, 0.0);
        self.env = 0.001;
        self.attacking = true;
        self.attack_inc = 1.0 / (0.0025 * sr);
        self.decay_mul =
            0.001_f32.powf(1.0 / (finite_clamp(signal.decay_sec, 0.025, 2.0, 0.2) * sr).max(60.0));
        self.fm_index = finite_clamp(signal.fm_index, 0.0, 7.0, 0.0);
        self.fm_ratio = finite_clamp(signal.fm_ratio, 0.25, 11.0, 1.0);
        self.noise_mix = finite_clamp(signal.noise_mix, 0.0, 0.92, 0.0);
        self.rng_state = self
            .rng_state
            .wrapping_add((signal.freq as u32).wrapping_mul(7919));
    }
}

struct TactileSynthSource {
    rx: Receiver<AudioEvent>,
    mood_rx: Receiver<AudioEvent>,
    sample_rate: u32,
    voices: [Voice; 48],
    next_voice: usize,
    drone_phase_a: f32,
    drone_phase_b: f32,
    drone_lfo: f32,
    drone_root: f32,
    drone_ratio: f32,
    drone_shimmer: f32,
    drone_warmth: f32,
    muted: bool,
    master_volume: f32,
    live_gain: f32,
    isolated: bool,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_idx_l: usize,
    delay_idx_r: usize,
    pending_right_sample: Option<f32>,
    aeterna: Soundscape,
    aeterna_controls: AeternaControls,
    aeterna_meter: Option<Arc<AtomicU32>>,
    meter_frames: u16,
    meter_peak: f32,
}

impl TactileSynthSource {
    fn new(
        rx: Receiver<AudioEvent>,
        mood_rx: Receiver<AudioEvent>,
        muted: bool,
        master_volume: f32,
    ) -> Self {
        Self {
            rx,
            mood_rx,
            sample_rate: 44100,
            voices: [Voice::default(); 48],
            next_voice: 0,
            drone_phase_a: 0.0,
            drone_phase_b: 0.0,
            drone_lfo: 0.0,
            drone_root: 73.42,
            drone_ratio: 1.5,
            drone_shimmer: 0.25,
            drone_warmth: 0.4,
            muted,
            master_volume: finite_clamp(master_volume, 0.0, 1.0, 0.0),
            live_gain: 1.0,
            isolated: false,
            delay_l: vec![0.0; 14112],
            delay_r: vec![0.0; 19845],
            delay_idx_l: 0,
            delay_idx_r: 0,
            pending_right_sample: None,
            aeterna: Soundscape::new(44_100),
            aeterna_controls: AeternaControls::default(),
            aeterna_meter: None,
            meter_frames: 0,
            meter_peak: 0.0,
        }
    }

    fn start_transient(&mut self, signal: VoiceSignal) {
        self.start_filtered_transient(signal, 1.0);
    }

    fn start_filtered_transient(&mut self, signal: VoiceSignal, brightness: f32) {
        if let Some(i) = (0..self.voices.len())
            .map(|offset| (self.next_voice + offset) % self.voices.len())
            .find(|&i| !self.voices[i].active || !self.voices[i].protected_turn)
        {
            self.voices[i].start(self.sample_rate, signal);
            if brightness < 1.0 {
                // Translate the dimensionless RESONANCE brightness into a
                // sample-rate-independent one-pole cutoff for this voice only.
                let cutoff_hz = 350.0 + 7_650.0 * brightness * brightness;
                self.voices[i].lowpass_alpha =
                    1.0 - (-std::f32::consts::TAU * cutoff_hz / self.sample_rate as f32).exp();
            }
            self.next_voice = (i + 1) % self.voices.len();
        }
    }

    fn start_exchange(&mut self, call: [VoiceSignal; 3], reply: Option<[VoiceSignal; 3]>) {
        let count = if reply.is_some() { 6 } else { 3 };
        let reserved = self
            .voices
            .iter()
            .filter(|v| v.active && v.protected_turn)
            .count();
        if reserved + count > PROTECTED_TURN_LIMIT {
            return;
        }
        let mut chosen = [0; 6];
        let mut len = 0;
        // Reserve the entire turn before starting any note. Prefer silent
        // slots; evict incidental transients only when needed.
        for idle in [true, false] {
            for offset in 0..self.voices.len() {
                if len == count {
                    break;
                }
                let i = (self.next_voice + offset) % self.voices.len();
                let v = &self.voices[i];
                if (idle && !v.active) || (!idle && v.active && !v.protected_turn) {
                    chosen[len] = i;
                    len += 1;
                }
            }
        }
        if len != count {
            return;
        }
        for (index, signal) in chosen
            .into_iter()
            .zip(call.into_iter().chain(reply.into_iter().flatten()))
        {
            self.voices[index].start(self.sample_rate, signal);
            self.voices[index].protected_turn = true;
            self.next_voice = (index + 1) % self.voices.len();
        }
    }

    fn process_events(&mut self) {
        // The one-slot mood queue is independent of the bounded note queue.
        if let Ok(event) = self.mood_rx.try_recv() {
            self.process_event(event);
        }
        for _ in 0..VOICE_EVENTS_PER_FRAME {
            let Ok(event) = self.rx.try_recv() else { break };
            self.process_event(event);
        }
    }

    fn process_event(&mut self, evt: AudioEvent) {
        match evt {
            AudioEvent::TriggerVoice {
                freq,
                freq_end,
                pan,
                amplitude,
                decay_sec,
                fm_index,
                fm_ratio,
                noise_mix,
            } => {
                self.start_transient(VoiceSignal {
                    freq,
                    freq_end,
                    pan,
                    amplitude,
                    decay_sec,
                    fm_index,
                    fm_ratio,
                    noise_mix,
                    delay_ms: 0,
                });
            }
            AudioEvent::Duet(voices) => {
                for signal in voices {
                    self.start_transient(signal);
                }
            }
            AudioEvent::Cathedral(voices) => {
                for signal in voices.into_iter().flatten() {
                    self.start_transient(signal);
                }
            }
            AudioEvent::SpatialWaystone(voices, brightness) => {
                for signal in voices.into_iter().flatten() {
                    self.start_filtered_transient(signal, brightness);
                }
            }
            #[cfg(any(target_os = "android", test))]
            AudioEvent::SpatialDuet(parts) => {
                for (voices, brightness) in parts {
                    for signal in voices.into_iter().flatten() {
                        self.start_filtered_transient(signal, brightness);
                    }
                }
            }
            AudioEvent::ToneExchange(call, reply) => self.start_exchange(call, reply),
            AudioEvent::SetDroneMood {
                root_freq,
                fm_ratio,
                shimmer,
                warmth,
                muted,
                master_volume,
                aeterna,
            } => {
                self.aeterna_controls = aeterna;
                self.drone_root = finite_clamp(root_freq, 42.0, 220.0, 73.42);
                self.drone_ratio = finite_clamp(fm_ratio, 0.5, 4.0, 1.5);
                self.drone_shimmer = finite_clamp(shimmer, 0.0, 1.0, 0.0);
                self.drone_warmth = finite_clamp(warmth, 0.0, 1.0, 0.0);
                self.muted = muted;
                self.master_volume = finite_clamp(master_volume, 0.0, 1.0, 0.0);
            }
        }
    }

    fn synthesize_stereo_frame(&mut self) -> (f32, f32) {
        self.process_events();
        let muted = self.muted;
        let vol = self.master_volume;
        let sr = self.sample_rate as f32;
        let tau = std::f32::consts::TAU;
        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;

        self.drone_lfo = (self.drone_lfo + 0.16 / sr).fract();
        let lfo = (self.drone_lfo * tau).sin() * 0.5 + 0.5;
        self.drone_phase_a = (self.drone_phase_a + self.drone_root / sr).fract();
        self.drone_phase_b =
            (self.drone_phase_b + (self.drone_root * self.drone_ratio) / sr).fract();

        let overtone = (self.drone_phase_b * tau).sin();
        let drone =
            (self.drone_phase_a * tau + overtone * self.drone_shimmer * (0.15 + 0.22 * lfo)).sin()
                * 0.52
                + overtone * (0.24 * self.drone_warmth);
        let drone_amp = 0.015 * (0.65 + 0.35 * lfo);
        if !self.isolated {
            mix_l += drone * drone_amp;
            mix_r += drone * drone_amp;
        }

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            if v.delay_frames > 0 {
                v.delay_frames -= 1;
                continue;
            }
            if v.attacking {
                v.env += v.attack_inc;
                if v.env >= 1.0 {
                    v.env = 1.0;
                    v.attacking = false;
                }
            } else {
                v.env *= v.decay_mul;
                if v.env < 0.0007 {
                    v.active = false;
                    continue;
                }
            }
            let inst_freq = v.freq_end + (v.freq_start - v.freq_end) * v.env;
            v.phase = (v.phase + inst_freq / sr).fract();
            v.mod_phase = (v.mod_phase + (inst_freq * v.fm_ratio) / sr).fract();
            let mod_sig = (v.mod_phase * tau).sin() * (v.fm_index * v.env);
            let tone = ((v.phase * tau) + mod_sig).sin();
            v.rng_state ^= v.rng_state << 13;
            v.rng_state ^= v.rng_state >> 17;
            v.rng_state ^= v.rng_state << 5;
            let white = ((v.rng_state as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
            let sample = (tone * (1.0 - v.noise_mix * 0.45) + white * v.noise_mix * v.env.powi(2))
                * v.env
                * v.amp;
            let sample = if v.lowpass_alpha < 1.0 {
                v.lowpass_sample += v.lowpass_alpha * (sample - v.lowpass_sample);
                v.lowpass_sample
            } else {
                sample
            };
            let angle = (v.pan + 1.0) * 0.25 * std::f32::consts::PI;
            mix_l += sample * angle.cos();
            mix_r += sample * angle.sin();
        }

        let dl = self.delay_l[self.delay_idx_l];
        let dr = self.delay_r[self.delay_idx_r];
        self.delay_l[self.delay_idx_l] = (mix_l + dr * 0.36).clamp(-1.0, 1.0);
        self.delay_r[self.delay_idx_r] = (mix_r + dl * 0.36).clamp(-1.0, 1.0);
        self.delay_idx_l = (self.delay_idx_l + 1) % self.delay_l.len();
        self.delay_idx_r = (self.delay_idx_r + 1) % self.delay_r.len();

        let (bed_l, bed_r, blend) = self.aeterna.next(self.aeterna_controls);
        let (bed_l, bed_r, blend) = if self.isolated {
            (0., 0., 0.)
        } else {
            (bed_l, bed_r, blend)
        };
        // Keep the habitat mix and its tails alive, but inaudible behind the
        // memorial. The same master limiter and mute apply to both scenes.
        let outside = 1.0 - blend;
        if let Some(meter) = &self.aeterna_meter {
            if muted || vol <= 0.0001 {
                // Clear visual feedback on the first silent audio frame.
                if meter.load(Ordering::Relaxed) != 0 {
                    meter.store(0, Ordering::Relaxed);
                }
                self.meter_frames = 0;
                self.meter_peak = 0.0;
            } else {
                self.meter_peak = self.meter_peak.max(bed_l.abs().max(bed_r.abs()) * vol);
                self.meter_frames += 1;
                if u32::from(self.meter_frames) == self.sample_rate / 100 {
                    meter.store(self.meter_peak.to_bits(), Ordering::Relaxed);
                    self.meter_peak = 0.0;
                    self.meter_frames = 0;
                }
            }
        }
        if muted || vol <= 0.0001 {
            (0.0, 0.0)
        } else if blend == 0.0 && bed_l == 0.0 && bed_r == 0.0 {
            (
                limited_channel(mix_l + dl * 0.28, self.live_gain, vol),
                limited_channel(mix_r + dr * 0.28, self.live_gain, vol),
            )
        } else {
            (
                limited_channel((mix_l + dl * 0.28) * outside + bed_l, self.live_gain, vol),
                limited_channel((mix_r + dr * 0.28) * outside + bed_r, self.live_gain, vol),
            )
        }
    }
}

impl Iterator for TactileSynthSource {
    type Item = f32;
    fn next(&mut self) -> Option<Self::Item> {
        if let Some(r) = self.pending_right_sample.take() {
            Some(r)
        } else {
            let (l, r) = self.synthesize_stereo_frame();
            self.pending_right_sample = Some(r);
            Some(l)
        }
    }
}

impl Source for TactileSynthSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[derive(Default)]
struct OutputProbe {
    callbacks: AtomicU32,
    failed: std::sync::atomic::AtomicBool,
    peak: AtomicU32,
    test_requested: std::sync::atomic::AtomicBool,
    frontier_output_closed: std::sync::atomic::AtomicBool,
    scene_epoch: AtomicU32,
    scene_mode: AtomicU32,
}

fn write_device_frames<T: SizedSample + FromSample<f32>>(
    output: &mut [T],
    channels: usize,
    mut next: impl FnMut() -> (f32, f32),
) -> f32 {
    let mut peak: f32 = 0.0;
    for frame in output.chunks_mut(channels) {
        let (left, right) = next();
        if channels == 1 {
            let mono = (left + right) * 0.5;
            frame[0] = T::from_sample(mono);
            peak = peak.max(mono.abs());
        } else {
            for (index, sample) in frame.iter_mut().enumerate() {
                *sample = T::from_sample(match index {
                    0 => left,
                    1 => right,
                    _ => 0.0,
                });
            }
            peak = peak.max(left.abs()).max(right.abs());
        }
    }
    peak
}

fn write_frontier_guarded_frames<T: SizedSample + FromSample<f32>>(
    output: &mut [T],
    channels: usize,
    closed: bool,
    next: impl FnMut() -> (f32, f32),
) -> f32 {
    if closed {
        output.fill(T::from_sample(0.0));
        0.0
    } else {
        write_device_frames(output, channels, next)
    }
}

fn native_stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut synth: TactileSynthSource,
    probe: Arc<OutputProbe>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let mut audition = 0;
    let mut scene_epoch = 0;
    let failures = Arc::clone(&probe);
    device.build_output_stream(
        config,
        move |output: &mut [T], _| {
            let epoch = probe.scene_epoch.load(Ordering::Acquire);
            let mode = probe.scene_mode.load(Ordering::Relaxed);
            if epoch != scene_epoch {
                scene_epoch = epoch;
                // Drop the old listening scene's queued transients and reverb
                // without reopening the device or allocating on its callback.
                for _ in 0..MAX_QUEUED_VOICES {
                    if synth.rx.try_recv().is_err() {
                        break;
                    }
                }
                synth.voices.fill(Voice::default());
                synth.delay_l.fill(0.);
                synth.delay_r.fill(0.);
            }
            synth.isolated = mode == 2;
            let scene_gain = match mode {
                1 => 0.46,
                2 => 0.69,
                _ => 1.,
            };
            if probe.test_requested.swap(false, Ordering::Relaxed) {
                audition = rate;
            }
            let closed = probe.frontier_output_closed.load(Ordering::Acquire);
            #[cfg(target_os = "android")]
            let closed = closed || !crate::android_host::audio_allowed();
            if closed {
                // Do not replay an audition held during a background/surface gap.
                audition = 0;
                if let Some(meter) = &synth.aeterna_meter {
                    if meter.load(Ordering::Relaxed) != 0 {
                        meter.store(0, Ordering::Relaxed);
                    }
                }
                synth.meter_frames = 0;
                synth.meter_peak = 0.0;
            }
            let peak = write_frontier_guarded_frames(output, channels, closed, || {
                let (left, right) = synth.synthesize_stereo_frame();
                let (left, right) = (left * scene_gain, right * scene_gain);
                if audition == 0 {
                    return (left, right);
                }
                let elapsed = 1.0 - audition as f32 / rate as f32;
                audition -= 1;
                if synth.muted {
                    return (0., 0.);
                }
                let part = elapsed % 0.5;
                let hz = if elapsed < 0.5 { 392. } else { 523.25 };
                let envelope = (part / 0.025).min(1.) * ((0.5 - part) / 0.13).min(1.);
                let tone = (part * hz * std::f32::consts::TAU).sin()
                    * envelope
                    * synth.master_volume
                    * 0.23;
                (
                    (left + tone).clamp(-0.85, 0.85),
                    (right + tone).clamp(-0.85, 0.85),
                )
            });
            if !output.is_empty() {
                probe.callbacks.fetch_add(1, Ordering::Relaxed);
                probe.peak.store(peak.to_bits(), Ordering::Relaxed);
            }
        },
        move |error| {
            failures.failed.store(true, Ordering::Relaxed);
            eprintln!("NOEMA audio callback error: {error}");
        },
        None,
    )
}

pub struct SoundEngine {
    stream: Option<Stream>,
    output_probe: Arc<OutputProbe>,
    output_detail: String,
    callback_deadline: Option<Instant>,
    stalled: bool,
    last_callback: u32,
    tx: Option<SyncSender<AudioEvent>>,
    mood_tx: Option<SyncSender<AudioEvent>>,
    aeterna_controls: Cell<AeternaControls>,
    aeterna_meter: Arc<AtomicU32>,
    #[cfg(target_os = "android")]
    scene_key: Cell<(u64, u32)>,
    #[cfg(target_os = "android")]
    last_soft_contact: Cell<Option<Instant>>,
    pub muted: bool,
    pub master_volume: f32,
}

impl SoundEngine {
    pub fn new(master_volume: f32, muted: bool) -> Self {
        let mut engine = Self::disconnected(master_volume, muted);
        engine.retry_output();
        engine
    }

    pub(crate) fn disconnected(master_volume: f32, muted: bool) -> Self {
        Self {
            stream: None,
            output_probe: Arc::default(),
            output_detail: String::new(),
            callback_deadline: None,
            stalled: false,
            last_callback: 0,
            tx: None,
            mood_tx: None,
            aeterna_controls: Cell::default(),
            aeterna_meter: Arc::default(),
            #[cfg(target_os = "android")]
            scene_key: Cell::new((0, 0)),
            #[cfg(target_os = "android")]
            last_soft_contact: Cell::new(None),
            muted,
            master_volume: finite_clamp(master_volume, 0.0, 1.0, 0.0),
        }
    }

    fn open_output(&mut self) -> Result<(), String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| "No system default output device".to_owned())?;
        let supported = device
            .default_output_config()
            .map_err(|error| format!("No default audio format: {error}"))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        if config.channels == 0 || !(8_000..=384_000).contains(&config.sample_rate.0) {
            return Err("Unsupported device channel count or sample rate".into());
        }
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
        let (mood_tx, mood_rx) = mpsc::sync_channel(1);
        let probe = Arc::new(OutputProbe::default());
        let mut synth = TactileSynthSource::new(rx, mood_rx, self.muted, self.master_volume);
        let rate = config.sample_rate.0;
        synth.sample_rate = rate;
        #[cfg(target_os = "android")]
        {
            synth.live_gain = ANDROID_LIVE_GAIN;
        }
        synth.delay_l.resize((f64::from(rate) * 0.32) as usize, 0.);
        synth.delay_r.resize((f64::from(rate) * 0.45) as usize, 0.);
        synth.aeterna = Soundscape::new(rate);
        synth.aeterna_controls = self.aeterna_controls.get();
        synth.aeterna_meter = Some(Arc::clone(&self.aeterna_meter));
        let stream = match format {
            cpal::SampleFormat::F32 => {
                native_stream::<f32>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::F64 => {
                native_stream::<f64>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::I8 => {
                native_stream::<i8>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::I16 => {
                native_stream::<i16>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::I32 => {
                native_stream::<i32>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::I64 => {
                native_stream::<i64>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::U8 => {
                native_stream::<u8>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::U16 => {
                native_stream::<u16>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::U32 => {
                native_stream::<u32>(&device, &config, synth, Arc::clone(&probe))
            }
            cpal::SampleFormat::U64 => {
                native_stream::<u64>(&device, &config, synth, Arc::clone(&probe))
            }
            _ => return Err(format!("Unsupported audio device sample format {format:?}")),
        }
        .map_err(|error| format!("Could not open audio output: {error}"))?;
        stream
            .play()
            .map_err(|error| format!("Could not start audio output: {error}"))?;
        let name = device.name().unwrap_or_else(|_| "System default".into());
        self.stream = Some(stream);
        self.output_probe = probe;
        self.output_detail = format!("{name} · {rate} Hz · {} ch · {format:?}", config.channels);
        self.tx = Some(tx);
        self.mood_tx = Some(mood_tx);
        Ok(())
    }

    pub(crate) fn retry_output(&mut self) {
        self.stream = None;
        self.tx = None;
        self.mood_tx = None;
        self.aeterna_meter.store(0, Ordering::Relaxed);
        self.output_probe = Arc::default();
        self.last_callback = 0;
        self.callback_deadline = Some(Instant::now() + Duration::from_secs(3));
        self.stalled = false;
        if let Err(error) = self.open_output() {
            self.output_detail = error;
            eprintln!("NOEMA audio: {}", self.output_detail);
        }
        #[cfg(target_os = "android")]
        crate::android_host::set_audio_wanted(
            self.stream.is_some() && !self.muted && self.master_volume > 0.001,
            true,
        );
    }

    /// Read callback liveness only. Reopen the device on explicit request;
    /// some platform drivers may block while opening a device.
    pub(crate) fn poll_output(&mut self) {
        #[cfg(target_os = "android")]
        crate::android_host::set_audio_wanted(
            self.stream.is_some() && !self.muted && self.master_volume > 0.001,
            false,
        );
        let callback = self.output_probe.callbacks.load(Ordering::Relaxed);
        let now = Instant::now();
        if callback != self.last_callback {
            self.last_callback = callback;
            self.callback_deadline = Some(now + Duration::from_secs(3));
            self.stalled = false;
        } else if self.stream.is_some() && self.callback_deadline.is_some_and(|when| now >= when) {
            self.stalled = true;
        }
    }

    /// Host smoke/diagnostic data. The peak is the most recent callback before
    /// operating-system volume control, not a microphone reading.
    pub(crate) fn output_probe(&self) -> (u32, f32) {
        (
            self.output_probe.callbacks.load(Ordering::Relaxed),
            f32::from_bits(self.output_probe.peak.load(Ordering::Relaxed)),
        )
    }

    pub(crate) fn output_status(&self) -> String {
        if self.muted {
            return "Muted in NOEMA".into();
        }
        if self.master_volume <= 0.001 {
            return "NOEMA master volume is zero".into();
        }
        if self.stalled || self.output_probe.failed.load(Ordering::Relaxed) {
            return format!("Audio interrupted · {}", self.output_detail);
        }
        if self.stream.is_none() {
            return self.output_detail.clone();
        }
        if self.output_probe.callbacks.load(Ordering::Relaxed) == 0 {
            return format!("Waiting for device callback · {}", self.output_detail);
        }
        #[cfg(target_os = "android")]
        if !crate::android_host::audio_allowed() {
            return "Audio paused by Android · retry to resume".into();
        }
        format!("Output active · {}", self.output_detail)
    }

    pub(crate) fn test_output(&self) -> bool {
        if self.muted || self.master_volume <= 0.001 || !self.output_available() {
            return false;
        }
        self.output_probe
            .test_requested
            .store(true, Ordering::Relaxed);
        true
    }

    pub(crate) fn play_waymark(
        &self,
        experience: crate::aetherium::waymarks::Encounter,
        sonic: &SonicGenome,
        pitch: usize,
        pan: f32,
        is_return: bool,
        path: Option<AcousticPath>,
    ) {
        use crate::aetherium::waymarks::Encounter;
        let kind = match experience {
            Encounter::Ease => NodeSoundKind::ResonantKey,
            Encounter::Neutral => NodeSoundKind::SpineChamber,
            Encounter::Strain => NodeSoundKind::TentacleBead,
        };
        self.play_spatial_waystone(
            kind,
            sonic,
            pitch,
            pan,
            if is_return { 0.27 } else { 0.34 },
            path,
        );
    }

    pub fn play_genome_sound(
        &self,
        kind: NodeSoundKind,
        sonic: &SonicGenome,
        pitch_idx: usize,
        pan: f32,
        intensity: f32,
    ) {
        self.play_spatial_waystone(kind, sonic, pitch_idx, pan, intensity, None);
    }

    pub(crate) fn play_spatial_waystone(
        &self,
        kind: NodeSoundKind,
        sonic: &SonicGenome,
        pitch_idx: usize,
        pan: f32,
        intensity: f32,
        path: Option<AcousticPath>,
    ) {
        if self.muted || self.master_volume <= 0.001 {
            return;
        }
        let scale = &SCALES[(sonic.scale_id as usize) % SCALES.len()];
        let ratio = scale[pitch_idx % scale.len()];
        let octave = (1 << ((pitch_idx / scale.len()) % 3)) as f32;
        let note_freq = sonic.root_freq * ratio * octave;
        let vel = intensity.clamp(0.15, 1.5);

        let (timbre_decay, timbre_fm, timbre_noise, timbre_ratio_mul): (f32, f32, f32, f32) =
            match sonic.timbre {
                TimbreFamily::GlassBell => (1.28, 0.9, 0.02, 2.0),
                TimbreFamily::ChitinPercussion => (0.58, 1.45, 0.24, 1.414),
                TimbreFamily::HarmonicPad => (1.55, 0.65, 0.03, 1.0),
                TimbreFamily::CrystallinePluck => (0.85, 1.25, 0.04, 1.618),
                TimbreFamily::SubResonator => (1.35, 0.85, 0.06, 0.5),
                TimbreFamily::WindFilament => (1.42, 0.55, 0.22, 1.5),
            };

        let fm_ratio = sonic.fm_ratio * timbre_ratio_mul;
        let fm_bright = sonic.fm_brightness * timbre_fm;

        let (f_start, f_end, amp, decay, fm_idx, mod_ratio, noise) = match kind {
            NodeSoundKind::SpineChamber => (
                note_freq,
                note_freq * 0.99,
                0.11 * vel,
                0.48 * timbre_decay,
                fm_bright * 1.3 * vel,
                fm_ratio,
                (0.04 + timbre_noise * 0.3).min(0.6),
            ),
            NodeSoundKind::LegJoint => (
                note_freq * 1.5,
                note_freq * 1.2,
                0.08 * vel,
                0.19 * timbre_decay,
                fm_bright * 2.0 * vel,
                fm_ratio * 1.414,
                (0.15 + timbre_noise * 0.4).min(0.75),
            ),
            NodeSoundKind::TentacleBead => (
                note_freq * 2.0,
                note_freq * 2.02,
                0.075 * vel,
                0.40 * timbre_decay,
                fm_bright * 1.5,
                fm_ratio * 0.5,
                0.06,
            ),
            NodeSoundKind::OcularCore => (
                note_freq * 1.5,
                note_freq * 1.5,
                0.13 * vel,
                0.72 * timbre_decay,
                fm_bright * 0.85,
                fm_ratio * 2.0,
                0.02,
            ),
            NodeSoundKind::Footstep => (
                note_freq * 0.65,
                note_freq * 0.35,
                0.028 * vel,
                0.055 * timbre_decay,
                2.2,
                fm_ratio * 2.3,
                (0.35 + timbre_noise * 0.4).min(0.85),
            ),
            NodeSoundKind::LaserBeam => (
                note_freq * 3.4,
                note_freq * 0.44,
                0.13 * vel,
                0.32,
                4.0 * vel,
                fm_ratio * 1.732,
                0.24,
            ),
            NodeSoundKind::WordShatter => (
                note_freq * 0.85,
                note_freq * 0.24,
                0.14 * vel,
                0.40,
                4.8,
                fm_ratio * 1.33,
                0.62,
            ),
            // New anatomical keys add a clean pitched attack without
            // changing any legacy voice or requiring samples.
            NodeSoundKind::ResonantKey => (
                note_freq,
                note_freq,
                0.115 * vel,
                0.51 * timbre_decay,
                0.84 + fm_bright * 0.24,
                2.0 + (sonic.fm_ratio - 1.5) * 0.055,
                0.012,
            ),
            NodeSoundKind::DigitalTick => (
                note_freq * 2.0,
                note_freq * 1.73,
                0.074 * vel,
                0.13,
                2.32 + fm_bright * 0.31,
                fm_ratio * 1.43,
                0.24,
            ),
            NodeSoundKind::MembraneTone => (
                note_freq * 1.5,
                note_freq * 1.497,
                0.090 * vel,
                0.72 * timbre_decay,
                0.45 + fm_bright * 0.55,
                fm_ratio * 0.76,
                0.058,
            ),
            NodeSoundKind::ArcZap => (
                note_freq * 2.3,
                note_freq * 3.7,
                0.095 * vel,
                0.16,
                5.2,
                fm_ratio * std::f32::consts::PI,
                0.44,
            ),
        };

        if let Some(tx) = &self.tx {
            let signal = VoiceSignal {
                freq: f_start,
                freq_end: f_end,
                pan,
                amplitude: amp,
                decay_sec: decay,
                fm_index: fm_idx,
                fm_ratio: mod_ratio,
                noise_mix: noise,
                delay_ms: 0,
            };
            let event = match path {
                Some(p) => spatial_waystone_event(signal, p),
                None => AudioEvent::TriggerVoice {
                    freq: signal.freq,
                    freq_end: signal.freq_end,
                    pan: signal.pan,
                    amplitude: signal.amplitude,
                    decay_sec: signal.decay_sec,
                    fm_index: signal.fm_index,
                    fm_ratio: signal.fm_ratio,
                    noise_mix: signal.noise_mix,
                },
            };
            let submitted = tx.try_send(event);
            // Keep the original contact percussion even if the softer pitched voice is dropped.
            if submitted.is_ok() && matches!(kind, NodeSoundKind::Footstep) {
                let _ = tx.try_send(gait_voice(sonic, pitch_idx, pan, intensity));
            }
        }
    }

    /// Independent discovery instrument; does not emit a language Cue.
    pub(crate) fn cathedral(&self, timbre: &SonicGenome, strike: Strike) -> bool {
        !self.muted
            && self.master_volume > 0.001
            && self
                .tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(cathedral_event(timbre, strike)).is_ok())
    }

    pub(crate) fn tone_exchange(
        &self,
        call: (&SonicGenome, f32, noema_core::phoneme::Phrase),
        answer: Option<(&SonicGenome, f32, noema_core::phoneme::Phrase)>,
    ) {
        if self.muted || self.master_volume <= 0.001 {
            return;
        }
        if let Some(tx) = &self.tx {
            let sleep = call.2.response_start_ms();
            let _ = tx.try_send(AudioEvent::ToneExchange(
                tone_voices(call.0.timbre, call.0.fm_brightness, call.1, call.2, 0),
                answer.map(|(tone, pan, phrase)| {
                    tone_voices(tone.timbre, tone.fm_brightness, pan, phrase, sleep)
                }),
            ));
        }
    }

    pub fn encounter(&self, a: (&Genome, f32), b: (&Genome, f32), closeness: f32) {
        if !self.muted && self.master_volume > 0.001 {
            if let Some(tx) = &self.tx {
                // Both notes share one queue slot: load cannot drop just the answer.
                let _ = tx.try_send(AudioEvent::Duet(encounter_voices(a, b, closeness)));
            }
        }
    }

    /// Stage the soundscape controls for the next drone/control update.
    #[cfg(target_os = "android")]
    pub(crate) fn encounter_spatial(
        &self,
        speakers: [(&Genome, f32, AcousticPath); 2],
        closeness: f32,
    ) -> bool {
        !self.muted
            && self.master_volume > 0.001
            && self
                .tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(spatial_duet_event(speakers, closeness)).is_ok())
    }

    pub(crate) fn update_aeterna(&self, active: bool, settings: crate::aeterna::GardenSettings) {
        self.aeterna_controls.set(AeternaControls {
            active,
            underlay: false,
            cue: settings.cue(),
            nature: settings.nature,
            weather: settings.weather,
            nature_only: settings.weather_only,
            gain: if settings.playing {
                settings.volume()
            } else {
                0.
            },
        });
    }

    pub(crate) fn close_frontier_output(&mut self) {
        // Gate the next callback before dropping the stream; pending internal
        // synth events cannot turn it back on. Device buffers already submitted
        // before this gate remain under the operating system's control.
        self.output_probe
            .frontier_output_closed
            .store(true, Ordering::Release);
        drop(self.stream.take());
        self.tx = None;
        self.mood_tx = None;
    }

    pub(crate) fn update_frontier_score(&self, profile: Option<crate::frontier_sound::Profile>) {
        self.aeterna_controls.set(frontier_score_controls(profile));
    }

    pub(crate) fn update_region_score(&self, palette: Option<crate::region_sound::Palette>) {
        self.aeterna_controls
            .set(
                palette.map_or_else(AeternaControls::default, |sound| AeternaControls {
                    active: true,
                    underlay: true,
                    cue: sound.cue,
                    nature: sound.nature,
                    weather: sound.weather,
                    nature_only: false,
                    gain: sound.gain,
                }),
            );
    }

    pub(crate) fn output_stream_open(&self) -> bool {
        self.stream.is_some()
    }

    pub(crate) fn output_available(&self) -> bool {
        #[cfg(target_os = "android")]
        if !crate::android_host::audio_allowed() {
            return false;
        }
        self.stream.is_some()
            && !self.stalled
            && self.output_probe.callbacks.load(Ordering::Relaxed) != 0
            && !self.output_probe.failed.load(Ordering::Relaxed)
    }

    #[cfg(target_os = "android")]
    pub(crate) fn set_wilds_scene(&self, scene: (u64, u32)) {
        // Recreated output probes start in mode zero; restore the current
        // mode even if the game-world focus key has not changed.
        let changed = self.scene_key.replace(scene) != scene;
        let old = self
            .output_probe
            .scene_mode
            .swap(scene.1, Ordering::Relaxed);
        if changed || old != scene.1 {
            self.last_soft_contact.set(None);
            self.output_probe
                .scene_epoch
                .fetch_add(1, Ordering::Release);
        }
    }

    pub(crate) fn sparse_contacts(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            self.output_probe.scene_mode.load(Ordering::Relaxed) != 0
        }
        #[cfg(not(target_os = "android"))]
        {
            false
        }
    }

    pub(crate) fn allow_soft_contact(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            if self.sparse_contacts() {
                let now = Instant::now();
                if self.last_soft_contact.get().is_some_and(|last| {
                    now.saturating_duration_since(last) < Duration::from_millis(145)
                }) {
                    return false;
                }
                self.last_soft_contact.set(Some(now));
            }
        }
        true
    }

    /// Most recent procedural bed peak (before limiting, after master gain).
    pub(crate) fn aeterna_level(&self) -> f32 {
        f32::from_bits(self.aeterna_meter.load(Ordering::Relaxed))
    }

    pub fn update_drone(&self, sonic: &SonicGenome, curiosity: f32, vitality: f32) {
        if let Some(tx) = &self.mood_tx {
            let _ = tx.try_send(AudioEvent::SetDroneMood {
                root_freq: sonic.root_freq * 0.5,
                fm_ratio: sonic.fm_ratio,
                shimmer: curiosity,
                warmth: vitality,
                muted: self.muted,
                master_volume: self.master_volume,
                aeterna: self.aeterna_controls.get(),
            });
        }
    }
}

fn frontier_score_controls(profile: Option<crate::frontier_sound::Profile>) -> AeternaControls {
    profile.map_or_else(AeternaControls::default, |sound| AeternaControls {
        active: true,
        underlay: true,
        cue: sound.cue,
        nature: true,
        weather: sound.texture,
        nature_only: false,
        gain: sound.gain,
    })
}

/// Keep the genetic voice's exact pitch, ratios, and direct envelope. The
/// engine path drives gain, stereo position, a low-pass, and two bounded
/// early reflections through the existing voice pool (one queue item).
fn spatial_waystone_event(signal: VoiceSignal, path: AcousticPath) -> AudioEvent {
    let (voices, brightness) = spatial_packet(signal, path);
    AudioEvent::SpatialWaystone(voices, brightness)
}

#[cfg(any(target_os = "android", test))]
fn spatial_duet_event(
    mut speakers: [(&Genome, f32, AcousticPath); 2],
    closeness: f32,
) -> AudioEvent {
    // encounter_voices orders by genetic seed, so keep the acoustic paths
    // attached to the correct speakers in that same order.
    if speakers[0].0.seed > speakers[1].0.seed {
        speakers.swap(0, 1);
    }
    let [a, b] = speakers;
    let [first, second] = encounter_voices((a.0, a.1), (b.0, b.1), closeness);
    AudioEvent::SpatialDuet([spatial_packet(first, a.2), spatial_packet(second, b.2)])
}

fn spatial_packet(signal: VoiceSignal, path: AcousticPath) -> ([Option<VoiceSignal>; 3], f32) {
    let pan = finite_clamp(path.pan, -1., 1., 0.);
    let gain = finite_clamp(path.occlusion_gain, 0.04, 1., 1.);
    let brightness = finite_clamp(path.brightness, 0.08, 1., 1.);
    let enclosure = finite_clamp(path.enclosure, 0., 1., 0.);
    let direct = VoiceSignal {
        pan: (pan * 0.68 + signal.pan * 0.32).clamp(-0.95, 0.95),
        amplitude: signal.amplitude * gain,
        ..signal
    };
    let mut voices = [Some(direct), None, None];
    if enclosure > 0.02 {
        for (dst, offset, delay_ms, weight) in [
            (1, -0.24, 55 + (enclosure * 32.) as u16, 0.21),
            (2, 0.24, 113 + (enclosure * 56.) as u16, 0.13),
        ] {
            voices[dst] = Some(VoiceSignal {
                pan: (direct.pan + offset).clamp(-0.95, 0.95),
                amplitude: direct.amplitude * weight * enclosure,
                decay_sec: direct.decay_sec * 0.76,
                delay_ms: direct.delay_ms.saturating_add(delay_ms),
                ..direct
            });
        }
    }
    (voices, brightness)
}

fn cathedral_event(sonic: &SonicGenome, strike: Strike) -> AudioEvent {
    let note = finite_clamp(sonic.root_freq, 105., 300., 164.8) * 1.5;
    let direct = VoiceSignal {
        freq: note,
        freq_end: note,
        pan: strike.direct_pan,
        amplitude: 0.15,
        decay_sec: 0.15,
        fm_index: finite_clamp(sonic.fm_brightness * 0.7, 0.3, 1.0, 0.65),
        fm_ratio: finite_clamp(sonic.fm_ratio, 0.5, 3., 1.5),
        noise_mix: 0.013,
        delay_ms: 0,
    };
    let mut voices = [None; 4];
    voices[0] = Some(direct);
    for (dst, tap) in voices[1..].iter_mut().zip(strike.taps) {
        *dst = tap.map(|t| VoiceSignal {
            pan: t.pan,
            amplitude: direct.amplitude * t.gain,
            decay_sec: direct.decay_sec * 0.78,
            fm_index: direct.fm_index * 0.67,
            delay_ms: t.delay_ms,
            ..direct
        });
    }
    AudioEvent::Cathedral(voices)
}

/// Render through the exact live event and mixer, including the ordinary global
/// delay on both controls. The only difference is the Cathedral's new taps.
pub(crate) fn capture_cathedral(
    file: &Path,
    sonic: &SonicGenome,
    strike: Strike,
) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(1);
    let (_, moods) = mpsc::sync_channel(1);
    let source = TactileSynthSource::new(rx, moods, false, 0.74);
    let wav = io::BufWriter::new(std::fs::File::create(file)?);
    write_stereo(wav, source, 3, |frame, rate| {
        if frame == rate / 4 {
            tx.try_send(cathedral_event(sonic, strike))
                .map_err(io::Error::other)?;
        }
        Ok(())
    })
}

fn tone_voices(
    timbre: TimbreFamily,
    brightness: f32,
    pan: f32,
    phrase: noema_core::phoneme::Phrase,
    start: u16,
) -> [VoiceSignal; 3] {
    let (fm, index, noise) = match timbre {
        TimbreFamily::GlassBell => (2.0, 1.1, 0.014),
        TimbreFamily::ChitinPercussion => (1.41, 1.8, 0.075),
        TimbreFamily::HarmonicPad => (1.0, 0.58, 0.009),
        TimbreFamily::CrystallinePluck => (1.618, 1.25, 0.020),
        TimbreFamily::SubResonator => (0.5, 0.71, 0.022),
        TimbreFamily::WindFilament => (1.5, 0.65, 0.10),
    };
    std::array::from_fn(|i| {
        let freq = phrase.notes[i].clamp(85., 900.);
        VoiceSignal {
            freq,
            freq_end: freq,
            pan: pan.clamp(-0.87, 0.87),
            amplitude: 0.105 - i as f32 * 0.010,
            decay_sec: if i == 2 { 0.19 } else { 0.12 },
            fm_index: index * finite_clamp(brightness, 0.42, 1.52, 0.9),
            fm_ratio: fm,
            noise_mix: noise,
            delay_ms: start.saturating_add(phrase.offset_ms(i)),
        }
    })
}

/// Render a marked, isolated study phrase through the production mixer.
pub(crate) fn render_voice_study(
    phrase: noema_core::phoneme::Phrase,
    timbre: TimbreFamily,
    brightness: f32,
    pan: f32,
) -> Vec<f32> {
    let (tx, rx) = mpsc::sync_channel(1);
    let (_, moods) = mpsc::sync_channel(1);
    let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
    tx.try_send(AudioEvent::ToneExchange(
        tone_voices(timbre, brightness, pan, phrase, 0),
        None,
    ))
    .expect("empty study queue");
    let frames = 44_100 * usize::from(phrase.offset_ms(2) + 27) / 1000;
    (0..frames)
        .map(|_| {
            let (l, r) = source.synthesize_stereo_frame();
            (l + r) * 0.5
        })
        .collect()
}

/// Native software synthesis through the same event and mixer path as the
/// live Sanctuary. It deliberately does not open or require an audio device.
pub fn capture_duets(path: &Path, genomes: [&Genome; 3]) -> io::Result<()> {
    write_duets(io::BufWriter::new(std::fs::File::create(path)?), genomes)
}

fn write_duets(wav: impl Write, genomes: [&Genome; 3]) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
    let (_mood, moods) = mpsc::sync_channel(1);
    let source = TactileSynthSource::new(rx, moods, false, 0.78);
    write_stereo(wav, source, 7, |frame, rate| {
        let pair = match frame {
            f if f == rate / 3 => Some((0, 1, 0.65)),
            f if f == rate * 2 => Some((1, 2, 0.85)),
            f if f == rate * 4 => Some((2, 0, 0.95)),
            _ => None,
        };
        if let Some((a, b, closeness)) = pair {
            tx.try_send(AudioEvent::Duet(encounter_voices(
                (genomes[a], -0.72),
                (genomes[b], 0.72),
                closeness,
            )))
            .map_err(io::Error::other)?;
        }
        Ok(())
    })
}

/// Hold genome, pitch, pan and volume fixed to isolate the three encounter voices.
pub(crate) fn capture_aftertones(path: &Path) -> io::Result<()> {
    use crate::aetherium::waymarks::Encounter;
    let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
    let (_mood, moods) = mpsc::sync_channel(1);
    let engine = SoundEngine {
        stream: None,
        output_probe: Arc::default(),
        output_detail: String::new(),
        callback_deadline: None,
        stalled: false,
        last_callback: 0,
        tx: Some(tx),
        mood_tx: None,
        aeterna_controls: Cell::default(),
        aeterna_meter: Arc::default(),
        muted: false,
        master_volume: 0.75,
    };
    let genome = Genome::from_seed(19);
    let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
    // A stationary phase removes the background drone from this dry comparison.
    source.drone_root = 0.;
    let wave = io::BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?,
    );
    write_stereo(wave, source, 7, |frame, rate| {
        let experience = match frame {
            f if f == rate / 2 => Some(Encounter::Neutral),
            f if f == rate * 2 + rate / 2 => Some(Encounter::Ease),
            f if f == rate * 4 + rate / 2 => Some(Encounter::Strain),
            _ => None,
        };
        if let Some(experience) = experience {
            engine.play_waymark(experience, &genome.sonic, 2, 0., true, None);
        }
        Ok(())
    })
}

pub(crate) fn capture_voice_pressure(path: &Path) {
    let (_, rx) = mpsc::sync_channel(1);
    let (_, moods) = mpsc::sync_channel(1);
    let mut synth = TactileSynthSource::new(rx, moods, false, 0.77);
    let lead = VoiceSignal {
        freq: 220.,
        freq_end: 220.,
        pan: -0.64,
        amplitude: 0.1,
        decay_sec: 0.14,
        fm_index: 0.65,
        fm_ratio: 1.6,
        noise_mix: 0.014,
        delay_ms: 0,
    };
    let reply = VoiceSignal {
        freq: 295.,
        freq_end: 295.,
        pan: 0.64,
        delay_ms: 593,
        ..lead
    };
    let call_marks = [0, 140, 368];
    let reply_marks = [593, 771, 961];
    synth.start_exchange(
        call_marks.map(|delay_ms| VoiceSignal { delay_ms, ..lead }),
        Some(reply_marks.map(|delay_ms| VoiceSignal { delay_ms, ..reply })),
    );
    let mut start_frames = [None; 6];
    let mut peak = 0_f32;
    let mut transients = 0_u32;
    for frame in 0_usize..44_100 {
        if frame.is_multiple_of(84_usize) {
            synth.start_transient(VoiceSignal {
                freq: 392.,
                freq_end: 402.,
                amplitude: 0.012,
                delay_ms: 0,
                ..lead
            });
            transients += 1;
        }
        let (l, r) = synth.synthesize_stereo_frame();
        assert!(l.is_finite() && r.is_finite());
        peak = peak.max(l.abs()).max(r.abs());
        for (i, start) in start_frames.iter_mut().enumerate() {
            if start.is_none() && synth.voices[i].phase > 0. {
                *start = Some(frame);
            }
        }
    }
    let expected = [0, 140, 368, 593, 771, 961].map(|mark| Some(44_100 * mark / 1_000));
    assert_eq!(start_frames, expected);
    assert!((0.001..=0.99).contains(&peak));
    let report = serde_json::json!({"schema":"noema.countervoice.v1","transient_events":transients,
        "protected_voice_limit":PROTECTED_TURN_LIMIT,"pool_size":synth.voices.len(),
        "sample_rate":synth.sample_rate,"start_frames":start_frames,"peak_abs":peak});
    std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
}

pub(crate) fn capture_dry_brush(
    path: &Path,
    muted: bool,
    mut brush: impl FnMut(&SoundEngine, u32, u32),
) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
    let (_mood, moods) = mpsc::sync_channel(1);
    let mut engine = SoundEngine::disconnected(0.77, muted);
    engine.tx = Some(tx);
    let mut source = TactileSynthSource::new(rx, moods, muted, 0.77);
    source.drone_root = 0.;
    let wave = io::BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?,
    );
    write_stereo(wave, source, 2, |frame, rate| {
        brush(&engine, frame, rate);
        Ok(())
    })
}

pub(crate) fn capture_brush(
    path: &Path,
    mut brush: impl FnMut(&SoundEngine, u32, u32),
) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
    let (mood_tx, moods) = mpsc::sync_channel(1);
    let engine = SoundEngine {
        stream: None,
        output_probe: Arc::default(),
        output_detail: String::new(),
        callback_deadline: None,
        stalled: false,
        last_callback: 0,
        tx: Some(tx),
        mood_tx: Some(mood_tx),
        aeterna_controls: Cell::default(),
        aeterna_meter: Arc::default(),
        muted: false,
        master_volume: 0.77,
    };
    let source = TactileSynthSource::new(rx, moods, false, 0.77);
    write_stereo(
        io::BufWriter::new(std::fs::File::create(path)?),
        source,
        5,
        |frame, rate| {
            brush(&engine, frame, rate);
            Ok(())
        },
    )
}

/// Render a short original synthetic excerpt through the live Aeterna mixer.
pub(crate) fn capture_aeterna(path: &Path, cue: u8, nature: bool) -> io::Result<()> {
    capture_aeterna_weather(path, cue, nature, Default::default())
}

pub(crate) fn capture_aeterna_weather(
    path: &Path,
    cue: u8,
    nature: bool,
    weather: crate::aeterna_audio::Weather,
) -> io::Result<()> {
    capture_aeterna_weather_mix(path, cue, nature, weather, false)
}

pub(crate) fn capture_aeterna_weather_mix(
    path: &Path,
    cue: u8,
    nature: bool,
    weather: crate::aeterna_audio::Weather,
    nature_only: bool,
) -> io::Result<()> {
    let (_tx, rx) = mpsc::sync_channel(1);
    let (_mood_tx, moods) = mpsc::sync_channel(1);
    let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
    source.aeterna_controls = AeternaControls {
        active: true,
        underlay: false,
        cue,
        nature,
        weather,
        nature_only,
        gain: 0.85,
    };
    write_stereo(
        io::BufWriter::new(
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?,
        ),
        source,
        12,
        |_, _| Ok(()),
    )
}

/// Controlled route through the real dwell selector and mixer. Both takes
/// receive the same synthetic tactile stream; only the regional bed differs.
pub(crate) fn capture_region_score(path: &Path, enabled: bool) -> io::Result<()> {
    capture_region_score_with(path, enabled, Default::default())
}

fn capture_region_score_with(
    path: &Path,
    enabled: bool,
    settings: crate::aeterna::GardenSettings,
) -> io::Result<()> {
    use noema_core::aetherium::{Region, World};

    let (tx, rx) = mpsc::sync_channel(1);
    let (mood_tx, moods) = mpsc::sync_channel(1);
    let source = TactileSynthSource::new(rx, moods, false, 0.78);
    let world = World::new(0xa37e);
    let mut selector = crate::region_sound::RegionSound::default();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    write_stereo(io::BufWriter::new(file), source, 15, |frame, rate| {
        if frame.is_multiple_of(rate / 60) {
            let region = match frame / rate {
                0..=2 => Some(Region::Grove),
                3..=5 => Some(Region::River),
                6..=8 => Some(Region::Forest),
                _ => None,
            };
            let bed = if enabled {
                region
                    .and_then(|r| selector.update(world, world.landmark(r), 1, 1. / 60.))
                    .map(|palette| palette.with_preferences(settings))
            } else {
                None
            };
            mood_tx
                .try_send(AudioEvent::SetDroneMood {
                    root_freq: 73.42,
                    fm_ratio: 1.5,
                    shimmer: 0.25,
                    warmth: 0.4,
                    muted: false,
                    master_volume: 0.78,
                    aeterna: bed.map_or_else(AeternaControls::default, |sound| AeternaControls {
                        active: true,
                        underlay: true,
                        cue: sound.cue,
                        nature: sound.nature,
                        weather: Default::default(),
                        nature_only: false,
                        gain: sound.gain,
                    }),
                })
                .map_err(io::Error::other)?;
        }
        if frame % rate == rate / 4 {
            let note = 261.6256 + (frame / rate % 3) as f32 * 18.0;
            tx.try_send(AudioEvent::TriggerVoice {
                freq: note,
                freq_end: note,
                pan: -0.3,
                amplitude: 0.19,
                decay_sec: 0.31,
                fm_index: 1.2,
                fm_ratio: 1.5,
                noise_mix: 0.012,
            })
            .map_err(io::Error::other)?;
        }
        Ok(())
    })
}

fn write_stereo(
    mut wav: impl Write,
    mut source: TactileSynthSource,
    seconds: u32,
    mut event: impl FnMut(u32, u32) -> io::Result<()>,
) -> io::Result<()> {
    let rate = source.sample_rate();
    let data_len = rate * seconds * 4;
    wav.write_all(b"RIFF")?;
    wav.write_all(&(36 + data_len).to_le_bytes())?;
    wav.write_all(b"WAVEfmt ")?;
    wav.write_all(&[16, 0, 0, 0, 1, 0, 2, 0])?; // PCM, stereo.
    wav.write_all(&rate.to_le_bytes())?;
    wav.write_all(&(rate * 4).to_le_bytes())?;
    wav.write_all(&[4, 0, 16, 0])?;
    wav.write_all(b"data")?;
    wav.write_all(&data_len.to_le_bytes())?;
    for frame in 0..rate * seconds {
        event(frame, rate)?;
        let (left, right) = source.synthesize_stereo_frame();
        // Smooth the boundaries of this finite excerpt, not the live synthesis.
        let fade = ((rate * seconds - frame) as f32 / (rate as f32 * 0.3)).min(1.0)
            * (frame as f32 / (rate as f32 * 0.1)).min(1.0);
        for channel in [left, right] {
            wav.write_all(&((channel * fade * f32::from(i16::MAX)).round() as i16).to_le_bytes())?;
        }
    }
    wav.flush()
}

#[cfg(test)]
mod tests {
    #[test]
    fn focused_mix_is_silent_until_an_allowed_note_and_keeps_master_mute() {
        let (_notes, rx) = mpsc::sync_channel(1);
        let (_controls, moods) = mpsc::sync_channel(1);
        let mut source = TactileSynthSource::new(rx, moods, false, 0.8);
        source.aeterna_controls = AeternaControls {
            active: true,
            underlay: true,
            cue: 0,
            nature: true,
            gain: 0.8,
            ..AeternaControls::default()
        };
        source.isolated = true;
        for _ in 0..22050 {
            assert_eq!(source.synthesize_stereo_frame(), (0., 0.));
        }
        source.process_event(AudioEvent::TriggerVoice {
            freq: 392.,
            freq_end: 392.,
            pan: 0.,
            amplitude: 0.20,
            decay_sec: 0.30,
            fm_index: 0.,
            fm_ratio: 1.,
            noise_mix: 0.,
        });
        let peak = (0..2048).fold(0.0_f32, |peak, _| {
            let (l, r) = source.synthesize_stereo_frame();
            peak.max(l.abs().max(r.abs()))
        });
        assert!(peak > 0.01, "one allowed note remains audible");
        source.muted = true;
        for _ in 0..64 {
            assert_eq!(source.synthesize_stereo_frame(), (0., 0.));
        }

        let (_notes, rx) = mpsc::sync_channel(1);
        let (_controls, moods) = mpsc::sync_channel(1);
        let mut overview = TactileSynthSource::new(rx, moods, false, 0.8);
        overview.aeterna_controls = source.aeterna_controls;
        let peak = (0..2048).fold(0.0_f32, |peak, _| {
            let (l, r) = overview.synthesize_stereo_frame();
            peak.max(l.abs().max(r.abs()))
        });
        assert!(peak > 0.001, "overview still has its background mix");
    }

    #[test]
    fn android_live_gain_makes_quiet_output_clearer_without_overriding_master() {
        for input in [0.007_f32, 0.02, 0.04, 0.08] {
            let old = limited_channel(input, 1.0, 0.78);
            let mobile = limited_channel(input, ANDROID_LIVE_GAIN, 0.78);
            assert!(
                (2.7..2.76).contains(&(mobile / old)),
                "{input}: {old} -> {mobile}"
            );
        }
        for master in [0.0_f32, 0.3, 0.78, 1.0] {
            assert_eq!(
                limited_channel(100.0, ANDROID_LIVE_GAIN, master),
                0.85 * master
            );
            assert_eq!(
                limited_channel(-100.0, ANDROID_LIVE_GAIN, master),
                -0.85 * master
            );
        }
    }

    use super::*;

    #[test]
    fn occupied_regions_leave_a_real_bed_then_restore_unmodified_mix() {
        let root = std::env::temp_dir().join(format!("noema-region-audit-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let (control, scored) = (root.join("control.wav"), root.join("scored.wav"));
        let (silent, no_nature) = (root.join("silent.wav"), root.join("no-nature.wav"));
        capture_region_score(&control, false).unwrap();
        capture_region_score(&scored, true).unwrap();
        capture_region_score_with(
            &silent,
            true,
            crate::aeterna::GardenSettings {
                region_volume: 0.,
                ..Default::default()
            },
        )
        .unwrap();
        capture_region_score_with(
            &no_nature,
            true,
            crate::aeterna::GardenSettings {
                region_music_nature: false,
                ..Default::default()
            },
        )
        .unwrap();
        let dry = std::fs::read(control).unwrap();
        let wet = std::fs::read(scored).unwrap();
        assert_eq!(dry, std::fs::read(silent).unwrap());
        let no_nature = std::fs::read(no_nature).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let stride = 44_100 * 4;
        assert_eq!(dry.len(), 44 + 15 * stride);
        assert_eq!(dry[..44 + stride / 2], wet[..44 + stride / 2]);
        for second in [2, 5, 8] {
            let offset = 44 + second * stride;
            assert_ne!(dry[offset..offset + stride], wet[offset..offset + stride]);
        }
        assert_eq!(dry[44 + stride * 14..], wet[44 + stride * 14..]);
        assert_eq!(no_nature[..44 + stride * 3], wet[..44 + stride * 3]);
        assert_ne!(
            no_nature[44 + stride * 5..44 + stride * 6],
            wet[44 + stride * 5..44 + stride * 6]
        );
    }

    #[test]
    fn aeterna_meters_live_stereo_and_clears_on_mute() {
        let (_, rx) = mpsc::sync_channel(1);
        let (_, moods) = mpsc::sync_channel(1);
        let meter = Arc::new(AtomicU32::new(0));
        let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
        source.aeterna_meter = Some(Arc::clone(&meter));
        source.aeterna_controls = AeternaControls {
            active: true,
            underlay: false,
            cue: 2,
            nature: true,
            weather: Default::default(),
            nature_only: false,
            gain: 0.8,
        };
        for _ in 0..22_050 {
            source.synthesize_stereo_frame();
        }
        let level = f32::from_bits(meter.load(Ordering::Relaxed));
        assert!((0.001..0.26).contains(&level));
        source.muted = true;
        assert_eq!(source.synthesize_stereo_frame(), (0.0, 0.0));
        assert_eq!(meter.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn aeterna_captures_a_downloadable_stereo_pcm_excerpt() {
        let path =
            std::env::temp_dir().join(format!("noema-aeterna-test-{}.wav", std::process::id()));
        capture_aeterna(&path, 2, true).unwrap();
        let wav = std::fs::read(&path).unwrap();
        assert_eq!(
            capture_aeterna(&path, 0, false).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&path).unwrap(), wav);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 44_100 * 4 * 12);
        let peak = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c).unsigned_abs())
            .max()
            .unwrap();
        assert!((100..14_000).contains(&peak));
    }

    #[test]
    fn native_frames_follow_device_format_and_channel_count() {
        let mut mono = [0_i16; 2];
        let peak = write_device_frames(&mut mono, 1, || (0.5, -0.25));
        assert_eq!(peak, 0.125);
        assert_eq!(mono, [4096; 2]);
        let mut surround = [0_u16; 8];
        let peak = write_device_frames(&mut surround, 4, || (0.5, -0.5));
        assert_eq!(peak, 0.5);
        assert_eq!(
            surround,
            [49152, 16384, 32768, 32768, 49152, 16384, 32768, 32768]
        );
    }

    #[test]
    #[ignore = "opens the system default audio device; use an isolated native test sink"]
    fn native_output_callback_delivers_music_interaction_and_diagnostic_samples() {
        use std::thread::sleep;
        fn wait(mut predicate: impl FnMut() -> bool) {
            let timeout = Instant::now() + Duration::from_secs(3);
            while Instant::now() < timeout {
                if predicate() {
                    return;
                }
                sleep(Duration::from_millis(1));
            }
            panic!("Did not observe expected native audio callback state");
        }
        let mut engine = SoundEngine::new(0.8, false);
        wait(|| engine.output_available());
        println!("{}", engine.output_status());
        let peak = || engine.output_probe().1;
        engine.play_genome_sound(NodeSoundKind::OcularCore, &signature(), 2, 0., 1.);
        wait(|| peak() > 0.025);
        sleep(Duration::from_secs(2));
        let settings = crate::aeterna::GardenSettings {
            playing: true,
            ..Default::default()
        };
        engine.update_aeterna(true, settings);
        engine.update_drone(&signature(), 0., 0.);
        wait(|| engine.aeterna_level() > 0.004 && peak() > 0.004);
        assert!(engine.test_output());
        wait(|| peak() > 0.08);
        engine.muted = true;
        engine.update_drone(&signature(), 0., 0.);
        wait(|| engine.output_probe().0 > 0 && engine.output_probe().1 == 0.);
        assert!(!engine.test_output());
        engine.retry_output();
        wait(|| engine.output_available());
    }

    fn signature() -> SonicGenome {
        SonicGenome {
            root_freq: 110.0,
            scale_id: 0,
            fm_ratio: 1.5,
            fm_brightness: 1.0,
            timbre: TimbreFamily::GlassBell,
            rhythm_density: 0.5,
            chord_interval: 1.5,
        }
    }

    #[test]
    fn cathedral_taps_use_their_sample_offsets_and_muting_skips_the_queue() {
        use noema_core::Vec2;
        let strike = Strike::plan(
            Vec2::ZERO,
            Vec2::new(-25., 34.),
            Vec2::new(117., -49.),
            true,
        )
        .unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        let mut engine = SoundEngine {
            stream: None,
            output_probe: Arc::default(),
            output_detail: String::new(),
            callback_deadline: None,
            stalled: false,
            last_callback: 0,
            tx: Some(tx),
            mood_tx: None,
            aeterna_controls: Cell::default(),
            aeterna_meter: Arc::default(),
            muted: true,
            master_volume: 0.75,
        };
        assert!(!engine.cathedral(&signature(), strike) && rx.try_recv().is_err());
        engine.muted = false;
        assert!(engine.cathedral(&signature(), strike));
        assert!(!engine.cathedral(&signature(), strike)); // atomic and bounded
        let (_, moods) = mpsc::sync_channel(1);
        let mut mixer = TactileSynthSource::new(rx, moods, false, 0.75);
        let mut seen = [None; 4];
        let mut room_peak: f32 = 0.;
        for frame in 0..44100 {
            let (l, r) = mixer.synthesize_stereo_frame();
            room_peak = room_peak.max(l.abs()).max(r.abs());
            for (i, slot) in seen.iter_mut().enumerate() {
                if slot.is_none() && mixer.voices[i].phase > 0. {
                    *slot = Some(frame);
                }
                assert!(!mixer.voices[i].protected_turn);
            }
        }
        let expected = [
            Some(0),
            strike.taps[0].map(|t| 44100 * u32::from(t.delay_ms) / 1000),
            strike.taps[1].map(|t| 44100 * u32::from(t.delay_ms) / 1000),
            strike.taps[2].map(|t| 44100 * u32::from(t.delay_ms) / 1000),
        ];
        assert_eq!(seen, expected);
        assert!((0.01..0.48).contains(&room_peak));
    }

    #[test]
    fn wilds_duet_keeps_each_speaker_path_and_reply_onset_in_one_native_packet() {
        use eidolith::{
            resonance_acoustics::trace_acoustic_path,
            worldforge::cosmogenesis::materials::CosmoMatter,
        };
        let dry = trace_acoustic_path(-5, 0, 0, 0, |_, _| CosmoMatter::Air);
        let canopy = trace_acoustic_path(5, 0, 0, 0, |x, y| {
            if (1..=8).contains(&x) && (-4..=4).contains(&y) {
                CosmoMatter::Timber
            } else {
                CosmoMatter::Air
            }
        });
        let a = Genome::from_seed(41);
        let b = Genome::from_seed(97);
        let vanilla = encounter_voices((&a, -0.5), (&b, 0.4), 0.65);
        let AudioEvent::SpatialDuet([(first, clear), (reply, sheltered)]) =
            spatial_duet_event([(&b, 0.4, canopy), (&a, -0.5, dry)], 0.65)
        else {
            panic!("expected one spatial chorus packet");
        };
        let direct_a = first[0].unwrap();
        let direct_b = reply[0].unwrap();
        assert_eq!(direct_a.freq, vanilla[0].freq);
        assert_eq!(direct_b.freq, vanilla[1].freq);
        assert_eq!(direct_a.delay_ms, vanilla[0].delay_ms);
        assert_eq!(direct_b.delay_ms, vanilla[1].delay_ms);
        assert!(direct_a.pan < 0. && direct_b.pan > 0.);
        assert_eq!(clear, 1.);
        assert!(sheltered < clear && direct_b.amplitude < vanilla[1].amplitude);
        for reflection in reply[1..].iter().flatten() {
            assert!(reflection.delay_ms > direct_b.delay_ms);
        }
    }

    #[test]
    fn resonance_waystone_preserves_pitch_and_emits_bounded_native_reflections() {
        use eidolith::{
            resonance_acoustics::trace_acoustic_path,
            worldforge::cosmogenesis::materials::CosmoMatter,
        };
        let open = trace_acoustic_path(2, 0, -6, 0, |_, _| CosmoMatter::Air);
        let canopy = trace_acoustic_path(2, 0, -6, 0, |x, y| {
            if (0..=3).contains(&x) && (-3..=3).contains(&y) {
                CosmoMatter::Timber
            } else {
                CosmoMatter::Air
            }
        });
        let signal = VoiceSignal {
            freq: 370.,
            freq_end: 350.,
            pan: 0.55,
            amplitude: 0.11,
            decay_sec: 0.055,
            fm_index: 1.4,
            fm_ratio: 2.0,
            noise_mix: 0.018,
            delay_ms: 0,
        };
        let dry = spatial_waystone_event(signal, open);
        let wet = spatial_waystone_event(signal, canopy);
        let AudioEvent::SpatialWaystone(voices, brightness) = wet else {
            panic!("expected a spatial waystone packet");
        };
        let [Some(direct), Some(first), Some(second)] = voices else {
            panic!("expected exactly two reflections inside the canopy");
        };
        assert_eq!(direct.freq, signal.freq);
        assert_eq!(direct.freq_end, signal.freq_end);
        assert_eq!(direct.fm_ratio, signal.fm_ratio);
        assert!(brightness < 1.);
        assert!(direct.pan > 0. && direct.amplitude < signal.amplitude);
        assert!(first.delay_ms > 0 && second.delay_ms > first.delay_ms);
        assert!(direct.amplitude + first.amplitude + second.amplitude < 0.15);

        let render = |evt| {
            let (tx, rx) = mpsc::sync_channel(1);
            let (_mood, moods) = mpsc::sync_channel(1);
            let mut synth = TactileSynthSource::new(rx, moods, false, 0.78);
            synth.drone_root = 0.;
            tx.try_send(evt).expect("empty spatial note queue");
            let mut onset = 0_f32;
            let mut reflections = 0_f32;
            for frame in 0..9_000 {
                let (l, r) = synth.synthesize_stereo_frame();
                assert!(l.is_finite() && r.is_finite());
                let peak = l.abs().max(r.abs());
                if frame < 2_000 {
                    onset = onset.max(peak);
                } else if frame > 3_950 {
                    reflections = reflections.max(peak);
                }
            }
            (onset, reflections)
        };
        let (dry_onset, dry_tail) = render(dry);
        let (wet_onset, wet_tail) = render(wet);
        assert!(0. < wet_onset && wet_onset < dry_onset);
        assert!(wet_tail > dry_tail + 0.000_1);
    }

    #[test]
    fn closed_frontier_callback_writes_only_audio_format_silence() {
        let mut floats = [0.9_f32; 12];
        let mut unsigned = [0_u16; 12];
        let forbidden = || panic!("closed Frontier callback sampled the synth");
        assert_eq!(
            write_frontier_guarded_frames(&mut floats, 2, true, forbidden),
            0.
        );
        assert_eq!(
            write_frontier_guarded_frames(&mut unsigned, 2, true, forbidden),
            0.
        );
        assert_eq!(floats, [0.; 12]);
        assert_eq!(unsigned, [32_768_u16; 12]);
        assert_eq!(
            write_frontier_guarded_frames(&mut floats, 2, false, || (0.2, -0.4)),
            0.4
        );
        let (frames, tail) = floats.as_chunks::<2>();
        assert!(tail.is_empty() && frames.iter().all(|f| *f == [0.2, -0.4]));
    }

    #[test]
    fn frontier_generated_river_and_dry_spawn_sound_distinct_in_native_mixer() {
        use crate::{frontier_preview::surface::Surface, frontier_sound::profile};
        let surface = Surface::new(41);
        let river = surface.fixture_route().unwrap().0;
        let dry = surface.spawn();
        let render = |at| {
            let (_tx, rx) = mpsc::sync_channel(1);
            let (_mood, moods) = mpsc::sync_channel(1);
            let mut synth = TactileSynthSource::new(rx, moods, false, 0.52);
            synth.drone_root = 0.;
            synth.aeterna_controls = frontier_score_controls(profile(&surface, at));
            let start = Instant::now();
            let mut peak = 0_f32;
            let mut checksum = 0_f64;
            for i in 1..=44_100 {
                let (l, r) = synth.synthesize_stereo_frame();
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                checksum += f64::from(l - r) / (i % 41 + 1) as f64;
            }
            eprintln!(
                "Frontier 44,100 stereo frames: {:.3} ms; peak {peak:.8}",
                start.elapsed().as_secs_f64() * 1_000.
            );
            assert!((0.000_1..=0.15).contains(&peak));
            (peak, checksum)
        };
        let wet_mix = render(river);
        let dry_mix = render(dry);
        assert_eq!(wet_mix, render(river));
        assert_ne!(wet_mix, dry_mix);
    }

    fn voice_freq(event: AudioEvent) -> f32 {
        match event {
            AudioEvent::TriggerVoice { freq, .. } => freq,
            _ => panic!("expected a pitched voice"),
        }
    }

    #[test]
    fn anatomical_keys_ticks_and_membranes_form_three_distinct_native_voices() {
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
        let engine = SoundEngine {
            stream: None,
            output_probe: Arc::default(),
            output_detail: String::new(),
            callback_deadline: None,
            stalled: false,
            last_callback: 0,
            tx: Some(tx),
            mood_tx: None,
            aeterna_controls: Cell::default(),
            aeterna_meter: Arc::default(),
            muted: false,
            master_volume: 0.75,
        };
        let tune = signature();
        for kind in [
            NodeSoundKind::ResonantKey,
            NodeSoundKind::DigitalTick,
            NodeSoundKind::MembraneTone,
        ] {
            engine.play_genome_sound(kind, &tune, 0, -0.4, 0.8);
        }
        let voices: Vec<_> = rx
            .try_iter()
            .map(|event| match event {
                AudioEvent::TriggerVoice {
                    freq,
                    freq_end,
                    decay_sec,
                    noise_mix,
                    ..
                } => (freq, freq_end, decay_sec, noise_mix),
                _ => panic!("Expected native tactile note"),
            })
            .collect();
        assert_eq!(voices.len(), 3);
        assert_eq!(voices[0].0, voices[0].1);
        assert!(voices[1].0 > voices[2].0 && voices[2].0 > voices[0].0);
        assert!(voices[1].2 < voices[0].2 && voices[0].2 < voices[2].2);
        assert!(voices[1].3 > voices[0].3);
    }

    #[test]
    fn duets_keep_each_participants_scale_pan_and_timed_answer() {
        let mut a = Genome::from_seed(17);
        let mut b = Genome::from_seed(42);
        a.sonic.root_freq = 133.0;
        a.sonic.scale_id = 2;
        a.sonic.timbre = TimbreFamily::GlassBell;
        b.sonic.root_freq = 221.0;
        b.sonic.scale_id = 11;
        b.sonic.timbre = TimbreFamily::ChitinPercussion;
        let pair = encounter_voices((&a, -0.65), (&b, 0.55), 0.8);
        assert_eq!(pair, encounter_voices((&b, 0.55), (&a, -0.65), 0.8));
        assert!(SCALES[2]
            .iter()
            .any(|r| (133.0 * r - pair[0].freq).abs() < 0.001));
        assert!(SCALES[11]
            .iter()
            .any(|r| (221.0 * r - pair[1].freq).abs() < 0.001));
        assert_eq!([pair[0].pan, pair[1].pan], [-0.65, 0.55]);
        assert_ne!(pair[0].noise_mix, pair[1].noise_mix);
        assert!(pair[1].delay_ms >= 80);
        b.sonic.root_freq = 148.0;
        assert_ne!(
            pair[1].freq,
            encounter_voices((&a, -0.65), (&b, 0.55), 0.8)[1].freq
        );

        let (tx, rx) = mpsc::sync_channel(1);
        let (_, moods) = mpsc::sync_channel(1);
        let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
        tx.try_send(AudioEvent::Duet(pair)).unwrap();
        for _ in 0..(44_100 * u32::from(pair[1].delay_ms) / 1_000) {
            let (left, right) = source.synthesize_stereo_frame();
            assert!(left.is_finite() && right.is_finite());
            assert_eq!(source.voices[1].phase, 0.0);
        }
        assert!(source.voices[0].phase > 0.0);
        let _ = source.synthesize_stereo_frame();
        assert!(source.voices[1].phase > 0.0);
    }

    #[test]
    fn protected_turns_survive_touch_bursts_and_over_budget_turns_are_not_split() {
        let (_, rx) = mpsc::sync_channel(1);
        let (_, moods) = mpsc::sync_channel(1);
        let mut source = TactileSynthSource::new(rx, moods, false, 0.78);
        let signal = VoiceSignal {
            freq: 220.,
            freq_end: 220.,
            pan: 0.,
            amplitude: 0.1,
            decay_sec: 0.15,
            fm_index: 0.6,
            fm_ratio: 1.,
            noise_mix: 0.,
            delay_ms: 600,
        };
        let pair = [signal; 3];
        source.start_exchange(pair, Some(pair));
        let delay = source.voices[5].delay_frames;
        let mut transient = signal;
        transient.delay_ms = 0;
        transient.freq = 380.;
        for _ in 0..264 {
            source.start_transient(transient);
        }
        assert!(source.voices[..6]
            .iter()
            .all(|v| v.protected_turn && v.delay_frames == delay && v.freq_start == 220.));
        source.start_exchange(pair, Some(pair));
        source.start_exchange(pair, Some(pair));
        assert_eq!(
            source
                .voices
                .iter()
                .filter(|v| v.active && v.protected_turn)
                .count(),
            18
        );
        let mutated = [VoiceSignal {
            freq: 469.,
            ..signal
        }; 3];
        source.start_exchange(mutated, Some(mutated));
        assert!(source.voices.iter().all(|v| v.freq_start != 469.));
        assert_eq!(
            source
                .voices
                .iter()
                .filter(|v| v.active && v.protected_turn)
                .count(),
            18
        );
        assert!(source
            .voices
            .iter()
            .any(|v| v.active && !v.protected_turn && v.freq_start == 380.));
    }

    #[test]
    fn a_slow_answer_reaches_the_real_mixer_on_three_distinct_sample_frames() {
        const RATE: u32 = 44_100;
        let (tx, rx) = mpsc::sync_channel(1);
        let (mood_tx, moods) = mpsc::sync_channel(1);
        let engine = SoundEngine {
            stream: None,
            output_probe: Arc::default(),
            output_detail: String::new(),
            callback_deadline: None,
            stalled: false,
            last_callback: 0,
            tx: Some(tx),
            mood_tx: Some(mood_tx),
            aeterna_controls: Cell::default(),
            aeterna_meter: Arc::default(),
            muted: false,
            master_volume: 0.77,
        };
        let g = Genome::from_seed(771);
        let mut call = noema_core::phoneme::compose(&g, noema_core::phoneme::Cue::Invite, 0.);
        let mut reply = noema_core::phoneme::compose(&g, noema_core::phoneme::Cue::Greet, 0.);
        call.spacing_ms = 184;
        reply.spacing_ms = 184;
        reply = reply.with_cadence(noema_core::rhythm::Cadence::LateStart);
        engine.tone_exchange((&g.sonic, -0.8, call), Some((&g.sonic, 0.8, reply)));
        let mut synth = TactileSynthSource::new(rx, moods, false, 0.77);
        let mut onsets = [None; 6];
        for frame in 0..RATE {
            let (left, right) = synth.synthesize_stereo_frame();
            assert!(left.is_finite() && right.is_finite());
            for (i, t) in onsets.iter_mut().enumerate() {
                if t.is_none() && synth.voices[i].phase > 0. {
                    *t = Some(frame);
                }
            }
        }
        assert_eq!(
            onsets,
            std::array::from_fn(|i| {
                let ms = if i < 3 {
                    call.offset_ms(i)
                } else {
                    call.response_start_ms() + reply.offset_ms(i - 3)
                };
                Some(RATE * u32::from(ms) / 1000)
            })
        );
        assert_eq!(onsets[3], Some(26_151)); // 593 ms.
        assert_eq!(onsets[5], Some(42_380)); // 961 ms.
    }

    #[test]
    fn native_capture_has_bounded_stereo_sound_and_smooth_boundaries() {
        let a = Genome::from_seed(17);
        let b = Genome::from_seed(42);
        let c = Genome::crossbreed(&a, &b, 989);
        let mut wav = Vec::new();
        write_duets(&mut wav, [&a, &b, &c]).unwrap();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + 7 * 44_100 * 4);
        let mut separated = 0;
        let mut peak = 0;
        for (i, pcm) in wav[44..].as_chunks::<4>().0.iter().enumerate() {
            let l = i16::from_le_bytes([pcm[0], pcm[1]]) as i32;
            let r = i16::from_le_bytes([pcm[2], pcm[3]]) as i32;
            let frame_peak = l.abs().max(r.abs());
            peak = peak.max(frame_peak);
            separated += usize::from((l - r).abs() > 200);
            if !(750..7 * 44_100 - 750).contains(&i) {
                assert!(frame_peak < 35);
            }
        }
        assert!((600..24_000).contains(&peak));
        assert!(separated > 4_410);
    }

    #[test]
    fn inherited_gait_cells_are_deterministic_quantized_and_timbre_specific() {
        let sonic = signature();
        let score = |sonic: &SonicGenome| {
            std::array::from_fn::<_, 4, _>(|joint| voice_freq(gait_voice(sonic, joint, 0.0, 0.45)))
        };
        assert_eq!(score(&sonic), [110.0, 137.5, 165.0, 137.5]);
        assert_eq!(
            voice_freq(gait_voice(&sonic, 5, -0.9, 1.5)),
            score(&sonic)[1]
        );
        assert_ne!(
            score(&SonicGenome {
                timbre: TimbreFamily::WindFilament,
                ..sonic
            }),
            score(&sonic)
        );
        assert_ne!(
            score(&SonicGenome {
                scale_id: 1,
                ..sonic
            }),
            score(&sonic)
        );
    }

    #[test]
    fn locomotion_adds_a_quiet_pitched_voice_without_replacing_the_contact() {
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
        let engine = SoundEngine {
            stream: None,
            output_probe: Arc::default(),
            output_detail: String::new(),
            callback_deadline: None,
            stalled: false,
            last_callback: 0,
            tx: Some(tx),
            mood_tx: None,
            aeterna_controls: Cell::default(),
            aeterna_meter: Arc::default(),
            muted: false,
            master_volume: 0.78,
        };
        engine.play_genome_sound(NodeSoundKind::Footstep, &signature(), 2, -0.4, 0.45);
        match (rx.try_recv().unwrap(), rx.try_recv().unwrap()) {
            (
                AudioEvent::TriggerVoice {
                    freq: contact,
                    freq_end: tail,
                    ..
                },
                AudioEvent::TriggerVoice {
                    freq,
                    freq_end,
                    pan,
                    amplitude,
                    ..
                },
            ) => {
                assert!(contact > tail);
                assert_eq!(freq, 165.0);
                assert_eq!(freq, freq_end);
                assert_eq!(pan, -0.4);
                assert!((0.0..0.02).contains(&amplitude));
            }
            _ => panic!("expected original contact and pitched gait voices"),
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn voice_flood_is_bounded_and_does_not_delay_mute() {
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_VOICES);
        let (mood_tx, mood_rx) = mpsc::sync_channel(1);
        let mut source = TactileSynthSource::new(rx, mood_rx, false, 0.78);
        let note = gait_voice(&signature(), 0, 0.0, 0.45);
        for _ in 0..MAX_QUEUED_VOICES {
            tx.try_send(note).unwrap();
        }
        assert!(matches!(
            tx.try_send(note),
            Err(mpsc::TrySendError::Full(_))
        ));
        mood_tx
            .try_send(AudioEvent::SetDroneMood {
                root_freq: 70.0,
                fm_ratio: 1.5,
                shimmer: 0.0,
                warmth: 0.0,
                muted: true,
                master_volume: 0.8,
                aeterna: AeternaControls::default(),
            })
            .unwrap();
        assert_eq!(source.synthesize_stereo_frame(), (0.0, 0.0));
        assert_eq!(
            source.voices.iter().filter(|voice| voice.active).count(),
            VOICE_EVENTS_PER_FRAME
        );
    }

    #[test]
    fn saved_mute_applies_to_first_frame_and_invalid_audio_parameters_cannot_poison_delay() {
        let (tx, rx) = mpsc::channel();
        let (mood_tx, mood_rx) = mpsc::channel();
        let mut source = TactileSynthSource::new(rx, mood_rx, true, 0.78);
        tx.send(AudioEvent::TriggerVoice {
            freq: f32::NAN,
            freq_end: f32::INFINITY,
            pan: f32::NAN,
            amplitude: 0.25,
            decay_sec: f32::NEG_INFINITY,
            fm_index: f32::NAN,
            fm_ratio: f32::NAN,
            noise_mix: f32::NAN,
        })
        .unwrap();
        assert_eq!(source.synthesize_stereo_frame(), (0.0, 0.0));
        mood_tx
            .send(AudioEvent::SetDroneMood {
                root_freq: f32::NAN,
                fm_ratio: f32::NAN,
                shimmer: f32::NAN,
                warmth: f32::NAN,
                muted: false,
                master_volume: 0.5,
                aeterna: AeternaControls::default(),
            })
            .unwrap();
        let mut audible = false;
        for _ in 0..22_050 {
            let (l, r) = source.synthesize_stereo_frame();
            assert!(l.is_finite() && r.is_finite() && l.abs() <= 0.425 && r.abs() <= 0.425);
            audible |= l.abs() > 0.01 && r.abs() > 0.01;
        }
        assert!(audible);
    }

    #[test]
    fn muted_synth_outputs_silence_while_voice_envelopes_continue() {
        let (tx, rx) = mpsc::channel();
        let (mood_tx, mood_rx) = mpsc::channel();
        let mut source = TactileSynthSource::new(rx, mood_rx, false, 0.78);
        tx.send(AudioEvent::TriggerVoice {
            freq: 440.0,
            freq_end: 220.0,
            pan: 0.0,
            amplitude: 0.2,
            decay_sec: 0.2,
            fm_index: 1.0,
            fm_ratio: 2.0,
            noise_mix: 0.0,
        })
        .unwrap();
        mood_tx
            .send(AudioEvent::SetDroneMood {
                root_freq: 73.0,
                fm_ratio: 1.5,
                shimmer: 0.2,
                warmth: 0.5,
                muted: true,
                master_volume: 0.8,
                aeterna: AeternaControls::default(),
            })
            .unwrap();

        assert_eq!(source.synthesize_stereo_frame(), (0.0, 0.0));
        assert!(source.voices[0].env > 0.001);
        assert!(source.voices[0].active);
    }

    #[test]
    fn active_synth_stays_finite_and_respects_volume() {
        let (tx, rx) = mpsc::channel();
        let (mood_tx, mood_rx) = mpsc::channel();
        let mut source = TactileSynthSource::new(rx, mood_rx, false, 0.78);
        mood_tx
            .send(AudioEvent::SetDroneMood {
                root_freq: 110.0,
                fm_ratio: 1.5,
                shimmer: 0.4,
                warmth: 0.6,
                muted: false,
                master_volume: 0.25,
                aeterna: AeternaControls::default(),
            })
            .unwrap();
        tx.send(AudioEvent::TriggerVoice {
            freq: 880.0,
            freq_end: 110.0,
            pan: 0.8,
            amplitude: 0.28,
            decay_sec: 0.4,
            fm_index: 5.0,
            fm_ratio: 3.0,
            noise_mix: 0.5,
        })
        .unwrap();
        for _ in 0..256 {
            let (left, right) = source.synthesize_stereo_frame();
            assert!(left.is_finite() && right.is_finite());
            assert!(left.abs() <= 0.25 && right.abs() <= 0.25);
        }
    }
}

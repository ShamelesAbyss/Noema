//! Experimental offline recovery of the three Sanctuary cues from waveform
//! samples, not packet labels. The caller supplies three isolated note windows.
//! No automatic onset detection, microphone, or live audio-thread integration.
use crate::phoneme::{self, Cue};

const START_HZ: f64 = 70.;
const STEP_HZ: f64 = 5.;
const BINS: usize = 171; // 70 through 920 Hz, including margins at both ends.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveCue {
    pub cue: Cue,
    pub frequencies_hz: [f32; 3],
    /// Lowest per-note spectral concentration, not a probability.
    pub concentration: f32,
}

/// Decode 40–120 ms windows of normalized mono PCM (8–96 kHz).
///
/// A small, fixed Hann-windowed Goertzel bank finds each fundamental. Silence,
/// strongly split in-band peaks, diffuse energy, invalid PCM, and unknown
/// interval patterns are rejected. Close-frequency overlap, identical pitches,
/// and heavily modulated timbres cannot necessarily be separated.
pub fn decode_windows(notes: [&[f32]; 3], sample_rate: u32) -> Option<WaveCue> {
    if !(8_000..=96_000).contains(&sample_rate) {
        return None;
    }
    let mut frequencies_hz = [0.; 3];
    let mut concentration = 1.0_f32;
    for (index, note) in notes.into_iter().enumerate() {
        let (pitch, clarity) = estimate(note, sample_rate)?;
        frequencies_hz[index] = pitch as f32;
        concentration = concentration.min(clarity as f32);
    }
    Some(WaveCue {
        cue: phoneme::decode(frequencies_hz)?,
        frequencies_hz,
        concentration,
    })
}

fn estimate(samples: &[f32], sample_rate: u32) -> Option<(f64, f64)> {
    use std::f64::consts::TAU;
    let rate = f64::from(sample_rate);
    let duration = samples.len() as f64 / rate;
    if !(0.040..=0.120).contains(&duration) || samples.iter().any(|x| !(-1.0..=1.0).contains(x)) {
        return None;
    }
    let mean = samples.iter().map(|&x| f64::from(x)).sum::<f64>() / samples.len() as f64;
    let mut energy = 0.;
    let mut weight = 0.;
    // Generate the Hann envelope once. RMS is measured after DC removal.
    let window: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let h = 0.5 - 0.5 * (TAU * i as f64 / (samples.len() - 1) as f64).cos();
            let y = f64::from(x) - mean;
            energy += h * y * y;
            weight += h;
            h * y
        })
        .collect();
    if energy / weight < 0.000_025 {
        return None;
    }
    let spectrum: [f64; BINS] = std::array::from_fn(|i| {
        let hz = START_HZ + STEP_HZ * i as f64;
        let coefficient = 2. * (TAU * hz / rate).cos();
        let (mut recent, mut previous) = (0.0, 0.0);
        for &sample in &window {
            let next = sample + coefficient * recent - previous;
            previous = recent;
            recent = next;
        }
        recent * recent + previous * previous - coefficient * recent * previous
    });
    let best = (0..BINS).max_by(|&a, &b| spectrum[a].total_cmp(&spectrum[b]))?;
    if !(1..BINS - 1).contains(&best) {
        return None;
    }
    let peak = spectrum[best];
    let concentration = (2. * peak / (weight * energy)).min(1.);
    let ambiguous = spectrum.iter().enumerate().any(|(i, &power)| {
        let gap_hz = i.abs_diff(best) as f64 * STEP_HZ;
        gap_hz >= 2.4 / duration && power >= 0.30 * peak
    });
    if concentration < 0.62 || ambiguous {
        return None;
    }
    // Local quadratic interpolation reduces grid quantization on transposition.
    let (left, right) = (spectrum[best - 1], spectrum[best + 1]);
    let curvature = left - 2. * peak + right;
    let offset = if curvature < 0. {
        (0.5 * (left - right) / curvature).clamp(-0.5, 0.5)
    } else {
        0.
    };
    Some((START_HZ + STEP_HZ * (best as f64 + offset), concentration))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(pitch: f32, rate: u32, overlap: Option<f32>, noise: f32) -> Vec<f32> {
        use std::f32::consts::TAU;
        let mut rng = 219_u32;
        (0..rate / 17)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let voice = |f: f32| {
                    if f > 0. {
                        (TAU * f * t + 0.31).sin()
                    } else {
                        0.
                    }
                };
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let variation = (rng >> 8) as f32 * (2. / 16_777_215.) - 1.;
                let envelope = (t * 230.).min(1.) * (1. - 6. * t);
                envelope
                    * (0.36 * voice(pitch)
                        + overlap.map_or(0., |f| 0.28 * voice(f))
                        + noise * variation)
            })
            .collect()
    }

    fn cue(notes: [f32; 3], rate: u32, overlap: Option<f32>, noise: f32) -> Option<WaveCue> {
        let buffers = notes.map(|f| render(f, rate, overlap, noise));
        decode_windows([&buffers[0], &buffers[1], &buffers[2]], rate)
    }

    #[test]
    fn resolves_transposed_cues_from_noisy_pcm_without_packet_labels() {
        for signal in Cue::ALL {
            for (rate, root) in [(8_000, 145.), (44_100, 228.), (48_000, 440.)] {
                let notes = signal.encode(root);
                let decoded = cue(notes, rate, None, 0.12).unwrap();
                assert_eq!(decoded.cue, signal);
                assert!(decoded.concentration > 0.83);
                for (ideal, measured) in notes.into_iter().zip(decoded.frequencies_hz) {
                    assert!((ideal - measured).abs() < 1.0, "{ideal} vs {measured}");
                }
            }
        }
    }

    #[test]
    fn declines_unfamiliar_intervals_overlap_silence_noise_and_malformed_pcm() {
        let rate = 8_000;
        let pitches = Cue::Invite.encode(220.);
        assert!(cue([200., 200., 200.], rate, None, 0.).is_none());
        assert!(cue(pitches, rate, Some(690.), 0.).is_none());
        let silence = [0.0; 400];
        let noise = render(0., rate, None, 0.5);
        assert!(decode_windows([&noise; 3], rate).is_none());
        assert!(decode_windows([&silence; 3], rate).is_none());
        let mut invalid = silence;
        invalid[4] = f32::NAN;
        assert!(decode_windows([&invalid; 3], rate).is_none());
        assert!(decode_windows([&silence; 3], 1).is_none());
        assert!(decode_windows([&silence[..5]; 3], rate).is_none());
    }
}

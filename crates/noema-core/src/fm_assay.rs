//! Experimental matched-pitch test for known-onset native call recordings.
//! This identifies a cue from mono PCM without assuming the caller or cue.
//! Note onsets must be supplied independently; this is not a stream decoder.
use crate::phoneme::Cue;

const BASE_HZ: f64 = 70.;
const STEP_HZ: f64 = 2.5;
const BINS: usize = 341;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchedCall {
    pub cue: Cue,
    pub root_hz: f32,
    /// Minimum of the three matched spectral concentrations, not probability.
    pub weakest_note: f32,
}

/// Analyze three 28 ms windows beginning 4 ms after the marked onsets.
/// Mono normalized PCM, 8–96 kHz, at most two seconds. Returns no result for
/// weak, ambiguous, non-motif, or distinctly split in-band candidates. A clean
/// separated note can still dominate a quiet or nearby overlapping voice.
pub fn match_call(samples: &[f32], sample_rate: u32, starts: [usize; 3]) -> Option<MatchedCall> {
    if !(8_000..=96_000).contains(&sample_rate)
        || samples.len() > 2 * sample_rate as usize
        || samples.iter().any(|x| !(-1.0..=1.0).contains(x))
    {
        return None;
    }
    let rate = sample_rate as usize;
    if starts.windows(2).any(|pair| {
        !(rate * 42 / 1000..=rate * 240 / 1000).contains(&pair[1].saturating_sub(pair[0]))
    }) {
        return None;
    }
    let mut spectra = [[0.0; BINS]; 3];
    for (i, start) in starts.into_iter().enumerate() {
        let at = start.checked_add(4 * rate / 1000)?;
        let end = at.checked_add(28 * rate / 1000)?;
        spectra[i] = spectrum(samples.get(at..end)?, sample_rate)?;
    }
    let mut candidates = Cue::ALL.map(|cue| {
        let mut best = (0.0_f64, 0.0_f32, [0.0_f64; 3]);
        for i in 0..=118 {
            let root = 145. + 2.5 * i as f32;
            let measured = cue.encode(root).map(f64::from);
            let score = (0..3)
                .map(|j| power_at(&spectra[j], measured[j]))
                .fold(1.0, |total, x| total * x)
                .cbrt();
            if score > best.0 {
                best = (score, root, measured);
            }
        }
        (cue, best)
    });
    candidates.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    let [(cue, (score, root_hz, notes)), (_, (runner_up, _, _)), _] = candidates;
    if score < 0.71 || score - runner_up < 0.18 {
        return None;
    }
    let mut weakest_note = 1.0_f64;
    for (spec, pitch) in spectra.iter().zip(notes) {
        let fitted = power_at(spec, pitch);
        if fitted < 0.63 {
            return None;
        }
        // Compare to an unrelated peak, outside the broad main lobe of a
        // short Hann window. Close or quieter voices are not isolated here.
        if spec.iter().enumerate().any(|(i, &power)| {
            (BASE_HZ + STEP_HZ * i as f64 - pitch).abs() > 84.0 && power > 0.36 * fitted
        }) {
            return None;
        }
        weakest_note = weakest_note.min(fitted);
    }
    Some(MatchedCall {
        cue,
        root_hz,
        weakest_note: weakest_note as f32,
    })
}

fn power_at(spectrum: &[f64; BINS], hz: f64) -> f64 {
    let offset = ((hz - BASE_HZ) / STEP_HZ).clamp(0.0, (BINS - 2) as f64);
    let i = offset.floor() as usize;
    let w = offset.fract();
    spectrum[i] * (1. - w) + spectrum[i + 1] * w
}

fn spectrum(samples: &[f32], sample_rate: u32) -> Option<[f64; BINS]> {
    use std::f64::consts::TAU;
    let mean = samples.iter().map(|&x| f64::from(x)).sum::<f64>() / samples.len() as f64;
    let mut energy = 0.;
    let mut weight = 0.;
    let window: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let hann = 0.5 - 0.5 * (TAU * i as f64 / (samples.len() - 1) as f64).cos();
            let y = f64::from(x) - mean;
            energy += hann * y * y;
            weight += hann;
            hann * y
        })
        .collect();
    if energy / weight < 0.000_025 {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let hz = BASE_HZ + STEP_HZ * i as f64;
        let coefficient = 2. * (TAU * hz / f64::from(sample_rate)).cos();
        let (mut a, mut b) = (0.0, 0.0);
        for &sample in &window {
            (a, b) = (sample + coefficient * a - b, a);
        }
        (2. * (a * a + b * b - coefficient * a * b) / (weight * energy)).clamp(0., 1.)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(
        rate: u32,
        onsets: [usize; 3],
        notes: [f32; 3],
        mix: Option<[f32; 3]>,
        index: f32,
    ) -> Vec<f32> {
        use std::f32::consts::TAU;
        let sr = rate as f32;
        let voice = |f: f32, t: f32| {
            let env = (t * 400.).min(1.) * (-58. * (t - 0.0025).max(0.)).exp();
            (TAU * f * t + (TAU * f * 1.41 * t).sin() * index * env).sin() * env * 0.31
        };
        let mut rng: u32 = 930;
        let mut data = (0..rate / 2)
            .map(|i| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (rng >> 8) as f32 * (2. / 16_777_215.) - 1.;
                (TAU * 75. * i as f32 / sr).sin() * 0.007 + noise * 0.008
            })
            .collect::<Vec<_>>();
        for (j, at) in onsets.into_iter().enumerate() {
            for (i, out) in data[at..at + rate as usize * 7 / 100]
                .iter_mut()
                .enumerate()
            {
                let t = i as f32 / sr;
                *out += voice(notes[j], t) + mix.map_or(0., |other| voice(other[j], t));
            }
        }
        data
    }

    #[test]
    fn matched_fm_recovers_cues_and_rejects_fixed_noisy_and_conflicting_controls() {
        for rate in [8_000, 44_100, 96_000] {
            let starts = [43, 149, 307].map(|ms| ms * rate as usize / 1000);
            for root in [145., 231., 440.] {
                for cue in Cue::ALL {
                    let pcm = render(rate, starts, cue.encode(root), None, 0.8);
                    let found = match_call(&pcm, rate, starts).expect("carrier-dominant FM");
                    assert_eq!(found.cue, cue);
                    assert!((found.root_hz - root).abs() <= 2.5);
                }
            }
            let notes = Cue::Invite.encode(220.);
            let mixed = render(rate, starts, notes, Some(Cue::Settle.encode(398.)), 0.8);
            let unfamiliar = render(rate, starts, [220., 220., 220.], None, 0.8);
            let valid = render(rate, starts, notes, None, 0.8);
            let sideband_dominant = render(rate, starts, Cue::Invite.encode(231.), None, 1.5);
            assert!(match_call(&sideband_dominant, rate, starts).is_none());
            let silence = vec![0.; rate as usize / 2];
            assert!(match_call(&mixed, rate, starts).is_none());
            assert!(match_call(&unfamiliar, rate, starts).is_none());
            assert!(match_call(&silence, rate, starts).is_none());
            assert!(match_call(
                &valid,
                rate,
                [starts[0], starts[1], starts[2] + rate as usize / 19]
            )
            .is_none());
            assert!(match_call(&valid, rate, [starts[0], starts[2], starts[1]]).is_none());
            assert!(match_call(&valid, rate, [starts[0], starts[1], usize::MAX]).is_none());
        }
    }

    /// Opt-in reproduction: extract capture/anima-tone-exchange.wav from an
    /// independently verified NOEMA preview ZIP and set NOEMA_FM_WAV.
    #[test]
    #[ignore = "requires exact repository capture fixture"]
    fn known_onset_native_fm_capture() {
        let path = std::env::var("NOEMA_FM_WAV").expect("set NOEMA_FM_WAV to the capture path");
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[20..24], &[1, 0, 2, 0]); // PCM 16-bit stereo
        assert_eq!(
            u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            44_100
        );
        assert_eq!(&bytes[34..36], &[16, 0]);
        assert_eq!(&bytes[36..40], b"data");
        let mono = bytes[44..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|frame| {
                let left = i16::from_le_bytes([frame[0], frame[1]]);
                let right = i16::from_le_bytes([frame[2], frame[3]]);
                (f32::from(left) + f32::from(right)) / 65_536.
            })
            .collect::<Vec<_>>();
        let rate = 44_100;
        let offsets = [[0, 99, 198], [0, 100, 200], [0, 105, 210]];
        for (i, expected) in [Cue::Invite, Cue::Greet, Cue::Settle]
            .into_iter()
            .enumerate()
        {
            let base = rate / 3 + (rate * 13 / 10) * i;
            let lead = rate / 100;
            let window = &mono[base - lead..base + rate * 32 / 100];
            let at = offsets[i].map(|ms| lead + ms * rate / 1000);
            let found = match_call(window, rate as u32, at).unwrap();
            assert_eq!(found.cue, expected);
            println!("call {i}: {found:?}");
            let wrong = [at[0], at[1] + rate * 45 / 1000, at[2]];
            assert!(match_call(window, rate as u32, wrong).is_none());
        }
    }
}

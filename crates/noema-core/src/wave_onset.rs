//! Offline, monophonic onset assay for an isolated three-note passage.
//! Detects separated bursts via a block energy gate, not a continuous stream.
use crate::wave_language::{self, WaveCue};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetCue {
    /// Start of each active 2 ms block, in samples from the passage start.
    pub onset_samples: [usize; 3],
    pub decoded: WaveCue,
}

/// Infer three note windows from normalized mono PCM, then run the interval
/// decoder. Sample rates: 8–96 kHz. Maximum clip length: two seconds. Requires
/// three clearly separated bursts (roughly ≥44 ms active and ≥12 ms silent),
/// including room for 40 ms analysis per note. Intended for isolated research
/// recordings, not mixdown demultiplexing: overlapping tails can mask onsets,
/// simultaneous voices inside a burst may be rejected by the pitch decoder,
/// and quiet or coincident voices are not guaranteed to be detected.
pub fn decode_passage(samples: &[f32], sample_rate: u32) -> Option<OnsetCue> {
    if !(8_000..=96_000).contains(&sample_rate) || samples.len() > 2 * sample_rate as usize {
        return None;
    }
    let hop = (sample_rate as usize).div_ceil(500);
    // Over the shortest supported block an 80 Hz tone may be almost flat at a
    // peak; bridge brief envelope dips instead of looking for sign crossings.
    let mut peak = 0.0_f64;
    let mut energy = [0.0_f64; 1000];
    let blocks = samples.len().div_ceil(hop);
    for (i, block) in samples.chunks(hop).enumerate() {
        let mut sum = 0.;
        for &sample in block {
            if !(-1.0..=1.0).contains(&sample) {
                return None;
            }
            sum += f64::from(sample).powi(2);
        }
        energy[i] = sum / block.len() as f64;
        peak = peak.max(energy[i]);
    }
    let threshold = (peak * 0.025).max(0.000_064);
    let min_silent = 6; // 12–12.75 ms, depending on the sample rate.
    let analysis = (sample_rate as usize).div_ceil(25);
    let attack_skip = (sample_rate as usize).div_ceil(250);
    let mut spans = [(0, 0); 3];
    let mut count = 0;
    let mut first = None;
    let mut last_above = 0;
    for (i, &power) in energy[..blocks].iter().enumerate() {
        if power >= threshold {
            first.get_or_insert(i);
            last_above = i;
        } else if i >= last_above + min_silent {
            if let Some(start) = first.take() {
                *spans.get_mut(count)? = (start * hop, (last_above + 1) * hop);
                count += 1;
            }
        }
    }
    if first.is_some() || count != 3 {
        return None;
    }
    let mut windows = [&samples[0..0]; 3];
    let mut onsets = [0; 3];
    for (i, (start, end)) in spans.into_iter().enumerate() {
        let window = start + attack_skip..start + attack_skip + analysis;
        if window.end > end {
            return None;
        }
        windows[i] = samples.get(window)?;
        onsets[i] = start;
    }
    Some(OnsetCue {
        onset_samples: onsets,
        decoded: wave_language::decode_windows(windows, sample_rate)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phoneme::Cue;
    use std::f32::consts::TAU;

    fn fixture(rate: usize, pulses: &[(usize, usize, f32)], noise: f32) -> Vec<f32> {
        let mut rng = 24u32;
        let mut pcm = (0..rate * 3 / 5)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 8_388_607.5 - 1.) * noise
            })
            .collect::<Vec<_>>();
        for &(start_ms, length_ms, pitch) in pulses {
            let start = rate * start_ms / 1000;
            let length = rate * length_ms / 1000;
            for i in 0..length {
                let time = i as f32 / rate as f32;
                let remaining = (length - i) as f32 / rate as f32;
                let envelope = (time / 0.005).min(1.) * (remaining / 0.009).min(1.);
                pcm[start + i] += 0.36 * envelope * (TAU * pitch * time + 0.17).sin();
            }
        }
        pcm
    }

    #[test]
    fn measured_onsets_and_pitch_hold_across_pitches_sample_rates_and_jittered_gaps() {
        let mut max_ms = 0.0_f64;
        for rate in [8_000, 44_100, 48_000, 96_000] {
            for kind in Cue::ALL {
                for root in [145., 226., 440.] {
                    let notes = kind.encode(root);
                    for (j, starts) in [[17, 131, 290], [43, 181, 323]].into_iter().enumerate() {
                        let mut pulses =
                            std::array::from_fn::<_, 3, _>(|i| (starts[i], 59 + 3 * i, notes[i]));
                        let pcm = fixture(rate, &pulses, 0.014 + j as f32 * 0.015);
                        let found = decode_passage(&pcm, rate as u32).unwrap();
                        assert_eq!(found.decoded.cue, kind);
                        for (i, found_sample) in found.onset_samples.into_iter().enumerate() {
                            let expected = rate * starts[i] / 1000;
                            max_ms = max_ms
                                .max(found_sample.abs_diff(expected) as f64 * 1000. / rate as f64);
                        }
                        // The detector must not infer the known cue if a fourth,
                        // clean pulse appears at an otherwise valid spacing.
                        pulses[2].0 += 7;
                        let mut extra = pulses.to_vec();
                        extra.push((476, 62, 230.));
                        assert!(
                            decode_passage(&fixture(rate, &extra, 0.014), rate as u32).is_none()
                        );
                    }
                }
            }
        }
        println!("worst absolute onset error: {max_ms:.3} ms (216 onsets)");
        assert!(max_ms <= 4.0);
    }

    #[test]
    fn declines_merged_out_of_range_truncated_or_unknown_passages() {
        let rate = 8_000;
        for pulses in [
            [(12, 65, 220.), (70, 65, 330.), (170, 65, 440.)], // merged first two
            [(12, 65, 220.), (125, 65, 220.), (253, 65, 220.)], // no known intervals
            [(12, 18, 220.), (125, 65, 330.), (253, 65, 440.)], // too short
            [(12, 65, 220.), (125, 65, 330.), (540, 60, 440.)], // no trailing silence
        ] {
            assert!(decode_passage(&fixture(rate, &pulses, 0.0), rate as u32).is_none());
        }
        let mut pcm = fixture(rate, &[], 0.015);
        assert!(decode_passage(&pcm, rate as u32).is_none());
        pcm[1] = 1.5;
        assert!(decode_passage(&pcm, rate as u32).is_none());
        assert!(decode_passage(&vec![0.; 2 * rate + 1], rate as u32).is_none());
        assert!(decode_passage(&[], 100).is_none());
    }
}

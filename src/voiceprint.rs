//! Offline, marked synthetic voice study. Never reads a microphone, a sender ID,
//! genome, or routing data. Enrollment and queries both use native mixer PCM.
use crate::audio::render_voice_study;
use noema_core::{
    phoneme::{Cue, Phrase},
    TimbreFamily,
};
use serde::Serialize;
use std::{io, path::Path};

const RATE: usize = 44_100;
const BINS: u8 = 12;
const FIRST: usize = RATE * 3 / 1000;
const LAST: usize = RATE * 24 / 1000;

fn shade(bin: u8) -> f32 {
    0.42 + 0.10 * f32::from(bin)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Print {
    family: usize,
    bin: u8,
}

struct Bank {
    marks: [usize; 3],
    templates: Vec<(Print, Vec<f32>)>,
}

fn windows(audio: &[f32], marks: [usize; 3]) -> Option<Vec<f32>> {
    if audio.len() > RATE / 2 || audio.iter().any(|v| !(-1. ..=1.).contains(v)) {
        return None;
    }
    let mut out = Vec::with_capacity(3 * (LAST - FIRST));
    for at in marks {
        let clip = audio.get(at.checked_add(FIRST)?..at.checked_add(LAST)?)?;
        let mean = clip.iter().sum::<f32>() / clip.len() as f32;
        let energy = clip.iter().map(|v| (v - mean).powi(2)).sum::<f32>();
        if energy < 0.003 {
            return None;
        }
        out.extend(clip.iter().map(|v| (v - mean) / energy.sqrt()));
    }
    Some(out)
}

impl Bank {
    // Pitch and onset marks are independent inputs supplied by the study, not
    // estimated by this classifier. Compare timbre under identical marks.
    fn new(phrase: Phrase) -> Self {
        let marks = std::array::from_fn(|n| RATE * usize::from(phrase.offset_ms(n)) / 1000);
        let mut templates = Vec::with_capacity(6 * usize::from(BINS));
        for (family, timbre) in TimbreFamily::ALL.into_iter().enumerate() {
            for bin in 0..BINS {
                let pcm = render_voice_study(phrase, timbre, shade(bin), 0.);
                if let Some(frame) = windows(&pcm, marks) {
                    templates.push((Print { family, bin }, frame));
                }
            }
        }
        Self { marks, templates }
    }

    fn fingerprint(&self, pcm: &[f32]) -> Option<Print> {
        let query = windows(pcm, self.marks)?;
        let score = |probe: &[f32]| {
            let size = LAST - FIRST;
            query
                .chunks_exact(size)
                .zip(probe.chunks_exact(size))
                .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>())
                .fold(1.0_f32, f32::min)
        };
        let mut best = [(f32::NEG_INFINITY, 0); 6];
        for (print, probe) in &self.templates {
            let fit = score(probe);
            if fit > best[print.family].0 {
                best[print.family] = (fit, print.bin);
            }
        }
        let (family, &(fit, bin)) = best
            .iter()
            .enumerate()
            .max_by(|a, b| a.1 .0.total_cmp(&b.1 .0))?;
        let competitor = best
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != family)
            .map(|(_, (fit, _))| *fit)
            .fold(f32::NEG_INFINITY, f32::max);
        (fit >= 0.97 && fit - competitor >= 0.009).then_some(Print { family, bin })
    }
}

fn recognize(print: Option<Print>, roster: &[Option<Print>]) -> Option<usize> {
    let print = print?;
    let mut possible = roster.iter().enumerate().filter(|(_, known)| {
        known.is_some_and(|k| k.family == print.family && k.bin.abs_diff(print.bin) <= 1)
    });
    let idx = possible.next()?.0;
    possible.next().is_none().then_some(idx)
}

#[derive(Debug, Serialize)]
struct Study {
    schema: &'static str,
    input: &'static str,
    attempts: usize,
    correct: usize,
    wrong: usize,
    abstained: usize,
    unknown_rejected: usize,
    unknown_attempts: usize,
    twins_rejected: usize,
    overlap_rejected: usize,
    silence_rejected: usize,
    unlisted_acoustic_twin_matched_existing: bool,
}

fn run() -> Study {
    let phrase = |cue: Cue, root: f32, spacing_ms: u16, swing_ms: i8| Phrase {
        notes: cue.encode(root),
        spacing_ms,
        swing_ms,
        chamber: 0,
    };
    let train = phrase(Cue::Greet, 265., 118, 0);
    let bank = Bank::new(train);
    // The lab knows which synthetic source it rendered to score the trial.
    // The recognizer has only the six enrolled measurements, never the label.
    let render =
        |phrase, family, bin, pan| render_voice_study(phrase, family, shade(bin) + 0.024, pan);
    let roster: Vec<_> = TimbreFamily::ALL
        .into_iter()
        .map(|family| bank.fingerprint(&render(train, family, 4, 0.57)))
        .collect();
    let mut report = Study {
        schema: "noema.voiceprint.v1",
        input: "native mixer, exact supplied pitch and onset marks; offline only",
        attempts: 0,
        correct: 0,
        wrong: 0,
        abstained: 0,
        unknown_rejected: 0,
        unknown_attempts: 0,
        twins_rejected: 0,
        overlap_rejected: 0,
        silence_rejected: 0,
        unlisted_acoustic_twin_matched_existing: false,
    };
    for (cue, root, spacing, swing) in [
        (Cue::Invite, 337., 142, -23),
        (Cue::Settle, 408., 123, 17),
        (Cue::Greet, 295., 103, 11),
    ] {
        let trial = phrase(cue, root, spacing, swing);
        let bank = Bank::new(trial);
        for (index, family) in TimbreFamily::ALL.into_iter().enumerate() {
            let frames = render(trial, family, 4, -0.36);
            let print = bank.fingerprint(&frames);
            report.attempts += 1;
            match recognize(print, &roster) {
                Some(found) if found == index => report.correct += 1,
                Some(_) => report.wrong += 1,
                None => report.abstained += 1,
            }
            let unknown = render(trial, family, 10, -0.36);
            report.unknown_attempts += 1;
            report.unknown_rejected +=
                usize::from(recognize(bank.fingerprint(&unknown), &roster).is_none());
            if index == 0 {
                // Distinct specimens with identical sound cannot be told apart.
                let mut twins = roster.clone();
                twins.push(roster[index]);
                report.twins_rejected += usize::from(recognize(print, &twins).is_none());
                report.unlisted_acoustic_twin_matched_existing |=
                    recognize(print, &roster) == Some(index);
                let other = render(trial, TimbreFamily::ChitinPercussion, 8, 0.36);
                let overlap: Vec<_> = frames
                    .iter()
                    .zip(other)
                    .map(|(a, b)| (a + b) * 0.5)
                    .collect();
                report.overlap_rejected +=
                    usize::from(recognize(bank.fingerprint(&overlap), &roster).is_none());
                report.silence_rejected += usize::from(
                    recognize(bank.fingerprint(&vec![0.; frames.len()]), &roster).is_none(),
                );
            }
        }
    }
    report
}

pub(crate) fn capture(path: &Path) -> io::Result<()> {
    use std::io::Write;
    let data = serde_json::to_vec_pretty(&run()).map_err(io::Error::other)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(&data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognition_rejects_duplicates_near_twins_and_outside_roster() {
        let k = Print { family: 1, bin: 2 };
        let close = Print { family: 1, bin: 3 };
        let far = Print { family: 1, bin: 8 };
        assert_eq!(recognize(Some(k), &[None, Some(k)]), Some(1));
        for ambiguous in [k, close] {
            assert_eq!(recognize(Some(k), &[Some(k), Some(ambiguous)]), None);
        }
        assert_eq!(recognize(Some(far), &[Some(k)]), None);
        assert_eq!(recognize(None, &[Some(k)]), None);
    }

    #[test]
    fn native_mixer_voice_study_scores_held_out_phrases_and_reports_false_identity() {
        let r = run();
        assert!(r.correct >= 12 && r.wrong == 0, "{r:?}");
        assert!(r.unknown_rejected >= 15, "{r:?}");
        assert_eq!(r.silence_rejected, 3);
        assert_eq!(r.twins_rejected, 3);
        assert_eq!(r.overlap_rejected, 3, "{r:?}");
        assert!(r.unlisted_acoustic_twin_matched_existing, "{r:?}");
    }
}

//! Portable observations, separate from both inherited DNA and active trust.
use crate::{
    format_hex_seed,
    phoneme::{decode, Phrase},
    Genome, GENOME_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MAX_BYTES: usize = 192 * 1024;
const MAX_EVENTS: usize = 24;
const SCHEMA: &str = "noema.experience.v1";
fn is_zero(x: &i8) -> bool {
    *x == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Heard {
        voice: u64,
        notes_hz: [f32; 3],
        spacing_ms: u16,
        #[serde(default, skip_serializing_if = "is_zero")]
        swing_ms: i8,
    },
    Evidence {
        voice: u64,
        invite: bool,
        passed: bool,
    },
}

#[derive(Default)]
pub struct Journal {
    entries: VecDeque<Event>,
}

impl Journal {
    pub fn heard(&mut self, voice: u64, phrase: Phrase) {
        if voice != 0
            && decode(phrase.notes).is_some()
            && (72..=184).contains(&phrase.spacing_ms)
            && phrase.swing_ms.unsigned_abs() <= 45
            && crate::rhythm::classify(phrase.gaps()).is_some()
        {
            self.record(Event::Heard {
                voice,
                notes_hz: phrase.notes,
                spacing_ms: phrase.spacing_ms,
                swing_ms: phrase.swing_ms,
            });
        }
    }
    pub fn evidence(&mut self, voice: u64, invite: bool, passed: bool) {
        self.record(Event::Evidence {
            voice,
            invite,
            passed,
        });
    }
    fn record(&mut self, event: Event) {
        if self.entries.len() == MAX_EVENTS {
            self.entries.pop_front();
        }
        self.entries.push_back(event);
    }
    pub fn archive(&self, genome: &Genome, captured_unix: u64) -> Archive {
        Archive {
            schema: SCHEMA.into(),
            seed_hex: format_hex_seed(genome.seed),
            genome: genome.clone(),
            captured_unix,
            events: self.entries.iter().cloned().collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archive {
    schema: String,
    seed_hex: String,
    genome: Genome,
    pub captured_unix: u64,
    events: Vec<Event>,
}

impl Archive {
    fn check(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err("Unsupported experience schema; nothing was applied.".into());
        }
        if self.seed_hex != format_hex_seed(self.genome.seed)
            || self.genome.generator_version != GENOME_VERSION
        {
            return Err("Experience genome identity/version does not match its envelope.".into());
        }
        if self.events.len() > MAX_EVENTS {
            return Err("Too many observations in the experience archive.".into());
        }
        for e in &self.events {
            match e {
                Event::Heard {
                    voice,
                    notes_hz,
                    spacing_ms,
                    swing_ms,
                } if *voice > 0
                    && decode(*notes_hz).is_some()
                    && (72..=184).contains(spacing_ms)
                    && swing_ms.unsigned_abs() <= 45
                    && crate::rhythm::classify(
                        Phrase {
                            notes: *notes_hz,
                            spacing_ms: *spacing_ms,
                            swing_ms: *swing_ms,
                            chamber: 0,
                        }
                        .gaps(),
                    )
                    .is_some() => {}
                Event::Evidence { voice, .. } if *voice > 0 => (),
                _ => return Err("Invalid pitch, pulse or voice observation.".into()),
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.check()?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err("Experience archive exceeds its byte budget.".into());
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err("Experience archive exceeds its byte budget.".into());
        }
        let archive: Self = serde_json::from_slice(bytes)
            .map_err(|e| format!("Unreadable experience archive: {e}"))?;
        archive.check()?;
        Ok(archive)
    }
    pub fn matches_genome(&self, genome: &Genome) -> bool {
        &self.genome == genome
    }
    pub fn seed_hex(&self) -> &str {
        &self.seed_hex
    }
    pub fn observations(&self) -> &[Event] {
        &self.events
    }
    /// Playback is read-only, through the active recipient's voice, not speaker audio.
    pub fn latest_phrase(&self) -> Option<Phrase> {
        self.events.iter().rev().find_map(|e| match e {
            Event::Heard {
                notes_hz,
                spacing_ms,
                swing_ms,
                ..
            } => Some(Phrase {
                notes: *notes_hz,
                spacing_ms: *spacing_ms,
                swing_ms: *swing_ms,
                chamber: 0,
            }),
            Event::Evidence { .. } => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        microfauna::Form,
        phoneme::{self, Cue},
    };
    #[test]
    fn archived_history_is_bounded_lossless_and_gated_by_full_dna() {
        let g = Form::Moth.generate(71);
        let mut j = Journal::default();
        let phrase =
            phoneme::compose(&g, Cue::Invite, 0.7).with_cadence(crate::rhythm::Cadence::LateStart);
        for id in 1..=50 {
            j.heard(id, phrase);
        }
        j.evidence(50, true, false);
        let a = Archive::decode(&j.archive(&g, 100).encode().unwrap()).unwrap();
        assert!(a.matches_genome(&g));
        let mut conflict = g.clone();
        conflict.sonic.fm_ratio += 0.01;
        assert_eq!(g.seed, conflict.seed);
        assert!(!a.matches_genome(&conflict));
        assert_eq!(a.observations().len(), 24);
        assert_eq!(a.latest_phrase().unwrap().notes, phrase.notes);
        assert_eq!(a.latest_phrase().unwrap().gaps(), phrase.gaps());
        let child = Genome::crossbreed(&g, &conflict, 99);
        assert!(Journal::default()
            .archive(&child, 101)
            .observations()
            .is_empty());
    }
    #[test]
    fn rejects_wrong_seed_schema_unknown_fields_and_invalid_claim() {
        let g = Form::Spider.generate(91);
        let a = Journal::default().archive(&g, 12);
        let valid = serde_json::to_value(&a).unwrap();
        for (key, value) in [
            ("seed_hex", serde_json::json!("not-the-right-genome")),
            ("schema", serde_json::json!("noema.experience.v2")),
            ("unexpected", serde_json::json!(1)),
            (
                "events",
                serde_json::json!([{"type":"heard","voice":1,"notes_hz":[200.,200.,200.],"spacing_ms":100}]),
            ),
        ] {
            let mut modified = valid.clone();
            modified[key] = value;
            assert!(Archive::decode(&serde_json::to_vec(&modified).unwrap()).is_err());
        }
        assert!(Archive::decode(&vec![b' '; MAX_BYTES + 1]).is_err());
    }
    #[test]
    fn legacy_unswung_archives_still_play_even_time() {
        let g = Form::Spider.generate(92);
        let mut j = Journal::default();
        j.heard(1, phoneme::compose(&g, Cue::Settle, 0.));
        let bytes = j.archive(&g, 5).encode().unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("swing_ms"));
        let p = Archive::decode(&bytes).unwrap().latest_phrase().unwrap();
        assert_eq!(p.gaps()[0], p.gaps()[1]);
    }
}

//! Short-lived, allocation-free auditory memory. Identities are local to a session.
use crate::phoneme::{Heard, Phrase};

const CAPACITY: usize = 4;
const RETENTION: f64 = 32.0;

#[derive(Clone, Copy, Debug)]
struct Trace {
    peer: u64,
    last: f64,
    visits: u8,
    channels: [f32; 3],
    pulse_ms: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Echo {
    pub channels: [f32; 3],
    pub familiarity: f32,
    pub pulse_ms: f32,
    pub meetings: u8,
}

#[derive(Default)]
pub struct EarMemory {
    entries: [Option<Trace>; CAPACITY],
}

impl EarMemory {
    pub fn receive(&mut self, peer: u64, heard: Heard, spacing: u16, now: f64) -> Echo {
        if !now.is_finite() || !(72..=184).contains(&spacing) {
            return Echo::default();
        }
        let previous = self.recall(peer, now);
        let channels = heard.channels();
        let index = self
            .entries
            .iter()
            .position(|slot| slot.is_some_and(|x| x.peer == peer))
            .or_else(|| self.entries.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                (0..CAPACITY)
                    .min_by(|&a, &b| {
                        self.entries[a]
                            .unwrap()
                            .last
                            .total_cmp(&self.entries[b].unwrap().last)
                    })
                    .unwrap_or(0)
            });
        self.entries[index] = Some(Trace {
            peer,
            last: now,
            visits: previous.meetings.saturating_add(1).min(12),
            channels: std::array::from_fn(|i| {
                (previous.channels[i] * 0.74 + channels[i] * 0.55).min(1.0)
            }),
            pulse_ms: if previous.meetings == 0 {
                f32::from(spacing)
            } else {
                previous.pulse_ms * 0.66 + f32::from(spacing) * 0.34
            },
        });
        self.recall(peer, now)
    }

    pub fn recall(&self, peer: u64, now: f64) -> Echo {
        let Some(trace) = self.entries.iter().flatten().find(|x| x.peer == peer) else {
            return Echo::default();
        };
        let age = now - trace.last;
        if !(0.0..RETENTION).contains(&age) {
            return Echo::default();
        }
        let decay = 1.0 - (age / RETENTION) as f32;
        Echo {
            channels: trace.channels.map(|level| level * decay),
            familiarity: (f32::from(trace.visits.saturating_sub(1)) * 0.22).min(1.0) * decay,
            pulse_ms: trace.pulse_ms,
            meetings: trace.visits,
        }
    }
}

impl Echo {
    /// Join a familiar partner's rhythm without erasing inherited pitch or timbre.
    pub fn sync_pulse(self, mut phrase: Phrase) -> Phrase {
        if self.pulse_ms.is_finite() && (72.0..=184.0).contains(&self.pulse_ms) {
            let weight = if self.familiarity.is_finite() {
                self.familiarity.clamp(0.0, 1.0) * 0.58
            } else {
                0.0
            };
            phrase.spacing_ms = (f32::from(phrase.spacing_ms) * (1.0 - weight)
                + self.pulse_ms * weight)
                .round() as u16;
        }
        phrase
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phoneme::{decode, Cue};

    #[test]
    fn repetition_bonds_only_the_actual_caller_and_fades_over_time() {
        let mut ear = EarMemory::default();
        let heard = Heard::from_notes(Cue::Invite.encode(240.), 55.).unwrap();
        for t in [0., 4., 9.] {
            ear.receive(3, heard, 173, t);
        }
        ear.receive(8, heard, 100, 9.);
        let close = ear.recall(3, 9.);
        assert!(close.familiarity > 0.4 && close.channels[1] > 0.7);
        assert_eq!(ear.recall(8, 9.).familiarity, 0.);
        assert!(ear.recall(3, 23.).channels[1] < close.channels[1]);
        let phrase = Phrase {
            notes: Cue::Greet.encode(220.),
            spacing_ms: 100,
            swing_ms: 0,
            chamber: 1,
        };
        let synced = close.sync_pulse(phrase);
        assert!((100..173).contains(&synced.spacing_ms) && synced.spacing_ms > 100);
        assert_eq!(decode(synced.notes), Some(Cue::Greet));
        assert_eq!(synced.chamber, 1);
        assert_eq!(ear.recall(3, 41.).meetings, 0);
        assert_eq!(ear.recall(3, f64::NAN).meetings, 0);
    }

    #[test]
    fn full_memory_evicts_oldest_and_invalid_updates_never_take_a_slot() {
        let mut ear = EarMemory::default();
        let heard = Heard::from_notes(Cue::Settle.encode(220.), 20.).unwrap();
        for id in 0..5 {
            ear.receive(id, heard, 140, id as f64);
        }
        ear.receive(2, heard, 0, 6.);
        assert_eq!(ear.recall(0, 6.).meetings, 0);
        assert_eq!(ear.recall(1, 6.).meetings, 1);
        assert_eq!(ear.recall(2, 6.).meetings, 1);
    }
}

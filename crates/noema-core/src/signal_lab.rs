//! Paired, synthetic coordination assay. This is neither a Sanctuary replay
//! nor an evolution experiment: there is no shared world, adaptive vocabulary,
//! spatial movement, or selection. Outcomes are choices, not physical arrivals.
use crate::{
    behavior::{Intent, Opportunity},
    dialogue::{EarMemory, Echo},
    microfauna::Form,
    phoneme::{self, Heard},
    temperament::{AuditoryContext, TinyBrain},
    OrganismProfile, SplitMix64,
};
use serde::{Deserialize, Serialize};

const MAX_PAIRS: u16 = 128;
const MAX_ROUNDS: u16 = 24;
const TRIAL_SPACING: f64 = 4.2;
const PROBE_DELAY: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LabConfig {
    pub seed: u64,
    pub pairs: u16,
    pub rounds: u16,
}

impl Default for LabConfig {
    fn default() -> Self {
        Self {
            seed: 0x004e_4f45_4d41,
            pairs: 24,
            rounds: 12,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Arm {
    pub immediate_matches: u32,
    pub delayed_matches: u32,
    pub immediate_false_rendezvous: u32,
    pub delayed_false_rendezvous: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Paired {
    /// Number only the later-named arm got right, using the same stimulus.
    pub gains: u32,
    /// Number only the earlier-named arm got right, using the same stimulus.
    pub losses: u32,
}

impl Paired {
    fn observe(&mut self, control: bool, treatment: bool) {
        if control != treatment {
            if treatment {
                self.gains += 1;
            } else {
                self.losses += 1;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LabReport {
    pub schema: &'static str,
    pub config: LabConfig,
    pub trials_per_arm: u32,
    pub target_rendezvous: u32,
    pub target_settle: u32,
    pub transmitted_call_types: [u32; 3],
    pub decodable_calls: u32,
    pub silent: Arm,
    pub signals_only: Arm,
    pub signals_with_memory: Arm,
    pub immediate_signals_vs_silent: Paired,
    pub delayed_signals_vs_silent: Paired,
    pub immediate_memory_vs_signals: Paired,
    pub delayed_memory_vs_signals: Paired,
    pub limitations: &'static str,
}

/// Run three isolated ablations with the same founders, opportunities and
/// physically finite pitch/distance inputs. The listener never receives the
/// sender's hidden intent, and choice probes cannot change later stimuli.
///
/// Targets alternate between rendezvous and settle for each pair. Assignment
/// of the first target is randomized from the experimental seed; goal epochs
/// are three trials long rather than iid, so learning can help or interfere on
/// switches. Both correct-guess and false-rendezvous counts are reported.
/// This isolates fast hearing from the existing session-local auditory trace;
/// it does not measure generalization to novel vocabularies or real movement.
pub fn run(config: LabConfig) -> Result<LabReport, &'static str> {
    if !(1..=MAX_PAIRS).contains(&config.pairs) || !(1..=MAX_ROUNDS).contains(&config.rounds) {
        return Err("signal lab requires pairs in 1..=128 and rounds in 1..=24");
    }
    let mut rng = SplitMix64::new(config.seed);
    let mut report = LabReport {
        schema: "noema.signal-lab.v1",
        config,
        trials_per_arm: u32::from(config.pairs) * u32::from(config.rounds),
        target_rendezvous: 0,
        target_settle: 0,
        transmitted_call_types: [0; 3],
        decodable_calls: 0,
        silent: Arm::default(),
        signals_only: Arm::default(),
        signals_with_memory: Arm::default(),
        immediate_signals_vs_silent: Paired::default(),
        delayed_signals_vs_silent: Paired::default(),
        immediate_memory_vs_signals: Paired::default(),
        delayed_memory_vs_signals: Paired::default(),
        limitations: "Synthetic isolated dyads; intent matches, not realized movement. Fixed vocabulary; no lexical learning, evolutionary process, or dialect claim. Paired observations within a dyad are not independent.",
    };

    for pair in 0..config.pairs {
        let i = usize::from(pair);
        let speaker = Form::PRISM[i % Form::PRISM.len()].generate(rng.next_u64());
        let listener = Form::PRISM[(i + 3) % Form::PRISM.len()].generate(rng.next_u64());
        let speaker_brain = TinyBrain::from_genome(&speaker);
        let listener_brain = TinyBrain::from_genome(&listener);
        let speaker_traits = OrganismProfile::new_for_genome(&speaker, 1).personality;
        let listener_traits = OrganismProfile::new_for_genome(&listener, 1).personality;
        let starts_social = rng.chance(0.5);
        let base_age = f64::from(rng.range_f32(0.0, 35.0));
        let mut memory = EarMemory::default();
        let speaker_id = u64::from(pair) + 1;

        for round in 0..config.rounds {
            let age = base_age + f64::from(round) * TRIAL_SPACING;
            let trial = u64::from(round) * 3;
            let target = if ((round / 3) % 2 == 0) == starts_social {
                report.target_rendezvous += 1;
                Intent::Socialize
            } else {
                report.target_settle += 1;
                Intent::Rest
            };
            let distance = rng.range_f32(45.0, 230.0);
            let env = Opportunity {
                words: rng.chance(0.55),
                familiar: rng.chance(0.30),
                familiar_landmark: false,
                neighbor_distance: Some(distance),
                current_speed: rng.range_f32(2.0, 24.0),
            };
            let prior = listener_brain
                .choose(age, listener_traits, env, Intent::Drift, trial)
                .intent;
            let speaker_state = speaker_brain.choose(age, speaker_traits, env, target, trial);
            let call = speaker_brain.sound_cue(target, speaker_state.hidden);
            report.transmitted_call_types[call.index()] += 1;
            let phrase = phoneme::compose(&speaker, call, speaker_state.hidden[2]);
            let heard = Heard::from_notes(phrase.notes, distance);
            if let Some(hearing) = heard {
                report.decodable_calls += 1;
                memory.receive(speaker_id, hearing, phrase.spacing_ms, age);
            }

            for delay in [false, true] {
                let probe_age = age + if delay { PROBE_DELAY } else { 0.0 };
                let heard = if delay { None } else { heard };
                let select = |heard, echo| {
                    listener_brain
                        .choose_listening(
                            probe_age,
                            listener_traits,
                            env,
                            prior,
                            trial + if delay { 2 } else { 1 },
                            AuditoryContext { heard, echo },
                        )
                        .intent
                };
                let silent = select(None, Echo::default());
                let signals = select(heard, Echo::default());
                let with_memory = select(heard, memory.recall(speaker_id, probe_age));
                let mut scored = [false; 3];

                for (index, (arm, choice)) in [
                    (&mut report.silent, silent),
                    (&mut report.signals_only, signals),
                    (&mut report.signals_with_memory, with_memory),
                ]
                .into_iter()
                .enumerate()
                {
                    let correct = choice == target;
                    let false_rendezvous = target == Intent::Rest && choice == Intent::Socialize;
                    if delay {
                        arm.delayed_matches += u32::from(correct);
                        arm.delayed_false_rendezvous += u32::from(false_rendezvous);
                    } else {
                        arm.immediate_matches += u32::from(correct);
                        arm.immediate_false_rendezvous += u32::from(false_rendezvous);
                    }
                    scored[index] = correct;
                }

                if delay {
                    report
                        .delayed_signals_vs_silent
                        .observe(scored[0], scored[1]);
                    report
                        .delayed_memory_vs_signals
                        .observe(scored[1], scored[2]);
                } else {
                    report
                        .immediate_signals_vs_silent
                        .observe(scored[0], scored[1]);
                    report
                        .immediate_memory_vs_signals
                        .observe(scored[1], scored[2]);
                }
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_inputs_pair_exactly_and_report_both_costs_and_benefits() {
        let config = LabConfig::default();
        let result = run(config).unwrap();
        assert_eq!(result, run(config).unwrap());
        assert_ne!(result, run(LabConfig { seed: 17, ..config }).unwrap());
        assert_eq!(
            result.target_rendezvous + result.target_settle,
            result.trials_per_arm
        );
        assert_eq!(
            result.transmitted_call_types.iter().sum::<u32>(),
            result.trials_per_arm
        );
        assert!(result.decodable_calls > 0 && result.decodable_calls < result.trials_per_arm);
        assert_ne!(
            result.silent.immediate_matches,
            result.signals_only.immediate_matches
        );
        assert_eq!(
            result.silent.delayed_matches,
            result.signals_only.delayed_matches
        );
        assert_eq!(
            result.silent.delayed_false_rendezvous,
            result.signals_only.delayed_false_rendezvous
        );
        assert_eq!(result.delayed_signals_vs_silent, Paired::default());
        let counts = result.delayed_memory_vs_signals;
        assert_eq!(
            i64::from(counts.gains) - i64::from(counts.losses),
            i64::from(result.signals_with_memory.delayed_matches)
                - i64::from(result.signals_only.delayed_matches),
        );
        assert!(counts.gains + counts.losses > 0);
        assert!(serde_json::to_string(&result)
            .unwrap()
            .contains("noema.signal-lab.v1"));
    }

    #[test]
    fn limits_are_explicit_and_fail_closed() {
        assert!(run(LabConfig {
            pairs: 0,
            ..LabConfig::default()
        })
        .is_err());
        assert!(run(LabConfig {
            rounds: MAX_ROUNDS + 1,
            ..LabConfig::default()
        })
        .is_err());
        assert!(run(LabConfig {
            pairs: MAX_PAIRS + 1,
            ..LabConfig::default()
        })
        .is_err());
        assert_eq!(
            run(LabConfig {
                seed: 0,
                pairs: 1,
                rounds: 1
            })
            .unwrap()
            .trials_per_arm,
            1
        );
        assert!(serde_json::from_str::<LabConfig>(r#"{"typo":3}"#).is_err());
    }
}

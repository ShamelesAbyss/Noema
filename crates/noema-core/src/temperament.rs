//! A small genome-derived controller for simulated choices and local pathing.
//! It is not trained, has no external inputs, and writes no new save fields.
use crate::{
    behavior::{choose_shaped, Intent, Opportunity},
    dialogue::Echo,
    phoneme::{self, Cue, Heard},
    rng::SplitMix64,
    Genome, PersonalityVector, Vec2,
};

pub const INPUTS: usize = 12;
pub const HIDDEN: usize = 6;
pub const OUTPUTS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct TinyBrain {
    key: u64,
    sensors: [[f32; INPUTS + 1]; HIDDEN],
    projections: [[f32; HIDDEN + 1]; OUTPUTS],
    ear: [[f32; 3]; HIDDEN],
    voice: [[f32; HIDDEN + 1]; 3],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AuditoryContext {
    pub heard: Option<Heard>,
    pub echo: Echo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub intent: Intent,
    pub heading: Vec2,
    pub dwell_scale: f32,
    pub hidden: [f32; HIDDEN],
}

/// Normalized observations from the synthetic ecosystem. Visibility and
/// reachability belong to its spatial layer, not the neural circuit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InstinctSenses {
    pub hunger: f32,
    pub threat: f32,
    pub quarry: f32,
    pub refuge: f32,
    pub alarm_memory: f32,
}

/// Physiology-biased response. Habitat and role still constrain what an actor
/// can actually do; these scores never create a target or resolve an attack.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InstinctReadout {
    pub vigilance: f32,
    pub drive: f32,
    pub cover_bias: f32,
    pub activation: [f32; HIDDEN],
}

fn squash(x: f32) -> f32 {
    x / (1.0 + x.abs())
}
fn sensor(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0., 1.)
    } else {
        0.5
    }
}

impl TinyBrain {
    pub fn from_genome(g: &Genome) -> Self {
        // Anchor weights mostly to each actual inherited gene slot; add a
        // smaller seed-specific term so a child isn't a copy of its parent.
        let traits: Vec<u8> = g
            .morph
            .segments
            .iter()
            .flat_map(|s| s.to_bytes())
            .chain(g.morph.appendages.iter().flat_map(|a| a.to_bytes()))
            .collect();
        let salt = 0x534d_414c_4c4d_494e_u64;
        let mut seed = SplitMix64::new(g.seed ^ salt);
        let coefficient = |index: usize, seed: &mut SplitMix64| {
            let coded = traits
                .get(index % traits.len().max(1))
                .copied()
                .unwrap_or(128);
            let archetype =
                SplitMix64::mix_u64(salt ^ (index as u64) << 16 ^ u64::from(coded / 16));
            let inherited = ((archetype >> 40) as f32 / 16_777_215.) * 2. - 1.;
            inherited * 0.73 + (seed.next_f32() * 2. - 1.) * 0.27
        };
        let sensors = std::array::from_fn(|i| {
            std::array::from_fn(|j| coefficient(i * (INPUTS + 1) + j, &mut seed))
        });
        let projections = std::array::from_fn(|i| {
            std::array::from_fn(|j| coefficient(193 + i * (HIDDEN + 1) + j, &mut seed))
        });
        let ear = std::array::from_fn(|i| {
            std::array::from_fn(|j| coefficient(319 + i * 3 + j, &mut seed))
        });
        let voice = std::array::from_fn(|i| {
            std::array::from_fn(|j| coefficient(421 + i * (HIDDEN + 1) + j, &mut seed))
        });
        Self {
            key: g.seed,
            sensors,
            projections,
            ear,
            voice,
        }
    }

    /// An opt-in sensory lane for digital ecology. The existing genome-derived
    /// weights color responses, without changing legacy dialogue or wandering.
    pub fn instinct(&self, senses: InstinctSenses) -> InstinctReadout {
        fn strength(value: f32) -> f32 {
            if value.is_finite() {
                value.clamp(0., 1.)
            } else {
                0.
            }
        }
        let hunger = strength(senses.hunger);
        let threat = strength(senses.threat);
        let quarry = strength(senses.quarry);
        let refuge = strength(senses.refuge);
        let memory = strength(senses.alarm_memory);
        let alarm = (threat + memory * 0.36).clamp(0., 1.);
        let hunt = hunger * quarry;
        let inputs = [hunger, threat, quarry, refuge, memory];
        let activation = std::array::from_fn(|i| {
            let inherited = inputs
                .into_iter()
                .zip(self.sensors[i][3..8].iter())
                .map(|(value, weight)| value * weight)
                .sum::<f32>();
            let sensory_drive = match i % 3 {
                0 => alarm,
                1 => hunt,
                _ => alarm * refuge,
            };
            squash(inherited * 0.51 + sensory_drive * 0.83)
        });
        let project = |index: usize| {
            squash(
                activation
                    .into_iter()
                    .zip(self.projections[index])
                    .map(|(value, weight)| value * weight)
                    .sum::<f32>()
                    + self.projections[index][HIDDEN],
            )
        };
        // Inheritance varies how strongly instincts are expressed, but cannot
        // reverse survival cues or manufacture danger/prey from empty senses.
        InstinctReadout {
            vigilance: (alarm * (0.91 + 0.23 * project(5))).clamp(0., 1.),
            drive: (hunt * (1.00 + 0.29 * project(6)) * (1. - 0.51 * threat)).clamp(0., 1.),
            cover_bias: (refuge * alarm * (0.90 + 0.28 * project(7))).clamp(0., 1.),
            activation,
        }
    }

    pub fn intent_wiring(&self, intent: Intent) -> [f32; HIDDEN] {
        let i = match intent {
            Intent::Drift => 0,
            Intent::Explore => 1,
            Intent::Revisit => 2,
            Intent::Socialize => 3,
            Intent::Rest => 4,
            Intent::Guided => return [0.; HIDDEN],
        };
        std::array::from_fn(|j| self.projections[i][j])
    }

    pub fn choose(
        &self,
        age: f64,
        p: PersonalityVector,
        env: Opportunity,
        prior: Intent,
        ordinal: u64,
    ) -> Choice {
        self.choose_heard(age, p, env, prior, ordinal, None)
    }

    pub fn sound_cue(&self, intent: Intent, hidden: [f32; HIDDEN]) -> Cue {
        let anchor = match intent {
            Intent::Rest => Cue::Settle,
            Intent::Explore | Intent::Revisit => Cue::Invite,
            _ => Cue::Greet,
        };
        Cue::ALL
            .into_iter()
            .max_by(|&a, &b| {
                let score = |cue: Cue| {
                    let weights = self.voice[cue.index()];
                    let learned = squash(
                        hidden
                            .into_iter()
                            .zip(weights)
                            .map(|(v, w)| if v.is_finite() { v * w } else { 0. })
                            .sum::<f32>()
                            + weights[HIDDEN],
                    );
                    learned * 0.53 + if cue == anchor { 0.42 } else { 0. }
                };
                score(a).total_cmp(&score(b))
            })
            .unwrap_or(anchor)
    }

    /// Re-evaluate the voice circuit at reception, instead of answering with
    /// the stale hidden activations from before the call.
    pub fn listen(&self, prior: [f32; HIDDEN], heard: Heard, echo: Echo) -> [f32; HIDDEN] {
        let ear = heard.channels();
        std::array::from_fn(|i| {
            let excitation = (0..3)
                .map(|j| self.ear[i][j] * (ear[j] * 0.83 + sensor(echo.channels[j]) * 0.47))
                .sum::<f32>();
            (if prior[i].is_finite() {
                prior[i].clamp(-1., 1.) * 0.67
            } else {
                0.0
            }) + squash(excitation) * 0.33
        })
    }

    pub fn sing_back(
        &self,
        heard: Heard,
        intent: Intent,
        hidden: [f32; HIDDEN],
        echo: Echo,
    ) -> Option<Cue> {
        let anchor = phoneme::answer(heard, intent, hidden[4])?;
        if anchor == Cue::Settle {
            return Some(anchor);
        }
        let projection = self.sound_cue(intent, hidden);
        let familiarity = sensor(echo.familiarity);
        let answer = if heard.cue == Cue::Invite
            && (familiarity * 0.43 + hidden[4] * 0.20 + heard.strength * 0.28) > 0.42
        {
            Cue::Invite
        } else if projection != Cue::Settle
            && projection != anchor
            && hidden[2] > 0.20
            && heard.strength > 0.42
        {
            projection
        } else {
            anchor
        };
        Some(answer)
    }

    pub fn choose_heard(
        &self,
        age: f64,
        p: PersonalityVector,
        env: Opportunity,
        prior: Intent,
        ordinal: u64,
        heard: Option<Heard>,
    ) -> Choice {
        self.choose_listening(
            age,
            p,
            env,
            prior,
            ordinal,
            AuditoryContext {
                heard,
                echo: Echo::default(),
            },
        )
    }

    pub fn choose_listening(
        &self,
        age: f64,
        p: PersonalityVector,
        env: Opportunity,
        prior: Intent,
        ordinal: u64,
        context: AuditoryContext,
    ) -> Choice {
        self.choose_embodied(age, p, env, prior, ordinal, (context, 0.))
    }

    pub fn choose_embodied(
        &self,
        age: f64,
        p: PersonalityVector,
        env: Opportunity,
        prior: Intent,
        ordinal: u64,
        observation: (AuditoryContext, f32),
    ) -> Choice {
        let (context, effort) = observation;
        let effort = if effort.is_finite() {
            effort.clamp(0., 1.)
        } else {
            0.
        };
        let mut channels = context.heard.map_or([0.; 3], Heard::channels);
        let mut lexical_bias = context.heard.map_or([0.; 5], Heard::biases);
        for (value, memory) in channels.iter_mut().zip(context.echo.channels) {
            *value += sensor(memory) * 0.56;
        }
        lexical_bias[1] += 0.10 * sensor(context.echo.channels[Cue::Invite.index()]);
        lexical_bias[3] += 0.23 * sensor(context.echo.familiarity);
        lexical_bias[4] += 0.12 * sensor(context.echo.channels[Cue::Settle.index()]);
        let age = if age.is_finite() { age.max(0.) } else { 0. };
        let phase = (age / (19.0 + (self.key & 15) as f64)).fract() as f32;
        let peer = env
            .neighbor_distance
            .filter(|x| x.is_finite() && *x >= 0.0)
            .map_or(0., |x| 1. - sensor(x / 460.));
        let inputs = [
            sensor(p.curiosity),
            sensor(p.boldness),
            sensor(p.sociability),
            sensor(p.playfulness),
            sensor(p.contemplation),
            if env.words { 1. } else { 0. },
            if env.familiar || env.familiar_landmark {
                1.
            } else {
                0.
            },
            peer,
            sensor(env.current_speed / 38.),
            phase,
            if prior == Intent::Rest { 1. } else { 0. },
            (SplitMix64::mix_u64(self.key ^ ordinal) >> 40) as f32 / 16_777_215.,
        ];
        let hidden = std::array::from_fn(|i| {
            squash(
                inputs
                    .iter()
                    .zip(self.sensors[i])
                    .map(|(x, w)| (2. * x - 1.) * w)
                    .sum::<f32>()
                    + self.sensors[i][INPUTS]
                    + channels
                        .into_iter()
                        .zip(self.ear[i])
                        .map(|(x, w)| x * w)
                        .sum::<f32>()
                        * 0.76
                    + effort * self.sensors[i][8] * 0.42,
            )
        });
        let values: [f32; OUTPUTS] = std::array::from_fn(|i| {
            squash(
                hidden
                    .iter()
                    .zip(self.projections[i])
                    .map(|(x, w)| x * w)
                    .sum::<f32>()
                    + self.projections[i][HIDDEN],
            )
        });
        lexical_bias[4] += effort * 0.21;
        let bias = std::array::from_fn(|i| values[i] * 0.28 + lexical_bias[i]);
        let turn = (values[5] + values[6] * 0.34) * 2.8;
        let base = (SplitMix64::mix_u64(self.key ^ ordinal.wrapping_mul(0xc32d_0e9a_76b8_cd43))
            >> 40) as f32
            / 16_777_215.0;
        Choice {
            intent: choose_shaped(self.key, age, p, env, bias),
            heading: Vec2::from_angle(base * std::f32::consts::TAU + turn)
                * (0.69 + values[6] * 0.24),
            dwell_scale: 1.0 + values[7] * 0.23,
            hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{microfauna::Form, OrganismProfile};

    #[test]
    fn ecology_lane_is_inherited_reproducible_and_does_not_create_targets() {
        let a = Form::Mantis.generate(44);
        let b = Form::Mantis.generate(1234);
        let brain = TinyBrain::from_genome(&a);
        let senses = InstinctSenses {
            hunger: 0.8,
            threat: 0.56,
            quarry: 0.89,
            refuge: 0.9,
            alarm_memory: 0.4,
        };
        let first = brain.instinct(senses);
        assert_eq!(first, TinyBrain::from_genome(&a).instinct(senses));
        assert_ne!(first, TinyBrain::from_genome(&b).instinct(senses));
        let mixed = Genome::crossbreed(&a, &b, 3381);
        assert_ne!(first, TinyBrain::from_genome(&mixed).instinct(senses));
        assert_eq!(
            brain
                .instinct(InstinctSenses {
                    hunger: 1.,
                    ..InstinctSenses::default()
                })
                .drive,
            0.,
        );
        assert_eq!(
            brain
                .instinct(InstinctSenses {
                    refuge: 1.,
                    ..InstinctSenses::default()
                })
                .cover_bias,
            0.,
        );
    }

    #[test]
    fn ecology_lane_responds_to_threat_hunger_and_learned_alarm() {
        for seed in 0..64 {
            let brain = TinyBrain::from_genome(&Form::Beetle.generate(seed));
            let safe = InstinctSenses {
                hunger: 0.4,
                quarry: 0.8,
                refuge: 0.9,
                ..Default::default()
            };
            let baseline = brain.instinct(safe);
            let danger = brain.instinct(InstinctSenses {
                threat: 0.84,
                ..safe
            });
            let after = brain.instinct(InstinctSenses {
                alarm_memory: 0.60,
                ..safe
            });
            let hungry = brain.instinct(InstinctSenses {
                hunger: 0.84,
                ..safe
            });
            assert!(danger.vigilance > after.vigilance && after.vigilance > baseline.vigilance);
            assert!(danger.cover_bias > baseline.cover_bias && danger.drive < baseline.drive);
            assert!(hungry.drive > baseline.drive);
            assert!(danger
                .activation
                .iter()
                .all(|value| (-1. ..=1.).contains(value)));
        }
    }

    #[test]
    fn ecology_lane_treats_bad_inputs_as_no_evidence() {
        let brain = TinyBrain::from_genome(&Form::Moth.generate(51));
        assert_eq!(
            brain.instinct(InstinctSenses {
                hunger: f32::NAN,
                threat: f32::INFINITY,
                quarry: f32::NEG_INFINITY,
                refuge: -3.,
                alarm_memory: f32::NAN,
            }),
            InstinctReadout::default(),
        );
    }

    #[test]
    fn same_dna_gives_same_circuit_after_save_and_children_are_not_clones() {
        let a = Form::Beetle.generate(886);
        let b = Form::Beetle.generate(887);
        let profile = OrganismProfile::new_for_genome(&a, 1);
        let bundle = crate::SpecimenBundle::new(a.clone(), profile);
        let bytes = bundle.to_json_pretty().unwrap();
        let restored = crate::SpecimenBundle::from_json_str(&bytes).unwrap();
        let a_brain = TinyBrain::from_genome(&a);
        assert_eq!(a_brain, TinyBrain::from_genome(&restored.genome));
        assert_ne!(
            a_brain,
            TinyBrain::from_genome(&Genome::crossbreed(&a, &b, 9001))
        );
        assert_eq!(bundle.to_json_pretty().unwrap(), bytes);
    }

    #[test]
    fn controls_vary_by_creature_and_scene_but_cannot_invent_targets() {
        let a = Form::Mantis.generate(100);
        let b = Form::Mantis.generate(101);
        let p = OrganismProfile::new_for_genome(&a, 1).personality;
        let brain = TinyBrain::from_genome(&a);
        let empty = Opportunity {
            current_speed: f32::NAN,
            neighbor_distance: Some(f32::NAN),
            ..Opportunity::default()
        };
        let rich = Opportunity {
            words: true,
            familiar: true,
            familiar_landmark: false,
            neighbor_distance: Some(40.),
            current_speed: 22.,
        };
        let one = brain.choose(f64::NAN, p, empty, Intent::Drift, 7);
        assert!(matches!(one.intent, Intent::Rest | Intent::Drift));
        assert!(one.hidden.iter().all(|h| h.is_finite() && h.abs() <= 1.0));
        assert!(one.heading.is_finite() && one.heading.length() < 1.);
        assert!((0.77..=1.23).contains(&one.dwell_scale));
        assert_eq!(one, brain.choose(0., p, empty, Intent::Drift, 7));
        assert_ne!(
            one.hidden,
            brain.choose(0., p, rich, Intent::Drift, 7).hidden
        );
        assert_ne!(
            one.heading,
            TinyBrain::from_genome(&b)
                .choose(0., p, empty, Intent::Drift, 7)
                .heading
        );
    }

    #[test]
    fn coexisting_specimens_do_not_make_one_universal_choice() {
        let p = PersonalityVector {
            boldness: 0.55,
            curiosity: 0.52,
            sociability: 0.59,
            playfulness: 0.12,
            contemplation: 0.48,
        };
        let scene = Opportunity {
            words: true,
            familiar: true,
            familiar_landmark: false,
            neighbor_distance: Some(32.0),
            current_speed: 3.0,
        };
        let mut intents = Vec::new();
        for seed in 46..110 {
            let brain = TinyBrain::from_genome(&Form::Beetle.generate(seed));
            let result = brain.choose(9.0, p, scene, Intent::Drift, 3);
            if !intents.contains(&result.intent) {
                intents.push(result.intent);
            }
        }
        assert!(intents.len() >= 3, "same scene choices {intents:?}");
    }

    #[test]
    fn heard_pitch_channels_change_hidden_state_without_inventing_targets() {
        let g = Form::Mantis.generate(93);
        let brain = TinyBrain::from_genome(&g);
        let p = OrganismProfile::new_for_genome(&g, 1).personality;
        let env = Opportunity::default();
        let initial = brain.choose(7., p, env, Intent::Drift, 12);
        let heard = Heard::from_notes(Cue::Invite.encode(220.), 30.).unwrap();
        let answer = brain.choose_heard(7., p, env, Intent::Drift, 12, Some(heard));
        assert_ne!(initial.hidden, answer.hidden);
        assert!(matches!(answer.intent, Intent::Rest | Intent::Drift));
        assert_eq!(
            initial,
            brain.choose_heard(7., p, env, Intent::Drift, 12, None)
        );
    }

    #[test]
    fn learned_partner_changes_some_feasible_intents_even_after_the_call_ends() {
        let echo = Echo {
            familiarity: 1.,
            channels: [0.5, 0.8, 0.],
            ..Echo::default()
        };
        let env = Opportunity {
            words: true,
            neighbor_distance: Some(140.),
            ..Opportunity::default()
        };
        let mut switched = 0;
        for seed in 40..72 {
            let g = Form::Beetle.generate(seed);
            let brain = TinyBrain::from_genome(&g);
            let p = OrganismProfile::new_for_genome(&g, 1).personality;
            let before = brain.choose(9., p, env, Intent::Drift, 5);
            let context = AuditoryContext { heard: None, echo };
            let after = brain.choose_listening(9., p, env, Intent::Drift, 5, context);
            assert_ne!(before.hidden, after.hidden);
            switched += usize::from(
                before.intent != Intent::Socialize && after.intent == Intent::Socialize,
            );
            let isolated =
                brain.choose_listening(9., p, Opportunity::default(), Intent::Drift, 5, context);
            assert!(matches!(isolated.intent, Intent::Rest | Intent::Drift));
        }
        assert!(switched > 0, "the learned signal never changed a behavior");
    }
}

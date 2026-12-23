//! Nutrition choices for the synthetic Wilds ecosystem.
//! This policy reads opportunities; only the authoritative world can debit
//! food stock, resolve contact, or grant energy. Nothing here changes DNA.
use super::diet_traits::DietTraits;
use noema_core::{
    temperament::{InstinctReadout, InstinctSenses, TinyBrain},
    Genome,
};

const FOODS: usize = 3;
const MIN_APPETITE: f32 = 0.12;
const HUNT_APPETITE: f32 = 0.19;
const MEMORY_HALF_LIFE: f32 = 28.;
const UNDEFENDED_PREY: DietTraits = DietTraits {
    plant: 0.,
    carrion: 0.,
    hunt: 0.,
    defense: 0.,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Food {
    Graze,
    Scavenge,
    Hunt,
}

impl Food {
    pub(crate) const ALL: [Self; FOODS] = [Self::Graze, Self::Scavenge, Self::Hunt];

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// Relative sensory strengths in [0, 1]. The caller owns locality, terrain,
/// physical access and actual target identity; absent food is exactly zero.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DietSenses {
    pub(crate) hunger: f32,
    pub(crate) threat: f32,
    pub(crate) refuge: f32,
    pub(crate) alarm_memory: f32,
    pub(crate) plant: f32,
    pub(crate) carrion: f32,
    pub(crate) quarry: f32,
    pub(crate) dry: bool,
    pub(crate) mature: bool,
}

/// Temporary, per-individual experience. Not a gene or a checkpoint field.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct DietMemory {
    reward: [f32; FOODS],
    last_food: Option<Food>,
}

impl DietMemory {
    pub(crate) fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0. {
            let retention = (-dt / MEMORY_HALF_LIFE).exp2();
            for value in &mut self.reward {
                *value *= retention;
            }
        }
    }

    /// Feed this actual positive reserve gain after stock/contact resolution,
    /// not visible stock, expected yield, a failed bite or movement intent.
    pub(crate) fn record_consumed(&mut self, food: Food, reserve_gain: f32) {
        if reserve_gain.is_finite() && reserve_gain > 0. {
            let rate = (reserve_gain * 5.).min(0.32);
            let prior = &mut self.reward[food.index()];
            *prior += (1. - *prior) * rate;
            self.last_food = Some(food);
        }
    }

    pub(crate) fn from_rewards(reward: [f32; FOODS], last_food: Option<Food>) -> Option<Self> {
        reward
            .iter()
            .all(|value| (0. ..=1.).contains(value))
            .then_some(Self { reward, last_food })
    }

    pub(crate) fn rewards(&self) -> [f32; FOODS] {
        self.reward
    }

    pub(crate) fn last_food(&self) -> Option<Food> {
        self.last_food
    }

    pub(crate) fn confidence(&self, food: Food) -> f32 {
        self.reward[food.index()]
    }
}

/// Zero is a hard physiological exclusion. Other values are inherited biases,
/// not a fixed trophic assignment. A feasible diet still needs local food.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DietPolicy {
    traits: DietTraits,
}

impl DietPolicy {
    pub(crate) fn from_genome(g: &Genome) -> Self {
        Self {
            traits: DietTraits::of(g),
        }
    }

    pub(crate) fn preference(&self) -> Food {
        Food::ALL
            .into_iter()
            .max_by(|a, b| {
                self.affinity(*a)
                    .total_cmp(&self.affinity(*b))
                    .then(b.index().cmp(&a.index()))
            })
            .unwrap_or(Food::Graze)
    }

    fn affinity(&self, food: Food) -> f32 {
        match food {
            Food::Graze => unit(self.traits.plant),
            Food::Scavenge => unit(self.traits.carrion),
            Food::Hunt => {
                if self.traits.can_hunt(UNDEFENDED_PREY) {
                    unit(self.traits.hunt)
                } else {
                    0.
                }
            }
        }
    }

    pub(crate) fn can_use(&self, food: Food) -> bool {
        self.affinity(food) > 0.
    }

    /// Pairwise handling/defense, independent of distance and local cover.
    pub(crate) fn can_hunt(&self, prey: &Self) -> bool {
        self.traits.can_hunt(prey.traits)
    }

    /// Deterministic intent with a normalized, explainable preference spread.
    /// A zero chance cannot authorize a feed, and a nonzero chance does not
    /// substitute for the world's resource debit or contact gate.
    pub(crate) fn choose(
        &self,
        memory: &DietMemory,
        brain: &TinyBrain,
        senses: DietSenses,
    ) -> DietDecision {
        let hunger = unit(senses.hunger);
        let refuge = unit(senses.refuge);
        let mut available = [
            unit(senses.plant),
            unit(senses.carrion),
            unit(senses.quarry),
        ];
        for food in Food::ALL {
            let can_attempt = senses.dry
                && self.can_use(food)
                && if food == Food::Hunt {
                    senses.mature && hunger > HUNT_APPETITE
                } else {
                    hunger >= MIN_APPETITE
                };
            if !can_attempt {
                available[food.index()] = 0.;
            }
        }
        let instinct = brain.instinct(InstinctSenses {
            hunger,
            threat: unit(senses.threat),
            quarry: available[Food::Hunt.index()],
            refuge,
            alarm_memory: unit(senses.alarm_memory),
        });
        let affinities = Food::ALL.map(|food| self.affinity(food));
        let typical_food = available
            .into_iter()
            .zip(affinities)
            .map(|(resource, inherited)| resource * (0.5 + inherited * 0.5))
            .fold(0.0_f32, f32::max);
        let explore = if senses.dry && hunger >= MIN_APPETITE {
            hunger * (1. - typical_food) * (1. - instinct.vigilance * 0.65)
        } else {
            0.
        };

        let alert = instinct.vigilance * (1. - unit(self.traits.defense) * 0.25);
        let weights = Food::ALL.map(|food| {
            let i = food.index();
            let learned = memory.confidence(food);
            let drive = match food {
                Food::Graze => (1. - alert * 0.34) * (0.90 + refuge * 0.10),
                Food::Scavenge => (1. - alert * 0.42) * (0.92 + refuge * 0.08),
                Food::Hunt => (1. - alert * 0.63) * (0.72 + instinct.drive * 0.57),
            };
            available[i]
                * drive
                * (0.20 + affinities[i] * 0.52 + learned * 0.65 + explore * 0.17 * (1. - learned))
        });
        let sum = weights.iter().sum::<f32>();
        let tendencies = if sum > 0. {
            weights.map(|weight| weight / sum)
        } else {
            [0.; FOODS]
        };
        let choice = Food::ALL
            .into_iter()
            .filter(|food| weights[food.index()] > 0.)
            .max_by(|a, b| {
                weights[a.index()]
                    .total_cmp(&weights[b.index()])
                    .then(b.index().cmp(&a.index()))
            });
        DietDecision {
            choice,
            tendencies,
            instinct,
            explore,
        }
    }
}

/// When no feasible food was observed, use exploration/idle rather than
/// fabricating a bite. `instinct` is derived from the same senses as the scores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DietDecision {
    pub(crate) choice: Option<Food>,
    pub(crate) tendencies: [f32; FOODS],
    pub(crate) instinct: InstinctReadout,
    pub(crate) explore: f32,
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::microfauna::Form;

    fn controlled(plant: f32, carrion: f32, hunt: f32, defense: f32) -> DietPolicy {
        DietPolicy {
            traits: DietTraits {
                plant,
                carrion,
                hunt,
                defense,
            },
        }
    }

    fn dry() -> DietSenses {
        DietSenses {
            dry: true,
            mature: true,
            hunger: 0.63,
            refuge: 0.25,
            ..Default::default()
        }
    }

    #[test]
    fn real_consumption_can_switch_repeated_intent_and_memory_forgets() {
        let genome = Form::Beetle.generate(19);
        let p = controlled(0.51, 0.92, 0.12, 0.4);
        let brain = TinyBrain::from_genome(&genome);
        let mut m = DietMemory::default();
        assert_eq!(p.preference(), Food::Scavenge);
        let balanced = DietSenses {
            plant: 0.75,
            carrion: 0.75,
            ..dry()
        };
        assert_eq!(p.choose(&m, &brain, balanced).choice, Some(Food::Scavenge));
        for _ in 0..18 {
            m.record_consumed(Food::Graze, 0.019);
        }
        assert!(m.confidence(Food::Graze) > 0.8);
        assert_eq!(m.confidence(Food::Scavenge), 0.);
        assert_eq!(m.last_food(), Some(Food::Graze));
        assert_eq!(
            DietMemory::from_rewards(m.rewards(), m.last_food()),
            Some(m)
        );
        assert!(DietMemory::from_rewards([f32::NAN, 0., 0.], None).is_none());
        assert!(DietMemory::from_rewards([0., 1.01, 0.], None).is_none());
        let learned = p.choose(&m, &brain, balanced);
        assert_eq!(learned.choice, Some(Food::Graze));
        assert!((learned.tendencies.iter().sum::<f32>() - 1.).abs() < 0.00001);
        assert_eq!(learned, p.choose(&m, &brain, balanced));
        m.advance(140.);
        assert!(m.confidence(Food::Graze) < 0.04);
        assert_eq!(p.choose(&m, &brain, balanced).choice, Some(Food::Scavenge));
    }

    #[test]
    fn local_scarcity_changes_choice_but_does_not_create_food() {
        let genome = Form::Mantis.generate(74);
        let p = controlled(0.32, 0.46, 0.95, 0.48);
        let brain = TinyBrain::from_genome(&genome);
        let mut m = DietMemory::default();
        let abundant = DietSenses {
            quarry: 0.98,
            plant: 0.08,
            ..dry()
        };
        let hunt = p.choose(&m, &brain, abundant);
        assert_eq!(hunt.choice, Some(Food::Hunt));
        assert!(hunt.instinct.drive > 0.3);
        assert!(hunt
            .instinct
            .activation
            .iter()
            .any(|value| value.abs() > 0.01));
        for _ in 0..6 {
            m.record_consumed(Food::Hunt, 0.08);
        }
        let fallback = p.choose(
            &m,
            &brain,
            DietSenses {
                plant: 0.35,
                ..dry()
            },
        );
        assert_eq!(fallback.choice, Some(Food::Graze));
        assert_eq!(fallback.tendencies[Food::Hunt.index()], 0.);
        assert!(fallback.explore > hunt.explore);
        let empty = p.choose(&m, &brain, dry());
        assert_eq!(empty.choice, None);
        assert_eq!(empty.tendencies, [0.; FOODS]);
        assert_eq!(empty.instinct.drive, 0.);
        assert!(empty.explore > fallback.explore);
    }

    #[test]
    fn real_hybrid_anatomy_and_stage_bracket_feasibility() {
        let parent_a = Form::Mantis.generate(2);
        let parent_b = Form::Moth.generate(3);
        let prey = DietPolicy::from_genome(&Form::Gnat.generate(5));
        let hybrid = Genome::crossbreed(&parent_a, &parent_b, 4);
        let real = DietPolicy::from_genome(&hybrid);
        let inherited = DietTraits::of(&hybrid);
        assert_eq!(
            real.can_use(Food::Hunt),
            inherited.can_hunt(UNDEFENDED_PREY)
        );
        assert_eq!(real.can_use(Food::Graze), inherited.plant > 0.);
        assert_eq!(real.can_hunt(&prey), inherited.can_hunt(prey.traits));

        let capable = controlled(0.42, 0.3, 0.9, 0.5);
        let limited = controlled(0.68, 0.3, 0.18, 0.5);
        assert!(capable.can_use(Food::Hunt));
        assert!(!limited.can_use(Food::Hunt));
        assert!(capable.can_hunt(&limited));
        assert!(!limited.can_hunt(&capable));
        let mut m = DietMemory::default();
        m.record_consumed(Food::Hunt, 1.);
        let brain = TinyBrain::from_genome(&hybrid);
        let prey_only = DietSenses {
            quarry: 1.,
            ..dry()
        };
        assert_eq!(limited.choose(&m, &brain, prey_only).choice, None);
        assert_eq!(
            capable
                .choose(
                    &m,
                    &brain,
                    DietSenses {
                        mature: false,
                        ..prey_only
                    }
                )
                .choice,
            None
        );
        assert_eq!(
            capable
                .choose(
                    &m,
                    &brain,
                    DietSenses {
                        dry: false,
                        ..prey_only
                    }
                )
                .choice,
            None
        );
        assert_eq!(
            capable
                .choose(
                    &m,
                    &brain,
                    DietSenses {
                        hunger: 0.18,
                        ..prey_only
                    }
                )
                .choice,
            None
        );
    }

    #[test]
    fn failed_observations_do_not_teach_and_noise_is_bounded() {
        let genome = Form::Moth.generate(52);
        let p = controlled(0.88, 0.2, 0.10, 0.42);
        let brain = TinyBrain::from_genome(&genome);
        let mut m = DietMemory::default();
        let initial = m;
        for input in [0., -0.4, f32::NAN, f32::INFINITY] {
            m.record_consumed(Food::Graze, input);
            m.advance(input);
        }
        assert_eq!(m, initial);
        let noisy = p.choose(
            &m,
            &brain,
            DietSenses {
                plant: f32::NAN,
                carrion: f32::INFINITY,
                quarry: 1.,
                threat: -3.,
                alarm_memory: f32::NAN,
                ..dry()
            },
        );
        assert_eq!(noisy.choice, None);
        assert!((0. ..=1.).contains(&noisy.explore));
        assert_eq!(noisy.tendencies, [0.; FOODS]);
        for _ in 0..200 {
            m.record_consumed(Food::Scavenge, f32::MAX);
        }
        assert!((0.99..=1.).contains(&m.confidence(Food::Scavenge)));
        m.advance(f32::MAX);
        assert_eq!(m.confidence(Food::Scavenge), 0.);
    }
}

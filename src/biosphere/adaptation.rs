//! Local selection pressure for NOEMA's fictional organisms.
//! Phenotypes are projections of existing portable genome fields. Habitat
//! changes energy costs/assimilation, never an individual's genome or ancestry.

use noema_core::{
    genome::{DorsalStructure, HeadMorphology, MaterialAppearance},
    morph::{AppendageClass, MAX_APPENDAGES, MAX_SEGMENTS},
    Genome,
};

/// Four local 0..=1 axes, supplied by engine terrain and the living habitat.
/// Values outside the interval saturate; unknown/non-finite is neutral (0.5).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pressure {
    pub(crate) warmth: f32,
    pub(crate) moisture: f32,
    pub(crate) canopy: f32,
    pub(crate) fertility: f32,
}

impl Default for Pressure {
    fn default() -> Self {
        Self {
            warmth: 0.5,
            moisture: 0.5,
            canopy: 0.5,
            fertility: 0.5,
        }
    }
}

/// Bounded inherited affinities. Cache once per immutable genome; evaluating
/// many pressure samples then takes four scalar products, not a genome scan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Phenotype {
    warmth: f32,
    moisture: f32,
    canopy: f32,
    fertility: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fitness {
    /// Signed local fit, from -1 to +1. Four preferences can offset each other.
    pub(crate) score: f32,
    /// Multiplier for existing maintenance costs, never a free energy source.
    pub(crate) metabolism: f32,
    /// Multiplier for food actually consumed; receiving nothing still gives zero.
    pub(crate) food_yield: f32,
}

/// Give a stocked patch more value when this particular inherited body
/// both digests its food well and spends less energy in its local climate.
/// Never give an empty or invalid patch a positive food signal.
#[cfg(test)]
pub(super) fn grazer_patch_score(
    producer: u16,
    travel: f32,
    fitness: Option<Fitness>,
) -> Option<f32> {
    if producer < 24 || !travel.is_finite() || travel < 0. {
        return None;
    }
    let (yield_factor, local_affinity) =
        fitness.map_or((1., 0.), |fit| (fit.food_yield, 1. - fit.metabolism));
    Some(f32::from(producer) * yield_factor + 700. * local_affinity - 0.9 * travel)
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.5
    }
}

fn signed(value: f32) -> f32 {
    unit(value).mul_add(2., -1.)
}

impl Phenotype {
    pub(crate) fn of(genome: &Genome) -> Self {
        let (mut flex, mut membrane, mut density, mut count) = (0., 0., 0., 0.);
        for segment in genome.morph.segments.iter().take(MAX_SEGMENTS) {
            flex += f32::from(segment.flex) / 255.;
            membrane += f32::from(segment.membrane.min(3)) / 3.;
            density += f32::from(segment.density.min(3)) / 3.;
            count += 1.;
        }
        if count > 0. {
            flex /= count;
            membrane /= count;
            density /= count;
        } else {
            (flex, membrane, density) = (0.5, 0.5, 0.5);
        }
        let (mut flaps, mut chains, mut limbs, mut physical) = (0., 0., 0., 0.);
        for appendage in genome.morph.appendages.iter().take(MAX_APPENDAGES) {
            let weight = appendage.physical_count() as f32;
            match appendage.class() {
                AppendageClass::Flap => flaps += weight,
                AppendageClass::Chain => chains += weight,
                AppendageClass::Limb => limbs += weight,
            }
            physical += weight;
        }
        if physical > 0. {
            flaps /= physical;
            chains /= physical;
            limbs /= physical;
        }
        let surface = match genome.material {
            MaterialAppearance::ChitinFiligree => 0.2,
            MaterialAppearance::BioluminescentInk => 0.36,
            MaterialAppearance::TranslucentGlass => 0.67,
            MaterialAppearance::PrismaticMesh => 0.8,
            MaterialAppearance::LuminousWireframe => 0.94,
        };
        let dorsal = match genome.dorsal_structure {
            DorsalStructure::LateralFins => 1.,
            DorsalStructure::CiliaFringe => 0.86,
            DorsalStructure::ResonantHalo => 0.56,
            DorsalStructure::OrbitingSatellites => 0.45,
            DorsalStructure::WireframeWings => 0.29,
            DorsalStructure::None => 0.27,
            DorsalStructure::DorsalSpikes => 0.14,
        };
        let head = match genome.head_morphology {
            HeadMorphology::AcousticDish | HeadMorphology::AntennaArray => 0.18,
            HeadMorphology::SensorHalo | HeadMorphology::CyclopsLens => 0.32,
            HeadMorphology::ArachnidCluster | HeadMorphology::TwinOcular => 0.58,
            HeadMorphology::CrescentCrest | HeadMorphology::TriProngCrown => 0.72,
            HeadMorphology::MandiblePincers => 0.9,
        };
        let tempo = unit((genome.speed_mul - 0.5) / 1.5);
        let bulk = unit((genome.anatomy.base_scale - 0.5) / 1.25);
        Self {
            // Light shells shed heat; denser bodies favor cooler terrain.
            warmth: signed(surface * 0.66 + (1. - density) * 0.22 + tempo * 0.12),
            // Flexible membranes and wet-adapted silhouette trade against dry
            // ground footholds, without imposing a movement lock.
            moisture: signed(dorsal * 0.60 + membrane * 0.22 + flex * 0.10 + flaps * 0.08),
            // Foliage gaps favor articulated, compact, sensory forms; gliders
            // feel more at home where the overhead path is open.
            canopy: signed((1. - flaps) * 0.39 + limbs * 0.22 + chains * 0.17 + (1. - bulk) * 0.22),
            // Active forms benefit from rich patches; surveyors can do more
            // with less in sparse ground, with no cost-free food creation.
            fertility: signed(head * 0.62 + tempo * 0.20 + bulk * 0.18),
        }
    }

    pub(crate) fn evaluate(self, pressure: Pressure) -> Fitness {
        let score = (self.warmth * signed(pressure.warmth) * 0.30
            + self.moisture * signed(pressure.moisture) * 0.29
            + self.canopy * signed(pressure.canopy) * 0.22
            + self.fertility * signed(pressure.fertility) * 0.19)
            .clamp(-1., 1.);
        Fitness {
            score,
            metabolism: 1. - 0.24 * score,
            food_yield: 1. + 0.16 * score,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::{genome::GenomeOrigin, microfauna::Form, SplitMix64};

    const HOT_DRY_OPEN: Pressure = Pressure {
        warmth: 0.95,
        moisture: 0.08,
        canopy: 0.1,
        fertility: 0.19,
    };
    const COOL_WET_CANOPY: Pressure = Pressure {
        warmth: 1. - HOT_DRY_OPEN.warmth,
        moisture: 1. - HOT_DRY_OPEN.moisture,
        canopy: 1. - HOT_DRY_OPEN.canopy,
        fertility: 1. - HOT_DRY_OPEN.fertility,
    };

    #[test]
    fn foraging_prefers_usable_local_fit_but_cannot_create_food() {
        let good = Some(Fitness {
            score: 0.6,
            metabolism: 0.856,
            food_yield: 1.096,
        });
        let bad = Some(Fitness {
            score: -0.6,
            metabolism: 1.144,
            food_yield: 0.904,
        });
        assert!(grazer_patch_score(400, 40., good) > grazer_patch_score(400, 40., bad));
        assert!(grazer_patch_score(400, 40., bad) > grazer_patch_score(0, 0., good));
        assert!(grazer_patch_score(900, 40., bad) > grazer_patch_score(400, 40., good));
        assert!(grazer_patch_score(400, 40., good) > grazer_patch_score(400, 420., good));
        assert_eq!(grazer_patch_score(400, f32::NAN, good), None);
    }

    #[test]
    fn local_conditions_trade_off_without_mutating_or_reseeding_the_genome() {
        let g = Form::Mantis.generate(771);
        let original = g.clone();
        let p = Phenotype::of(&g);
        let open = p.evaluate(HOT_DRY_OPEN);
        let canopy = p.evaluate(COOL_WET_CANOPY);
        assert!((open.score + canopy.score).abs() < 0.000001);
        assert!((open.score - canopy.score).abs() > 0.005);
        assert!((0.76..=1.24).contains(&open.metabolism));
        assert!((0.84..=1.16).contains(&open.food_yield));
        let mut other_id = g.clone();
        other_id.seed = 123;
        other_id.generation += 21;
        other_id.species_name = "different label".into();
        assert_eq!(p, Phenotype::of(&other_id));
        assert_eq!(g, original);
        let neutral = p.evaluate(Pressure {
            warmth: f32::NAN,
            moisture: f32::INFINITY,
            canopy: f32::NEG_INFINITY,
            ..Pressure::default()
        });
        assert_eq!(
            neutral,
            Fitness {
                score: 0.,
                metabolism: 1.,
                food_yield: 1.,
            }
        );
    }

    #[test]
    fn neutral_noisy_and_extreme_world_samples_have_bounded_costs_and_yields() {
        for id in 0..144 {
            let genome = Form::PRISM[id as usize % 8].generate(id);
            let phenotype = Phenotype::of(&genome);
            for pressures in [
                HOT_DRY_OPEN,
                COOL_WET_CANOPY,
                Pressure {
                    warmth: -12.,
                    fertility: 48.,
                    ..Pressure::default()
                },
                Pressure::default(),
            ] {
                let result = phenotype.evaluate(pressures);
                assert!((-1. ..=1.).contains(&result.score));
                assert!((0.76..=1.24).contains(&result.metabolism));
                assert!((0.84..=1.16).contains(&result.food_yield));
            }
        }
    }

    fn ranked_selection(mut cohort: Vec<Genome>, pressure: Pressure) -> Vec<Genome> {
        // Controlled strong selection premise: parents are the highest-scoring
        // sixteens. The real world uses bounded energy feedback instead; this
        // checks heritability and directional potential, not Android speed.
        for generation in 1..=4 {
            cohort.sort_by(|a, b| {
                Phenotype::of(b)
                    .evaluate(pressure)
                    .score
                    .total_cmp(&Phenotype::of(a).evaluate(pressure).score)
                    .then_with(|| a.seed.cmp(&b.seed))
            });
            cohort = (0..64)
                .map(|i| {
                    let a = &cohort[i % 16];
                    let b = &cohort[(i + 3 + i / 16) % 16];
                    let seed =
                        SplitMix64::mix_u64(0xa731_7634_a441_2826 ^ (generation * 71 + i as u64));
                    let child = Genome::crossbreed(a, b, seed);
                    assert_eq!(child.generation, generation as u32);
                    assert_eq!(
                        child.origin,
                        GenomeOrigin::Crossbred {
                            parent_a: a.seed,
                            parent_b: b.seed,
                        }
                    );
                    child
                })
                .collect();
        }
        cohort
    }

    fn mean(cohort: &[Genome], pressure: Pressure) -> f32 {
        cohort
            .iter()
            .map(|g| Phenotype::of(g).evaluate(pressure).score)
            .sum::<f32>()
            / cohort.len() as f32
    }

    #[test]
    fn one_founder_pool_can_diverge_under_opposing_selection_with_real_crossbreeding() {
        let founders = (0..64)
            .map(|id| Form::PRISM[id as usize % 8].generate(id))
            .collect::<Vec<_>>();
        let dry = ranked_selection(founders.clone(), HOT_DRY_OPEN);
        let wet = ranked_selection(founders.clone(), COOL_WET_CANOPY);
        let dry_local = mean(&dry, HOT_DRY_OPEN);
        let dry_visitor = mean(&wet, HOT_DRY_OPEN);
        let wet_local = mean(&wet, COOL_WET_CANOPY);
        let wet_visitor = mean(&dry, COOL_WET_CANOPY);
        eprintln!("four-generation dry local {dry_local:.4} vs visitor {dry_visitor:.4}, wet local {wet_local:.4} vs visitor {wet_visitor:.4}");
        assert!(dry_local > mean(&founders, HOT_DRY_OPEN) + 0.025);
        assert!(wet_local > mean(&founders, COOL_WET_CANOPY) + 0.025);
        assert!(dry_local > dry_visitor + 0.1 && wet_local > wet_visitor + 0.1);
        // Same stock and travel: inherited cohorts favor opposite climates.
        let mean_patch = |cohort: &[Genome], pressure| {
            cohort
                .iter()
                .map(|g| {
                    let fit = Phenotype::of(g).evaluate(pressure);
                    grazer_patch_score(440, 100., Some(fit)).unwrap()
                })
                .sum::<f32>()
                / cohort.len() as f32
        };
        assert!(mean_patch(&dry, HOT_DRY_OPEN) > mean_patch(&dry, COOL_WET_CANOPY));
        assert!(mean_patch(&wet, COOL_WET_CANOPY) > mean_patch(&wet, HOT_DRY_OPEN));
        assert_eq!(dry, ranked_selection(founders, HOT_DRY_OPEN));
    }
}

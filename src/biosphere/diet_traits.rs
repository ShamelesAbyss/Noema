//! Inherited feeding performance for the fictional Wilds simulation.
//! A genome constrains what a resident can use, not what it chooses to eat.

use noema_core::{
    genome::{CapabilityKind, HeadMorphology},
    morph::{AppendageClass, MAX_APPENDAGES, MAX_SEGMENTS},
    Genome,
};

/// Independent, normalized performance channels. They are not probabilities
/// and do not sum to one: an efficient omnivore can have multiple strengths.
/// Calculate once per immutable active genome, not per target or world tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DietTraits {
    pub(crate) plant: f32,
    pub(crate) carrion: f32,
    pub(crate) hunt: f32,
    pub(crate) defense: f32,
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.5
    }
}

impl DietTraits {
    pub(crate) fn of(genome: &Genome) -> Self {
        use HeadMorphology::*;
        // Intake and capture are different functions of the same inherited
        // head. A head shape alone is never a permit or a feeding class.
        let (bite, sieve) = match genome.head_morphology {
            MandiblePincers => (1., 0.22),
            ArachnidCluster => (0.68, 0.25),
            CrescentCrest => (0.55, 0.61),
            TriProngCrown => (0.56, 0.56),
            TwinOcular => (0.33, 0.75),
            CyclopsLens => (0.35, 0.66),
            AntennaArray => (0.24, 0.93),
            SensorHalo => (0.28, 0.81),
            AcousticDish => (0.29, 0.87),
        };

        let mut armor = 0.;
        let mut slim = 0.;
        let mut sections = 0.0f32;
        for segment in genome.morph.segments.iter().take(MAX_SEGMENTS) {
            sections += 1.;
            armor += f32::from(segment.density.min(3)) / 3.;
            slim += 1. - f32::from(segment.width) / 255.;
        }
        if sections > 0. {
            armor /= sections;
            slim /= sections;
        }

        let mut legs = 0.;
        let mut raptors = 0.;
        let mut foils = 0.;
        let mut antennae = 0.;
        for appendage in genome.morph.appendages.iter().take(MAX_APPENDAGES) {
            let span = f32::from(appendage.length) / 255. * appendage.physical_count() as f32;
            match appendage.class() {
                AppendageClass::Limb => {
                    legs += span;
                    // Code 9 is the jointed raptorial appendage, not a species.
                    if appendage.kind == 9 {
                        raptors += span;
                    }
                }
                AppendageClass::Flap => foils += span,
                AppendageClass::Chain => antennae += span,
            }
        }
        let grip = unit(0.52 * unit(legs / 4.) + 0.72 * unit(raptors / 1.4));
        let flight = unit(foils / 3.8);
        let tracking = unit(antennae / 1.5);
        let silk = unit(
            genome
                .has_capability(CapabilityKind::SilkWeaver)
                .unwrap_or(0.),
        );
        let speed = unit((genome.speed_mul - 0.55) / 1.65);
        let bulk = unit((genome.anatomy.base_scale - 0.55) / 1.3);
        let pursuit = unit((0.38 * speed + 0.62 * flight) * (0.37 + 0.63 * slim));
        let mobility = unit(0.47 * speed + 0.32 * flight + 0.21 * unit(legs / 4.));

        // Capture anatomy shifts plant efficiency downward without disabling
        // grazing; jointed front limbs and foil-assisted tracking can instead
        // strengthen capture without pincers. Harder bodies handle carrion
        // better, while armor and mobility make for a tougher target.
        Self {
            plant: unit(0.18 + 0.52 * sieve + 0.15 * tracking + 0.16 * flight - 0.19 * grip),
            carrion: unit(0.13 + 0.33 * bite + 0.20 * armor + 0.18 * tracking + 0.13 * bulk),
            hunt: unit(0.06 + 0.25 * bite + 0.36 * grip + 0.33 * pursuit + 0.08 * silk),
            defense: unit(0.13 + 0.28 * mobility + 0.27 * armor + 0.24 * bulk + 0.08 * grip),
        }
    }

    /// Anatomical capture edge only. Range, cover, contact, reserves, and
    /// tactics still decide whether a resident attempts or makes a catch.
    pub(crate) fn hunt_advantage(self, prey: Self) -> f32 {
        self.hunt - prey.defense
    }

    pub(crate) fn can_hunt(self, prey: Self) -> bool {
        self.hunt >= 0.34 && self.hunt_advantage(prey) >= 0.02
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::microfauna::Form;

    #[test]
    fn identity_metadata_and_lineage_history_do_not_confer_feeding_ability() {
        let g = Form::Moth.generate(31);
        let mut renamed = g.clone();
        renamed.seed = 5001;
        renamed.species_name = "Predator".into();
        renamed.glyph_tag = "MICRO:MANTIS".into();
        renamed.generation = 42;
        renamed.history = vec!["Hunting lessons".into()];
        assert_eq!(DietTraits::of(&g), DietTraits::of(&renamed));
    }

    #[test]
    fn anatomical_changes_affect_matchups_without_a_species_switch() {
        let mut grazer = Form::Gnat.generate(41);
        let moth = DietTraits::of(&Form::Moth.generate(31));
        let shell = DietTraits::of(&Form::Beetle.generate(91));
        let before = DietTraits::of(&grazer);
        grazer.head_morphology = HeadMorphology::MandiblePincers;
        for a in &mut grazer.morph.appendages {
            if a.class() == AppendageClass::Limb {
                a.kind = 9;
                a.length = 120;
            }
        }
        let after = DietTraits::of(&grazer);
        assert!(before.plant > after.plant && after.plant > 0.);
        assert!(after.carrion > before.carrion);
        assert!(!before.can_hunt(moth));
        assert!(after.can_hunt(moth));
        assert!(after.hunt_advantage(moth) > after.hunt_advantage(shell));
        assert_eq!(Form::identify(&grazer), Some(Form::Gnat));
    }

    #[test]
    fn two_plant_efficient_parents_can_produce_both_flexible_and_grazing_offspring() {
        let a = Form::Moth.generate(32);
        let b = Form::Gnat.generate(41);
        let target = DietTraits::of(&b);
        let defended = DietTraits::of(&Form::Beetle.generate(91));
        assert!(!DietTraits::of(&a).can_hunt(target));
        assert!(!DietTraits::of(&b).can_hunt(target));
        let keeper = |seed| DietTraits::of(&Genome::crossbreed(&a, &b, seed));
        let grazer = keeper(200);
        let opportunist = keeper(210);
        assert!(!grazer.can_hunt(target));
        assert!(opportunist.can_hunt(target));
        assert!(!opportunist.can_hunt(defended));
        assert!(opportunist.plant > 0.60 && opportunist.carrion > 0.30);
        assert_eq!(keeper(210), opportunist);
    }

    #[test]
    fn a_mutation_can_change_flexibility_without_relabeling_the_body_plan() {
        let parent = Form::Moth.generate(32);
        let target = DietTraits::of(&Form::Gnat.generate(41));
        let descendant = parent.mutate(0.70, 204);
        let fit = DietTraits::of(&descendant);
        assert_eq!(Form::identify(&descendant), Some(Form::Moth));
        assert!(!DietTraits::of(&parent).can_hunt(target));
        assert!(fit.can_hunt(target) && fit.plant > 0.70);
    }

    #[test]
    fn choosing_parents_under_capture_pressure_shifts_the_next_generation() {
        let a = Form::Moth.generate(31);
        let b = Form::Gnat.generate(41);
        let mut pool = (200..=455)
            .map(|seed| {
                let child = Genome::crossbreed(&a, &b, seed);
                (DietTraits::of(&child).hunt, child)
            })
            .collect::<Vec<_>>();
        pool.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mean_hunt = |a, b| {
            (502..=565)
                .map(|seed| DietTraits::of(&Genome::crossbreed(a, b, seed)).hunt)
                .sum::<f32>()
                / 64.
        };
        let low = mean_hunt(&pool[0].1, &pool[1].1);
        let high = mean_hunt(&pool[255].1, &pool[254].1);
        assert!(high - low > 0.06, "{low} vs {high}");
    }

    #[test]
    fn tissues_can_support_different_feeding_niches_without_exclusive_roles() {
        let moth = DietTraits::of(&Form::Moth.generate(31));
        let ant = DietTraits::of(&Form::Ant.generate(41));
        let mantis = DietTraits::of(&Form::Mantis.generate(41));
        let gnat = DietTraits::of(&Form::Gnat.generate(41));
        assert!(moth.plant > ant.plant && ant.carrion > moth.carrion);
        assert!(mantis.hunt > gnat.hunt && mantis.can_hunt(gnat));
        assert!(moth.plant > 0. && moth.carrion > 0. && moth.hunt > 0.);
    }

    #[test]
    fn malformed_float_inputs_cannot_escape_bounded_performance() {
        let mut g = Genome::from_seed(32);
        g.anatomy.base_scale = f32::NAN;
        g.speed_mul = f32::INFINITY;
        if let Some(c) = g.capabilities.first_mut() {
            c.affinity = f32::NEG_INFINITY;
        }
        let d = DietTraits::of(&g);
        for value in [d.plant, d.carrion, d.hunt, d.defense] {
            assert!((0.0..=1.0).contains(&value));
        }
    }
}

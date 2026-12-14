//! Constrained, seed-driven body plans. The result is an ordinary portable
//! specimen, not a special save format or a change to legacy seed generation.
use crate::{
    morph::{AppendageClass, AppendageGene, SegmentGene},
    BodyTopology, DorsalStructure, Genome, HeadMorphology, LocomotionStyle, MaterialAppearance,
    SplitMix64, SymmetryMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Ant,
    Beetle,
    Centipede,
    Spider,
    Gnat,
    Mantis,
    Moth,
    Dragonfly,
}

impl Form {
    pub const ALL: [Self; 5] = [
        Self::Ant,
        Self::Beetle,
        Self::Centipede,
        Self::Spider,
        Self::Gnat,
    ];

    pub const PRISM: [Self; 8] = [
        Self::Ant,
        Self::Beetle,
        Self::Centipede,
        Self::Spider,
        Self::Gnat,
        Self::Mantis,
        Self::Moth,
        Self::Dragonfly,
    ];

    /// Constrains fresh interactive emergence without changing legacy seed decoding.
    pub fn for_emergence(seed: u64) -> Self {
        let index = SplitMix64::mix_u64(seed ^ 0xE449_4D45_5247_454E) % Self::PRISM.len() as u64;
        Self::PRISM[index as usize]
    }

    pub fn airborne(self) -> bool {
        matches!(self, Self::Gnat | Self::Moth | Self::Dragonfly)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ant => "Ant",
            Self::Beetle => "Beetle",
            Self::Centipede => "Centipede",
            Self::Spider => "Spider",
            Self::Gnat => "Gnat",
            Self::Mantis => "Mantis",
            Self::Moth => "Moth",
            Self::Dragonfly => "Dragonfly",
        }
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Ant => "MICRO:ANT",
            Self::Beetle => "MICRO:BEETLE",
            Self::Centipede => "MICRO:CENTIPEDE",
            Self::Spider => "MICRO:SPIDER",
            Self::Gnat => "MICRO:GNAT",
            Self::Mantis => "MICRO:MANTIS",
            Self::Moth => "MICRO:MOTH",
            Self::Dragonfly => "MICRO:DRAGONFLY",
        }
    }

    pub fn identify(genome: &Genome) -> Option<Self> {
        if !matches!(
            genome.topology,
            BodyTopology::ArthropodChain | BodyTopology::SerpentineRibbon
        ) {
            return None;
        }
        let form = Self::PRISM
            .into_iter()
            .find(|form| genome.glyph_tag == form.marker())?;
        let tally = |class| {
            genome
                .morph
                .appendages
                .iter()
                .filter(|a| a.class() == class)
                .map(AppendageGene::physical_count)
                .sum::<usize>()
        };
        let feet = tally(AppendageClass::Limb);
        let antennae = tally(AppendageClass::Chain);
        let foils = tally(AppendageClass::Flap);
        let count = genome.morph.segments.len();
        let valid = match form {
            Self::Ant => (count, feet, antennae, foils) == (4, 6, 2, 0),
            Self::Beetle => (count, feet, antennae, foils) == (3, 6, 2, 0),
            Self::Centipede => {
                (8..=11).contains(&count) && feet == (count - 1) * 2 && antennae == 2 && foils == 0
            }
            Self::Spider => (count, feet, antennae, foils) == (2, 8, 0, 0),
            Self::Gnat => (count, feet, antennae, foils) == (3, 6, 2, 2),
            Self::Mantis => (count, feet, antennae, foils) == (4, 6, 2, 0),
            Self::Moth => (count, feet, antennae, foils) == (4, 6, 2, 4),
            Self::Dragonfly => (count, feet, antennae, foils) == (6, 6, 2, 4),
        };
        valid.then_some(form)
    }

    pub fn generate(self, seed: u64) -> Genome {
        let mut rng = SplitMix64::new(seed ^ 0x38E4_A71F_0C27_B163 ^ (self as u64) << 39);
        let mut genome = Genome::from_seed(seed);
        let ancestor = genome.species_name.clone();
        genome.species_name = format!("{} {ancestor}", self.label());
        genome.glyph_tag = self.marker().into();
        genome.symmetry = SymmetryMode::Bilateral;
        genome.topology = if self == Self::Centipede {
            BodyTopology::SerpentineRibbon
        } else {
            BodyTopology::ArthropodChain
        };
        genome.locomotion = match self {
            Self::Centipede => LocomotionStyle::SerpentineUndulation,
            Self::Gnat | Self::Moth | Self::Dragonfly => LocomotionStyle::GyroscopicGlide,
            Self::Mantis => LocomotionStyle::DendriticReach,
            _ => LocomotionStyle::ArticulatedGait,
        };
        genome.head_morphology = match self {
            Self::Spider => HeadMorphology::ArachnidCluster,
            Self::Ant | Self::Centipede => HeadMorphology::MandiblePincers,
            _ => HeadMorphology::TwinOcular,
        };
        genome.dorsal_structure = DorsalStructure::None;
        genome.material = MaterialAppearance::ChitinFiligree;
        let roll = rng.range_u32(0, 25) as f32 / 100.0;
        genome.anatomy.base_scale = if self == Self::Gnat {
            0.62 + roll * 0.72
        } else {
            0.90 + roll
        };
        genome.anatomy.bioluminescence = 0.35 + roll;
        genome.anatomy.asymmetry_bias = 0.0;
        genome.speed_mul = 0.9 + roll * 1.9;

        // Length, width, outer polygon family, membrane type. The winged form
        // is small but keeps physical limbs and a thoracic wing pair.
        let mut plans = match self {
            Self::Ant => vec![
                (72, 82, 4, 1),
                (100, 92, 3, 3),
                (65, 12, 2, 0),
                (153, 145, 4, 1),
            ],
            Self::Beetle => vec![(48, 57, 4, 1), (86, 158, 4, 3), (220, 218, 4, 3)],
            Self::Centipede => {
                let count = rng.range_u32(8, 12) as usize;
                let mut sections = vec![(78, 117, 3, 3)];
                for i in 1..count {
                    sections.push((
                        53 - i as i32,
                        109 - i as i32 * 6,
                        3,
                        if i % 2 == 0 { 3 } else { 0 },
                    ));
                }
                sections
            }
            Self::Spider => vec![(114, 147, 4, 3), (176, 181, 4, 1)],
            Self::Gnat => vec![(50, 83, 4, 1), (81, 100, 4, 1), (107, 53, 7, 0)],
            Self::Mantis => vec![
                (72, 96, 6, 1),
                (158, 43, 7, 3),
                (91, 44, 2, 0),
                (206, 112, 5, 2),
            ],
            Self::Moth => vec![
                (55, 86, 1, 1),
                (95, 111, 3, 2),
                (105, 82, 6, 3),
                (60, 55, 8, 1),
            ],
            Self::Dragonfly => vec![
                (60, 111, 1, 2),
                (99, 85, 0, 3),
                (86, 41, 3, 0),
                (111, 26, 3, 2),
                (105, 26, 6, 1),
                (67, 18, 8, 3),
            ],
        };
        let count = plans.len();
        let mut segments = Vec::with_capacity(count);
        for (i, (length, width, outer, membrane)) in plans.drain(..).enumerate() {
            let prototype = genome.morph.segments[i % genome.morph.segments.len()];
            segments.push(SegmentGene {
                length: varied(length, 12, &mut rng),
                width: varied(
                    width,
                    if self == Self::Ant && i == 2 { 4 } else { 16 },
                    &mut rng,
                ),
                outer: outer as u8,
                membrane: membrane as u8,
                attach: 128,
                angle: 128,
                layers: 2 + prototype.layers % 3,
                partition: 1 + prototype.partition % 5,
                ornament: prototype.ornament % 3,
                sensory: if i == 0 {
                    if self == Self::Spider {
                        5
                    } else {
                        2
                    }
                } else {
                    0
                },
                organelle: 2 + prototype.organelle % 4,
                density: if self == Self::Beetle { 3 } else { 1 },
                osc_amp: if self == Self::Centipede {
                    varied(72, 23, &mut rng)
                } else {
                    varied(44, 19, &mut rng)
                },
                ..prototype
            });
        }
        let mut appendages = Vec::with_capacity(count + 1);
        let mut add = |kind, segment, length, curl, phase| {
            appendages.push(AppendageGene {
                kind,
                segment,
                side: 2,
                joints: if kind == 1 { 4 } else { 3 },
                length: varied(length, 18, &mut rng),
                taper: 126,
                branch: if kind == 10 { 2 } else { 0 },
                node_shape: 1,
                speed: varied(122, 28, &mut rng),
                curl,
                phase,
                hue: 128,
            })
        };
        if self != Self::Spider {
            let whisker = if self == Self::Moth { 6 } else { 1 };
            let reach = match self {
                Self::Mantis => 196,
                Self::Moth => 126,
                Self::Ant => 121,
                Self::Dragonfly | Self::Gnat => 56,
                _ => 77,
            };
            add(whisker, 0, reach, 50, 88);
        }
        match self {
            Self::Centipede => {
                for i in 1..count {
                    add(0, i as u8, 35 + (count - i) as i32 * 4, 128, (i * 24) as u8);
                }
            }
            Self::Spider => {
                for (i, curl) in [14, 84, 168, 238].into_iter().enumerate() {
                    add(0, 0, 198 + (1 - i as i32).abs() * -14, curl, i as u8 * 50);
                }
            }
            Self::Mantis => {
                add(9, 1, 164, 13, 10);
                add(0, 2, 121, 106, 91);
                add(0, 2, 167, 218, 153);
            }
            _ => {
                let reach = match self {
                    Self::Ant => 106,
                    Self::Beetle => 62,
                    _ => 31,
                };
                for (i, curl) in [27, 128, 231].into_iter().enumerate() {
                    add(0, 1, reach, curl, i as u8 * 72);
                }
                match self {
                    Self::Gnat => add(10, 1, 199, 154, 55),
                    Self::Moth => {
                        add(10, 1, 243, 78, 30);
                        add(10, 2, 163, 201, 113);
                    }
                    Self::Dragonfly => {
                        add(10, 1, 244, 166, 52);
                        add(10, 2, 220, 131, 83);
                    }
                    _ => {}
                }
            }
        }
        // Long-tail variants keep the same physical roles but can split a
        // mirrored socket pair into independently tuned left/right organs.
        if rng.chance(0.37) {
            let slot = rng.range_u32(0, appendages.len() as u32) as usize;
            let mut other = appendages[slot];
            appendages[slot].side = 0;
            other.side = 1;
            other.length = varied(i32::from(other.length), 31, &mut rng);
            other.phase = other.phase.wrapping_add(rng.range_u32(20, 94) as u8);
            appendages.insert(slot + 1, other);
            genome.symmetry = SymmetryMode::Asymmetric;
        }
        genome.morph.segments = segments;
        genome.morph.appendages = appendages;
        genome.anatomy.segment_count = count as u8;
        genome.anatomy.limb_pairs = (genome
            .morph
            .appendages
            .iter()
            .filter(|g| g.class() == AppendageClass::Limb)
            .map(AppendageGene::physical_count)
            .sum::<usize>() as u8
            / 2)
        .min(8);
        genome.validate_bounds();
        genome
    }
}

/// Recombine a scaffold without changing its homologous appendage sockets or
/// roles. Relative indexing aligns short and long centipede trunks.
pub(crate) fn inherit_shape(child: &mut Genome, backbone: &Genome, donor: &Genome, strength: f32) {
    let Some(form) = Form::identify(backbone) else {
        return;
    };
    let mut rng = SplitMix64::new(child.seed ^ 0xA700_D57E_BD61_2E4B);
    child.topology = backbone.topology;
    child.locomotion = backbone.locomotion;
    child.symmetry = backbone.symmetry;
    child.head_morphology = backbone.head_morphology;
    child.dorsal_structure = backbone.dorsal_structure;
    child.material = backbone.material;
    child.anatomy.segment_count = backbone.anatomy.segment_count;
    child.anatomy.limb_pairs = backbone.anatomy.limb_pairs;
    child.anatomy.branch_depth = backbone.anatomy.branch_depth;
    child.anatomy.tendril_count = backbone.anatomy.tendril_count;
    child.anatomy.tendril_nodes = backbone.anatomy.tendril_nodes;
    child.glyph_tag = form.marker().into();
    child.species_name = format!("{} {}", form.label(), child.species_name);
    child.morph = backbone.morph.clone();

    let interpolate = |a: u8, b: u8, blend: f32| {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * blend).round() as u8
    };
    let map = |i: usize, src: usize, dst: usize| {
        if i == 0 || dst <= 1 {
            0
        } else {
            1 + (i - 1) * (dst - 2) / src.saturating_sub(2).max(1)
        }
    };
    let count = child.morph.segments.len();
    for (i, gene) in child.morph.segments.iter_mut().enumerate() {
        let other = donor.morph.segments[map(i, count, donor.morph.segments.len())];
        let blend = strength * (0.25 + rng.range_u32(0, 76) as f32 / 100.0);
        gene.length = interpolate(gene.length, other.length, blend);
        gene.width = interpolate(gene.width, other.width, blend);
        gene.flex = interpolate(gene.flex, other.flex, blend);
        gene.osc_amp = interpolate(gene.osc_amp, other.osc_amp, blend);
        if rng.chance(blend) {
            gene.hue = other.hue;
            gene.density = other.density;
        }
    }
    let count = child.morph.appendages.len();
    for (i, gene) in child.morph.appendages.iter_mut().enumerate() {
        let other = donor.morph.appendages[map(i, count, donor.morph.appendages.len())];
        if gene.class() == other.class() {
            let blend = strength * (0.28 + rng.range_u32(0, 73) as f32 / 100.0);
            gene.length = interpolate(gene.length, other.length, blend);
            gene.speed = interpolate(gene.speed, other.speed, blend);
            gene.taper = interpolate(gene.taper, other.taper, blend);
            gene.curl = interpolate(gene.curl, other.curl, blend);
        }
    }
}

fn varied(center: i32, amount: i32, rng: &mut SplitMix64) -> u8 {
    (center + rng.range_u32(0, (amount * 2 + 1) as u32) as i32 - amount).clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyRig, OrganismProfile, SpecimenBundle, Vec2};

    #[test]
    fn same_family_offspring_inherit_shape_without_regenerating_or_changing_parents() {
        for (i, form) in Form::ALL.into_iter().enumerate() {
            let a = form.generate(467 + i as u64);
            let b = form.generate(41_392 + i as u64);
            let unmodified = [a.clone(), b.clone()];
            for seed in 900..932 {
                let mutant = a.mutate(0.67, seed);
                let child = Genome::crossbreed(&a, &b, seed);
                assert_eq!(Form::identify(&mutant), Some(form));
                assert_eq!(Form::identify(&child), Some(form));
                assert_eq!(child.generation, 1);
                assert!(
                    matches!(child.origin, crate::GenomeOrigin::Crossbred{parent_a,parent_b}
                    if parent_a==a.seed && parent_b==b.seed)
                );
                assert_eq!(Genome::crossbreed(&a, &b, seed), child);
            }
            assert_eq!([a.clone(), b.clone()], unmodified);
            let child = Genome::crossbreed(&a, &b, 904);
            assert_ne!(child.morph, a.morph);
            assert_ne!(child.morph, b.morph);
            let other = Form::ALL[(i + 1) % Form::ALL.len()].generate(444);
            assert_eq!(Form::identify(&Genome::crossbreed(&a, &other, 999)), None);
        }
    }

    #[test]
    fn interactive_emergence_is_readable_and_has_an_explicit_replay_seed() {
        let mut seen = [false; Form::PRISM.len()];
        for seed in 0..512 {
            let form = Form::for_emergence(seed);
            seen[form as usize] = true;
            let organism = form.generate(seed);
            assert_eq!(Form::identify(&organism), Some(form));
            let token = format!("micro:{}:{}", form.label(), organism.hex_seed());
            assert_eq!(
                crate::parse_seed_input(&token),
                Ok(crate::SeedSpec::Microfauna(form, seed))
            );
            assert_eq!(Form::for_emergence(seed).generate(seed), organism);
            assert_eq!(
                crate::parse_seed_input(&organism.hex_seed()),
                Ok(crate::SeedSpec::HexSeed(seed))
            );
            assert_ne!(Genome::from_seed(seed), organism);
        }
        assert!(seen.into_iter().all(|found| found));
        assert!(crate::parse_seed_input("micro:unknown:0x01").is_err());
        assert!(crate::parse_seed_input("micro:ant:invalid").is_err());
    }

    #[test]
    fn seeded_specimens_keep_distinct_body_plans() {
        for form in Form::PRISM {
            assert_ne!(form.generate(1).morph, form.generate(2).morph);
            assert_eq!(form.generate(4), form.generate(4));
            for seed in 0..200 {
                let genome = form.generate(seed);
                assert_eq!(Form::identify(&genome), Some(form), "{form:?} {seed}");
                assert_ne!(genome, Genome::from_seed(seed));
                let mut rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
                rig.enable_development(&genome);
                rig.update_kinematics(&genome, 1.0 / 60.0, 0.3, Vec2::new(20.0, 0.0), 1.17);
                assert_eq!(rig.nodes.len(), genome.morph.segments.len());
                assert!(rig.nodes.iter().all(|n| n.pos.is_finite()));
                assert_eq!(
                    rig.limbs.len(),
                    if form == Form::Centipede {
                        (rig.nodes.len() - 1) * 2
                    } else if form == Form::Spider {
                        8
                    } else {
                        6
                    }
                );
            }
            let genome = form.generate(0xABAD_D00D_FEDC_BA98);
            let profile = OrganismProfile::new_for_genome(&genome, 41);
            let bundle = SpecimenBundle::new(genome, profile);
            assert_eq!(
                SpecimenBundle::from_json_str(&bundle.to_json_pretty().unwrap()).unwrap(),
                bundle
            );
        }
    }
}

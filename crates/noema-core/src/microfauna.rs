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
}

impl Form {
    pub const ALL: [Self; 5] = [
        Self::Ant,
        Self::Beetle,
        Self::Centipede,
        Self::Spider,
        Self::Gnat,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ant => "Ant",
            Self::Beetle => "Beetle",
            Self::Centipede => "Centipede",
            Self::Spider => "Spider",
            Self::Gnat => "Gnat",
        }
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Ant => "MICRO:ANT",
            Self::Beetle => "MICRO:BEETLE",
            Self::Centipede => "MICRO:CENTIPEDE",
            Self::Spider => "MICRO:SPIDER",
            Self::Gnat => "MICRO:GNAT",
        }
    }

    pub fn identify(genome: &Genome) -> Option<Self> {
        if !matches!(
            genome.topology,
            BodyTopology::ArthropodChain | BodyTopology::SerpentineRibbon
        ) {
            return None;
        }
        let form = Self::ALL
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
            Self::Gnat => LocomotionStyle::GyroscopicGlide,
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
                layers: 1,
                partition: u8::from(self == Self::Centipede),
                ornament: 0,
                sensory: if i == 0 {
                    if self == Self::Spider {
                        5
                    } else {
                        2
                    }
                } else {
                    0
                },
                organelle: 0,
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
            add(1, 0, if self == Self::Ant { 121 } else { 73 }, 50, 88);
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
            _ => {
                let reach = match self {
                    Self::Ant => 106,
                    Self::Beetle => 62,
                    _ => 31,
                };
                for (i, curl) in [27, 128, 231].into_iter().enumerate() {
                    add(0, 1, reach, curl, i as u8 * 72);
                }
                if self == Self::Gnat {
                    add(10, 1, 199, 154, 55);
                }
            }
        }
        genome.morph.segments = segments;
        genome.morph.appendages = appendages;
        genome.anatomy.segment_count = count as u8;
        genome.anatomy.limb_pairs = (genome
            .morph
            .appendages
            .iter()
            .filter(|g| g.class() == AppendageClass::Limb)
            .count() as u8)
            .min(8);
        genome.validate_bounds();
        genome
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
    fn one_thousand_seeded_specimens_keep_distinct_body_plans() {
        for form in Form::ALL {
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

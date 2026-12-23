//! New-world founder silhouettes. These are synthetic founders, not children
//! of the construction templates. Already-saved genomes never enter here.
use super::{
    diet_traits::DietTraits,
    engine_field::{BiomeKind, FieldSample},
};
use noema_core::{
    genome::GenomeOrigin,
    microfauna::Form,
    morph::{AppendageClass, AppendageGene},
    BodyTopology, Genome, LocomotionStyle, SplitMix64, SymmetryMode,
};

#[derive(Clone, Copy, Debug)]
enum Niche {
    Plant,
    Carrion,
    Hunt,
}

const COHORT: [Niche; 32] = {
    use Niche::{Carrion as C, Hunt as H, Plant as P};
    [
        P, P, C, P, P, H, P, C, C, P, P, H, P, P, C, P, P, H, P, C, C, P, P, H, P, P, C, P, P, H,
        P, C,
    ]
};

#[derive(Clone, Copy, Debug)]
enum Layout {
    Wing,
    Ground,
    Ribbon,
}

fn scaffold(niche: Niche, layout: Layout, rng: &mut SplitMix64) -> Form {
    use Form::*;
    let forms: &[Form] = match (niche, layout) {
        (Niche::Hunt, Layout::Ground) => &[Mantis, Spider, Centipede],
        (Niche::Hunt, Layout::Wing) => &[Dragonfly, Mantis],
        (Niche::Hunt, Layout::Ribbon) => &[Centipede, Mantis],
        (Niche::Carrion, _) => &[Ant, Beetle],
        (Niche::Plant, Layout::Wing) => &[Moth, Gnat],
        (Niche::Plant, _) => &[Moth, Gnat, Beetle],
    };
    forms[rng.range_u32(0, forms.len() as u32) as usize]
}

fn layout(field: FieldSample, rng: &mut SplitMix64) -> Layout {
    let (wing, ribbon) = match field.biome {
        BiomeKind::Reedbank | BiomeKind::PearlFen => (0.25, 0.52),
        BiomeKind::LanternCanopy | BiomeKind::Sporewood => (0.58, 0.15),
        BiomeKind::GlassMeadow | BiomeKind::TwilightHeath => (0.46, 0.22),
        _ => (0.18, 0.20),
    };
    let roll = rng.next_f32();
    if roll < wing {
        Layout::Wing
    } else if roll < wing + ribbon {
        Layout::Ribbon
    } else {
        Layout::Ground
    }
}

fn synthesize(seed: u64, niche: Niche, field: FieldSample, rng: &mut SplitMix64) -> Genome {
    let layout = layout(field, rng);
    let form = scaffold(niche, layout, rng);
    let primary = form.generate(rng.next_u64());
    let donor = rng.range_u32(0, Form::PRISM.len() as u32) as usize;
    let donor = (donor + usize::from(Form::PRISM[donor] == form)) % Form::PRISM.len();
    let secondary = Form::PRISM[donor].generate(rng.next_u64());
    let mut g = Genome::crossbreed(&primary, &secondary, seed);
    let plan = &g.morph.segments;
    let count = match layout {
        Layout::Wing | Layout::Ground => rng.range_u32(3, 7),
        Layout::Ribbon => rng.range_u32(6, 11),
    };
    let shoulder = rng.range_u32(121, 217) as f32;
    let tail = rng.range_u32(45, 119) as f32;
    let segments = (0..count)
        .map(|i| {
            let progress = i as f32 / (count - 1) as f32;
            let donor = if i % 3 == 0 {
                &secondary.morph.segments
            } else {
                plan
            };
            let j = ((i as usize * donor.len()) / count as usize).min(donor.len() - 1);
            let mut s = donor[j];
            let taper = match layout {
                Layout::Wing => (1.0 - (progress - 0.36).abs() * 1.3).max(0.),
                Layout::Ground => (1.0 - (progress - 0.49).abs() * 1.2).max(0.),
                Layout::Ribbon => 1.0 - progress * 0.96,
            };
            s.width = (0.28 * f32::from(s.width)
                + 0.72 * tail.mul_add(1. - taper, shoulder * taper)) as u8;
            s.length = match layout {
                Layout::Ribbon => s.length.clamp(42, 112),
                _ => s.length.clamp(53, 183),
            };
            s.attach = 128;
            s.angle = 128;
            if i > 0 {
                s.sensory = 0;
            }
            s
        })
        .collect();

    // Ordered, real sockets, not decorative sprites: remap core appendage
    // genes onto the new skeleton. Preserve one coherent gait per layout.
    let prototype = |class: AppendageClass| {
        primary
            .morph
            .appendages
            .iter()
            .chain(&secondary.morph.appendages)
            .find(|a| a.class() == class)
            .copied()
    };
    let mut limbs = Vec::with_capacity(10);
    let mut add = |kind, segment, length, side| {
        let raw = AppendageGene {
            kind,
            segment,
            side,
            joints: 3,
            length,
            taper: 126,
            branch: 1,
            node_shape: 0,
            speed: 117,
            curl: 128,
            phase: segment * 23,
            hue: 128,
        };
        let mut gene = prototype(raw.class()).unwrap_or(raw);
        gene.kind = kind;
        gene.segment = segment;
        gene.length = length;
        gene.side = side;
        gene.phase = raw.phase;
        limbs.push(gene);
    };
    let hunt = matches!(niche, Niche::Hunt);
    let pairs = match layout {
        Layout::Wing => rng.range_u32(1, 4),
        Layout::Ground => rng.range_u32(2, 5),
        Layout::Ribbon => rng.range_u32(2, 6),
    };
    for i in 0..pairs {
        let socket = 1 + i * (count - 2) / pairs;
        add(
            if hunt && i == 0 { 9 } else { 0 },
            socket as u8,
            if hunt {
                rng.range_u32(121, 199)
            } else {
                rng.range_u32(40, 133)
            } as u8,
            2,
        );
    }

    let lateral = match layout {
        Layout::Wing => rng.range_u32(1, 4),
        Layout::Ground => u32::from(rng.chance(0.14)),
        Layout::Ribbon => rng.range_u32(0, 3),
    };
    for i in 0..lateral {
        let socket = 1 + i * (count - 2) / lateral;
        add(
            if rng.chance(0.53) { 10 } else { 8 },
            socket as u8,
            match layout {
                Layout::Wing => rng.range_u32(145, 241),
                _ => rng.range_u32(68, 151),
            } as u8,
            2,
        );
    }

    let feelers = if matches!(niche, Niche::Carrion) {
        2
    } else {
        rng.range_u32(0, 3)
    };
    for i in 0..feelers {
        add(
            if i == 0 { 1 } else { 6 },
            i as u8,
            rng.range_u32(63, 202) as u8,
            2,
        );
    }

    g.morph.segments = segments;
    g.morph.appendages = limbs;
    g.anatomy.segment_count = count as u8;
    g.anatomy.limb_pairs = pairs as u8;
    g.anatomy.base_scale = g.anatomy.base_scale.clamp(0.74, 1.17);
    g.symmetry = SymmetryMode::Bilateral;
    (g.topology, g.locomotion) = match layout {
        Layout::Wing => (
            BodyTopology::ArthropodChain,
            LocomotionStyle::GyroscopicGlide,
        ),
        Layout::Ground => (
            BodyTopology::ArthropodChain,
            LocomotionStyle::ArticulatedGait,
        ),
        Layout::Ribbon => (
            BodyTopology::SerpentineRibbon,
            LocomotionStyle::SerpentineUndulation,
        ),
    };
    g.origin = GenomeOrigin::Procedural;
    g.generation = 0;
    g.history.clear();
    g.validate_bounds();
    g
}

/// Fixed-size startup search. Soft niche weighting biases the starting food
/// web without locking anyone to a permanent role. Site+seed are sufficient to
/// reproduce the pattern; no call-order, ambient randomness, or names matter.
pub(crate) fn generate(seed: u64, slot: usize, field: FieldSample) -> Genome {
    let niche = COHORT[slot % COHORT.len()];
    let mut rng = SplitMix64::new(seed ^ 0xC0A0_6AD5_BE31_841F ^ (field.biome as u64) << 39);
    (0..5)
        .map(|_| {
            let g = synthesize(seed, niche, field, &mut rng);
            let d = DietTraits::of(&g);
            let merit = match niche {
                Niche::Plant => d.plant - 0.42 * d.hunt,
                Niche::Carrion => d.carrion - 0.22 * d.hunt + 0.12 * d.plant,
                Niche::Hunt => d.hunt - 0.18 * d.defense,
            };
            let cost = if matches!(niche, Niche::Hunt) {
                0.0
            } else {
                0.017
            };
            let canopy = f32::from(field.canopy) / 4096.;
            let fit = match g.locomotion {
                LocomotionStyle::GyroscopicGlide => canopy,
                LocomotionStyle::SerpentineUndulation => 1. - canopy,
                _ => 0.50,
            };
            (
                merit + fit * 0.034 - cost * g.morph.segments.len() as f32,
                g,
            )
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("five founder candidates")
        .1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biosphere::{
        engine_field::EngineField,
        habitat::{Habitat, STOCK_MAX},
        life::Life,
    };
    use noema_core::{
        aetherium::{World, RADIUS},
        anatomy::BodyRig,
        morph::MAX_PHYSICAL_APPENDAGES,
        OrganismProfile, SpecimenBundle, Vec2,
    };
    use std::collections::BTreeSet;

    fn sites(world_seed: u64) -> Vec<FieldSample> {
        let field = EngineField::build(world_seed);
        let world = World::new(world_seed);
        let mut habitat = Habitat::with_hydrology(world_seed, |x, y| {
            let px = (x - 0.5) * 2. * RADIUS;
            let py = (y - 0.5) * 2. * RADIUS;
            let banks = world.water_ratio(Vec2::new(px, py));
            ((1. - (banks - 0.65).max(0.) * 0.54).clamp(0., 1.) * f32::from(STOCK_MAX)) as u16
        });
        habitat.seed_producers(|x, y| field.sample(x, y).initial_producer());
        habitat
            .field_founder_sites(32, world, &field)
            .into_iter()
            .map(|p| {
                field.sample(
                    (p.x / (2. * RADIUS) + 0.5).clamp(0., 1.),
                    (p.y / (2. * RADIUS) + 0.5).clamp(0., 1.),
                )
            })
            .collect()
    }

    fn population(world_seed: u64) -> Vec<Genome> {
        let mut rng = SplitMix64::new(world_seed ^ 0x4f55_544c_414e_4453);
        sites(world_seed)
            .into_iter()
            .enumerate()
            .map(|(i, field)| generate(rng.next_u64(), i, field))
            .collect()
    }

    fn frame_key(g: &Genome) -> (usize, usize, usize, usize) {
        let physical = |class| {
            g.morph
                .appendages
                .iter()
                .filter(|a| a.class() == class)
                .map(AppendageGene::physical_count)
                .sum::<usize>()
        };
        (
            g.morph.segments.len(),
            physical(AppendageClass::Limb),
            physical(AppendageClass::Chain),
            physical(AppendageClass::Flap),
        )
    }

    #[test]
    fn seeded_cohorts_vary_real_frames_not_only_render_colors() {
        for world in [1, 41, 771, 20261223] {
            let a = population(world);
            assert_eq!(a, population(world));
            assert_eq!(32, a.iter().map(|g| g.seed).collect::<BTreeSet<_>>().len());
            assert_eq!(
                32,
                a.iter()
                    .map(|g| g.morph.silhouette_signature())
                    .collect::<BTreeSet<_>>()
                    .len()
            );
            let coarse = a.iter().map(frame_key).collect::<BTreeSet<_>>();
            assert!(coarse.len() >= 20, "{world}, {coarse:?}");
            assert!(a.iter().all(|g| Form::identify(g).is_none()));
            assert!(a
                .iter()
                .any(|g| g.topology == BodyTopology::SerpentineRibbon));
            assert!(a
                .iter()
                .any(|g| g.locomotion == LocomotionStyle::GyroscopicGlide));
            assert!(a
                .iter()
                .any(|g| g.locomotion == LocomotionStyle::ArticulatedGait));
            assert_ne!(a, population(world + 1));
        }
    }

    #[test]
    fn new_founders_save_exact_genomes_and_build_finite_functioning_rigs() {
        let mut life = Life::with_capacity(41, 64);
        let pop = population(41);
        for g in pop {
            life.register_at(g.seed, g.clone(), macroquad::prelude::Vec2::ZERO)
                .unwrap();
            assert_eq!(g.generation, 0);
            assert!(matches!(g.origin, GenomeOrigin::Procedural));
            assert!(g.history.is_empty());
            assert_eq!(g.anatomy.segment_count as usize, g.morph.segments.len());
            assert!(g.morph.segments.len() <= 10);
            assert!(
                g.morph
                    .appendages
                    .iter()
                    .map(AppendageGene::physical_count)
                    .sum::<usize>()
                    <= MAX_PHYSICAL_APPENDAGES
            );
            assert!(g
                .morph
                .appendages
                .iter()
                .all(|a| (a.segment as usize) < g.morph.segments.len()));
            let original = SpecimenBundle::new(g.clone(), OrganismProfile::new_for_genome(&g, 0));
            let decoded =
                SpecimenBundle::from_json_str(&original.to_json_pretty().unwrap()).unwrap();
            assert_eq!(decoded.genome, g);
            let mut body = BodyRig::from_genome(&g, Vec2::ZERO, 1.);
            assert_eq!(body.nodes.len(), g.morph.segments.len());
            assert_eq!(body.limbs.len(), frame_key(&g).1);
            for i in 0..90 {
                body.update_kinematics(&g, 1. / 60., i as f32 / 60., Vec2::new(1., 2.), 1.);
            }
            assert!(body
                .nodes
                .iter()
                .all(|n| n.pos.x.is_finite() && n.pos.y.is_finite()));
            assert!(body
                .limbs
                .iter()
                .all(|l| l.foot_pos.x.is_finite() && l.foot_pos.y.is_finite()));
        }
        let reopened = Life::from_json(&life.to_json().unwrap()).unwrap();
        assert_eq!(reopened.alive_count(), 32);
        for record in life.active_records() {
            assert_eq!(reopened.record(record.id).unwrap().genome, record.genome);
        }
    }

    #[test]
    fn communities_keep_inherited_feeding_strengths_without_locking_diets() {
        for world in [1, 41, 771, 20261223] {
            let p = population(world);
            let diets = p.iter().map(DietTraits::of).collect::<Vec<_>>();
            let mean = |is_niche: fn(Niche) -> bool, score: fn(DietTraits) -> f32| {
                let mut sum = 0.;
                let mut count = 0;
                for (diet, n) in diets.iter().zip(COHORT) {
                    if is_niche(n) {
                        sum += score(*diet);
                        count += 1;
                    }
                }
                sum / count as f32
            };
            let plant = |n| matches!(n, Niche::Plant);
            let carrion = |n| matches!(n, Niche::Carrion);
            let hunt = |n| matches!(n, Niche::Hunt);
            assert!(mean(plant, |d| d.plant) > mean(hunt, |d| d.plant) + 0.10);
            assert!(mean(carrion, |d| d.carrion) > mean(plant, |d| d.carrion) + 0.09);
            assert!(mean(hunt, |d| d.hunt) > mean(plant, |d| d.hunt) + 0.15);
            assert!(diets.iter().all(|d| d.plant > 0.08 && d.carrion > 0.15));
            for (d, n) in diets.iter().zip(COHORT).filter(|(_, n)| hunt(*n)) {
                assert!(
                    diets
                        .iter()
                        .zip(COHORT)
                        .any(|(prey, n)| plant(n) && d.can_hunt(*prey)),
                    "{world}: hunter {d:?} cannot catch any plant-leaning founder; slot {n:?}"
                );
            }
        }
    }

    #[test]
    fn actual_biome_identity_changes_shape_at_fixed_founder_identity() {
        let mut samples = sites(41)
            .into_iter()
            .filter(|s| s.biome != BiomeKind::OpenWater);
        let base = samples.next().unwrap();
        let other = samples.find(|s| s.biome != base.biome).unwrap();
        let unique = (0..32)
            .filter(|i| {
                frame_key(&generate(744 + *i as u64, *i, base))
                    != frame_key(&generate(744 + *i as u64, *i, other))
            })
            .count();
        assert!(unique >= 20);
    }
}

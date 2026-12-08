use noema_core::morph::*;
use noema_core::{BodyRig, BodyTopology, Genome, OrganismProfile, SpecimenBundle, Vec2};
use std::collections::HashSet;

#[test]
fn generated_morphology_is_bounded_diverse_and_deterministic() {
    let mut silhouettes = HashSet::new();
    let mut shapes = HashSet::new();
    let mut kinds = HashSet::new();
    for seed in 0..2048 {
        let genome = Genome::from_seed(seed);
        let morph = &genome.morph;
        assert_eq!(*morph, Genome::from_seed(seed).morph);
        assert!((MIN_SEGMENTS..=MAX_SEGMENTS).contains(&morph.segments.len()));
        assert!(morph.physical_appendages() <= MAX_PHYSICAL_APPENDAGES);
        let mut validated = morph.clone();
        validated.validate();
        assert_eq!(*morph, validated);
        for segment in &morph.segments {
            shapes.insert(segment.outer);
            assert_eq!(*segment, SegmentGene::from_bytes(&segment.to_bytes()));
        }
        for appendage in &morph.appendages {
            kinds.insert(appendage.kind);
            assert!((appendage.segment as usize) < morph.segments.len());
            assert_eq!(*appendage, AppendageGene::from_bytes(&appendage.to_bytes()));
        }
        silhouettes.insert(morph.silhouette_signature());
    }
    assert!(silhouettes.len() > 1900);
    assert_eq!(shapes.len(), OUTER_SHAPES as usize);
    assert_eq!(kinds.len(), APPENDAGE_KINDS as usize);
}

#[test]
fn inherited_morphology_survives_bundle_roundtrip_without_regeneration() {
    let a = Genome::from_seed(1);
    let b = Genome::from_seed(2);
    for child in [a.mutate(0.4, 567), Genome::crossbreed(&a, &b, 789)] {
        let regenerated = Genome::from_seed(child.seed);
        assert_ne!(child.morph, regenerated.morph);
        let bundle = SpecimenBundle::new(child.clone(), OrganismProfile::new_for_genome(&child, 0));
        let imported = SpecimenBundle::from_json_str(&bundle.to_json_pretty().unwrap()).unwrap();
        assert_eq!(child, imported.genome);
        assert!(child.generation > 0);
    }
}

#[test]
fn morphology_validation_handles_hostile_codes_and_excessive_counts() {
    let mut morph = Genome::from_seed(1).morph;
    morph.segments = vec![SegmentGene::from_bytes(&[255; SEGMENT_BYTES]); 100];
    morph.appendages = vec![AppendageGene::from_bytes(&[255; APPENDAGE_BYTES]); 100];
    morph.validate();
    assert_eq!(morph.segments.len(), MAX_SEGMENTS);
    assert!(morph.physical_appendages() <= MAX_PHYSICAL_APPENDAGES);
    for s in &morph.segments {
        assert!(s.outer < OUTER_SHAPES);
        assert!(s.layers <= 4);
    }
    morph.segments.clear();
    morph.validate();
    assert_eq!(morph.segments.len(), MIN_SEGMENTS);
}

#[test]
fn segment_dimensions_reach_actual_rig() {
    let genome = Genome::from_seed(77);
    let rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
    let scale = genome.anatomy.base_scale.clamp(0.6, 2.0);
    assert!((rig.nodes[0].width - genome.morph.segments[0].width_px() * scale).abs() < 0.001);
}

#[test]
fn every_segment_and_appendage_maps_exactly_across_all_topologies() {
    let mut topologies = HashSet::new();
    for seed in 0..2048 {
        let genome = Genome::from_seed(seed);
        let anatomy_before = genome.anatomy;
        topologies.insert(genome.topology);
        let mut rig = BodyRig::from_genome(&genome, Vec2::new(10.0, -20.0), 1.0);
        let duplicate = BodyRig::from_genome(&genome, Vec2::new(10.0, -20.0), 1.0);
        assert_eq!(rig.nodes.len(), genome.morph.segments.len(), "seed {seed}");
        let scale = genome.anatomy.base_scale.clamp(0.6, 2.0);
        for (i, (node, gene)) in rig.nodes.iter().zip(&genome.morph.segments).enumerate() {
            assert_eq!(node.pos, duplicate.nodes[i].pos);
            assert!((node.width - gene.width_px() * scale).abs() < 0.001);
            assert!((node.length - gene.length_px() * scale).abs() < 0.001);
            assert!(node.parent_idx.is_none_or(|parent| parent < i));
        }
        assert!(rig
            .links
            .iter()
            .all(|link| link.a < rig.nodes.len() && link.b < rig.nodes.len()));
        let mut expected_limbs = Vec::new();
        let mut expected_chains = Vec::new();
        for gene in &genome.morph.appendages {
            for _ in 0..gene.physical_count() {
                match gene.class() {
                    AppendageClass::Limb => expected_limbs.push(gene.segment as usize),
                    AppendageClass::Chain => expected_chains.push(gene.segment as usize),
                    AppendageClass::Flap => assert!((gene.segment as usize) < rig.nodes.len()),
                }
            }
        }
        assert_eq!(
            rig.limbs
                .iter()
                .map(|limb| limb.node_idx)
                .collect::<Vec<_>>(),
            expected_limbs
        );
        assert_eq!(
            rig.tendrils
                .iter()
                .map(|chain| chain.attach_node)
                .collect::<Vec<_>>(),
            expected_chains
        );
        // Exercise topology constraints, IK gait and chain solvers together.
        for frame in 0..24 {
            rig.update_kinematics(
                &genome,
                0.016,
                frame as f32 * 0.08,
                Vec2::new(30.0, -5.0),
                1.0,
            );
            assert!(rig.nodes.iter().all(|node| node.pos.x.is_finite()
                && node.pos.y.is_finite()
                && node.angle.is_finite()));
            assert!(rig
                .limbs
                .iter()
                .all(|limb| limb.foot_pos.x.is_finite() && limb.foot_pos.y.is_finite()));
            assert!(rig
                .tendrils
                .iter()
                .all(|chain| chain
                    .nodes
                    .iter()
                    .all(|node| node.pos.x.is_finite() && node.pos.y.is_finite())));
        }
        assert_eq!(genome.anatomy, anatomy_before);
    }
    assert_eq!(topologies.len(), BodyTopology::ALL.len());
}

#[test]
fn inherited_angles_and_oscillators_drive_each_topology() {
    for topology in BodyTopology::ALL {
        let mut genome = Genome::from_seed(517);
        genome.topology = topology;
        genome.morph = Morphology::generate(genome.seed, topology, genome.symmetry);
        let mut reference = genome.clone();
        for gene in &mut reference.morph.segments {
            gene.angle = 0;
        }
        let rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
        let reference_rig = BodyRig::from_genome(&reference, Vec2::ZERO, 1.0);
        for (i, node) in rig.nodes.iter().enumerate() {
            let expected =
                genome.morph.segments[i].local_angle() - reference.morph.segments[i].local_angle();
            assert!(
                (node.local_angle - reference_rig.nodes[i].local_angle - expected).abs() < 0.001
            );
        }
        for gene in &mut genome.morph.segments {
            gene.flex = 255;
            gene.osc_amp = 255;
            gene.osc_phase = 0;
        }
        let mut rigid = genome.clone();
        for gene in &mut rigid.morph.segments {
            gene.flex = 0;
            gene.osc_amp = 0;
        }
        let mut moving_rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
        let mut rigid_rig = BodyRig::from_genome(&rigid, Vec2::ZERO, 1.0);
        for frame in 1..12 {
            let phase = frame as f32 * 0.1;
            moving_rig.update_kinematics(&genome, 0.016, phase, Vec2::new(4.0, 1.0), 1.0);
            rigid_rig.update_kinematics(&rigid, 0.016, phase, Vec2::new(4.0, 1.0), 1.0);
        }
        assert!(
            moving_rig
                .nodes
                .iter()
                .zip(&rigid_rig.nodes)
                .skip(1)
                .any(|(moving, rigid)| moving.pos.distance(rigid.pos) > 0.001
                    || (moving.angle - rigid.angle).abs() > 0.001),
            "{topology:?}"
        );
    }
}

#[test]
fn imported_segment_counts_keep_all_topology_indices_valid() {
    for topology in BodyTopology::ALL {
        for count in MIN_SEGMENTS..=MAX_SEGMENTS {
            let mut genome = Genome::from_seed(31);
            genome.topology = topology;
            genome
                .morph
                .segments
                .resize(count, genome.morph.segments[0]);
            genome.morph.validate();
            let mut rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
            assert_eq!(rig.nodes.len(), count, "{topology:?} count {count}");
            assert!(rig
                .links
                .iter()
                .all(|link| link.a < count && link.b < count));
            for (i, node) in rig.nodes.iter().enumerate() {
                assert!(node.parent_idx.is_none_or(|parent| parent < i));
            }
            rig.update_kinematics(&genome, 0.016, 1.0, Vec2::ZERO, 1.0);
            assert!(rig
                .nodes
                .iter()
                .all(|node| node.pos.x.is_finite() && node.pos.y.is_finite()));
        }
    }
}

#[test]
fn legacy_migration_preserves_inherited_traits_and_is_idempotent() {
    let mut genome = Genome::from_seed(41).mutate(0.7, 42);
    genome.generator_version = 2;
    genome.morph = Morphology::default();
    let before = genome.clone();
    assert!(genome.migrate());
    assert_eq!(genome.legacy_version, 2);
    assert_eq!(genome.anatomy, before.anatomy);
    assert_eq!(genome.palette, before.palette);
    assert_eq!(genome.sonic, before.sonic);
    assert_eq!(genome.origin, before.origin);
    assert_eq!(genome.species_name, before.species_name);
    let migrated = genome.clone();
    assert!(!genome.migrate());
    assert_eq!(genome, migrated);
}

#[test]
fn appendages_mutate_and_recombine_from_both_parents() {
    let a = Genome::from_seed(1);
    let mut b = Genome::from_seed(2);
    b.morph.appendages = a.morph.appendages.clone();
    for gene in &mut b.morph.appendages {
        gene.length = 255;
    }
    let mut changed = false;
    let mut mixed = false;
    for seed in 100..200 {
        changed |= a.mutate(0.8, seed).morph.appendages != a.morph.appendages;
        let child = Genome::crossbreed(&a, &b, seed);
        let from_a = child
            .morph
            .appendages
            .iter()
            .enumerate()
            .any(|(i, g)| *g == a.morph.appendages[i]);
        let from_b = child
            .morph
            .appendages
            .iter()
            .enumerate()
            .any(|(i, g)| *g == b.morph.appendages[i]);
        mixed |= from_a && from_b;
    }
    assert!(changed);
    assert!(mixed);
}

#[test]
fn mismatched_bundle_identity_is_rejected() {
    let genome = Genome::from_seed(5);
    let mut bundle =
        SpecimenBundle::new(genome.clone(), OrganismProfile::new_for_genome(&genome, 0));
    bundle.seed_hex = "0x0000000000000006".into();
    assert!(SpecimenBundle::from_json_str(&bundle.to_json_pretty().unwrap()).is_err());
}

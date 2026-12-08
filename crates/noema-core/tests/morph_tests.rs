use noema_core::morph::*;
use noema_core::{BodyRig, Genome, OrganismProfile, SpecimenBundle, Vec2};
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

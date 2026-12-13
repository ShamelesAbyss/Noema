use noema_core::{
    format_hex_seed, parse_seed_input, BodyRig, BodyTopology, Genome, GenomeOrigin,
    OrganismProfile, SeedSpec, SpecimenBundle, Vec2, FOUNDING_CATALOG_COUNT, GENOME_VERSION,
};
use std::collections::HashSet;

#[test]
fn seed_parsing_and_formatting_roundtrip() {
    let seed = 0x7E9C_4A1F_82B6_D305_u64;
    let hex = format_hex_seed(seed);
    assert_eq!(hex, "0x7E9C4A1F82B6D305");
    assert_eq!(parse_seed_input(&hex), Ok(SeedSpec::HexSeed(seed)));
    assert_eq!(
        parse_seed_input("7e9c4a1f82b6d305"),
        Ok(SeedSpec::HexSeed(seed))
    );
    assert_eq!(parse_seed_input("#42"), Ok(SeedSpec::FoundingId(42)));
    assert_eq!(parse_seed_input("#1111"), Ok(SeedSpec::FoundingId(1111)));
    assert!(parse_seed_input("#0").is_err());
    assert!(parse_seed_input("#1112").is_err());
    assert!(parse_seed_input("0xZZZZ").is_err());
}

#[test]
fn genome_generation_is_deterministic_across_founding_and_hex_seeds() {
    let a = Genome::from_seed(0x7E9C_4A1F_82B6_D305);
    let b = Genome::from_seed(0x7E9C_4A1F_82B6_D305);
    assert_eq!(a, b);
    assert_eq!(a.generator_version, GENOME_VERSION);

    let f1 = Genome::from_founding_id(1);
    let f1_b = Genome::from_founding_id(1);
    assert_eq!(f1, f1_b);
    assert_eq!(f1.origin, GenomeOrigin::FoundingCatalog { catalog_id: 1 });

    let f_over = Genome::from_founding_id(FOUNDING_CATALOG_COUNT + 99);
    assert_eq!(
        f_over.origin,
        GenomeOrigin::FoundingCatalog {
            catalog_id: FOUNDING_CATALOG_COUNT
        }
    );

    // Entering the founding specimen's hex seed reproduces the exact same anatomy & traits.
    let from_hex = Genome::from_seed(f1.seed);
    assert_eq!(from_hex.topology, f1.topology);
    assert_eq!(from_hex.capabilities, f1.capabilities);
    assert_eq!(from_hex.palette, f1.palette);
    assert_eq!(from_hex.sonic, f1.sonic);
}

#[test]
fn infinite_generator_covers_all_eight_topologies_and_rigs_stay_finite() {
    let mut seen_topologies = HashSet::new();
    for i in 0..256_u64 {
        let seed = 0x1000_0000_0000_0001_u64
            .wrapping_mul(i + 1)
            .wrapping_add(i * 97);
        let genome = Genome::from_seed(seed);
        seen_topologies.insert(genome.topology);
        assert!(genome.capabilities.len() >= 2 && genome.capabilities.len() <= 4);

        let mut rig = BodyRig::from_genome(&genome, Vec2::new(24.0, -18.0), 1.0);
        assert!(!rig.nodes.is_empty());
        for step in 0..20 {
            let landed = rig.update_kinematics(
                &genome,
                0.016,
                step as f32 * 0.1,
                Vec2::new(65.0, -25.0),
                1.0,
            );
            assert!(landed.len() <= rig.limbs.len());
            for node in &rig.nodes {
                assert!(node.pos.is_finite());
                assert!(node.angle.is_finite());
                assert!(node.width.is_finite() && node.width > 0.0);
            }
        }
    }
    assert_eq!(seen_topologies.len(), BodyTopology::ALL.len());
}

#[test]
fn mutation_and_crossbreeding_preserve_lineage_and_bounds() {
    let parent_a = Genome::from_seed(0xAAAA_BBBB_CCCC_DDDD);
    let parent_b = Genome::from_seed(0x1111_2222_3333_4444);

    let mutant = parent_a.mutate(0.45, 0x9999_8888_7777_6666);
    assert_eq!(
        mutant.origin,
        GenomeOrigin::Mutated {
            parent_seed: parent_a.seed,
            rate: 0.45
        }
    );
    assert_ne!(mutant.seed, parent_a.seed);
    assert!(mutant.capabilities.len() >= 2);

    let child = Genome::crossbreed(&parent_a, &parent_b, 0xFEED_FACE_CAFE_BEEF);
    assert_eq!(
        child.origin,
        GenomeOrigin::Crossbred {
            parent_a: parent_a.seed,
            parent_b: parent_b.seed
        }
    );
    assert!(child.capabilities.len() >= 2 && child.capabilities.len() <= 4);
}

#[test]
fn specimen_bundle_roundtrip_preserves_identity_and_memories() {
    let genome = Genome::from_seed(0x7E9C_4A1F_82B6_D305);
    let mut profile = OrganismProfile::new_for_genome(&genome, 1_765_000_000);
    profile.custom_name = Some("Vespera".to_string());
    profile.favorite = true;
    profile.record_habitat("Bioluminescence", 1_765_000_010);
    profile.record_word("photon", 1_765_000_015);

    let bundle = SpecimenBundle::new(genome.clone(), profile.clone());
    let json = bundle.to_json_pretty().unwrap();
    let restored = SpecimenBundle::from_json_str(&json).unwrap();
    assert_eq!(restored.genome, genome);
    assert_eq!(restored.profile.custom_name.as_deref(), Some("Vespera"));
    assert!(restored.profile.favorite);
    assert_eq!(restored.profile.words_harvested, 1);

    // Also verify string-encoded hex/decimal seeds exported from browser JS deserialize cleanly
    let hex_seed_json = json.replace(
        &format!("\"seed\": {}", genome.seed),
        &format!("\"seed\": \"{}\"", genome.hex_seed()),
    );
    let restored_from_hex = SpecimenBundle::from_json_str(&hex_seed_json).unwrap();
    assert_eq!(restored_from_hex.genome, genome);
}

#[test]
fn published_habitat_browser_dna_migrates_without_losing_identity() {
    // Original tag v0.4.0 browser exporter, with fixed test profile timestamps.
    let raw = include_str!("fixtures/habitat-v0.4.0.noema.json");
    let raw_fields: serde_json::Value = serde_json::from_str(raw).unwrap();
    let restored = SpecimenBundle::from_json_str(raw).unwrap();
    assert_eq!(restored.genome.seed, 0xBA9876543210FEDC);
    assert_eq!(
        restored.genome.generator_version,
        noema_core::GENOME_VERSION
    );
    assert_eq!(restored.genome.legacy_version, 2);
    assert!(!restored.genome.morph.segments.is_empty());
    assert_eq!(
        restored.profile.custom_name.as_deref(),
        Some("Archive fixture")
    );
    assert!(restored.profile.favorite);
    assert_eq!(restored.profile.memories[0].timestamp_unix, 1_765_000_000);
    assert_eq!(restored.genome.species_name, "Mycellattice");
    let GenomeOrigin::Mutated { parent_seed, .. } = restored.genome.origin else {
        panic!("Original parent was lost");
    };
    assert_eq!(parent_seed, 0xFEDCBA9876543211);
    let pretty = restored.to_json_pretty().unwrap();
    assert_eq!(SpecimenBundle::from_json_str(&pretty).unwrap(), restored);
    for (field, value) in [
        ("schema", serde_json::json!("noema.specimen.v3")),
        ("generator_version", serde_json::json!(99)),
    ] {
        let mut candidate = raw_fields.clone();
        candidate[field] = value;
        assert!(SpecimenBundle::from_json_str(&candidate.to_string()).is_err());
    }
}

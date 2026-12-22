pub mod aetherium;
pub mod anatomy;
pub mod behavior;
pub mod body_bench;
pub mod circuit;
pub mod conduction;
pub mod dialogue;
pub mod ear_field;
pub mod experience;
pub mod expression;
pub mod fm_assay;
pub mod frontier_ecology;
mod gait;
pub mod genome;
pub mod group_lab;
pub mod habitat;
pub mod lineage;
pub mod microfauna;
pub mod morph;
pub mod motor_pulse;
pub mod nerve;
pub mod nursery;
pub mod phoneme;
pub mod profile;
pub mod propulsion;
pub mod resonance;
pub mod rhythm;
pub mod rng;
pub mod signal_lab;
pub mod temperament;
pub mod trust;
pub mod turn_floor;
pub mod vec2;
pub mod wave_language;
pub mod wave_onset;

pub const GENOME_VERSION: u32 = 3;
pub const FOUNDING_CATALOG_COUNT: u16 = 1_111;
pub const SPECIMEN_BUNDLE_SCHEMA: &str = "noema.specimen.v2";

pub use anatomy::{
    ArticulatedLimb, BodyNode, BodyRig, ElasticLink, LinkKind, TendrilChain, TendrilNode,
    TrailSample,
};
pub use genome::{
    format_hex_seed, founding_seed, parse_seed_input, AnatomyGenes, BodyTopology, CapabilityGene,
    CapabilityKind, ChamberGeometry, ColorPalette, DorsalStructure, Genome, GenomeOrigin,
    HeadMorphology, LocomotionStyle, MaterialAppearance, SeedSpec, SonicGenome, SymmetryMode,
    TimbreFamily,
};
pub use profile::{MemoryFragment, OrganismProfile, PersonalityVector, SpecimenBundle};
pub use rng::SplitMix64;
pub use vec2::Vec2;

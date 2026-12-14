use crate::morph::Morphology;
use crate::rng::SplitMix64;
use crate::{FOUNDING_CATALOG_COUNT, GENOME_VERSION};
use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_seed_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum SeedRepr {
        Int(u64),
        Str(String),
    }

    match SeedRepr::deserialize(deserializer)? {
        SeedRepr::Int(v) => Ok(v),
        SeedRepr::Str(s) => {
            let trimmed = s.trim();
            if let Some(hex) = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
            {
                u64::from_str_radix(hex, 16).map_err(serde::de::Error::custom)
            } else {
                trimmed.parse::<u64>().map_err(serde::de::Error::custom)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedSpec {
    HexSeed(u64),
    Microfauna(crate::microfauna::Form, u64),
    FoundingId(u16),
}

pub fn format_hex_seed(seed: u64) -> String {
    format!("0x{seed:016X}")
}

/// Deterministic mapping from the preserved 1..=1111 Founding Catalog IDs to 64-bit seeds.
pub fn founding_seed(catalog_id: u16) -> u64 {
    let clamped = catalog_id.clamp(1, FOUNDING_CATALOG_COUNT);
    SplitMix64::mix_u64(0x4E4F_454D_415F_3131_u64 ^ (clamped as u64))
}

/// Parses hex seeds, founding IDs, and explicit `micro:<form>:<hex>` seeds.
pub fn parse_seed_input(input: &str) -> Result<SeedSpec, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a hex seed (0x...) or #1..#1111".to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("micro:") {
        let (label, seed) = rest
            .split_once(':')
            .ok_or_else(|| "Enter micro:<form>:<hex>".to_string())?;
        let form = crate::microfauna::Form::PRISM
            .into_iter()
            .find(|form| form.label().eq_ignore_ascii_case(label))
            .ok_or_else(|| "Unknown microfauna form".to_string())?;
        return parse_hex_seed(seed).map(|value| SeedSpec::Microfauna(form, value));
    }
    if let Some(rest) = trimmed.strip_prefix('#') {
        let id: u16 = rest
            .trim()
            .parse()
            .map_err(|_| "Founding catalog ID must be between #1 and #1111".to_string())?;
        if id == 0 || id > FOUNDING_CATALOG_COUNT {
            return Err("Founding catalog ID must be between #1 and #1111".to_string());
        }
        return Ok(SeedSpec::FoundingId(id));
    }

    parse_hex_seed(trimmed).map(SeedSpec::HexSeed)
}

fn parse_hex_seed(trimmed: &str) -> Result<u64, String> {
    let hex_body = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);

    if hex_body.is_empty() || hex_body.len() > 16 {
        return Err("Hex seed must be 1 to 16 hexadecimal digits".to_string());
    }
    u64::from_str_radix(hex_body, 16)
        .map_err(|_| "Invalid hexadecimal characters in seed".to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GenomeOrigin {
    FoundingCatalog {
        catalog_id: u16,
    },
    Procedural,
    Mutated {
        #[serde(deserialize_with = "deserialize_seed_u64")]
        parent_seed: u64,
        rate: f32,
    },
    Crossbred {
        #[serde(deserialize_with = "deserialize_seed_u64")]
        parent_a: u64,
        #[serde(deserialize_with = "deserialize_seed_u64")]
        parent_b: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BodyTopology {
    ArthropodChain,
    SerpentineRibbon,
    RadialMedusa,
    BranchingDendrite,
    AsymmetricAutomaton,
    FractalLattice,
    PolyCoreColony,
    TensegrityWeb,
}

impl BodyTopology {
    pub const ALL: [Self; 8] = [
        Self::ArthropodChain,
        Self::SerpentineRibbon,
        Self::RadialMedusa,
        Self::BranchingDendrite,
        Self::AsymmetricAutomaton,
        Self::FractalLattice,
        Self::PolyCoreColony,
        Self::TensegrityWeb,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ArthropodChain => "Arthropod Chain",
            Self::SerpentineRibbon => "Serpentine Ribbon",
            Self::RadialMedusa => "Radial Medusa",
            Self::BranchingDendrite => "Branching Dendrite",
            Self::AsymmetricAutomaton => "Asymmetric Automaton",
            Self::FractalLattice => "Fractal Lattice",
            Self::PolyCoreColony => "Poly-Core Colony",
            Self::TensegrityWeb => "Tensegrity Web",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymmetryMode {
    Bilateral,
    Radial { folds: u8 },
    Asymmetric,
    ChiralHelix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChamberGeometry {
    HollowRect,
    DualCell,
    CrossCore,
    NestedDiamond,
    HexFrame,
    RibbedCompartment,
    ConcentricRing,
    PrismLattice,
    VesicleCluster,
    AstrolabeArc,
}

impl ChamberGeometry {
    pub const ALL: [Self; 10] = [
        Self::HollowRect,
        Self::DualCell,
        Self::CrossCore,
        Self::NestedDiamond,
        Self::HexFrame,
        Self::RibbedCompartment,
        Self::ConcentricRing,
        Self::PrismLattice,
        Self::VesicleCluster,
        Self::AstrolabeArc,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadMorphology {
    TwinOcular,
    CyclopsLens,
    ArachnidCluster,
    MandiblePincers,
    CrescentCrest,
    TriProngCrown,
    AntennaArray,
    SensorHalo,
    AcousticDish,
}

impl HeadMorphology {
    pub const ALL: [Self; 9] = [
        Self::TwinOcular,
        Self::CyclopsLens,
        Self::ArachnidCluster,
        Self::MandiblePincers,
        Self::CrescentCrest,
        Self::TriProngCrown,
        Self::AntennaArray,
        Self::SensorHalo,
        Self::AcousticDish,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DorsalStructure {
    None,
    WireframeWings,
    LateralFins,
    OrbitingSatellites,
    DorsalSpikes,
    ResonantHalo,
    CiliaFringe,
}

impl DorsalStructure {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::WireframeWings,
        Self::LateralFins,
        Self::OrbitingSatellites,
        Self::DorsalSpikes,
        Self::ResonantHalo,
        Self::CiliaFringe,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialAppearance {
    LuminousWireframe,
    TranslucentGlass,
    ChitinFiligree,
    BioluminescentInk,
    PrismaticMesh,
}

impl MaterialAppearance {
    pub const ALL: [Self; 5] = [
        Self::LuminousWireframe,
        Self::TranslucentGlass,
        Self::ChitinFiligree,
        Self::BioluminescentInk,
        Self::PrismaticMesh,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LuminousWireframe => "Luminous Wireframe",
            Self::TranslucentGlass => "Translucent Glass",
            Self::ChitinFiligree => "Chitin Filigree",
            Self::BioluminescentInk => "Bioluminescent Ink",
            Self::PrismaticMesh => "Prismatic Mesh",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocomotionStyle {
    ArticulatedGait,
    SerpentineUndulation,
    MedusaPulse,
    DendriticReach,
    GyroscopicGlide,
    PeristalticTumble,
    ColonySwarm,
    TensegrityRoll,
}

impl LocomotionStyle {
    pub const ALL: [Self; 8] = [
        Self::ArticulatedGait,
        Self::SerpentineUndulation,
        Self::MedusaPulse,
        Self::DendriticReach,
        Self::GyroscopicGlide,
        Self::PeristalticTumble,
        Self::ColonySwarm,
        Self::TensegrityRoll,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ArticulatedGait => "Articulated Gait",
            Self::SerpentineUndulation => "Serpentine Undulation",
            Self::MedusaPulse => "Medusa Pulse",
            Self::DendriticReach => "Dendritic Reach",
            Self::GyroscopicGlide => "Gyroscopic Glide",
            Self::PeristalticTumble => "Peristaltic Tumble",
            Self::ColonySwarm => "Colony Swarm",
            Self::TensegrityRoll => "Tensegrity Roll",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CapabilityKind {
    WordPlucker,
    OrbitalAttractor,
    SilkWeaver,
    ArcResonator,
    CymaticSculptor,
    ImageCarrier,
    ThermalEtcher,
    HyperlinkExplorer,
    SymbioticCommunicator,
}

impl CapabilityKind {
    pub const ALL: [Self; 9] = [
        Self::WordPlucker,
        Self::OrbitalAttractor,
        Self::SilkWeaver,
        Self::ArcResonator,
        Self::CymaticSculptor,
        Self::ImageCarrier,
        Self::ThermalEtcher,
        Self::HyperlinkExplorer,
        Self::SymbioticCommunicator,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WordPlucker => "Word Plucker",
            Self::OrbitalAttractor => "Orbital Attractor",
            Self::SilkWeaver => "Silk Weaver",
            Self::ArcResonator => "Arc Resonator",
            Self::CymaticSculptor => "Cymatic Sculptor",
            Self::ImageCarrier => "Image Carrier",
            Self::ThermalEtcher => "Thermal Etcher",
            Self::HyperlinkExplorer => "Hyperlink Explorer",
            Self::SymbioticCommunicator => "Symbiotic Communicator",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapabilityGene {
    pub kind: CapabilityKind,
    pub affinity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimbreFamily {
    GlassBell,
    ChitinPercussion,
    HarmonicPad,
    CrystallinePluck,
    SubResonator,
    WindFilament,
}

impl TimbreFamily {
    pub const ALL: [Self; 6] = [
        Self::GlassBell,
        Self::ChitinPercussion,
        Self::HarmonicPad,
        Self::CrystallinePluck,
        Self::SubResonator,
        Self::WindFilament,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::GlassBell => "Glass Bell",
            Self::ChitinPercussion => "Chitin Percussion",
            Self::HarmonicPad => "Harmonic Pad",
            Self::CrystallinePluck => "Crystalline Pluck",
            Self::SubResonator => "Sub Resonator",
            Self::WindFilament => "Wind Filament",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SonicGenome {
    pub root_freq: f32,
    pub scale_id: u8,
    pub fm_ratio: f32,
    pub fm_brightness: f32,
    pub timbre: TimbreFamily,
    pub rhythm_density: f32,
    pub chord_interval: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorPalette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub glow: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnatomyGenes {
    pub segment_count: u8,
    pub base_scale: f32,
    pub taper_profile: u8,
    pub limb_pairs: u8,
    pub limb_reach: f32,
    pub limb_segments: u8,
    pub tendril_count: u8,
    pub tendril_nodes: u8,
    pub branch_depth: u8,
    pub colony_cores: u8,
    pub asymmetry_bias: f32,
    pub oscillation_freq: f32,
    pub bioluminescence: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub generator_version: u32,
    #[serde(deserialize_with = "deserialize_seed_u64")]
    pub seed: u64,
    pub origin: GenomeOrigin,
    pub species_name: String,
    pub glyph_tag: String,
    pub topology: BodyTopology,
    pub symmetry: SymmetryMode,
    pub primary_chamber: ChamberGeometry,
    pub secondary_chamber: ChamberGeometry,
    pub head_morphology: HeadMorphology,
    pub dorsal_structure: DorsalStructure,
    pub material: MaterialAppearance,
    pub locomotion: LocomotionStyle,
    pub speed_mul: f32,
    pub anatomy: AnatomyGenes,
    pub palette: ColorPalette,
    pub capabilities: Vec<CapabilityGene>,
    pub sonic: SonicGenome,
    #[serde(default)]
    pub morph: Morphology,
    #[serde(default)]
    pub generation: u32,
    #[serde(default)]
    pub history: Vec<String>,
    #[serde(default)]
    pub legacy_version: u32,
}

pub(crate) const PREFIXES: [&str; 24] = [
    "Xeno", "Chitin", "Pyro", "Vortex", "Cryo", "Tesla", "Aether", "Nyx", "Lumen", "Kronos",
    "Sclero", "Mycel", "Stridul", "Phasmo", "Vex", "Orphic", "Helio", "Morpho", "Cymat", "Lyra",
    "Aster", "Kinet", "Plect", "Mneme",
];

pub(crate) const SUFFIXES: [&str; 24] = [
    "weaver",
    "clast",
    "mantis",
    "leviathan",
    "scythe",
    "wyrm",
    "arachne",
    "cephalon",
    "seraph",
    "isopod",
    "stalker",
    "locust",
    "hydra",
    "scolopendra",
    "drifter",
    "architect",
    "medusa",
    "dendrite",
    "lattice",
    "filament",
    "prism",
    "resonator",
    "nautilus",
    "automaton",
];

pub(crate) const GLYPHS: [&str; 16] = [
    "~*NOEMA*~",
    "~*KAIROS*~",
    "~*SYLPH*~",
    "~*VEXIL*~",
    "~*ORPHIC*~",
    "~*XENON*~",
    "~*AETHER*~",
    "~*CHITIN*~",
    "~*LYRA*~",
    "~*THALAS*~",
    "~*MNEME*~",
    "~*CYMA*~",
    "~*PHASIS*~",
    "~*ASTER*~",
    "~*LUMEN*~",
    "~*PRISM*~",
];

pub(crate) const FM_RATIOS: [f32; 10] = [
    0.5,
    1.0,
    std::f32::consts::SQRT_2,
    1.5,
    std::f32::consts::GOLDEN_RATIO,
    2.0,
    2.5,
    std::f32::consts::E,
    3.0,
    4.0,
];

const CHORD_INTERVALS: [f32; 6] = [1.25, 1.333_333_4, 1.5, 1.666_666_6, 1.875, 2.0];

impl Genome {
    pub fn hex_seed(&self) -> String {
        format_hex_seed(self.seed)
    }

    pub fn from_founding_id(catalog_id: u16) -> Self {
        let clamped = catalog_id.clamp(1, FOUNDING_CATALOG_COUNT);
        let mut g = Self::from_seed(founding_seed(clamped));
        g.origin = GenomeOrigin::FoundingCatalog {
            catalog_id: clamped,
        };
        g
    }

    pub fn from_seed(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed);

        let topology = BodyTopology::ALL[rng.range_u32(0, BodyTopology::ALL.len() as u32) as usize];
        let symmetry = pick_symmetry_for_topology(topology, &mut rng);
        let locomotion = pick_locomotion_for_topology(topology, &mut rng);

        let primary_chamber =
            ChamberGeometry::ALL[rng.range_u32(0, ChamberGeometry::ALL.len() as u32) as usize];
        let secondary_chamber =
            ChamberGeometry::ALL[rng.range_u32(0, ChamberGeometry::ALL.len() as u32) as usize];
        let head_morphology =
            HeadMorphology::ALL[rng.range_u32(0, HeadMorphology::ALL.len() as u32) as usize];
        let dorsal_structure =
            DorsalStructure::ALL[rng.range_u32(0, DorsalStructure::ALL.len() as u32) as usize];
        let material = MaterialAppearance::ALL
            [rng.range_u32(0, MaterialAppearance::ALL.len() as u32) as usize];

        let anatomy = build_anatomy_genes(topology, &mut rng);
        let palette = build_color_palette(&mut rng);
        let capabilities = build_capabilities(topology, &mut rng);
        let sonic = build_sonic_genome(&mut rng);

        let speed_mul = rng.range_f32(0.82, 1.65);

        let p_idx = rng.range_u32(0, PREFIXES.len() as u32) as usize;
        let s_idx = rng.range_u32(0, SUFFIXES.len() as u32) as usize;
        let g_idx = rng.range_u32(0, GLYPHS.len() as u32) as usize;

        let mut genome = Self {
            generator_version: GENOME_VERSION,
            seed,
            origin: GenomeOrigin::Procedural,
            species_name: format!("{}{}", PREFIXES[p_idx], SUFFIXES[s_idx]),
            glyph_tag: GLYPHS[g_idx].to_string(),
            topology,
            symmetry,
            primary_chamber,
            secondary_chamber,
            head_morphology,
            dorsal_structure,
            material,
            locomotion,
            speed_mul,
            anatomy,
            palette,
            capabilities,
            sonic,
            morph: Morphology::default(),
            generation: 0,
            history: Vec::new(),
            legacy_version: 0,
        };
        genome.validate_bounds();
        genome.finish_generation();
        genome
    }

    /// Attach the v3 hierarchical morphology to a freshly generated base genome.
    pub fn finish_generation(&mut self) {
        self.morph = Morphology::generate(self.seed, self.topology, self.symmetry);
        self.validate_bounds();
    }

    /// Upgrade a legacy (pre-v3) genome in place, preserving every v2 trait.
    /// Returns true when a migration was performed.
    pub fn migrate(&mut self) -> bool {
        if !self.morph.segments.is_empty() && self.generator_version >= GENOME_VERSION {
            return false;
        }
        if self.morph.segments.is_empty() {
            self.legacy_version = self.generator_version.max(1);
            self.morph = Morphology::generate(self.seed, self.topology, self.symmetry);
        }
        self.generator_version = GENOME_VERSION;
        self.validate_bounds();
        true
    }

    pub fn mutate(&self, rate: f32, child_seed: u64) -> Self {
        let rate = rate.clamp(0.05, 1.0);
        let mut rng = SplitMix64::new(child_seed ^ 0xA5A5_5A5A_1357_2468);
        let fresh = Self::from_seed(child_seed);

        let mut child = self.clone();
        child.seed = child_seed;
        child.generator_version = GENOME_VERSION;
        child.origin = GenomeOrigin::Mutated {
            parent_seed: self.seed,
            rate,
        };

        if rng.chance(rate * 0.28) {
            child.topology = fresh.topology;
            child.locomotion = fresh.locomotion;
            child.symmetry = fresh.symmetry;
        } else if rng.chance(rate * 0.35) {
            child.locomotion = pick_locomotion_for_topology(child.topology, &mut rng);
        }

        if rng.chance(rate * 0.55) {
            child.primary_chamber = fresh.primary_chamber;
        }
        if rng.chance(rate * 0.55) {
            child.secondary_chamber = fresh.secondary_chamber;
        }
        if rng.chance(rate * 0.50) {
            child.head_morphology = fresh.head_morphology;
        }
        if rng.chance(rate * 0.50) {
            child.dorsal_structure = fresh.dorsal_structure;
        }
        if rng.chance(rate * 0.45) {
            child.material = fresh.material;
        }

        if rng.chance(rate * 0.65) {
            child.palette = fresh.palette;
        } else {
            child.palette.primary = lerp_rgb(child.palette.primary, fresh.palette.primary, 0.35);
            child.palette.secondary =
                lerp_rgb(child.palette.secondary, fresh.palette.secondary, 0.35);
            child.palette.accent = lerp_rgb(child.palette.accent, fresh.palette.accent, 0.40);
            child.palette.glow = lerp_rgb(child.palette.glow, fresh.palette.glow, 0.40);
        }

        if rng.chance(rate * 0.60) {
            child.anatomy.segment_count = fresh.anatomy.segment_count;
        }
        if rng.chance(rate * 0.60) {
            child.anatomy.limb_pairs = fresh.anatomy.limb_pairs;
            child.anatomy.limb_reach = fresh.anatomy.limb_reach;
        }
        if rng.chance(rate * 0.60) {
            child.anatomy.tendril_count = fresh.anatomy.tendril_count;
            child.anatomy.tendril_nodes = fresh.anatomy.tendril_nodes;
        }
        child.anatomy.base_scale = lerp_f32(
            child.anatomy.base_scale,
            fresh.anatomy.base_scale,
            rate * 0.5,
        );
        child.anatomy.bioluminescence = lerp_f32(
            child.anatomy.bioluminescence,
            fresh.anatomy.bioluminescence,
            rate * 0.6,
        );
        child.speed_mul = lerp_f32(child.speed_mul, fresh.speed_mul, rate * 0.5);

        if rng.chance(rate * 0.60) {
            child.capabilities = fresh.capabilities;
        } else if !child.capabilities.is_empty() && !fresh.capabilities.is_empty() {
            let replace_idx = rng.range_u32(0, child.capabilities.len() as u32) as usize;
            let candidate = fresh.capabilities[0];
            if !child.capabilities.iter().any(|c| c.kind == candidate.kind) {
                child.capabilities[replace_idx] = candidate;
            }
        }

        if rng.chance(rate * 0.50) {
            child.sonic.timbre = fresh.sonic.timbre;
            child.sonic.scale_id = fresh.sonic.scale_id;
        }
        child.sonic.root_freq = lerp_f32(child.sonic.root_freq, fresh.sonic.root_freq, rate * 0.4);
        child.sonic.fm_brightness = lerp_f32(
            child.sonic.fm_brightness,
            fresh.sonic.fm_brightness,
            rate * 0.5,
        );

        let p_idx = rng.range_u32(0, PREFIXES.len() as u32) as usize;
        let s_idx = rng.range_u32(0, SUFFIXES.len() as u32) as usize;
        child.species_name = if rng.chance(0.5) {
            format!("{}{}", PREFIXES[p_idx], SUFFIXES[s_idx])
        } else {
            fresh.species_name
        };
        child.glyph_tag = fresh.glyph_tag;
        child.generation = self.generation.saturating_add(1);
        child.history = vec![self.hex_seed()];
        child.morph = self.morph.clone();
        let fresh_morph = &fresh.morph;
        for (i, segment) in child.morph.segments.iter_mut().enumerate() {
            if rng.chance(rate) {
                *segment = fresh_morph.segments[i % fresh_morph.segments.len()];
            }
        }
        for (i, appendage) in child.morph.appendages.iter_mut().enumerate() {
            if !fresh_morph.appendages.is_empty() && rng.chance(rate) {
                *appendage = fresh_morph.appendages[i % fresh_morph.appendages.len()];
            }
        }
        if rng.chance(rate * 0.3) {
            if rng.chance(0.5) {
                if let Some(gene) = fresh_morph.appendages.first() {
                    child.morph.appendages.push(*gene);
                }
            } else {
                child.morph.appendages.pop();
            }
        }
        if let Some(form) = crate::microfauna::Form::identify(self) {
            let donor = form.generate(child_seed);
            crate::microfauna::inherit_shape(&mut child, self, &donor, rate);
        }
        child.validate_bounds();
        child
    }

    pub fn crossbreed(a: &Self, b: &Self, child_seed: u64) -> Self {
        let mut rng = SplitMix64::new(child_seed ^ 0x517C_C1B7_2722_0A95);
        let pick_a = |r: &mut SplitMix64| r.chance(0.5);

        let topology = if pick_a(&mut rng) {
            a.topology
        } else {
            b.topology
        };
        let symmetry = if topology == a.topology && rng.chance(0.75) {
            a.symmetry
        } else if topology == b.topology && rng.chance(0.75) {
            b.symmetry
        } else {
            pick_symmetry_for_topology(topology, &mut rng)
        };
        let locomotion = if topology == a.topology && rng.chance(0.7) {
            a.locomotion
        } else if topology == b.topology && rng.chance(0.7) {
            b.locomotion
        } else {
            pick_locomotion_for_topology(topology, &mut rng)
        };

        let blend_t = rng.range_f32(0.25, 0.75);
        let palette = ColorPalette {
            primary: lerp_rgb(a.palette.primary, b.palette.primary, blend_t),
            secondary: lerp_rgb(a.palette.secondary, b.palette.secondary, 1.0 - blend_t),
            accent: if pick_a(&mut rng) {
                a.palette.accent
            } else {
                b.palette.accent
            },
            glow: lerp_rgb(a.palette.glow, b.palette.glow, 0.5),
        };

        let mut capabilities = Vec::new();
        for cap in a.capabilities.iter().chain(b.capabilities.iter()) {
            if !capabilities
                .iter()
                .any(|c: &CapabilityGene| c.kind == cap.kind)
                && (capabilities.len() < 4 && (capabilities.len() < 2 || rng.chance(0.55)))
            {
                capabilities.push(*cap);
            }
        }
        if capabilities.len() < 2 {
            capabilities = build_capabilities(topology, &mut rng);
        }

        let anatomy = AnatomyGenes {
            segment_count: ((a.anatomy.segment_count as u16 + b.anatomy.segment_count as u16) / 2)
                as u8,
            base_scale: lerp_f32(a.anatomy.base_scale, b.anatomy.base_scale, blend_t),
            taper_profile: if pick_a(&mut rng) {
                a.anatomy.taper_profile
            } else {
                b.anatomy.taper_profile
            },
            limb_pairs: if pick_a(&mut rng) {
                a.anatomy.limb_pairs
            } else {
                b.anatomy.limb_pairs
            },
            limb_reach: lerp_f32(a.anatomy.limb_reach, b.anatomy.limb_reach, 0.5),
            limb_segments: if pick_a(&mut rng) {
                a.anatomy.limb_segments
            } else {
                b.anatomy.limb_segments
            },
            tendril_count: ((a.anatomy.tendril_count as u16 + b.anatomy.tendril_count as u16) / 2)
                as u8,
            tendril_nodes: ((a.anatomy.tendril_nodes as u16 + b.anatomy.tendril_nodes as u16) / 2)
                as u8,
            branch_depth: a.anatomy.branch_depth.max(b.anatomy.branch_depth),
            colony_cores: ((a.anatomy.colony_cores as u16 + b.anatomy.colony_cores as u16) / 2)
                as u8,
            asymmetry_bias: lerp_f32(a.anatomy.asymmetry_bias, b.anatomy.asymmetry_bias, blend_t),
            oscillation_freq: lerp_f32(a.anatomy.oscillation_freq, b.anatomy.oscillation_freq, 0.5),
            bioluminescence: lerp_f32(
                a.anatomy.bioluminescence,
                b.anatomy.bioluminescence,
                blend_t,
            ),
        };

        let sonic = SonicGenome {
            root_freq: lerp_f32(a.sonic.root_freq, b.sonic.root_freq, blend_t),
            scale_id: if pick_a(&mut rng) {
                a.sonic.scale_id
            } else {
                b.sonic.scale_id
            },
            fm_ratio: if pick_a(&mut rng) {
                a.sonic.fm_ratio
            } else {
                b.sonic.fm_ratio
            },
            fm_brightness: lerp_f32(a.sonic.fm_brightness, b.sonic.fm_brightness, 0.5),
            timbre: if pick_a(&mut rng) {
                a.sonic.timbre
            } else {
                b.sonic.timbre
            },
            rhythm_density: lerp_f32(a.sonic.rhythm_density, b.sonic.rhythm_density, 0.5),
            chord_interval: if pick_a(&mut rng) {
                a.sonic.chord_interval
            } else {
                b.sonic.chord_interval
            },
        };

        let p_idx = rng.range_u32(0, PREFIXES.len() as u32) as usize;
        let s_idx = rng.range_u32(0, SUFFIXES.len() as u32) as usize;
        let g_idx = rng.range_u32(0, GLYPHS.len() as u32) as usize;

        let mut child = Self {
            generator_version: GENOME_VERSION,
            seed: child_seed,
            origin: GenomeOrigin::Crossbred {
                parent_a: a.seed,
                parent_b: b.seed,
            },
            species_name: format!("{}{}", PREFIXES[p_idx], SUFFIXES[s_idx]),
            glyph_tag: GLYPHS[g_idx].to_string(),
            topology,
            symmetry,
            primary_chamber: a.primary_chamber,
            secondary_chamber: b.secondary_chamber,
            head_morphology: if pick_a(&mut rng) {
                a.head_morphology
            } else {
                b.head_morphology
            },
            dorsal_structure: if pick_a(&mut rng) {
                a.dorsal_structure
            } else {
                b.dorsal_structure
            },
            material: if pick_a(&mut rng) {
                a.material
            } else {
                b.material
            },
            locomotion,
            speed_mul: lerp_f32(a.speed_mul, b.speed_mul, 0.5),
            anatomy,
            palette,
            capabilities,
            sonic,
            morph: if pick_a(&mut rng) {
                a.morph.clone()
            } else {
                b.morph.clone()
            },
            generation: a.generation.max(b.generation).saturating_add(1),
            history: vec![format_hex_seed(a.seed), format_hex_seed(b.seed)],
            legacy_version: 0,
        };
        for (i, segment) in child.morph.segments.iter_mut().enumerate() {
            let donor = if pick_a(&mut rng) { &a.morph } else { &b.morph };
            if !donor.segments.is_empty() {
                *segment = donor.segments[i % donor.segments.len()];
            }
        }
        for (i, appendage) in child.morph.appendages.iter_mut().enumerate() {
            let donor = if pick_a(&mut rng) { &a.morph } else { &b.morph };
            if !donor.appendages.is_empty() {
                *appendage = donor.appendages[i % donor.appendages.len()];
            }
        }
        if let Some(form) = crate::microfauna::Form::identify(a) {
            if crate::microfauna::Form::identify(b) == Some(form) {
                let (backbone, donor) = if child_seed.is_multiple_of(2) {
                    (a, b)
                } else {
                    (b, a)
                };
                crate::microfauna::inherit_shape(&mut child, backbone, donor, 0.76);
            }
        }
        child.validate_bounds();
        child
    }

    pub fn has_capability(&self, kind: CapabilityKind) -> Option<f32> {
        self.capabilities
            .iter()
            .find(|c| c.kind == kind)
            .map(|c| c.affinity)
    }

    /// Ensures every parameter remains finite and within safe simulation complexity limits.
    pub fn validate_bounds(&mut self) {
        self.speed_mul = finite_clamp(self.speed_mul, 0.55, 2.2, 1.0);
        self.anatomy.segment_count = self.anatomy.segment_count.clamp(1, 18);
        self.anatomy.base_scale = finite_clamp(self.anatomy.base_scale, 0.55, 1.85, 1.0);
        self.anatomy.taper_profile %= 6;
        self.anatomy.limb_pairs = self.anatomy.limb_pairs.min(8);
        self.anatomy.limb_reach = finite_clamp(self.anatomy.limb_reach, 34.0, 128.0, 64.0);
        self.anatomy.limb_segments = self.anatomy.limb_segments.clamp(2, 3);
        self.anatomy.tendril_count = self.anatomy.tendril_count.min(10);
        self.anatomy.tendril_nodes = self.anatomy.tendril_nodes.clamp(4, 9);
        self.anatomy.branch_depth = self.anatomy.branch_depth.clamp(1, 3);
        self.anatomy.colony_cores = self.anatomy.colony_cores.clamp(2, 4);
        self.anatomy.asymmetry_bias = finite_clamp(self.anatomy.asymmetry_bias, -1.0, 1.0, 0.0);
        self.anatomy.oscillation_freq = finite_clamp(self.anatomy.oscillation_freq, 0.6, 5.5, 2.2);
        self.anatomy.bioluminescence = finite_clamp(self.anatomy.bioluminescence, 0.25, 1.0, 0.75);

        for rgb in [
            &mut self.palette.primary,
            &mut self.palette.secondary,
            &mut self.palette.accent,
            &mut self.palette.glow,
        ] {
            for c in rgb.iter_mut() {
                *c = finite_clamp(*c, 0.0, 1.0, 0.8);
            }
        }

        self.sonic.root_freq = finite_clamp(self.sonic.root_freq, 48.0, 420.0, 110.0);
        self.sonic.scale_id %= 12;
        self.sonic.fm_ratio = finite_clamp(self.sonic.fm_ratio, 0.25, 6.0, 1.5);
        self.sonic.fm_brightness = finite_clamp(self.sonic.fm_brightness, 0.3, 3.0, 1.0);
        self.sonic.rhythm_density = finite_clamp(self.sonic.rhythm_density, 0.2, 1.0, 0.5);
        self.sonic.chord_interval = finite_clamp(self.sonic.chord_interval, 1.1, 2.5, 1.5);

        if self.capabilities.is_empty() {
            self.capabilities.push(CapabilityGene {
                kind: CapabilityKind::WordPlucker,
                affinity: 0.8,
            });
        }
        self.capabilities.truncate(4);
        for c in &mut self.capabilities {
            c.affinity = finite_clamp(c.affinity, 0.25, 1.0, 0.7);
        }

        if !self.morph.segments.is_empty() {
            self.morph.validate();
        }
        self.history.truncate(8);
    }
}

pub(crate) fn pick_symmetry_for_topology(
    topology: BodyTopology,
    rng: &mut SplitMix64,
) -> SymmetryMode {
    match topology {
        BodyTopology::RadialMedusa => SymmetryMode::Radial {
            folds: rng.range_u32(5, 10) as u8,
        },
        BodyTopology::FractalLattice => {
            if rng.chance(0.5) {
                SymmetryMode::Radial {
                    folds: rng.range_u32(4, 7) as u8,
                }
            } else {
                SymmetryMode::Bilateral
            }
        }
        BodyTopology::AsymmetricAutomaton => SymmetryMode::Asymmetric,
        BodyTopology::SerpentineRibbon => {
            if rng.chance(0.45) {
                SymmetryMode::ChiralHelix
            } else {
                SymmetryMode::Bilateral
            }
        }
        BodyTopology::PolyCoreColony | BodyTopology::TensegrityWeb => match rng.range_u32(0, 3) {
            0 => SymmetryMode::Radial {
                folds: rng.range_u32(4, 7) as u8,
            },
            1 => SymmetryMode::Asymmetric,
            _ => SymmetryMode::Bilateral,
        },
        BodyTopology::ArthropodChain | BodyTopology::BranchingDendrite => {
            if rng.chance(0.82) {
                SymmetryMode::Bilateral
            } else {
                SymmetryMode::ChiralHelix
            }
        }
    }
}

pub(crate) fn pick_locomotion_for_topology(
    topology: BodyTopology,
    rng: &mut SplitMix64,
) -> LocomotionStyle {
    match topology {
        BodyTopology::ArthropodChain => {
            if rng.chance(0.75) {
                LocomotionStyle::ArticulatedGait
            } else {
                LocomotionStyle::PeristalticTumble
            }
        }
        BodyTopology::SerpentineRibbon => LocomotionStyle::SerpentineUndulation,
        BodyTopology::RadialMedusa => LocomotionStyle::MedusaPulse,
        BodyTopology::BranchingDendrite => LocomotionStyle::DendriticReach,
        BodyTopology::AsymmetricAutomaton => {
            if rng.chance(0.5) {
                LocomotionStyle::GyroscopicGlide
            } else {
                LocomotionStyle::ArticulatedGait
            }
        }
        BodyTopology::FractalLattice => LocomotionStyle::GyroscopicGlide,
        BodyTopology::PolyCoreColony => LocomotionStyle::ColonySwarm,
        BodyTopology::TensegrityWeb => LocomotionStyle::TensegrityRoll,
    }
}

fn build_anatomy_genes(topology: BodyTopology, rng: &mut SplitMix64) -> AnatomyGenes {
    let (seg_min, seg_max, limb_min, limb_max, tend_min, tend_max) = match topology {
        BodyTopology::ArthropodChain => (3, 14, 2, 7, 1, 5),
        BodyTopology::SerpentineRibbon => (7, 18, 0, 3, 2, 6),
        BodyTopology::RadialMedusa => (5, 9, 0, 2, 4, 9),
        BodyTopology::BranchingDendrite => (5, 11, 1, 4, 2, 7),
        BodyTopology::AsymmetricAutomaton => (3, 8, 1, 5, 2, 6),
        BodyTopology::FractalLattice => (5, 13, 0, 3, 2, 6),
        BodyTopology::PolyCoreColony => (4, 12, 1, 4, 2, 6),
        BodyTopology::TensegrityWeb => (5, 10, 2, 5, 1, 5),
    };

    AnatomyGenes {
        segment_count: rng.range_u32(seg_min, seg_max + 1) as u8,
        base_scale: rng.range_f32(0.76, 1.38),
        taper_profile: rng.range_u32(0, 6) as u8,
        limb_pairs: rng.range_u32(limb_min, limb_max + 1) as u8,
        limb_reach: rng.range_f32(46.0, 108.0),
        limb_segments: if rng.chance(0.65) { 3 } else { 2 },
        tendril_count: rng.range_u32(tend_min, tend_max + 1) as u8,
        tendril_nodes: rng.range_u32(4, 9) as u8,
        branch_depth: rng.range_u32(1, 4) as u8,
        colony_cores: rng.range_u32(2, 5) as u8,
        asymmetry_bias: rng.range_f32(-0.85, 0.85),
        oscillation_freq: rng.range_f32(1.1, 4.2),
        bioluminescence: rng.range_f32(0.45, 1.0),
    }
}

fn build_color_palette(rng: &mut SplitMix64) -> ColorPalette {
    let hue_a = rng.range_f32(0.0, 360.0);
    let harmony = rng.range_u32(0, 5);
    let (off_b, off_c) = match harmony {
        0 => (180.0_f32, 300.0_f32),
        1 => (120.0, 240.0),
        2 => (42.0, 200.0),
        3 => (150.0, 210.0),
        _ => (24.0, 332.0),
    };
    let hue_b = (hue_a + off_b) % 360.0;
    let hue_c = (hue_a + off_c) % 360.0;
    let hue_g = (hue_a + 18.0) % 360.0;

    ColorPalette {
        primary: hsv_to_rgb(hue_a, rng.range_f32(0.65, 0.96), rng.range_f32(0.84, 1.0)),
        secondary: hsv_to_rgb(hue_b, rng.range_f32(0.60, 0.95), rng.range_f32(0.78, 0.98)),
        accent: hsv_to_rgb(hue_c, rng.range_f32(0.72, 1.0), 0.98),
        glow: hsv_to_rgb(hue_g, 0.48, 1.0),
    }
}

pub(crate) fn build_capabilities(
    topology: BodyTopology,
    rng: &mut SplitMix64,
) -> Vec<CapabilityGene> {
    let count = rng.range_u32(2, 5) as usize;
    let mut chosen = Vec::with_capacity(count);

    // Give each topology a mild ecological inclination without locking it into a single archetype.
    let anchor = match topology {
        BodyTopology::ArthropodChain => CapabilityKind::SilkWeaver,
        BodyTopology::SerpentineRibbon => CapabilityKind::WordPlucker,
        BodyTopology::RadialMedusa => CapabilityKind::OrbitalAttractor,
        BodyTopology::BranchingDendrite => CapabilityKind::HyperlinkExplorer,
        BodyTopology::AsymmetricAutomaton => CapabilityKind::ArcResonator,
        BodyTopology::FractalLattice => CapabilityKind::CymaticSculptor,
        BodyTopology::PolyCoreColony => CapabilityKind::SymbioticCommunicator,
        BodyTopology::TensegrityWeb => CapabilityKind::ImageCarrier,
    };
    if rng.chance(0.55) {
        chosen.push(CapabilityGene {
            kind: anchor,
            affinity: rng.range_f32(0.55, 1.0),
        });
    }

    let mut guard = 0;
    while chosen.len() < count && guard < 32 {
        guard += 1;
        let idx = rng.range_u32(0, CapabilityKind::ALL.len() as u32) as usize;
        let kind = CapabilityKind::ALL[idx];
        if !chosen.iter().any(|c| c.kind == kind) {
            chosen.push(CapabilityGene {
                kind,
                affinity: rng.range_f32(0.38, 1.0),
            });
        }
    }
    chosen
}

fn build_sonic_genome(rng: &mut SplitMix64) -> SonicGenome {
    let root_freq = rng.range_f32(55.0, 360.0);
    let scale_id = rng.range_u32(0, 12) as u8;
    let fm_ratio = FM_RATIOS[rng.range_u32(0, FM_RATIOS.len() as u32) as usize];
    let fm_brightness = rng.range_f32(0.45, 2.35);
    let timbre = TimbreFamily::ALL[rng.range_u32(0, TimbreFamily::ALL.len() as u32) as usize];
    let rhythm_density = rng.range_f32(0.28, 0.96);
    let chord_interval = CHORD_INTERVALS[rng.range_u32(0, CHORD_INTERVALS.len() as u32) as usize];

    SonicGenome {
        root_freq,
        scale_id,
        fm_ratio,
        fm_brightness,
        timbre,
        rhythm_density,
        chord_interval,
    }
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [r + m, g + m, b + m]
}

#[inline]
pub(crate) fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub(crate) fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp_f32(a[0], b[0], t),
        lerp_f32(a[1], b[1], t),
        lerp_f32(a[2], b[2], t),
    ]
}

#[inline]
pub(crate) fn finite_clamp(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

use crate::genome::{format_hex_seed, Genome};
use crate::{GENOME_VERSION, SPECIMEN_BUNDLE_SCHEMA};
use serde::{Deserialize, Serialize};

const MAX_HABITATS: usize = 32;
const MAX_FAVORITE_WORDS: usize = 24;
const MAX_MEMORIES: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonalityVector {
    pub curiosity: f32,
    pub boldness: f32,
    pub sociability: f32,
    pub playfulness: f32,
    pub contemplation: f32,
}

impl Default for PersonalityVector {
    fn default() -> Self {
        Self {
            curiosity: 0.65,
            boldness: 0.50,
            sociability: 0.55,
            playfulness: 0.60,
            contemplation: 0.50,
        }
    }
}

impl PersonalityVector {
    pub fn from_seed_bits(seed: u64) -> Self {
        let unit = |shift: u32| -> f32 {
            let byte = ((seed >> shift) & 0xFF) as f32 / 255.0;
            0.25 + byte * 0.65
        };
        Self {
            curiosity: unit(0),
            boldness: unit(8),
            sociability: unit(16),
            playfulness: unit(24),
            contemplation: unit(32),
        }
    }

    pub fn nudge_curiosity(&mut self, delta: f32) {
        self.curiosity = (self.curiosity + delta).clamp(0.05, 1.0);
    }

    pub fn nudge_sociability(&mut self, delta: f32) {
        self.sociability = (self.sociability + delta).clamp(0.05, 1.0);
    }

    pub fn nudge_playfulness(&mut self, delta: f32) {
        self.playfulness = (self.playfulness + delta).clamp(0.05, 1.0);
    }

    pub fn dominant_trait_label(&self) -> &'static str {
        let pairs = [
            (self.curiosity, "Inquisitive"),
            (self.boldness, "Audacious"),
            (self.sociability, "Symbiotic"),
            (self.playfulness, "Playful"),
            (self.contemplation, "Contemplative"),
        ];
        pairs
            .iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|p| p.1)
            .unwrap_or("Inquisitive")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryFragment {
    pub timestamp_unix: u64,
    pub kind: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrganismProfile {
    pub custom_name: Option<String>,
    pub favorite: bool,
    pub created_at_unix: u64,
    pub last_seen_unix: u64,
    pub age_seconds: f64,
    pub growth_stage: f32,
    pub words_harvested: u64,
    pub habitats_visited: Vec<String>,
    pub favorite_words: Vec<String>,
    pub personality: PersonalityVector,
    pub memories: Vec<MemoryFragment>,
}

impl OrganismProfile {
    pub fn new_for_genome(genome: &Genome, now_unix: u64) -> Self {
        Self {
            custom_name: None,
            favorite: false,
            created_at_unix: now_unix,
            last_seen_unix: now_unix,
            age_seconds: 0.0,
            growth_stage: 1.0,
            words_harvested: 0,
            habitats_visited: Vec::new(),
            favorite_words: Vec::new(),
            personality: PersonalityVector::from_seed_bits(genome.seed),
            memories: vec![MemoryFragment {
                timestamp_unix: now_unix,
                kind: "genesis".to_string(),
                detail: format!(
                    "Emergence of {} ({}) from {}",
                    genome.species_name,
                    genome.topology.label(),
                    genome.hex_seed()
                ),
            }],
        }
    }

    pub fn display_name<'a>(&'a self, genome: &'a Genome) -> &'a str {
        self.custom_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&genome.species_name)
    }

    pub fn record_habitat(&mut self, title: &str, now_unix: u64) {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return;
        }
        if !self.habitats_visited.iter().any(|h| h == trimmed) {
            if self.habitats_visited.len() >= MAX_HABITATS {
                self.habitats_visited.remove(0);
            }
            self.habitats_visited.push(trimmed.to_string());
            self.push_memory(now_unix, "habitat", format!("Explored '{trimmed}'"));
            self.personality.nudge_curiosity(0.015);
        }
        self.last_seen_unix = now_unix;
    }

    pub fn record_word(&mut self, word: &str, now_unix: u64) {
        self.words_harvested = self.words_harvested.saturating_add(1);
        self.growth_stage = (1.0 + (self.words_harvested as f32 * 0.004)).clamp(1.0, 1.38);

        let clean = word.trim();
        if clean.len() >= 4
            && !self
                .favorite_words
                .iter()
                .any(|w| w.eq_ignore_ascii_case(clean))
        {
            if self.favorite_words.len() >= MAX_FAVORITE_WORDS {
                self.favorite_words.remove(0);
            }
            self.favorite_words.push(clean.to_string());
            if self.words_harvested == 1 || self.words_harvested.is_multiple_of(20) {
                self.push_memory(
                    now_unix,
                    "lexicon",
                    format!("Absorbed '{}' (total {})", clean, self.words_harvested),
                );
            }
        }
        self.personality.nudge_playfulness(0.004);
        self.last_seen_unix = now_unix;
    }

    pub fn record_encounter(&mut self, other_name: &str, now_unix: u64) {
        self.personality.nudge_sociability(0.012);
        let detail = format!("Resonated with {other_name}");
        if self.memories.last().map(|m| m.detail.as_str()) != Some(detail.as_str()) {
            self.push_memory(now_unix, "encounter", detail);
        }
        self.last_seen_unix = now_unix;
    }

    pub fn push_memory(&mut self, timestamp_unix: u64, kind: &str, detail: String) {
        if self.memories.len() >= MAX_MEMORIES {
            self.memories.remove(0);
        }
        self.memories.push(MemoryFragment {
            timestamp_unix,
            kind: kind.to_string(),
            detail,
        });
    }
}

/// Portable lossless specimen format shared across native desktop and browser extension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpecimenBundle {
    pub schema: String,
    pub seed_hex: String,
    pub generator_version: u32,
    pub genome: Genome,
    pub profile: OrganismProfile,
}

impl SpecimenBundle {
    pub fn new(genome: Genome, profile: OrganismProfile) -> Self {
        Self {
            schema: SPECIMEN_BUNDLE_SCHEMA.to_string(),
            seed_hex: format_hex_seed(genome.seed),
            generator_version: genome.generator_version.max(GENOME_VERSION),
            genome,
            profile,
        }
    }

    pub fn from_json_str(json: &str) -> Result<Self, String> {
        let mut bundle: Self =
            serde_json::from_str(json).map_err(|e| format!("Invalid specimen JSON: {e}"))?;
        bundle.validate_and_migrate()?;
        Ok(bundle)
    }

    /// Accept the historical v2 envelope, but never reinterpret data from a
    /// future generator as if it had this version's semantics.
    pub fn validate_and_migrate(&mut self) -> Result<(), String> {
        if self.schema != SPECIMEN_BUNDLE_SCHEMA {
            return Err(format!(
                "Unsupported specimen schema {:?}; DNA was not opened",
                self.schema
            ));
        }
        for version in [self.generator_version, self.genome.generator_version] {
            if !(1..=GENOME_VERSION).contains(&version) {
                return Err(format!(
                    "Unsupported specimen generator {version}; DNA was not opened"
                ));
            }
        }
        if self.seed_hex != format_hex_seed(self.genome.seed) {
            return Err("Specimen seed_hex does not match genome seed".to_string());
        }
        self.genome.migrate();
        self.genome.validate_bounds();
        self.generator_version = self.genome.generator_version;
        Ok(())
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Failed to serialize specimen: {e}"))
    }
}

//! Hierarchical segment- and appendage-level morphology (generator v3).
//!
//! Every field is a quantized `u8` so that the morphology has an exact, portable binary form
//! (via specimen JSON) and identical interpretation in Rust and JavaScript.

use crate::genome::{AnatomyGenes, BodyTopology, ColorPalette, SymmetryMode};
use crate::rng::SplitMix64;
use serde::{Deserialize, Serialize};

pub const MAX_SEGMENTS: usize = 18;
pub const MIN_SEGMENTS: usize = 2;
pub const MAX_APPENDAGES: usize = 16;
/// Upper bound on physical appendages once mirrored pairs are expanded.
pub const MAX_PHYSICAL_APPENDAGES: usize = 22;
pub const MORPH_SALT: u64 = 0x4D4F_5250_485F_5633;

pub const OUTER_SHAPES: u8 = 9;
pub const INNER_STYLES: u8 = 8;
pub const PARTITIONS: u8 = 7;
pub const ORGANELLES: u8 = 7;
pub const ORNAMENTS: u8 = 7;
pub const SENSORS: u8 = 6;
pub const APPENDAGE_KINDS: u8 = 12;
pub const PATTERNS: u8 = 6;

pub const OUTER_NAMES: [&str; 9] = [
    "Rect",
    "Diamond",
    "Hex",
    "Oct",
    "Capsule",
    "Chevron",
    "Kite",
    "Trapezoid",
    "Wedge",
];
pub const APPENDAGE_NAMES: [&str; 12] = [
    "Leg",
    "Antenna",
    "Grasper",
    "Fork",
    "Manipulator",
    "Tendril",
    "BranchedTendril",
    "Tentacle",
    "Fin",
    "Pincer",
    "Wing",
    "Support",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendageClass {
    /// Stepping, ground-contacting jointed limbs solved with the IK gait.
    Limb,
    /// Flexible Verlet chains (antennae, tendrils, tentacles).
    Chain,
    /// Oscillating wireframe plates (fins, wings).
    Flap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentGene {
    pub length: u8,
    pub width: u8,
    pub outer: u8,
    pub inner: u8,
    pub layers: u8,
    pub partition: u8,
    pub organelle: u8,
    pub ornament: u8,
    pub sensory: u8,
    pub transparency: u8,
    pub hue: u8,
    pub angle: u8,
    pub flex: u8,
    pub osc_amp: u8,
    pub osc_phase: u8,
    pub attach: u8,
    pub density: u8,
    pub membrane: u8,
}

pub const SEGMENT_BYTES: usize = 18;

impl SegmentGene {
    pub fn to_bytes(&self) -> [u8; SEGMENT_BYTES] {
        [
            self.length,
            self.width,
            self.outer,
            self.inner,
            self.layers,
            self.partition,
            self.organelle,
            self.ornament,
            self.sensory,
            self.transparency,
            self.hue,
            self.angle,
            self.flex,
            self.osc_amp,
            self.osc_phase,
            self.attach,
            self.density,
            self.membrane,
        ]
    }

    pub fn from_bytes(b: &[u8; SEGMENT_BYTES]) -> Self {
        Self {
            length: b[0],
            width: b[1],
            outer: b[2],
            inner: b[3],
            layers: b[4],
            partition: b[5],
            organelle: b[6],
            ornament: b[7],
            sensory: b[8],
            transparency: b[9],
            hue: b[10],
            angle: b[11],
            flex: b[12],
            osc_amp: b[13],
            osc_phase: b[14],
            attach: b[15],
            density: b[16],
            membrane: b[17],
        }
    }

    pub fn clamp_codes(&mut self) {
        self.outer %= OUTER_SHAPES;
        self.inner %= INNER_STYLES;
        self.layers = self.layers.clamp(1, 4);
        self.partition %= PARTITIONS;
        self.organelle %= ORGANELLES;
        self.ornament %= ORNAMENTS;
        self.sensory %= SENSORS;
        self.density %= 4;
        self.membrane %= 4;
        self.length = self.length.max(8);
        self.width = self.width.max(8);
    }

    /// Segment length in pre-scale simulation pixels.
    #[inline]
    pub fn length_px(&self) -> f32 {
        12.0 + self.length as f32 * (62.0 / 255.0)
    }

    #[inline]
    pub fn width_px(&self) -> f32 {
        10.0 + self.width as f32 * (76.0 / 255.0)
    }

    #[inline]
    pub fn alpha(&self) -> f32 {
        0.05 + self.transparency as f32 * (0.50 / 255.0)
    }

    #[inline]
    pub fn local_angle(&self) -> f32 {
        (self.angle as f32 - 128.0) * (0.5 / 128.0)
    }

    #[inline]
    pub fn hue_degrees(&self) -> f32 {
        (self.hue as f32 - 128.0) * (36.0 / 128.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppendageGene {
    pub kind: u8,
    pub segment: u8,
    /// 0 = left, 1 = right, 2 = mirrored pair, 3 = dorsal/midline.
    pub side: u8,
    pub joints: u8,
    pub length: u8,
    pub taper: u8,
    pub branch: u8,
    pub node_shape: u8,
    pub speed: u8,
    pub curl: u8,
    pub phase: u8,
    pub hue: u8,
}

pub const APPENDAGE_BYTES: usize = 12;

impl AppendageGene {
    pub fn to_bytes(&self) -> [u8; APPENDAGE_BYTES] {
        [
            self.kind,
            self.segment,
            self.side,
            self.joints,
            self.length,
            self.taper,
            self.branch,
            self.node_shape,
            self.speed,
            self.curl,
            self.phase,
            self.hue,
        ]
    }

    pub fn from_bytes(b: &[u8; APPENDAGE_BYTES]) -> Self {
        Self {
            kind: b[0],
            segment: b[1],
            side: b[2],
            joints: b[3],
            length: b[4],
            taper: b[5],
            branch: b[6],
            node_shape: b[7],
            speed: b[8],
            curl: b[9],
            phase: b[10],
            hue: b[11],
        }
    }

    pub fn class(&self) -> AppendageClass {
        match self.kind % APPENDAGE_KINDS {
            1 | 5 | 6 | 7 => AppendageClass::Chain,
            8 | 10 => AppendageClass::Flap,
            _ => AppendageClass::Limb,
        }
    }

    pub fn physical_count(&self) -> usize {
        if self.side % 4 == 2 {
            2
        } else {
            1
        }
    }

    pub fn clamp_codes(&mut self, segment_count: usize) {
        self.kind %= APPENDAGE_KINDS;
        self.segment = (self.segment as usize % segment_count.max(1)) as u8;
        self.side %= 4;
        self.joints = self.joints.clamp(2, 8);
        self.length = self.length.max(24);
        self.branch %= 4;
        self.node_shape %= 4;
    }

    #[inline]
    pub fn length_px(&self) -> f32 {
        24.0 + self.length as f32 * (110.0 / 255.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Morphology {
    pub segments: Vec<SegmentGene>,
    pub appendages: Vec<AppendageGene>,
    /// Stable pigmentation pattern (0 uniform .. 5 head/tail zoning).
    pub pattern: u8,
    pub pattern_freq: u8,
}

pub fn seg_range(topology: BodyTopology) -> (u32, u32) {
    match topology {
        BodyTopology::ArthropodChain => (3, 14),
        BodyTopology::SerpentineRibbon => (7, 18),
        BodyTopology::RadialMedusa => (5, 9),
        BodyTopology::BranchingDendrite => (5, 11),
        BodyTopology::AsymmetricAutomaton => (3, 8),
        BodyTopology::FractalLattice => (5, 13),
        BodyTopology::PolyCoreColony => (4, 12),
        BodyTopology::TensegrityWeb => (5, 10),
    }
}

const OUTER_NARROW: [u8; 4] = [0, 4, 1, 5];
const OUTER_ARMORED: [u8; 4] = [2, 3, 7, 0];
const LEG_KINDS: [u8; 8] = [0, 0, 0, 2, 3, 4, 9, 11];
const TENDRIL_KINDS: [u8; 4] = [5, 5, 6, 7];

fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

impl Morphology {
    pub fn physical_appendages(&self) -> usize {
        self.appendages.iter().map(|a| a.physical_count()).sum()
    }

    pub fn count_class(&self, class: AppendageClass) -> usize {
        self.appendages
            .iter()
            .filter(|a| a.class() == class)
            .map(|a| a.physical_count())
            .sum()
    }

    /// Deterministic quantized morphology generator.
    pub fn generate(seed: u64, topology: BodyTopology, symmetry: SymmetryMode) -> Self {
        let mut rng = SplitMix64::new(seed ^ MORPH_SALT);
        let elong = rng.range_u32(0, 256) as i32;
        let armor = rng.range_u32(0, 256) as i32;
        let legginess = rng.range_u32(0, 256) as i32;
        let tendril_dom = rng.range_u32(0, 256) as i32;
        let richness = rng.range_u32(0, 256) as i32;

        let (smin, smax) = seg_range(topology);
        let jitter = rng.range_u32(0, 3) as i32 - 1;
        let n = ((smin as i32 + ((smax - smin) as i32 * elong) / 255 + jitter)
            .clamp(smin as i32, smax as i32)) as usize;

        let regions = 1 + rng.range_u32(0, 3) as usize;
        let taper_profile = rng.range_u32(0, 6);

        let mut segments: Vec<SegmentGene> = Vec::with_capacity(n);
        let mut region_start = 0usize;
        for r in 0..regions {
            let region_end = if r + 1 == regions {
                n
            } else {
                (n * (r + 1)) / regions
            };
            let template = region_template(&mut rng, r, elong, armor, richness);
            let period = 1 + rng.range_u32(0, 3) as usize;
            let mut subs: Vec<SegmentGene> = Vec::with_capacity(period);
            for p in 0..period {
                let mut s = template;
                if p > 0 {
                    s.inner = rng.range_u32(0, INNER_STYLES as u32) as u8;
                    s.partition = rng.range_u32(0, PARTITIONS as u32) as u8;
                    if richness > 60 {
                        s.organelle = rng.range_u32(0, ORGANELLES as u32) as u8;
                    }
                    let wscale = 80 + rng.range_u32(0, 41) as i32;
                    s.width = clamp_u8(s.width as i32 * wscale / 100);
                }
                subs.push(s);
            }
            for i in region_start..region_end {
                let mut s = subs[(i - region_start) % period];
                let pct = taper_percent(taper_profile, i as i32, n as i32);
                let jw = rng.range_u32(0, 13) as i32 - 6;
                let jl = rng.range_u32(0, 13) as i32 - 6;
                s.width = clamp_u8(s.width as i32 * pct / 100 + jw);
                s.length = clamp_u8(s.length as i32 * (50 + pct / 2) / 100 + jl);
                // Occasional single-field variant keeps individual segments interesting.
                if rng.range_u32(0, 100) < 12 {
                    match rng.range_u32(0, 4) {
                        0 => s.organelle = rng.range_u32(0, ORGANELLES as u32) as u8,
                        1 => s.ornament = rng.range_u32(0, ORNAMENTS as u32) as u8,
                        2 => s.partition = rng.range_u32(0, PARTITIONS as u32) as u8,
                        _ => s.inner = rng.range_u32(0, INNER_STYLES as u32) as u8,
                    }
                }
                s.osc_phase = ((i as u32 * 37 + s.osc_phase as u32) % 256) as u8;
                s.clamp_codes();
                segments.push(s);
            }
            region_start = region_end;
        }

        let mut appendages: Vec<AppendageGene> = Vec::new();
        let asym = symmetry == SymmetryMode::Asymmetric;

        // Stepping limbs.
        let groups = (legginess * 7 / 255) as usize;
        for g in 0..groups {
            let seg = (g * n) / groups.max(1);
            let kind = LEG_KINDS[rng.range_u32(0, LEG_KINDS.len() as u32) as usize];
            let side = if asym && rng.range_u32(0, 100) < 60 {
                rng.range_u32(0, 2) as u8
            } else {
                2
            };
            let joints = if kind == 4 {
                3 + rng.range_u32(0, 3)
            } else {
                2 + rng.range_u32(0, 3)
            } as u8;
            appendages.push(AppendageGene {
                kind,
                segment: seg as u8,
                side,
                joints,
                length: clamp_u8(70 + rng.range_u32(0, 120) as i32),
                taper: rng.range_u32(0, 256) as u8,
                branch: if kind == 3 {
                    2
                } else {
                    rng.range_u32(0, 2) as u8
                },
                node_shape: rng.range_u32(0, 4) as u8,
                speed: clamp_u8(100 + rng.range_u32(0, 120) as i32),
                curl: rng.range_u32(0, 256) as u8,
                phase: rng.range_u32(0, 256) as u8,
                hue: rng.range_u32(0, 256) as u8,
            });
        }

        // Antennae.
        let antennae = rng.range_u32(0, 3);
        for _ in 0..antennae {
            appendages.push(AppendageGene {
                kind: 1,
                segment: 0,
                side: 2,
                joints: (3 + rng.range_u32(0, 3)) as u8,
                length: clamp_u8(60 + rng.range_u32(0, 100) as i32),
                taper: rng.range_u32(0, 256) as u8,
                branch: rng.range_u32(0, 2) as u8,
                node_shape: rng.range_u32(0, 4) as u8,
                speed: clamp_u8(90 + rng.range_u32(0, 100) as i32),
                curl: rng.range_u32(0, 256) as u8,
                phase: rng.range_u32(0, 256) as u8,
                hue: rng.range_u32(0, 256) as u8,
            });
        }

        // Tendrils / tentacles.
        let tgroups = (tendril_dom * 6 / 255) as usize;
        for _ in 0..tgroups {
            let kind = TENDRIL_KINDS[rng.range_u32(0, TENDRIL_KINDS.len() as u32) as usize];
            let seg = match rng.range_u32(0, 3) {
                0 => 0,
                1 => n - 1,
                _ => rng.range_u32(0, n as u32) as usize,
            };
            let side = if asym { rng.range_u32(0, 3) as u8 } else { 2 };
            appendages.push(AppendageGene {
                kind,
                segment: seg as u8,
                side,
                joints: (4 + rng.range_u32(0, 5)) as u8,
                length: clamp_u8(60 + rng.range_u32(0, 140) as i32),
                taper: rng.range_u32(0, 256) as u8,
                branch: if kind == 6 {
                    1 + rng.range_u32(0, 3)
                } else {
                    0
                } as u8,
                node_shape: rng.range_u32(0, 4) as u8,
                speed: clamp_u8(80 + rng.range_u32(0, 120) as i32),
                curl: rng.range_u32(0, 256) as u8,
                phase: rng.range_u32(0, 256) as u8,
                hue: rng.range_u32(0, 256) as u8,
            });
        }

        // Fins / wireframe wings.
        if rng.range_u32(0, 100) < 45 {
            let fcount = 1 + rng.range_u32(0, 2);
            for _ in 0..fcount {
                let kind = if rng.range_u32(0, 2) == 0 { 8 } else { 10 };
                let limit = (n / 3).max(1) as u32;
                appendages.push(AppendageGene {
                    kind,
                    segment: rng.range_u32(0, limit) as u8,
                    side: 2,
                    joints: 2,
                    length: clamp_u8(80 + rng.range_u32(0, 140) as i32),
                    taper: rng.range_u32(0, 256) as u8,
                    branch: rng.range_u32(0, 3) as u8,
                    node_shape: rng.range_u32(0, 4) as u8,
                    speed: clamp_u8(100 + rng.range_u32(0, 100) as i32),
                    curl: rng.range_u32(0, 256) as u8,
                    phase: rng.range_u32(0, 256) as u8,
                    hue: rng.range_u32(0, 256) as u8,
                });
            }
        }

        let pattern = rng.range_u32(0, PATTERNS as u32) as u8;
        let pattern_freq = (2 + rng.range_u32(0, 5)) as u8;

        let mut m = Morphology {
            segments,
            appendages,
            pattern,
            pattern_freq,
        };
        m.validate();
        m
    }

    /// Clamp every gene into its legal range and enforce complexity budgets.
    pub fn validate(&mut self) {
        if self.segments.is_empty() {
            self.segments.push(default_segment());
        }
        while self.segments.len() < MIN_SEGMENTS {
            let last = *self.segments.last().unwrap();
            self.segments.push(last);
        }
        self.segments.truncate(MAX_SEGMENTS);
        for s in &mut self.segments {
            s.clamp_codes();
        }
        let n = self.segments.len();
        self.appendages.truncate(MAX_APPENDAGES);
        for a in &mut self.appendages {
            a.clamp_codes(n);
        }
        let mut physical = 0usize;
        let mut keep = 0usize;
        for a in &self.appendages {
            if physical + a.physical_count() > MAX_PHYSICAL_APPENDAGES {
                break;
            }
            physical += a.physical_count();
            keep += 1;
        }
        self.appendages.truncate(keep);
        self.pattern %= PATTERNS;
        self.pattern_freq = self.pattern_freq.clamp(2, 6);
    }

    /// A compact hash of the visible silhouette (shapes, size buckets, appendage kinds).
    pub fn silhouette_signature(&self) -> u64 {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        let mut feed = |b: u8| {
            h = SplitMix64::mix_u64(h ^ (b as u64 + 1));
        };
        feed(self.segments.len() as u8);
        for s in &self.segments {
            feed(s.outer);
            feed(s.width / 32);
            feed(s.length / 32);
        }
        for a in &self.appendages {
            feed(a.kind);
            feed(a.side);
            feed(a.joints);
            feed(a.length / 48);
        }
        h
    }
}

fn default_segment() -> SegmentGene {
    SegmentGene {
        length: 128,
        width: 128,
        outer: 0,
        inner: 0,
        layers: 1,
        partition: 0,
        organelle: 0,
        ornament: 0,
        sensory: 0,
        transparency: 128,
        hue: 128,
        angle: 128,
        flex: 128,
        osc_amp: 64,
        osc_phase: 0,
        attach: 128,
        density: 0,
        membrane: 0,
    }
}

fn taper_percent(profile: u32, i: i32, n: i32) -> i32 {
    let denom = (n - 1).max(1);
    match profile {
        0 => 100 - i * 50 / n.max(1),
        1 => {
            let tri = 100 - (200 * i / denom - 100).abs();
            55 + tri * 45 / 100
        }
        2 => {
            if i % 2 == 0 {
                114
            } else {
                72
            }
        }
        3 => {
            let tri = 100 - (200 * i / denom - 100).abs();
            70 + tri * 40 / 100
        }
        4 => {
            if i == 0 {
                132
            } else {
                86 - 30 * i / n.max(1)
            }
        }
        _ => 96,
    }
}

fn region_template(
    rng: &mut SplitMix64,
    region: usize,
    elong: i32,
    armor: i32,
    richness: i32,
) -> SegmentGene {
    let outer = if elong > 150 {
        OUTER_NARROW[rng.range_u32(0, 4) as usize]
    } else if armor > 150 {
        OUTER_ARMORED[rng.range_u32(0, 4) as usize]
    } else {
        rng.range_u32(0, OUTER_SHAPES as u32) as u8
    };
    let inner = rng.range_u32(0, INNER_STYLES as u32) as u8;
    let layers = (1 + rng.range_u32(0, 2 + (richness / 128) as u32)) as u8;
    let partition = rng.range_u32(0, PARTITIONS as u32) as u8;
    let organelle = if richness > 60 {
        rng.range_u32(0, ORGANELLES as u32) as u8
    } else {
        0
    };
    let ornament = if rng.range_u32(0, 100) < 50 {
        1 + rng.range_u32(0, (ORNAMENTS - 1) as u32) as u8
    } else {
        0
    };
    let sensory = if region == 0 {
        if rng.range_u32(0, 3) < 2 {
            1 + rng.range_u32(0, (SENSORS - 1) as u32) as u8
        } else {
            0
        }
    } else if rng.range_u32(0, 100) < 12 {
        1 + rng.range_u32(0, (SENSORS - 1) as u32) as u8
    } else {
        0
    };
    let transparency = (40 + rng.range_u32(0, 160)) as u8;
    let hue = rng.range_u32(0, 256) as u8;
    let width = if elong > 150 {
        clamp_u8(40 + rng.range_u32(0, 50) as i32)
    } else if armor > 150 {
        clamp_u8(140 + rng.range_u32(0, 90) as i32)
    } else {
        clamp_u8(80 + rng.range_u32(0, 90) as i32)
    };
    let length = clamp_u8(60 + rng.range_u32(0, 100) as i32 + elong * 60 / 255);
    let angle = if elong > 150 || armor > 150 {
        (122 + rng.range_u32(0, 13)) as u8
    } else {
        (96 + rng.range_u32(0, 65)) as u8
    };
    let flex = rng.range_u32(0, 256) as u8;
    let osc_amp = rng.range_u32(0, 256) as u8;
    let osc_phase = rng.range_u32(0, 256) as u8;
    let attach = (60 + rng.range_u32(0, 136)) as u8;
    let density = rng.range_u32(0, 4) as u8;
    let membrane = rng.range_u32(0, 4) as u8;
    SegmentGene {
        length,
        width,
        outer,
        inner,
        layers,
        partition,
        organelle,
        ornament,
        sensory,
        transparency,
        hue,
        angle,
        flex,
        osc_amp,
        osc_phase,
        attach,
        density,
        membrane,
    }
}

/// Resolved pigment of segment `i` (pattern + local hue shift).
pub fn segment_color(morph: &Morphology, palette: &ColorPalette, i: usize) -> [f32; 3] {
    let n = morph.segments.len().max(1);
    let freq = morph.pattern_freq.max(2) as usize;
    let p = palette;
    let base = match morph.pattern % PATTERNS {
        0 => p.primary,
        1 => {
            let t = i as f32 / (n.saturating_sub(1).max(1)) as f32;
            [
                p.primary[0] + (p.secondary[0] - p.primary[0]) * t,
                p.primary[1] + (p.secondary[1] - p.primary[1]) * t,
                p.primary[2] + (p.secondary[2] - p.primary[2]) * t,
            ]
        }
        2 => {
            if (i / (freq / 2).max(1)).is_multiple_of(2) {
                p.primary
            } else {
                p.secondary
            }
        }
        3 => {
            if (i / 2).is_multiple_of(2) {
                p.primary
            } else {
                p.secondary
            }
        }
        4 => {
            if i.is_multiple_of(freq) {
                p.accent
            } else {
                p.primary
            }
        }
        _ => {
            if i < n / 3 {
                p.primary
            } else if i > (2 * n) / 3 {
                p.accent
            } else {
                p.secondary
            }
        }
    };
    let shift = morph
        .segments
        .get(i)
        .map(|s| s.hue_degrees())
        .unwrap_or(0.0);
    hue_rotate(base, shift)
}

pub fn hue_rotate(rgb: [f32; 3], degrees: f32) -> [f32; 3] {
    if degrees.abs() < 0.01 {
        return rgb;
    }
    let (h, s, v) = rgb_to_hsv(rgb);
    crate::genome::hsv_to_rgb((h + degrees).rem_euclid(360.0), s, v)
}

pub fn rgb_to_hsv(rgb: [f32; 3]) -> (f32, f32, f32) {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

/// Segment-level appearance bounds used by diversity tests and complexity budgeting.
pub fn complexity_cost(morph: &Morphology) -> u32 {
    let mut c = 0u32;
    for s in &morph.segments {
        c += 4 + s.layers as u32 * 3 + (s.partition > 0) as u32 * 3 + (s.organelle > 0) as u32 * 2;
    }
    for a in &morph.appendages {
        c += (a.joints as u32 + a.branch as u32 * 3) * a.physical_count() as u32;
    }
    c
}

pub fn anatomy_sync(morph: &Morphology, anatomy: &mut AnatomyGenes) {
    anatomy.segment_count = morph.segments.len() as u8;
    anatomy.limb_pairs = morph.count_class(AppendageClass::Limb).div_ceil(2).min(8) as u8;
    anatomy.tendril_count = morph.count_class(AppendageClass::Chain).min(10) as u8;
}

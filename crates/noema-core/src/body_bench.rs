//! Native sequential microbenchmark of NOEMA's anatomy and motor kernels.
//! Inputs, initialization, warmup and post-run verification are not timed.
use crate::{
    microfauna::Form, morph::MAX_PHYSICAL_APPENDAGES, motor_pulse::MotorPulse, nerve::ChamberNerve,
    BodyRig, Genome, SplitMix64, Vec2,
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

const DT: f32 = 1.0 / 60.0;
const GROWTH: f32 = 1.14;
const MAX_WORK: usize = 2_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BodyBenchConfig {
    pub seed: u64,
    pub populations: Vec<u8>,
    pub steps: u16,
    pub warmup_steps: u16,
    pub repetitions: u8,
}

impl Default for BodyBenchConfig {
    fn default() -> Self {
        Self {
            seed: 0x4e4f_454d_4101,
            populations: vec![1, 8, 32],
            steps: 300,
            warmup_steps: 90,
            repetitions: 9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kernel {
    /// Established IK, Verlet, constraints, and trail updates.
    SolvedAnatomy,
    /// Fixed morphology graph, synthetic impulses, chamber propagation,
    /// fixed central input and rhythmic motor-rate update; no rig solve.
    ChamberNerveAndMotor,
    /// Solved anatomy and nerve/motor with actual footfall feedback.
    CoupledBody,
}

impl Kernel {
    const ALL: [Self; 3] = [
        Self::SolvedAnatomy,
        Self::ChamberNerveAndMotor,
        Self::CoupledBody,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Witness {
    pub checksum: StringHash,
    pub nodes: usize,
    pub limbs: usize,
    pub tendril_points: usize,
    pub footfalls: u32,
    pub injected_contact_impulses: u32,
    pub synthetic_impulses: u32,
    pub final_nerve_peak_ppm: u32,
    pub min_motor_gain_ppm: u32,
    pub max_motor_gain_ppm: u32,
    pub unchanged_scratch_capacity: bool,
}

// Hex serialization avoids accidentally rounding the fingerprint in JSON consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StringHash(u64);

impl Serialize for StringHash {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:016x}", self.0))
    }
}

#[derive(Debug, Serialize)]
pub struct Timing {
    pub kernel: Kernel,
    pub min_trial_ns: u64,
    pub median_trial_ns: u64,
    pub p95_trial_ns: u64,
    pub median_ns_per_world_step: f64,
    pub p95_ns_per_world_step: f64,
    pub median_world_steps_per_second: f64,
    pub witness: Witness,
}

#[derive(Debug, Serialize)]
pub struct Population {
    pub creatures: u8,
    pub kernels: Vec<Timing>,
}

#[derive(Debug, Serialize)]
pub struct BodyBenchReport {
    pub schema: &'static str,
    pub config: BodyBenchConfig,
    pub results: Vec<Population>,
    pub limitations: &'static str,
}

#[derive(Clone, Copy)]
struct Drive {
    velocity: Vec2,
    speed: f32,
    central: f32,
    motif: Option<[u16; 2]>,
    synthetic_contact: bool,
}

impl Drive {
    fn at(frame: usize) -> Self {
        let t = frame as f32 * 0.055;
        let velocity = Vec2::new(76.0 + (t * 0.81).sin() * 14.0, (t * 0.32).cos() * 21.0);
        Self {
            velocity,
            speed: velocity.length(),
            central: 0.25 + (t * 0.63).sin() * 0.22,
            motif: match frame % 150 {
                0 => Some([80, 80]),
                75 => Some([175, 175]),
                _ => None,
            },
            synthetic_contact: frame % 9 == 2,
        }
    }
}

struct Founder {
    genome: Genome,
    spawn: Vec2,
    phase: f32,
    sensitivity: f32,
    airborne_marker: bool,
}

fn population(count: usize, seed: u64) -> Vec<Founder> {
    let mut rng = SplitMix64::new(seed);
    (0..count)
        .map(|i| {
            // Four authored families followed by legacy seeded founders.
            // A larger population retains the smaller population's prefix.
            let form = match i % 6 {
                0 => Some(Form::Ant),
                1 => Some(Form::Centipede),
                2 => Some(Form::Moth),
                3 => Some(Form::Dragonfly),
                _ => None,
            };
            let seed = rng.next_u64();
            let genome = form.map_or_else(|| Genome::from_seed(seed), |f| f.generate(seed));
            let sensitivity = genome
                .morph
                .appendages
                .first()
                .map_or(0.54, |a| 0.45 + 0.55 * f32::from(a.speed) / 255.0);
            Founder {
                genome,
                sensitivity,
                spawn: Vec2::new((i % 8) as f32 * 26.0, (i / 8) as f32 * 29.0),
                phase: rng.range_f32(0.0, std::f32::consts::TAU),
                airborne_marker: form.is_some_and(Form::airborne),
            }
        })
        .collect()
}

struct State<'a> {
    founder: &'a Founder,
    rig: BodyRig,
    nerve: ChamberNerve,
    motor: MotorPulse,
    contacts: Vec<usize>,
    capacity: usize,
    phase: f32,
    stride_min: f32,
    stride_max: f32,
    footfalls: u32,
    contact_impulses: u32,
    synthetic_impulses: u32,
    invalid_contact: bool,
}

impl<'a> State<'a> {
    fn new(founder: &'a Founder) -> Self {
        let mut rig = BodyRig::from_genome(&founder.genome, founder.spawn, GROWTH);
        rig.enable_development(&founder.genome);
        let contacts = Vec::with_capacity(MAX_PHYSICAL_APPENDAGES.max(rig.limbs.len()));
        Self {
            founder,
            rig,
            nerve: ChamberNerve::default(),
            motor: MotorPulse::default(),
            capacity: contacts.capacity(),
            contacts,
            phase: founder.phase,
            stride_min: 1.,
            stride_max: 1.,
            footfalls: 0,
            contact_impulses: 0,
            synthetic_impulses: 0,
            invalid_contact: false,
        }
    }

    fn clear_observations(&mut self) {
        self.stride_min = 1.0;
        self.stride_max = 1.0;
        self.footfalls = 0;
        self.contact_impulses = 0;
        self.synthetic_impulses = 0;
        self.invalid_contact = false;
    }

    fn update(&mut self, drive: Drive, which: Kernel) {
        if which != Kernel::SolvedAnatomy {
            if let Some(gaps) = drive.motif {
                self.motor.hear(gaps, 0.8);
            }
            if which == Kernel::ChamberNerveAndMotor && drive.synthetic_contact {
                // Distal production chamber, not an invented footfall.
                self.nerve
                    .impulse(self.rig.nodes.len().saturating_sub(1), 0.67);
                self.synthetic_impulses += 1;
            }
            self.nerve
                .advance(DT, self.rig.nodes.len(), &self.rig.links, drive.central);
            let rhythm = self
                .motor
                .step(DT, drive.speed, self.founder.sensitivity, true);
            self.stride_min = self.stride_min.min(rhythm);
            self.stride_max = self.stride_max.max(rhythm);
            self.rig.set_motor_gain(self.nerve.motor_gain() * rhythm);
        }

        self.phase += DT * 3.3 * self.founder.genome.speed_mul * self.rig.gait_gain();
        if which == Kernel::ChamberNerveAndMotor {
            return;
        }
        self.rig.update_kinematics_into(
            &self.founder.genome,
            DT,
            self.phase,
            drive.velocity,
            GROWTH,
            &mut self.contacts,
        );
        self.footfalls += self.contacts.len() as u32;
        for &index in &self.contacts {
            let Some(limb) = self.rig.limbs.get(index) else {
                self.invalid_contact = true;
                continue;
            };
            if which == Kernel::CoupledBody {
                let reach = (limb.rest_reach / 130.0).clamp(0., 1.);
                self.nerve.impulse(limb.node_idx, 0.42 + reach * 0.27);
                self.contact_impulses += 1;
            }
        }
    }
}

fn witness(population: &[State<'_>]) -> Result<Witness, &'static str> {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |value: f32| {
        if !value.is_finite() || value.abs() > 10_000_000.0 {
            return Err("nonfinite or out-of-range state escaped the body kernel");
        }
        hash = (hash ^ u64::from(value.to_bits())).wrapping_mul(0x0100_0000_01b3);
        Ok(())
    };
    let mut total = Witness {
        checksum: StringHash(0),
        nodes: 0,
        limbs: 0,
        tendril_points: 0,
        footfalls: 0,
        injected_contact_impulses: 0,
        synthetic_impulses: 0,
        final_nerve_peak_ppm: 0,
        min_motor_gain_ppm: 1_000_000,
        max_motor_gain_ppm: 1_000_000,
        unchanged_scratch_capacity: true,
    };
    for state in population {
        if state.invalid_contact || (state.founder.airborne_marker && state.footfalls != 0) {
            return Err("unexpected contact from anatomy kernel");
        }
        add(state.phase)?;
        add(state.rig.gait_gain())?;
        for (i, node) in state.rig.nodes.iter().enumerate() {
            let nerve = state.nerve.level(i);
            if !(0.0..=1.0).contains(&nerve) {
                return Err("chamber activation escaped its bounded range");
            }
            for value in [
                node.pos.x, node.pos.y, node.vel.x, node.vel.y, node.angle, nerve,
            ] {
                add(value)?;
            }
            total.final_nerve_peak_ppm =
                total.final_nerve_peak_ppm.max((nerve * 1e6).round() as u32);
        }
        for limb in &state.rig.limbs {
            for joint in [limb.hip_pos, limb.knee_pos, limb.ankle_pos, limb.foot_pos] {
                add(joint.x)?;
                add(joint.y)?;
            }
        }
        for chain in &state.rig.tendrils {
            for node in &chain.nodes {
                add(node.pos.x)?;
                add(node.pos.y)?;
                total.tendril_points += 1;
            }
        }
        if !(0.9349..=1.0).contains(&state.stride_min)
            || !(1.0..=1.0651).contains(&state.stride_max)
        {
            return Err("motor correction exceeded the expected rhythm bounds");
        }
        add(state.stride_min)?;
        add(state.stride_max)?;
        total.min_motor_gain_ppm = total
            .min_motor_gain_ppm
            .min((state.stride_min * 1e6).round() as u32);
        total.max_motor_gain_ppm = total
            .max_motor_gain_ppm
            .max((state.stride_max * 1e6).round() as u32);
        total.unchanged_scratch_capacity &= state.capacity == state.contacts.capacity();
        total.nodes += state.rig.nodes.len();
        total.limbs += state.rig.limbs.len();
        total.footfalls += state.footfalls;
        total.injected_contact_impulses += state.contact_impulses;
        total.synthetic_impulses += state.synthetic_impulses;
    }
    total.checksum = StringHash(hash);
    if !total.unchanged_scratch_capacity {
        return Err("footfall scratch storage unexpectedly reallocated");
    }
    Ok(total)
}

fn sample(
    founders: &[Founder],
    drives: &[Drive],
    warmup: usize,
    which: Kernel,
) -> Result<(u64, Witness), &'static str> {
    let mut specimens: Vec<_> = founders.iter().map(State::new).collect();
    let play = |specimens: &mut [State<'_>], drives: &[Drive]| {
        for &input in drives {
            for state in &mut *specimens {
                state.update(input, which);
            }
        }
    };
    play(&mut specimens, &drives[..warmup]);
    specimens.iter_mut().for_each(State::clear_observations);
    let start = Instant::now();
    play(&mut specimens, &drives[warmup..]);
    std::hint::black_box(&specimens);
    let elapsed = u64::try_from(start.elapsed().as_nanos()).map_err(|_| "timer overflow")?;
    let result = witness(&specimens)?;
    let relevant = match which {
        Kernel::SolvedAnatomy => {
            result.synthetic_impulses == 0
                && result.injected_contact_impulses == 0
                && result.final_nerve_peak_ppm == 0
        }
        Kernel::ChamberNerveAndMotor => {
            result.footfalls == 0 && result.injected_contact_impulses == 0
        }
        Kernel::CoupledBody => {
            result.synthetic_impulses == 0 && result.injected_contact_impulses == result.footfalls
        }
    };
    if !relevant {
        return Err("body benchmark lane mixed an excluded subsystem");
    }
    Ok((elapsed, result))
}

pub fn run(config: BodyBenchConfig) -> Result<BodyBenchReport, &'static str> {
    let (steps, warmup) = (usize::from(config.steps), usize::from(config.warmup_steps));
    if config.populations.is_empty()
        || config.populations.len() > 8
        || config.populations.iter().any(|n| !(1..=64).contains(n))
        || config.populations.windows(2).any(|w| w[0] >= w[1])
        || !(30..=1_200).contains(&steps)
        || !(1..=240).contains(&warmup)
        || !(3..=21).contains(&config.repetitions)
    {
        return Err("body bench requires 1–8 increasing populations (1..=64), 30..=1200 steps, 1..=240 warmup steps and 3..=21 repetitions");
    }
    if config
        .populations
        .iter()
        .map(|&n| usize::from(n))
        .sum::<usize>()
        * (steps + warmup)
        * usize::from(config.repetitions)
        * Kernel::ALL.len()
        > MAX_WORK
    {
        return Err("body benchmark exceeds two million creature-step-lane combinations");
    }

    let drives: Vec<_> = (0..steps + warmup).map(Drive::at).collect();
    let mut results = Vec::with_capacity(config.populations.len());
    for &creatures in &config.populations {
        let founders = population(usize::from(creatures), config.seed);
        let mut kernels = Vec::with_capacity(Kernel::ALL.len());
        for kernel in Kernel::ALL {
            let (first_sample, checksum) = sample(&founders, &drives, warmup, kernel)?;
            let mut times = Vec::with_capacity(usize::from(config.repetitions));
            times.push(first_sample);
            for _ in 1..config.repetitions {
                let (elapsed, current) = sample(&founders, &drives, warmup, kernel)?;
                if current != checksum {
                    return Err(
                        "repeated body kernel run disagrees with its deterministic witness",
                    );
                }
                times.push(elapsed);
            }
            times.sort_unstable();
            let n = times.len();
            let a = times[(n - 1) / 2];
            let median = a + (times[n / 2] - a) / 2;
            let p95 = times[(95 * n).div_ceil(100) - 1];
            kernels.push(Timing {
                kernel,
                min_trial_ns: times[0],
                median_trial_ns: median,
                p95_trial_ns: p95,
                median_ns_per_world_step: median as f64 / steps as f64,
                p95_ns_per_world_step: p95 as f64 / steps as f64,
                median_world_steps_per_second: steps as f64 * 1e9 / median.max(1) as f64,
                witness: checksum,
            });
        }
        results.push(Population { creatures, kernels });
    }
    Ok(BodyBenchReport {
        schema: "noema.body-bench.v1",
        config, results,
        limitations: "Sequential native wall time of named simulation kernels only (not hardware CPU-time counters). Predefined inputs; initialized geometry and warmup excluded. Includes small observation bookkeeping. Anatomy and coupled lanes can solve different poses, so do not subtract their timings to infer the isolated nerve cost. No GPU, render, live desktop frame rate, audio or networking. Timings are host/build-specific; fingerprints assume the same executable and floating-point environment.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_lanes_verify_work_and_emit_ordered_positive_timing() {
        let config = BodyBenchConfig {
            populations: vec![1, 8],
            steps: 150,
            warmup_steps: 30,
            repetitions: 3,
            ..BodyBenchConfig::default()
        };
        let report = run(config.clone()).unwrap();
        let replay = run(config).unwrap();
        for (p, q) in report.results.iter().zip(&replay.results) {
            assert_eq!(p.kernels.len(), 3);
            for (lane, other) in p.kernels.iter().zip(&q.kernels) {
                assert_eq!(lane.witness, other.witness);
                assert!(
                    lane.min_trial_ns > 0
                        && lane.min_trial_ns <= lane.median_trial_ns
                        && lane.median_trial_ns <= lane.p95_trial_ns
                );
                assert!(lane.witness.unchanged_scratch_capacity && lane.witness.nodes > 0);
            }
            assert!(p.kernels[0].witness.footfalls > 0);
            assert!(
                p.kernels[1].witness.synthetic_impulses > 0
                    && p.kernels[1].witness.final_nerve_peak_ppm > 0
            );
            assert!(p.kernels[2].witness.injected_contact_impulses > 0);
            assert_ne!(p.kernels[2].witness.checksum, p.kernels[0].witness.checksum);
            assert_ne!(p.kernels[2].witness.min_motor_gain_ppm, 1_000_000);
        }
        assert!(serde_json::to_string(&report)
            .unwrap()
            .contains("noema.body-bench.v1"));
    }

    #[test]
    fn budgets_reject_bad_sizes_and_unknown_config() {
        assert!(run(BodyBenchConfig {
            populations: vec![8, 8],
            ..BodyBenchConfig::default()
        })
        .is_err());
        assert!(run(BodyBenchConfig {
            steps: 0,
            ..BodyBenchConfig::default()
        })
        .is_err());
        assert!(run(BodyBenchConfig {
            steps: 1_200,
            warmup_steps: 240,
            repetitions: 21,
            populations: (57..=64).collect(),
            ..BodyBenchConfig::default()
        })
        .is_err());
        assert!(serde_json::from_str::<BodyBenchConfig>(r#"{"typo":3}"#).is_err());
    }
}

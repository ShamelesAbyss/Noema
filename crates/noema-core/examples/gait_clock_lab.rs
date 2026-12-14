//! Renderer-free comparison of rig integration under the same frame-time tape.
//! This only exercises BodyRig; it does not change or model the desktop loop,
//! cognition, audio scheduling, user input, or display frame presentation.
use noema_core::{microfauna::Form, BodyRig, Genome, Vec2};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

const LEGACY_LIMIT: f64 = 0.033;
const MAX_REPLAY_DT: f64 = 0.25;
const MAX_TAPE_LEN: usize = 4096;
const MAX_TAPE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy)]
enum Clock {
    Legacy,
    Bounded,
    Reference,
}

impl Clock {
    fn budget(self, elapsed: f64) -> (f64, u32) {
        match self {
            Self::Legacy => (elapsed.min(LEGACY_LIMIT), 1),
            Self::Bounded if elapsed <= LEGACY_LIMIT => (elapsed, 1),
            Self::Bounded => {
                let accepted = elapsed.min(4.0 / 60.0);
                (accepted, ((accepted * 60.0).ceil() as u32).clamp(1, 4))
            }
            Self::Reference => (elapsed, (elapsed * 120.0).ceil() as u32),
        }
    }
}

#[derive(Default, Serialize)]
struct Metrics {
    simulated_s: f64,
    max_steps_per_frame: u32,
    contacts: usize,
    peak_hip_relative_foot_delta_px: f32,
    mean_head_error_px: f64,
    mean_body_relative_node_error_px: f64,
    max_head_error_px: f32,
}

struct Replay {
    clock: Clock,
    rig: BodyRig,
    metrics: Metrics,
    landed: Vec<usize>,
    previous_feet: Vec<Vec2>,
}

impl Replay {
    fn new(clock: Clock, initial: BodyRig) -> Self {
        let previous_feet = initial
            .limbs
            .iter()
            .map(|l| l.foot_pos - l.hip_pos)
            .collect();
        Self {
            clock,
            landed: Vec::with_capacity(initial.limbs.len()),
            rig: initial,
            metrics: Metrics::default(),
            previous_feet,
        }
    }

    fn advance(&mut self, genome: &Genome, elapsed: f64) {
        let (accepted, steps) = self.clock.budget(elapsed);
        self.metrics.max_steps_per_frame = self.metrics.max_steps_per_frame.max(steps);
        let dt = accepted / f64::from(steps);
        for _ in 0..steps {
            let t = (self.metrics.simulated_s + dt * 0.5) as f32;
            let vel = Vec2::new(48.0 + (t * 0.6).sin() * 16.0, (t * 0.85).cos() * 28.0);
            self.rig
                .update_kinematics_into(genome, dt as f32, t * 3.3, vel, 1.0, &mut self.landed);
            self.metrics.contacts += self.landed.len();
            self.metrics.simulated_s += dt;
        }
        for (limb, previous) in self.rig.limbs.iter().zip(&mut self.previous_feet) {
            let current = limb.foot_pos - limb.hip_pos;
            self.metrics.peak_hip_relative_foot_delta_px = self
                .metrics
                .peak_hip_relative_foot_delta_px
                .max(current.distance(*previous));
            *previous = current;
            assert!(current.is_finite(), "nonfinite limb in rig replay");
        }
        assert!(self.rig.nodes.iter().all(|node| node.pos.is_finite()));
        assert!(self
            .rig
            .tendrils
            .iter()
            .all(|chain| chain.nodes.iter().all(|node| node.pos.is_finite())));
    }

    fn compare(&mut self, reference: &BodyRig, samples: usize) {
        let h = self.rig.head_pos();
        let r = reference.head_pos();
        let error = h.distance(r);
        self.metrics.max_head_error_px = self.metrics.max_head_error_px.max(error);
        self.metrics.mean_head_error_px += f64::from(error) / samples as f64;
        let node_error = self
            .rig
            .nodes
            .iter()
            .zip(&reference.nodes)
            .map(|(a, b)| f64::from((a.pos - h).distance(b.pos - r)))
            .sum::<f64>();
        self.metrics.mean_body_relative_node_error_px +=
            node_error / (samples * self.rig.nodes.len().max(1)) as f64;
    }
}

fn read_tape(path: &Path) -> Result<Vec<f64>, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_TAPE_BYTES {
        return Err("Expected a bounded presentation-study JSON file".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_TAPE_BYTES {
        return Err("Tape grew beyond size limit".into());
    }
    let d: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    decode_tape(&d)
}

fn decode_tape(d: &Value) -> Result<Vec<f64>, String> {
    if d["schema"].as_str() != Some("noema.aetherium.presentation-study.v2") {
        return Err("Expected presentation study v2".into());
    }
    let frames = d["frames"]
        .as_array()
        .filter(|f| (1..=MAX_TAPE_LEN).contains(&f.len()))
        .ok_or("Invalid tape length")?;
    frames
        .iter()
        .map(|f| {
            if f["checkpoint"].as_bool() != Some(false) || f["save_ms"].as_f64() != Some(0.) {
                return Err("Expected an autosave-free frame".into());
            }
            f["input_frame_ms"]
                .as_f64()
                .map(|ms| ms / 1000.)
                .filter(|dt| dt.is_finite() && *dt > 0. && *dt <= MAX_REPLAY_DT)
                .ok_or_else(|| "Invalid frame duration".into())
        })
        .collect()
}

fn run_tape(frames: &[f64], tape: &str) {
    let mut genomes: Vec<_> = Form::PRISM
        .into_iter()
        .enumerate()
        .map(|(i, f)| (f.label().to_owned(), f.generate(0xA37E_4A00 + i as u64)))
        .collect();
    genomes.extend([7, 71, 1111].map(|i| (format!("Catalog-{i}"), Genome::from_founding_id(i))));
    let mut results = Vec::with_capacity(genomes.len());
    for (name, genome) in &genomes {
        let initial = BodyRig::from_genome(genome, Vec2::new(0., 0.), 1.0);
        let mut legacy = Replay::new(Clock::Legacy, initial.clone());
        let mut bounded = Replay::new(Clock::Bounded, initial.clone());
        let mut reference = Replay::new(Clock::Reference, initial);
        for dt in frames {
            for replay in [&mut reference, &mut legacy, &mut bounded] {
                replay.advance(genome, *dt);
            }
            legacy.compare(&reference.rig, frames.len());
            bounded.compare(&reference.rig, frames.len());
        }
        results.push(serde_json::json!({"form":name,"legacy":legacy.metrics,"bounded":bounded.metrics,"reference":reference.metrics}));
    }
    println!(
        "{}",
        serde_json::json!({
            "schema":"noema.gait-clock-replay.v1","tape":tape,"frames":frames.len(),
            "elapsed_s":frames.iter().sum::<f64>(),"specimens":results,
        })
    );
}

fn main() -> Result<(), String> {
    if let Some(path) = std::env::args_os().nth(1) {
        run_tape(&read_tape(Path::new(&path))?, "measured");
    } else {
        run_tape(&[1. / 60.; 432], "steady-60-hz");
        run_tape(
            &[0.045, 0.048, 0.051, 0.037, 0.045, 0.046].repeat(72),
            "irregular-host-like",
        );
        let mut interrupted = vec![1. / 60.; 432];
        interrupted[108] = 0.20;
        interrupted[216] = 0.10;
        run_tape(&interrupted, "pause-control");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_budget_keeps_normal_updates_and_cannot_accumulate_a_backlog() {
        for dt in [1. / 144., 1. / 60., 0.033] {
            assert_eq!(Clock::Legacy.budget(dt), Clock::Bounded.budget(dt));
        }
        for dt in [0.033_001, 0.045, 0.057, 0.20] {
            let (accepted, steps) = Clock::Bounded.budget(dt);
            assert!(steps <= 4 && accepted <= dt && accepted / f64::from(steps) <= 1. / 60.);
        }
    }
    #[test]
    fn only_bounded_unsaved_frames_can_be_replayed() {
        let tape = |ms, save| {
            serde_json::json!({
                "schema":"noema.aetherium.presentation-study.v2",
                "frames":[{"input_frame_ms":ms,"save_ms":0,"checkpoint":save}]
            })
        };
        assert_eq!(decode_tape(&tape(45., false)).unwrap(), vec![0.045]);
        assert!(decode_tape(&tape(45., true)).is_err());
        assert!(decode_tape(&tape(0., false)).is_err());
        assert!(decode_tape(&tape(251., false)).is_err());
    }
}

//! Opt-in live-loop timing for an isolated, synthetic Aetherium fixture.
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

const WARMUP: u32 = 24;
const SAMPLES: u32 = 432;
pub(crate) const MAX_FIXTURE_POPULATION: usize = 8;
const CHECKPOINT_STRIDE: u32 = 24;

pub(crate) struct Study {
    output: PathBuf,
    frame: u32,
    background_world: bool,
    rows: Vec<Sample>,
    prior: Option<(Instant, Sample)>,
}

#[derive(Serialize)]
struct Sample {
    index: u32,
    input_frame_ms: f64,
    creature_dt_discarded_ms: f64,
    creature_dt_budget_ms: f64,
    sample_heads: [[f32; 2]; MAX_FIXTURE_POPULATION],
    before_save_ms: f64,
    save_ms: f64,
    after_save_to_submit_ms: f64,
    submit_ms: f64,
    wall_to_next_update_ms: f64,
    checkpoint: bool,
    preferences_policy: Option<&'static str>,
    preferences_written: Option<bool>,
    preferences_ms: Option<f64>,
    world_checkpoint_ms: Option<f64>,
    companion_snapshot_ms: Option<f64>,
    collection_checkpoint_ms: Option<f64>,
    environment_submit_ms: f64,
    creatures_submit_ms: f64,
}

pub(crate) struct Frame {
    started: Instant,
    index: u32,
    render_at: Option<Instant>,
    creatures_at: Option<Instant>,
    row: Sample,
}
impl Frame {
    pub(crate) fn mark_before_save(&mut self) {
        self.row.before_save_ms = self.started.elapsed().as_secs_f64() * 1000.;
    }
    pub(crate) fn mark_before_render(&mut self) {
        let now = Instant::now();
        let at = now.duration_since(self.started).as_secs_f64() * 1000.;
        self.render_at = Some(now);
        self.row.save_ms = if self.row.checkpoint {
            at - self.row.before_save_ms
        } else {
            0.
        };
    }
    pub(crate) fn mark_before_creatures(&mut self) {
        let now = Instant::now();
        self.creatures_at = Some(now);
        if let Some(start) = self.render_at {
            self.row.environment_submit_ms = now.duration_since(start).as_secs_f64() * 1000.;
        }
    }
    pub(crate) fn mark_after_creatures(&mut self) {
        if let Some(start) = self.creatures_at {
            self.row.creatures_submit_ms = start.elapsed().as_secs_f64() * 1000.;
        }
    }
    pub(crate) fn record_world_checkpoint(&mut self, elapsed: f64) {
        self.row.world_checkpoint_ms = Some(elapsed);
    }
    pub(crate) fn record_collection_checkpoint(&mut self, snapshot: f64, durable_write: f64) {
        self.row.companion_snapshot_ms = Some(snapshot);
        self.row.collection_checkpoint_ms = Some(durable_write);
    }
    pub(crate) fn heads(&mut self) -> &mut [[f32; 2]; MAX_FIXTURE_POPULATION] {
        &mut self.row.sample_heads
    }
    pub(crate) fn checkpoint(&self) -> bool {
        self.row.checkpoint
    }
    pub(crate) fn force_identical_settings(&self) -> bool {
        self.row.preferences_policy == Some("legacy")
    }
    pub(crate) fn record_preferences(&mut self, written: bool, time_ms: f64) {
        self.row.preferences_written = Some(written);
        self.row.preferences_ms = Some(time_ms);
    }
}

fn selected_checkpoint(frame: u32) -> bool {
    frame > WARMUP
        && frame <= WARMUP + SAMPLES
        && (frame - WARMUP).is_multiple_of(CHECKPOINT_STRIDE)
}

fn preferences_policy(frame: u32) -> Option<&'static str> {
    if !selected_checkpoint(frame) {
        return None;
    }
    let checkpoint = (frame - WARMUP) / CHECKPOINT_STRIDE;
    Some(match checkpoint {
        1 | 2 => "warmup",
        n if matches!((n - 3) % 4, 0 | 3) => "legacy",
        _ => "skip-identical",
    })
}

impl Study {
    pub(crate) fn new(output: PathBuf, background_world: bool) -> Self {
        Self {
            output,
            background_world,
            frame: 0,
            rows: Vec::with_capacity(SAMPLES as usize),
            prior: None,
        }
    }
    /// Attribute frame-to-frame wall pacing to the previous frame's work.
    pub(crate) fn begin(&mut self, measured_dt: f32) -> Option<Frame> {
        let now = Instant::now();
        if let Some((started, mut sample)) = self.prior.take() {
            sample.wall_to_next_update_ms = now.duration_since(started).as_secs_f64() * 1000.;
            self.rows.push(sample);
        }
        self.frame += 1;
        if self.rows.len() == SAMPLES as usize {
            return None;
        }
        let dt = f64::from(measured_dt);
        let safe_dt = dt.clamp(0., 0.033);
        Some(Frame {
            started: now,
            index: self.frame,
            render_at: None,
            creatures_at: None,
            row: Sample {
                index: self.frame,
                input_frame_ms: dt * 1000.,
                creature_dt_discarded_ms: (dt - safe_dt) * 1000.,
                creature_dt_budget_ms: safe_dt * 1000.,
                sample_heads: [[0.; 2]; MAX_FIXTURE_POPULATION],
                before_save_ms: 0.,
                save_ms: 0.,
                submit_ms: 0.,
                after_save_to_submit_ms: 0.,
                wall_to_next_update_ms: 0.,
                checkpoint: selected_checkpoint(self.frame),
                preferences_policy: preferences_policy(self.frame),
                preferences_written: None,
                preferences_ms: None,
                world_checkpoint_ms: None,
                companion_snapshot_ms: None,
                collection_checkpoint_ms: None,
                environment_submit_ms: 0.,
                creatures_submit_ms: 0.,
            },
        })
    }
    pub(crate) fn submit(&mut self, mut frame: Frame) {
        if frame.index <= WARMUP {
            return;
        }
        frame.row.submit_ms = frame.started.elapsed().as_secs_f64() * 1000.;
        frame.row.after_save_to_submit_ms =
            frame.row.submit_ms - frame.row.before_save_ms - frame.row.save_ms;
        self.prior = Some((frame.started, frame.row));
    }
    pub(crate) fn finish(&self, width: f32, height: f32, population: usize) -> std::io::Result<()> {
        let proof = serde_json::json!({
            "schema": "noema.aetherium.live-frame-study.v4",
            "world_checkpoint_mode": if self.background_world { "worker" } else { "inline" },
            "version": env!("CARGO_PKG_VERSION"),
            "viewport": [width, height],
            "population": population,
            "warmup_frames": WARMUP,
            "checkpoint_stride_frames": CHECKPOINT_STRIDE,
            "notes": "Actual live update and draw path on a synthetic fixture. Run without user input. Checkpoints deliberately scheduled at fixed frame indices for matched phase timing. Preferences write control rotates AB/BA within one run; first two checkpoints are excluded from the paired comparison. World checkpoint time measures the main-thread call: durable I/O inline or dispatch on the worker. Collection time always includes validation, backups and durable writes. CPU submission does not measure GPU completion.",
            "frames": self.rows,
        });
        std::fs::write(self.output.join("live-frame-study.json"), proof.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fixture_balances_paired_policy_order_after_seed_checkpoints() {
        let marks: Vec<_> = (0..=WARMUP + SAMPLES + 1)
            .filter(|n| selected_checkpoint(*n))
            .collect();
        assert_eq!(marks, (2..=19).map(|n| n * 24).collect::<Vec<_>>());
        let policies: Vec<_> = marks.into_iter().map(preferences_policy).collect();
        assert_eq!(&policies[..2], &[Some("warmup"); 2]);
        assert_eq!(
            &policies[2..],
            ["legacy", "skip-identical", "skip-identical", "legacy"]
                .map(Some)
                .repeat(4)
        );
        assert_eq!(preferences_policy(457), None);
    }
}

//! Opt-in live-loop timing for an isolated, synthetic Aetherium fixture.
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

const WARMUP: u32 = 24;
const SAMPLES: u32 = 240;
const CHECKPOINT_STRIDE: u32 = 48;

pub(crate) struct Study {
    output: PathBuf,
    frame: u32,
    rows: Vec<Sample>,
    prior: Option<(Instant, Sample)>,
}

#[derive(Serialize)]
struct Sample {
    index: u32,
    input_frame_ms: f64,
    creature_dt_discarded_ms: f64,
    creature_dt_budget_ms: f64,
    sample_heads: [[f32; 2]; 2],
    before_save_ms: f64,
    save_ms: f64,
    after_save_to_submit_ms: f64,
    submit_ms: f64,
    wall_to_next_update_ms: f64,
    checkpoint: bool,
}

pub(crate) struct Frame {
    started: Instant,
    index: u32,
    row: Sample,
}
impl Frame {
    pub(crate) fn mark_before_save(&mut self) {
        self.row.before_save_ms = self.started.elapsed().as_secs_f64() * 1000.;
    }
    pub(crate) fn mark_before_render(&mut self) {
        let at = self.started.elapsed().as_secs_f64() * 1000.;
        self.row.save_ms = if self.row.checkpoint {
            at - self.row.before_save_ms
        } else {
            0.
        };
    }
    pub(crate) fn heads(&mut self) -> &mut [[f32; 2]; 2] {
        &mut self.row.sample_heads
    }
    pub(crate) fn checkpoint(&self) -> bool {
        selected_checkpoint(self.index)
    }
}

fn selected_checkpoint(frame: u32) -> bool {
    frame > WARMUP
        && frame <= WARMUP + SAMPLES
        && (frame - WARMUP).is_multiple_of(CHECKPOINT_STRIDE)
}

impl Study {
    pub(crate) fn new(output: PathBuf) -> Self {
        Self {
            output,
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
            row: Sample {
                index: self.frame,
                input_frame_ms: dt * 1000.,
                creature_dt_discarded_ms: (dt - safe_dt) * 1000.,
                creature_dt_budget_ms: safe_dt * 1000.,
                sample_heads: [[0.; 2]; 2],
                before_save_ms: 0.,
                save_ms: 0.,
                submit_ms: 0.,
                after_save_to_submit_ms: 0.,
                wall_to_next_update_ms: 0.,
                checkpoint: selected_checkpoint(self.frame),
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
            "schema": "noema.aetherium.live-frame-study.v1",
            "version": env!("CARGO_PKG_VERSION"),
            "viewport": [width, height],
            "population": population,
            "warmup_frames": WARMUP,
            "checkpoint_stride_frames": CHECKPOINT_STRIDE,
            "notes": "Actual live update and draw path on a synthetic fixture. Run without user input. Checkpoints deliberately scheduled at fixed frame indices for matched phase timing. CPU submission does not measure GPU completion.",
            "frames": self.rows,
        });
        std::fs::write(self.output.join("live-frame-study.json"), proof.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fixture_keeps_five_checkpoint_frames_outside_warmup() {
        let marks: Vec<_> = (0..=WARMUP + SAMPLES + 1)
            .filter(|n| selected_checkpoint(*n))
            .collect();
        assert_eq!(marks, [72, 120, 168, 216, 264]);
    }
}

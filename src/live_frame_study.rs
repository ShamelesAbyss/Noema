//! Opt-in live-loop timing for an isolated, synthetic Aetherium fixture.
use crate::persistence::CheckpointProof;
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

const WARMUP: u32 = 24;
const SAMPLES: u32 = 432;
pub(crate) const MAX_FIXTURE_POPULATION: usize = 8;
const CHECKPOINT_STRIDE: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PresentProbe {
    Natural,
    NoVeins,
    ShaderMath,
    Flush,
    Finish,
}

impl PresentProbe {
    pub(crate) fn parse(arg: Option<&str>) -> Option<Self> {
        match arg {
            Some("--study-present-natural") => Some(Self::Natural),
            Some("--study-present-no-veins") => Some(Self::NoVeins),
            Some("--study-present-shader-math") => Some(Self::ShaderMath),
            Some("--study-present-flush") => Some(Self::Flush),
            Some("--study-present-finish") => Some(Self::Finish),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::NoVeins => "no-veins",
            Self::ShaderMath => "shader-math",
            Self::Flush => "flush",
            Self::Finish => "finish",
        }
    }
}

pub(crate) struct Study {
    output: PathBuf,
    frame: u32,
    background_batch: bool,
    requested_samples: Option<u8>,
    framebuffer: Option<FramebufferSampling>,
    present_probe: Option<PresentProbe>,
    rows: Vec<Sample>,
    completed: Vec<CheckpointProof>,
    prior: Option<(Instant, Sample)>,
}

#[derive(Serialize)]
struct FramebufferSampling {
    draw_binding: i32,
    sample_buffers: i32,
    samples: i32,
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
    snapshot_ms: Option<f64>,
    dispatch_ms: Option<f64>,
    environment_submit_ms: f64,
    creatures_submit_ms: f64,
    explicit_flush_wall_ms: Option<f64>,
    finish_wall_ms: Option<f64>,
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
    pub(crate) fn record_dispatch(&mut self, snapshot_ms: f64, dispatch_ms: f64) {
        self.row.snapshot_ms = Some(snapshot_ms);
        self.row.dispatch_ms = Some(dispatch_ms);
    }
    pub(crate) fn index(&self) -> u32 {
        self.index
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
    pub(crate) fn new(
        output: PathBuf,
        background_batch: bool,
        requested_samples: Option<u8>,
    ) -> Self {
        Self {
            output,
            background_batch,
            requested_samples,
            framebuffer: None,
            present_probe: None,
            frame: 0,
            rows: Vec::with_capacity(SAMPLES as usize),
            completed: Vec::with_capacity((SAMPLES / CHECKPOINT_STRIDE) as usize),
            prior: None,
        }
    }
    pub(crate) fn with_present_probe(mut self, probe: Option<PresentProbe>) -> Self {
        assert!(probe.is_none() || self.requested_samples == Some(4));
        self.present_probe = probe;
        self
    }

    /// Time an explicit Macroquad batch flush, optionally followed by the
    /// blocking GL completion call. This deliberately perturbs batching/overlap
    /// and is reachable only from the isolated probe on native OpenGL.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub(crate) fn observe_present(&self, frame: &mut Frame) {
        if !matches!(
            self.present_probe,
            Some(PresentProbe::Flush | PresentProbe::Finish)
        ) {
            return;
        }
        let start = Instant::now();
        // SAFETY: the isolated native draw loop exclusively owns the active
        // OpenGL context; no borrowed context escapes this scope.
        unsafe { macroquad::window::get_internal_gl().flush() };
        frame.row.explicit_flush_wall_ms = Some(start.elapsed().as_secs_f64() * 1000.);
        if self.present_probe == Some(PresentProbe::Finish) {
            let start = Instant::now();
            // SAFETY: still on the active native OpenGL render thread.
            unsafe { macroquad::miniquad::gl::glFinish() };
            frame.row.finish_wall_ms = Some(start.elapsed().as_secs_f64() * 1000.);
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
                checkpoint: self.requested_samples.is_none() && selected_checkpoint(self.frame),
                preferences_policy: if self.requested_samples.is_none() {
                    preferences_policy(self.frame)
                } else {
                    None
                },
                snapshot_ms: None,
                dispatch_ms: None,
                environment_submit_ms: 0.,
                creatures_submit_ms: 0.,
                explicit_flush_wall_ms: None,
                finish_wall_ms: None,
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
    pub(crate) fn complete(&mut self, completion: CheckpointProof) {
        assert_eq!(
            completion.frame,
            WARMUP + (self.completed.len() as u32 + 1) * CHECKPOINT_STRIDE,
            "The fixture must finish checkpoints in dispatch order"
        );
        self.completed.push(completion);
    }
    pub(crate) fn warmup_capture(&self, frame: u32) -> Option<PathBuf> {
        if self.requested_samples.is_some() && frame == WARMUP / 2 {
            Some(self.output.join("warmup-preview.png"))
        } else {
            None
        }
    }
    /// Measure the actual framebuffer once, before timed frames. A window
    /// backend can ignore the requested sample count on a particular driver.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub(crate) fn read_framebuffer_sampling(&mut self) {
        use macroquad::miniquad::gl::{glGetIntegerv, GL_DRAW_FRAMEBUFFER_BINDING};
        // OpenGL 4.6 Core Specification §23, framebuffer-dependent state.
        const GL_SAMPLE_BUFFERS: u32 = 0x80A8;
        const GL_SAMPLES: u32 = 0x80A9;
        let mut draw_binding = -1;
        let mut sample_buffers = -1;
        let mut samples = -1;
        // SAFETY: This is called by the native render loop on its active
        // OpenGL thread. Each enum writes one integer to local writable memory.
        unsafe {
            glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &mut draw_binding);
            glGetIntegerv(GL_SAMPLE_BUFFERS, &mut sample_buffers);
            glGetIntegerv(GL_SAMPLES, &mut samples);
        }
        if draw_binding >= 0 && sample_buffers >= 0 && samples >= 0 {
            self.framebuffer = Some(FramebufferSampling {
                draw_binding,
                sample_buffers,
                samples,
            });
        }
    }

    pub(crate) fn finish(&self, width: f32, height: f32, population: usize) -> std::io::Result<()> {
        if let Some(samples) = self.requested_samples {
            assert!(self.completed.is_empty());
            assert!(!self.output.join("isolated-noema-data").exists());
            let proof = serde_json::json!({
                "schema": if self.present_probe.is_some() {
                    "noema.aetherium.present-boundary.v1"
                } else {
                    "noema.aetherium.presentation-study.v2"
                },
                "present_probe": self.present_probe.map(PresentProbe::label),
                "terrain_veins": self.present_probe.map(|p| p != PresentProbe::NoVeins),
                "shader_power_chains": self.present_probe.map(|p| p == PresentProbe::ShaderMath),
                "version": env!("CARGO_PKG_VERSION"),
                "requested_samples": samples,
                "framebuffer": self.framebuffer,
                "viewport": [width, height],
                "population": population,
                "warmup_frames": WARMUP,
                "preview_frame": WARMUP / 2,
                "notes": "Synthetic no-save fixture. Warmup captures actual draw framebuffer samples and a qualitative screenshot. Optional explicit batch flush and blocking GL completion are invasive wall-time probes, neither GPU timers nor isolates of swap timing. Probe durations are included in submit_ms. Post-submit wall includes framework/platform/driver/scheduling work.",
                "frames": self.rows,
            });
            return std::fs::write(
                self.output.join("presentation-study.json"),
                proof.to_string(),
            );
        }
        assert_eq!(self.completed.len(), (SAMPLES / CHECKPOINT_STRIDE) as usize);
        let proof = serde_json::json!({
            "schema": "noema.aetherium.live-frame-study.v5",
            "checkpoint_mode": if self.background_batch { "worker" } else { "inline" },
            "version": env!("CARGO_PKG_VERSION"),
            "viewport": [width, height],
            "population": population,
            "warmup_frames": WARMUP,
            "checkpoint_stride_frames": CHECKPOINT_STRIDE,
            "notes": "Actual live update and draw path with a synthetic fixture and no input. The same serial world, collection and preferences writes run inline or on a worker, with an AB/BA preferences policy after two seed checkpoints. Frames report main-thread snapshot/dispatch or inline work; completions independently report actual I/O. CPU submission does not measure GPU completion.",
            "completed_checkpoints": self.completed,
            "frames": self.rows,
        });
        std::fs::write(self.output.join("live-frame-study.json"), proof.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presentation_probe_captures_only_in_warmup_and_never_schedules_a_save() {
        let mut study = Study::new(PathBuf::from("synthetic"), false, Some(1));
        for index in 1..=WARMUP + SAMPLES {
            let frame = study.begin(1. / 60.).unwrap();
            assert_eq!(frame.index(), index);
            assert!(!frame.checkpoint());
            assert_eq!(study.warmup_capture(index).is_some(), index == WARMUP / 2);
        }
    }

    #[test]
    fn present_completion_probe_is_never_enabled_by_default() {
        assert_eq!(PresentProbe::parse(None), None);
        assert_eq!(PresentProbe::parse(Some("--study-presentation-4x")), None);
        for (arg, mode) in [
            ("--study-present-natural", PresentProbe::Natural),
            ("--study-present-no-veins", PresentProbe::NoVeins),
            ("--study-present-shader-math", PresentProbe::ShaderMath),
            ("--study-present-flush", PresentProbe::Flush),
            ("--study-present-finish", PresentProbe::Finish),
        ] {
            let probe = PresentProbe::parse(Some(arg));
            assert_eq!(probe, Some(mode));
            let mut study =
                Study::new(PathBuf::from("synthetic"), false, Some(4)).with_present_probe(probe);
            let frame = study.begin(0.045).unwrap();
            assert!(!frame.checkpoint());
            assert!(frame.row.explicit_flush_wall_ms.is_none());
            assert!(frame.row.finish_wall_ms.is_none());
        }
    }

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

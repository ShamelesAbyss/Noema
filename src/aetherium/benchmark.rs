//! Reproducible staged native rendering assay. No user files or audio device.
use super::*;
use crate::persistence::QualityPreset;
use serde_json::{json, Value};
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

const WARMUP: usize = 12;
const SAMPLES: usize = 40;

fn summary(values: &mut [f64]) -> Value {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    json!({
        "samples":n,
        "p50":(values[(n-1)/2]+values[n/2])*0.5,
        "p95":values[(n*95).div_ceil(100)-1]
    })
}

pub async fn run(path: &Path) -> io::Result<()> {
    let mut output = std::fs::File::options()
        .create_new(true)
        .write(true)
        .open(path)?;
    let world = World::new(DEFAULT_SEED);
    let shelters = Shelters::new(world);
    let terrain = Terrain::new();
    if !terrain.shader_ready() {
        return Err(io::Error::other("AETHERIUM shader could not compile"));
    }
    let web = KnowledgeWeb::new(&mut crate::lexicon::LexiconEngine::new());
    let forest = forest::Forest::capture_fixture(world);
    let memory = Memory::default();
    let (w, h) = (screen_width(), screen_height());
    let mut rows = Vec::new();
    for (scene, biome, clock, zoom) in [
        ("forest", Region::Forest, 28., 0.00165),
        ("river", Region::River, 68., 0.00149),
        ("cathedral", Region::Cathedral, 207., 0.00185),
    ] {
        let origin = as_mq(world.landmark(biome));
        let specimens: Vec<_> = Form::PRISM
            .into_iter()
            .enumerate()
            .map(|(i, form)| {
                let genome = form.generate(193 + i as u64 * 37);
                let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1);
                let position =
                    origin + vec2(-290. + (i % 4) as f32 * 190., -150. + (i / 4) as f32 * 294.);
                Crawler::from_genome_and_profile(i + 1, genome, profile, position)
            })
            .collect();
        for count in [3, 8] {
            let mut timings: [[Vec<f64>; 2]; 2] = Default::default();
            // ABBA keeps the second repetition from favoring the first preset.
            for preset in [0, 1, 1, 0] {
                let detailed = preset == 1;
                let settings = AppSettings {
                    quality: if detailed {
                        QualityPreset::High
                    } else {
                        QualityPreset::Low
                    },
                    ..Default::default()
                };
                for i in 0..WARMUP + SAMPLES {
                    let t = i as f32 / 60.;
                    let camera = Camera2D {
                        target: origin + vec2((t * 2.).sin() * 55., (t * 1.2).sin() * 35.),
                        zoom: vec2(zoom, zoom * w / h),
                        ..Default::default()
                    };
                    let start = Instant::now();
                    clear_background(BLACK);
                    set_camera(&camera);
                    let view = View::camera(&camera, w, h);
                    terrain.draw(world, &shelters, view, clock + t, detailed);
                    forest.draw(view, clock + t, &memory);
                    for (j, creature) in specimens.iter().take(count).enumerate() {
                        crate::render::draw_crawler_view(
                            creature,
                            &web,
                            &settings,
                            j == 0,
                            Some(view),
                        );
                    }
                    set_default_camera();
                    let submit = start.elapsed().as_secs_f64() * 1000.;
                    next_frame().await;
                    if i >= WARMUP {
                        timings[preset][0].push(submit);
                        timings[preset][1].push(start.elapsed().as_secs_f64() * 1000.);
                    }
                }
            }
            for (preset, [mut cpu, mut wall]) in ["low", "high"].into_iter().zip(timings) {
                rows.push(json!({"scene":scene,"companions":count,"preset":preset,
                    "submit_ms":summary(&mut cpu),"wall_frame_ms":summary(&mut wall)}));
            }
        }
    }
    serde_json::to_writer_pretty(
        &mut output,
        &json!({
            "schema":"noema.aetherium.render-assay.v1",
            "seed":world.seed,
            "viewport":[w,h],
            "cases":rows,
            "assay":"native animated terrain + staged body render; no locomotion, audio, atlas or network",
            "clock_step_seconds":1./60.,
            "swap_interval_requested":0,
            "warmup_frames_per_repeat":WARMUP,
            "samples_per_repeat":SAMPLES,
            "repetitions":2,
            "limits":"Wall includes graphics, presentation and scheduling. CPU draw phase may include driver flushes. Report the graphics backend and compare only like environments."
        }),
    )?;
    output.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_independent_median_and_nearest_rank_p95() {
        let mut measurements: Vec<_> = (1..=80).rev().map(f64::from).collect();
        let stats = summary(&mut measurements);
        assert_eq!(stats, json!({"samples":80,"p50":40.5,"p95":76.0}));
    }
}

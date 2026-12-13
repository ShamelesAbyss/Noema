//! Controlled, renderer-free timing of the same seeded rig workload.
//! This is not a measurement of desktop frame rate or GPU performance.
use noema_core::{BodyRig, Genome, Vec2};
use std::hint::black_box;
use std::time::Instant;

fn run(count: usize, steps: usize) -> (u128, f32) {
    let mut rigs: Vec<_> = (0..count)
        .map(|index| {
            let g = Genome::from_founding_id((index % 1111 + 1) as u16);
            let rig = BodyRig::from_genome(&g, Vec2::new(index as f32 * 3.0, 0.0), 1.0);
            (g, rig)
        })
        .collect();
    let now = Instant::now();
    for step in 0..steps {
        let phase = step as f32 * 0.055;
        let velocity = black_box(Vec2::new(
            44.0 + (phase * 0.45).sin() * 12.0,
            (phase * 0.3).cos() * 24.0,
        ));
        for (genome, rig) in &mut rigs {
            black_box(rig.update_kinematics(genome, 1.0 / 60.0, phase, velocity, 1.0));
        }
    }
    let micros = now.elapsed().as_micros();
    let check = rigs.iter().map(|(_, rig)| rig.centroid().x).sum();
    (micros, check)
}

fn main() {
    println!("specimens,steps,runs,median_us,p95_us,centroid_checksum");
    for count in [2, 8, 32, 128] {
        let mut timings = Vec::with_capacity(9);
        let mut check = 0.0;
        black_box(run(count, 120));
        for _ in 0..9 {
            let (t, checksum) = run(count, 600);
            timings.push(t);
            check = checksum;
        }
        timings.sort_unstable();
        println!("{count},600,9,{},{},{check:.5}", timings[4], timings[8]);
    }
}

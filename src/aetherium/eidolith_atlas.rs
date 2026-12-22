//! Read-only top-down presentation adapter for EIDOLITH's 2D Cosmogenesis plans.
//!
//! Aetherium's world, field physics, and journal keep their existing definitions.
//! Two orthogonal seeded profiles project LUMEN climate into a bounded texture;
//! this is a visual field, not another authoritative world or persistence store.

use std::{sync::mpsc, thread};

use eidolith::{
    genesis::Size,
    lumen_atmosphere::BiomeAtmosphereWeights,
    worldforge::cosmogenesis::{ModifierFlags, WorldDescriptor, WorldPlan},
};

pub(super) const SIDE: u16 = 64;
const ROW_SEED_SALT: u64 = 0x4174_6865_7269_756d;

#[derive(Clone, Copy)]
struct Climate {
    atmosphere: BiomeAtmosphereWeights,
    moisture: f32,
}

fn profile(seed: u64) -> Vec<Climate> {
    // Same bits for every u64 NOEMA seed, including those above i64::MAX.
    let plan = WorldPlan::build(WorldDescriptor::new(
        Size::Tiny,
        i64::from_le_bytes(seed.to_le_bytes()),
        ModifierFlags::NONE,
    ));
    let side = i32::from(SIDE);
    (0..side)
        .map(|i| {
            // Tile centers, in the engine's centered signed horizontal domain.
            let x = (i * 2 + 1) * plan.width / (side * 2) - plan.width / 2;
            let surface = plan.surface_y(x);
            Climate {
                atmosphere: BiomeAtmosphereWeights::sample_from_plan(&plan, x, surface),
                moisture: f32::from(plan.region_for_x(x).moisture) / 4096.0,
            }
        })
        .collect()
}

fn combine(east: Climate, south: Climate) -> [u8; 4] {
    let mix = |a: f32, b: f32| a * 0.58 + b * 0.42;
    let a = east.atmosphere;
    let b = south.atmosphere;
    let [r, g, blue] = BiomeAtmosphereWeights {
        coastal: mix(a.coastal, b.coastal),
        highland: mix(a.highland, b.highland),
        arid: mix(a.arid, b.arid),
        cavern: mix(a.cavern, b.cavern),
        thermal: mix(a.thermal, b.thermal),
    }
    .sky_zenith_rgb(0.5);
    let wet = mix(east.moisture, south.moisture).clamp(0.0, 1.0);
    [r, g, blue, (wet * 255.0).round() as u8]
}

pub(super) fn raster(seed: u64) -> Vec<u8> {
    let east = profile(seed);
    let south = profile(seed.rotate_left(27) ^ ROW_SEED_SALT);
    let mut pixels = Vec::with_capacity(usize::from(SIDE).pow(2) * 4);
    for &row in &south {
        for &column in &east {
            pixels.extend_from_slice(&combine(column, row));
        }
    }
    pixels
}

// Render thread never waits for atlas planning; rapid world changes still
// allow only one concurrent worker and cannot show a stale world's atlas.
#[derive(Default)]
pub(super) struct Preparation {
    pending: Option<(u64, mpsc::Receiver<Vec<u8>>)>,
    failed_seed: Option<u64>,
}

impl Preparation {
    pub(super) fn poll(&mut self, desired_seed: u64) -> Option<Vec<u8>> {
        if self.failed_seed.is_some_and(|seed| seed != desired_seed) {
            self.failed_seed = None;
        }
        if let Some((seed, ready)) = &self.pending {
            let seed = *seed;
            match ready.try_recv() {
                Ok(raster) => {
                    self.pending = None;
                    if seed == desired_seed {
                        return Some(raster);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.failed_seed = Some(seed);
                }
            }
        }
        if self.failed_seed == Some(desired_seed) {
            return None;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        match thread::Builder::new()
            .name("noema-eidolith-atlas".into())
            .spawn(move || {
                let _ = tx.send(raster(desired_seed));
            }) {
            Ok(_) => self.pending = Some((desired_seed, rx)),
            Err(error) => {
                eprintln!("AETHERIUM engine atlas worker: {error}");
                self.failed_seed = Some(desired_seed);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{combine, profile, raster, ROW_SEED_SALT, SIDE};

    #[test]
    fn only_the_requested_seed_is_published_and_work_is_single_flight() {
        use std::{
            sync::mpsc,
            thread,
            time::{Duration, Instant},
        };
        let (send, receive) = mpsc::sync_channel(1);
        let mut prep = super::Preparation {
            pending: Some((41, receive)),
            failed_seed: None,
        };
        assert_eq!(prep.poll(247), None);
        assert_eq!(prep.pending.as_ref().unwrap().0, 41);
        send.send(vec![255; 16]).unwrap();
        assert_eq!(prep.poll(247), None);
        assert_eq!(prep.pending.as_ref().unwrap().0, 247);
        let deadline = Instant::now() + Duration::from_secs(5);
        let ready = loop {
            if let Some(raster) = prep.poll(247) {
                break raster;
            }
            assert!(Instant::now() < deadline, "atlas worker did not deliver");
            thread::yield_now();
        };
        assert_eq!(ready, raster(247));
        assert!(prep.pending.is_none());
    }

    #[test]
    fn disconnected_worker_does_not_spin_restarting_the_same_seed() {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let mut prep = super::Preparation {
            pending: Some((41, receive)),
            failed_seed: None,
        };
        drop(send);
        for _ in 0..10 {
            assert_eq!(prep.poll(41), None);
            assert_eq!(prep.failed_seed, Some(41));
            assert!(prep.pending.is_none());
        }
        assert_eq!(prep.poll(247), None);
        assert_eq!(prep.pending.as_ref().unwrap().0, 247);
    }

    #[test]
    fn stable_for_same_seed_and_distinct_for_other_worlds() {
        let first = raster(u64::MAX);
        assert_eq!(first.len(), usize::from(SIDE).pow(2) * 4);
        assert_eq!(first, raster(u64::MAX));
        assert_ne!(first, raster(u64::MAX - 1));
        assert!(first
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[..3] != [0, 0, 0]));
    }

    #[test]
    fn equal_to_engine_projection_at_intersections_and_not_a_one_axis_stripe() {
        let seed = 41u64;
        let pixels = raster(seed);
        let side = usize::from(SIDE);
        let east = profile(seed);
        let south = profile(seed.rotate_left(27) ^ ROW_SEED_SALT);
        for (x, y) in [(0, 0), (9, 27), (24, 17), (side - 1, side - 1)] {
            let at = (y * side + x) * 4;
            assert_eq!(&pixels[at..at + 4], &combine(east[x], south[y]));
        }
        assert!(pixels
            .chunks_exact(side * 4)
            .skip(1)
            .any(|row| row != &pixels[..side * 4]));
        assert!(pixels[..side * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .skip(1)
            .any(|pixel| pixel != &pixels[..4]));
    }
}

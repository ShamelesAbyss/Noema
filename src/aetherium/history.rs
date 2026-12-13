//! Bounded observations of real companion presence. No creature identities or
//! trails are written to disk; positions are rounded to sixteen world units.
use super::{as_mq, region, Memory, Region, World, RADIUS};
use macroquad::prelude::Vec2;
use serde::{Deserialize, Serialize};

pub const LIMIT: usize = 24;
pub const DWELL: f32 = 1.75;
const STEP: f32 = 16.;

// Compact disk row: (region, cycle, second, x/16, y/16).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct Visit(u8, u32, u8, i16, i16);

impl Visit {
    pub fn region(self) -> Region {
        Region::ALL
            .get(self.0 as usize)
            .copied()
            .unwrap_or(Region::Forest)
    }
    pub fn point(self) -> Vec2 {
        Vec2::new(f32::from(self.3) * STEP, f32::from(self.4) * STEP)
    }
    pub fn cycle(self) -> u32 {
        self.1
    }
    pub fn second(self) -> u8 {
        self.2
    }
    fn timestamp(self) -> (u32, u8) {
        (self.1, self.2)
    }
}
pub fn valid(events: &[Visit], cycle: u32, time: f32) -> bool {
    events.len() <= LIMIT
        && events
            .windows(2)
            .all(|p| p[0].timestamp() <= p[1].timestamp())
        && events.iter().all(|&visit| {
            visit.0 < Region::ALL.len() as u8
                && visit.2 < 240
                && visit.timestamp() <= (cycle, time.floor() as u8)
                && visit.point().abs().max_element() <= RADIUS
        })
}

#[derive(Default, Clone, Copy)]
struct Slot {
    id: u64,
    candidate: Option<Region>,
    observed: Option<Region>,
    time: f32,
}
#[derive(Default)]
pub struct Recorder {
    slots: [Slot; 8],
}
impl Recorder {
    pub fn observe(&mut self, memory: &mut Memory, world: World, heads: &[(u64, Vec2)], dt: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let mut fresh = [Slot::default(); 8];
        for ((id, p), dst) in heads.iter().copied().zip(&mut fresh) {
            if id == 0 || !p.is_finite() || p.abs().max_element() > RADIUS {
                continue;
            }
            let r = region(world, p);
            *dst = self
                .slots
                .iter()
                .find(|slot| slot.id == id)
                .copied()
                .unwrap_or(Slot {
                    id,
                    ..Slot::default()
                });
            if dst.candidate != Some(r) {
                dst.candidate = Some(r);
                dst.time = 0.;
            }
            dst.time = (dst.time + dt.min(0.04)).min(DWELL);
            if dst.observed != Some(r) && dst.time >= DWELL {
                dst.observed = Some(r);
                memory.remember_visit(r, p);
            }
        }
        self.slots = fresh;
    }
}

pub fn fixture(world: World) -> Memory {
    let mut memory = Memory::default();
    let mut recorder = Recorder::default();
    let gallery = [
        Region::Forest,
        Region::River,
        Region::Grove,
        Region::Cathedral,
        Region::Forest,
    ];
    for (index, r) in gallery.into_iter().enumerate() {
        let p = as_mq(world.landmark(r))
            + Vec2::new(
                index as f32 * 37.,
                if r == Region::River { 8. } else { 36. },
            );
        // Same tracker, scheduled example presence, never personal history.
        for _ in 0..(60 + index * 90) {
            memory.advance(0.04);
            recorder.observe(&mut memory, world, &[(1, p)], 0.04);
        }
    }
    memory
}

impl Memory {
    fn remember_visit(&mut self, region: Region, p: Vec2) {
        let snap = |v: f32| (v / STEP).round() as i16;
        if self.history.len() == LIMIT {
            self.history.remove(0);
        }
        self.history.push(Visit(
            region as u8,
            self.cycle,
            self.clock.floor() as u8,
            snap(p.x),
            snap(p.y),
        ));
        self.visit(region);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dwell_is_per_creature_and_interruptions_do_not_rearm_an_arrival() {
        let w = World::new(123);
        let a = as_mq(w.landmark(Region::Forest));
        let b = as_mq(w.landmark(Region::Grove));
        let mut mem = Memory::default();
        let mut track = Recorder::default();
        for _ in 0..80 {
            track.observe(&mut mem, w, &[(7, a)], 0.04);
            track.observe(&mut mem, w, &[(7, b)], 0.04);
        }
        assert!(mem.history.is_empty());
        for _ in 0..80 {
            track.observe(&mut mem, w, &[(7, a), (8, b)], 0.04);
        }
        assert_eq!(mem.history.len(), 2);
        for _ in 0..15 {
            track.observe(&mut mem, w, &[(8, b), (7, b)], 0.04);
        }
        for _ in 0..80 {
            track.observe(&mut mem, w, &[(8, b), (7, a)], 0.04);
        }
        assert_eq!(mem.history.len(), 2);
        for _ in 0..80 {
            track.observe(&mut mem, w, &[(7, b)], 0.04);
        }
        assert_eq!(mem.history.len(), 3);
        assert_eq!(mem.history[2].region(), Region::Grove);
    }
    #[test]
    fn compact_history_rolls_forward_and_refuses_future_coordinates_and_time() {
        let mut m = Memory {
            clock: 239.99,
            ..Memory::default()
        };
        m.advance(0.03);
        assert_eq!(m.cycle, 1);
        for _ in 0..60 {
            m.remember_visit(Region::River, Vec2::new(-3600., 3600.));
        }
        assert_eq!(m.history.len(), LIMIT);
        assert!(m.valid());
        for i in 0..24 {
            m.record_site(u64::MAX - i);
        }
        let data = serde_json::to_vec_pretty(&m).unwrap();
        assert!(data.len() < 4096);
        let restored: Memory = serde_json::from_slice(&data).unwrap();
        assert!(restored.valid() && restored.history == m.history);
        m.history[0].2 = 99;
        assert!(!m.valid());
    }
}

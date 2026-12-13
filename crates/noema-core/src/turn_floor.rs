//! Small spatial turn budget for meaningful pauses between neighboring calls.
use crate::Vec2;

const ZONES: usize = 3;
const HOLD: f32 = 1.02;
const OVERLAP: f32 = 210.;

#[derive(Clone, Copy)]
struct Turn {
    center: Vec2,
    left: f32,
}

#[derive(Default)]
pub struct TurnFloor {
    slots: [Option<Turn>; ZONES],
}

impl TurnFloor {
    pub fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        for slot in self.slots.iter_mut() {
            if let Some(turn) = slot {
                turn.left -= dt.min(0.1);
                if turn.left <= 0. {
                    *slot = None;
                }
            }
        }
    }

    pub fn admit(&mut self, center: Vec2) -> bool {
        if !center.is_finite()
            || self
                .slots
                .iter()
                .flatten()
                .any(|turn| turn.center.distance(center) < OVERLAP)
        {
            return false;
        }
        let Some(slot) = self.slots.iter_mut().find(|turn| turn.is_none()) else {
            return false;
        };
        *slot = Some(Turn { center, left: HOLD });
        true
    }

    pub fn occupancy(&self) -> usize {
        self.slots.iter().flatten().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearby_sites_wait_but_far_ones_can_play_in_parallel_under_a_hard_cap() {
        let mut floor = TurnFloor::default();
        assert!(floor.admit(Vec2::ZERO));
        assert!(!floor.admit(Vec2::new(209., 0.)));
        assert!(floor.admit(Vec2::new(270., 0.)));
        assert!(floor.admit(Vec2::new(-270., 0.)));
        assert_eq!(floor.occupancy(), 3);
        assert!(!floor.admit(Vec2::new(0., 272.)));
        assert!(!floor.admit(Vec2::new(f32::NAN, 0.)));
        for _ in 0..10 {
            floor.advance(0.1);
        }
        assert_eq!(floor.occupancy(), 3);
        floor.advance(0.03);
        assert_eq!(floor.occupancy(), 0);
        assert!(floor.admit(Vec2::new(45., 0.)));
    }
}

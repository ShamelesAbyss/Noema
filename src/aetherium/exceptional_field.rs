//! Deterministic natural history for rare, visual-only Aetherium wildlife.
//! No save registration, private assets, random frame state, or external dependencies.

pub(super) const CELL: f32 = 420.0;
pub(super) const WANDER: f32 = 30.0;
pub(super) const CALENDAR_SECONDS: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    CrownRay,
    PrismCrawler,
    ChordLantern,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Candidate {
    pub anchor: [f32; 2],
    phase: f32,
    speed: f32,
    mirror: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub center: [f32; 2],
    pub heading: [f32; 2],
    pub beat: f32,
    pub glow: f32,
}

#[inline]
fn mix(mut bits: u64) -> u64 {
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    bits ^ (bits >> 31)
}

#[inline]
fn unit(bits: u64, shift: u32) -> f32 {
    ((bits >> shift) & 0xff) as f32 / 255.0
}

pub(super) fn candidate(seed: u64, x: i32, y: i32) -> Option<Candidate> {
    let bits = mix(seed.wrapping_add(0xb1b0_51a3_c176_0feb)
        ^ (x as u64).wrapping_mul(0x517c_c1b7_2722_0a95)
        ^ (y as u64).wrapping_mul(0x6eed_0e9d_a4d9_4a4f));
    if bits & 7 != 0 {
        return None;
    }
    Some(Candidate {
        anchor: [
            (x as f32 + 0.2 + 0.6 * unit(bits, 8)) * CELL,
            (y as f32 + 0.2 + 0.6 * unit(bits, 16)) * CELL,
        ],
        phase: std::f32::consts::TAU * unit(bits, 24),
        speed: 5.0 + f32::from(((bits >> 32) & 7) as u8),
        mirror: if bits & (1 << 40) == 0 { -1.0 } else { 1.0 },
    })
}

impl Candidate {
    pub fn pose(self, kind: Kind, seconds: f32) -> Option<Pose> {
        if !seconds.is_finite() {
            return None;
        }
        let t = seconds.rem_euclid(CALENDAR_SECONDS) * (std::f32::consts::TAU / CALENDAR_SECONDS);
        let orbit = self.phase + t * self.speed;
        let (y, x) = orbit.sin_cos();
        let (span, depth, beat_rate) = match kind {
            Kind::CrownRay => (WANDER, 12.0, 46.0),
            Kind::PrismCrawler => (12.0, 8.0, 30.0),
            Kind::ChordLantern => (9.0, WANDER, 18.0),
        };
        let direction = [-y, self.mirror * x];
        // The orbit tangent supplies a stable forward axis, including at a stop
        // in either component. Integer periods keep the sample continuous at dawn.
        let beat = (self.phase + t * beat_rate).sin() * 0.5 + 0.5;
        Some(Pose {
            center: [
                self.anchor[0] + x * span,
                self.anchor[1] + y * self.mirror * depth,
            ],
            heading: direction,
            beat,
            glow: 0.38 + 0.62 * beat * beat,
        })
    }
}

pub(super) fn span(low: f32, high: f32, radius: f32, margin: f32) -> Option<(i32, i32)> {
    if !low.is_finite()
        || !high.is_finite()
        || !radius.is_finite()
        || !margin.is_finite()
        || low > high
        || radius < 0.0
        || margin < 0.0
        || low > radius + margin
        || high < -radius - margin
    {
        return None;
    }
    let max = (radius / CELL).ceil() as i32;
    let l = ((low - margin) / CELL).floor() as i32;
    let h = ((high + margin) / CELL).floor() as i32;
    Some((l.clamp(-max, max), h.clamp(-max, max)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_is_seeded_sparse_and_inside_its_cell() {
        let mut count = 0;
        let mut different = 0;
        for y in -9..=9 {
            for x in -9..=9 {
                let a = candidate(17, x, y);
                assert_eq!(a, candidate(17, x, y));
                if a != candidate(18, x, y) {
                    different += 1;
                }
                if let Some(a) = a {
                    count += 1;
                    assert_eq!((a.anchor[0] / CELL).floor() as i32, x);
                    assert_eq!((a.anchor[1] / CELL).floor() as i32, y);
                }
            }
        }
        assert!((20..85).contains(&count));
        assert!(different > 30);
    }

    #[test]
    fn each_species_has_bounded_motion_and_continuous_dawn_wrap() {
        let a = (-30..30).find_map(|x| candidate(17, x, 5)).unwrap();
        for kind in [Kind::CrownRay, Kind::PrismCrawler, Kind::ChordLantern] {
            let midnight = a.pose(kind, 0.0).unwrap();
            let dawn = a.pose(kind, CALENDAR_SECONDS).unwrap();
            assert_eq!(midnight.center, dawn.center);
            assert_eq!(midnight.beat, dawn.beat);
            assert_eq!(midnight.glow, dawn.glow);
            assert_eq!(midnight.heading, dawn.heading);
            assert!(a.pose(kind, f32::NAN).is_none());
            for seconds in [-900.0, -0.001, 0.001, 90.0, 239.999, f32::MAX] {
                let p = a.pose(kind, seconds).unwrap();
                assert!(p.center[0].is_finite() && p.center[1].is_finite());
                for (coordinate, origin) in p.center.into_iter().zip(a.anchor) {
                    assert!((coordinate - origin).abs() <= WANDER + 0.01);
                }
                assert!((0.0..=1.0).contains(&p.beat));
                assert!((0.37..=1.01).contains(&p.glow));
            }
            let p = a.pose(kind, CALENDAR_SECONDS - 0.001).unwrap();
            assert!((p.center[0] - dawn.center[0]).abs() < 0.03);
            assert!((p.center[1] - dawn.center[1]).abs() < 0.03);
        }
    }

    #[test]
    fn view_candidates_are_clamped_and_off_world_views_are_empty() {
        assert_eq!(span(-1.0e20, 1.0e20, 3600.0, 60.0), Some((-9, 9)));
        assert_eq!(span(4000.0, 4700.0, 3600.0, 60.0), None);
        assert_eq!(span(-4700.0, -4000.0, 3600.0, 60.0), None);
        assert_eq!(span(f32::NAN, 0.0, 3600.0, 60.0), None);
        assert_eq!(span(400.0, 401.0, 3600.0, 60.0), Some((0, 1)));
    }
}

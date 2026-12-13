//! A bounded, geometry-derived single-bounce model for an artificial space.
//! Not an acoustic room solver: simulation distances are not real-world meters.
use crate::Vec2;

pub const RADIUS: f32 = 390.;
pub const REFLECTORS: usize = 9;
pub const TAPS: usize = 3;
const UNITS_PER_SECOND: f32 = 1330.;

pub fn wall(center: Vec2, index: usize) -> Vec2 {
    let (s, c) = (index as f32 * std::f32::consts::TAU / REFLECTORS as f32).sin_cos();
    center + Vec2::new(c * 233., s * 145.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    pub wall: Vec2,
    pub delay_ms: u16,
    pub gain: f32,
    pub pan: f32,
    pub path_units: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub source: Vec2,
    pub listener: Vec2,
    pub direct_pan: f32,
    pub taps: [Option<Tap>; TAPS],
}
impl Strike {
    pub fn plan(center: Vec2, source: Vec2, listener: Vec2, wet: bool) -> Option<Self> {
        if !(center.is_finite() && source.is_finite() && listener.is_finite())
            || source.distance(center) > RADIUS
            || listener.distance(center) > RADIUS
        {
            return None;
        }
        let mut strike = Self {
            source,
            listener,
            direct_pan: ((source.x - listener.x) / 360.).clamp(-0.8, 0.8),
            taps: [None; TAPS],
        };
        if !wet {
            return Some(strike);
        }
        let direct = source.distance(listener);
        let mut candidates: [Tap; REFLECTORS] = std::array::from_fn(|i| {
            let p = wall(center, i);
            let length = source.distance(p) + p.distance(listener);
            let excess = (length - direct).max(0.);
            let material = if i % 3 == 0 { 0.86 } else { 1. };
            let gain = material * 0.31 / (1. + (length / 600.).powi(2));
            Tap {
                wall: p,
                delay_ms: (excess / UNITS_PER_SECOND * 1000.).round() as u16,
                gain,
                pan: ((p.x - listener.x) / 280.).clamp(-0.82, 0.82),
                path_units: length,
            }
        });
        candidates.sort_by(|a, b| {
            a.delay_ms
                .cmp(&b.delay_ms)
                .then_with(|| b.gain.total_cmp(&a.gain))
        });
        let mut count = 0;
        for tap in candidates {
            if !(74..=620).contains(&tap.delay_ms)
                || strike
                    .taps
                    .iter()
                    .flatten()
                    .any(|other| other.delay_ms.abs_diff(tap.delay_ms) < 24)
            {
                continue;
            }
            strike.taps[count] = Some(tap);
            count += 1;
            if count == TAPS {
                break;
            }
        }
        Some(strike)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_timing_controls_and_bounds() {
        let c = Vec2::new(1300., -1000.);
        let s = c + Vec2::new(-25., 34.);
        let l = c + Vec2::new(117., -49.);
        let p = Strike::plan(c, s, l, true).unwrap();
        let taps: Vec<_> = p.taps.iter().flatten().collect();
        assert_eq!(taps.len(), 3);
        assert!(taps
            .windows(2)
            .all(|pair| pair[1].delay_ms - pair[0].delay_ms >= 24));
        assert!(taps.iter().all(|tap| tap.gain > 0.
            && tap.gain < 0.31
            && (tap.path_units - tap.delay_ms as f32 * UNITS_PER_SECOND / 1000. - s.distance(l))
                .abs()
                < 0.7));
        assert_ne!(
            p.taps,
            Strike::plan(c, s, c + Vec2::new(-135., -55.), true)
                .unwrap()
                .taps
        );
        assert_eq!(Strike::plan(c, s, l, false).unwrap().taps, [None; 3]);
        assert!(Strike::plan(c, s, c + Vec2::new(550., 0.), true).is_none());
        assert!(Strike::plan(c, s, Vec2::new(f32::NAN, 0.), true).is_none());
    }
}

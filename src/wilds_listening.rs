//! Android listening scope chosen from what the player is actually observing.
use macroquad::prelude::Vec2;

const CLOSE_ENTER: f32 = 380.;
const CLOSE_EXIT: f32 = 450.;
const GROUP_RADIUS: f32 = 225.;
const WIDE_RADIUS: f32 = 740.;

#[derive(Clone, Copy, Default)]
pub(crate) struct Listening {
    members: [Option<u64>; 3],
    close: bool,
    single: bool,
    center: Vec2,
}

impl Listening {
    pub(crate) fn resolve(
        previous: Self,
        inspect: Option<(u64, Vec2)>,
        center: Vec2,
        half_world_width: f32,
        actors: &[(u64, Vec2)],
    ) -> Self {
        if let Some((id, at)) = inspect {
            return Self {
                members: [Some(id), None, None],
                close: true,
                single: true,
                center: at,
            };
        }
        let close = half_world_width.is_finite()
            && half_world_width
                <= if previous.close && !previous.single {
                    CLOSE_EXIT
                } else {
                    CLOSE_ENTER
                };
        if !close {
            return Self {
                center,
                ..Self::default()
            };
        }
        let mut nearest = [(f32::INFINITY, u64::MAX); 3];
        for &(id, at) in actors.iter().take(8) {
            let distance = center.distance_squared(at);
            if !distance.is_finite() || distance > GROUP_RADIUS * GROUP_RADIUS {
                continue;
            }
            let candidate = (distance, id);
            if let Some(i) = nearest.iter().position(|old| candidate < *old) {
                for n in (i + 1..nearest.len()).rev() {
                    nearest[n] = nearest[n - 1];
                }
                nearest[i] = candidate;
            }
        }
        let mut members = nearest.map(|(d, id)| d.is_finite().then_some(id));
        members.sort_unstable();
        Self {
            members,
            close,
            single: false,
            center,
        }
    }
    pub(crate) fn admits(self, id: u64, at: Vec2) -> bool {
        if self.close {
            self.members.contains(&Some(id))
        } else {
            at.is_finite() && self.center.distance_squared(at) <= WIDE_RADIUS * WIDE_RADIUS
        }
    }
    pub(crate) fn admits_pair(self, a: (u64, Vec2), b: (u64, Vec2)) -> bool {
        !self.single && self.admits(a.0, a.1) && self.admits(b.0, b.1)
    }
    pub(crate) fn close(self) -> bool {
        self.close
    }
    pub(crate) fn listener(self, normal_half_view: Vec2) -> (Vec2, Vec2) {
        if self.single {
            (self.center, Vec2::splat(160.))
        } else {
            (self.center, normal_half_view)
        }
    }
    pub(crate) fn scene(self) -> (u64, u32) {
        if !self.close {
            return (1, 1);
        }
        let mut key = if self.single { 7_u64 } else { 19_u64 };
        for id in self.members.into_iter().flatten() {
            key = key.rotate_left(19) ^ id.wrapping_mul(0x9e3779b97f4a7c15);
        }
        (key, 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspector_does_not_leak_a_close_neighbor_or_duet() {
        let center = Vec2::new(450., 450.);
        let listening = Listening::resolve(
            Listening::default(),
            Some((17, center)),
            Vec2::ZERO,
            999.,
            &[],
        );
        assert!(listening.admits(17, center));
        assert!(!listening.admits(20, center));
        assert!(!listening.admits_pair((17, center), (20, center)));
        assert_eq!(listening.listener(Vec2::ONE).0, center);
    }
    #[test]
    fn zoom_limits_group_to_three_with_hysteresis_and_stable_members() {
        let a = [
            (4, Vec2::X * 110.),
            (2, Vec2::X * 70.),
            (7, Vec2::X * 90.),
            (1, Vec2::X * 40.),
            (99, Vec2::X * 900.),
        ];
        let focus = Listening::resolve(Listening::default(), None, Vec2::ZERO, 365., &a);
        assert!(focus.admits_pair(a[1], a[3]));
        assert!(!focus.admits(a[0].0, a[0].1));
        assert!(!focus.admits(a[4].0, a[4].1));
        let before = focus.scene();
        let mut reversed = a;
        reversed.reverse();
        let still = Listening::resolve(focus, None, Vec2::ZERO, 425., &reversed);
        assert_eq!(before, still.scene());
        let wide = Listening::resolve(still, None, Vec2::ZERO, 500., &a);
        assert!(!wide.close());
        assert!(wide.admits(a[0].0, a[0].1));
        assert!(!wide.admits(a[4].0, a[4].1));
    }
}

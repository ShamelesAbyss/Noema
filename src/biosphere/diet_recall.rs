//! A short itinerary from paid meals, not a remote read of habitat stock.
use super::diet_decision::Food;
use noema_core::aetherium::RADIUS;
use serde::{Deserialize, Serialize};

const MAX_AGE: f64 = 85.;
const MAX_TRAVEL: f32 = 450.;
const ARRIVAL: f32 = 24.;
type Point = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    at: Point,
    seen: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub(super) struct DietRecall([Option<Site>; 2]);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    version: u8,
    sites: [Option<Site>; 2],
}

impl From<DietRecall> for Wire {
    fn from(recall: DietRecall) -> Self {
        Self {
            version: 1,
            sites: recall.0,
        }
    }
}
impl TryFrom<Wire> for DietRecall {
    type Error = &'static str;
    fn try_from(wire: Wire) -> Result<Self, Self::Error> {
        if wire.version != 1 || wire.sites.iter().flatten().any(|p| !valid(p.at, p.seen)) {
            return Err("invalid remembered food site");
        }
        Ok(Self(wire.sites))
    }
}

fn valid(at: Point, now: f64) -> bool {
    at.into_iter().all(|x| (-RADIUS..=RADIUS).contains(&x)) && (0. ..=31_536_000.).contains(&now)
}
fn index(food: Food) -> Option<usize> {
    match food {
        Food::Graze => Some(0),
        Food::Scavenge => Some(1),
        Food::Hunt => None,
    }
}
fn gap(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

impl DietRecall {
    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
    pub(super) fn remember_paid(&mut self, food: Food, at: Point, now: f64, gain: f32) {
        if !gain.is_finite() || gain <= 0. || !valid(at, now) {
            return;
        }
        if let Some(i) = index(food) {
            if self.0[i].is_none_or(|site| site.seen <= now) {
                self.0[i] = Some(Site { at, seen: now });
            }
        }
    }
    fn select(&self, food: Food, from: Point, now: f64) -> Option<Site> {
        let s = self.0[index(food)?]?;
        (valid(from, now) && (0. ..=MAX_AGE).contains(&(now - s.seen))).then_some(s)
    }
    pub(super) fn waypoint(&self, food: Food, from: Point, now: f64) -> Option<Point> {
        let s = self.select(food, from, now)?;
        let gap = gap(s.at, from);
        (gap > ARRIVAL * ARRIVAL && gap <= MAX_TRAVEL * MAX_TRAVEL).then_some(s.at)
    }
    pub(super) fn arrived_site(&self, food: Food, at: Point, now: f64) -> Option<Point> {
        let s = self.select(food, at, now)?;
        (gap(s.at, at) <= ARRIVAL * ARRIVAL).then_some(s.at)
    }
    pub(super) fn forget_empty_on_arrival(&mut self, food: Food, at: Point, now: f64) {
        if self.arrived_site(food, at, now).is_some() {
            if let Some(i) = index(food) {
                self.0[i] = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_paid_stationary_food_creates_a_bounded_route() {
        let mut r = DietRecall::default();
        r.remember_paid(Food::Hunt, [100., 0.], 20., 0.3);
        r.remember_paid(Food::Graze, [100., 0.], 20., 0.);
        assert!(r.is_empty());
        r.remember_paid(Food::Graze, [100., 0.], 20., 0.04);
        r.remember_paid(Food::Scavenge, [0., 200.], 21., 0.07);
        assert_eq!(r.waypoint(Food::Graze, [0.; 2], 22.), Some([100., 0.]));
        assert_eq!(r.waypoint(Food::Scavenge, [0.; 2], 22.), Some([0., 200.]));
        assert_eq!(r.waypoint(Food::Scavenge, [0.; 2], 107.), None);
        assert_eq!(r.waypoint(Food::Graze, [-400., 0.], 22.), None);
        r.forget_empty_on_arrival(Food::Graze, [0.; 2], 22.);
        assert!(r.waypoint(Food::Graze, [0.; 2], 22.).is_some());
        r.forget_empty_on_arrival(Food::Graze, [110., 0.], 22.);
        assert!(r.waypoint(Food::Graze, [0.; 2], 22.).is_none());
        let wire = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<DietRecall>(&wire).unwrap(), r);
        assert!(serde_json::from_str::<DietRecall>(
            r#"{"version":1,"sites":[{"at":[50000,0],"seen":1},null]}"#
        )
        .is_err());
    }
}

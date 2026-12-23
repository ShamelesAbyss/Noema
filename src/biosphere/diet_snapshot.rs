//! Versioned compact persistence of observed outcomes, never inherited.
use super::{
    diet_decision::{DietMemory, Food},
    diet_recall::DietRecall,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub(super) struct DietSnapshot(Wire);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    version: u8,
    rewards: [u32; 3],
    last: Option<u8>,
    #[serde(default)]
    meals: [u32; 3],
    #[serde(default, skip_serializing_if = "DietRecall::is_empty")]
    recall: DietRecall,
}

fn decode(last: Option<u8>) -> Option<Option<Food>> {
    Some(match last {
        None => None,
        Some(0) => Some(Food::Graze),
        Some(1) => Some(Food::Scavenge),
        Some(2) => Some(Food::Hunt),
        _ => return None,
    })
}

impl DietSnapshot {
    pub(super) fn capture(memory: &DietMemory, meals: [u32; 3], recall: DietRecall) -> Self {
        Self(Wire {
            version: 1,
            rewards: memory.rewards().map(f32::to_bits),
            last: memory.last_food().map(|food| match food {
                Food::Graze => 0,
                Food::Scavenge => 1,
                Food::Hunt => 2,
            }),
            meals,
            recall,
        })
    }

    pub(super) fn restore(self) -> (DietMemory, [u32; 3], DietRecall) {
        let w = self.0;
        (
            DietMemory::from_rewards(
                w.rewards.map(f32::from_bits),
                decode(w.last).expect("valid food"),
            )
            .expect("valid diet rewards"),
            w.meals,
            w.recall,
        )
    }
}

impl From<DietSnapshot> for Wire {
    fn from(snapshot: DietSnapshot) -> Self {
        snapshot.0
    }
}

impl TryFrom<Wire> for DietSnapshot {
    type Error = &'static str;
    fn try_from(w: Wire) -> Result<Self, Self::Error> {
        if w.version != 1
            || decode(w.last)
                .and_then(|last| DietMemory::from_rewards(w.rewards.map(f32::from_bits), last))
                .is_none()
            || w.last.is_some_and(|idx| w.meals[usize::from(idx)] == 0)
        {
            return Err("invalid diet checkpoint");
        }
        Ok(Self(w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_outcomes_survive_reload_and_bad_rewards_are_rejected() {
        let mem = DietMemory::from_rewards([0.12345, 0.9, 0.], Some(Food::Scavenge)).unwrap();
        let original = DietSnapshot::capture(&mem, [2, 7, 0], DietRecall::default());
        let wire = serde_json::to_string(&original).unwrap();
        let (restored, counts, _) = serde_json::from_str::<DietSnapshot>(&wire)
            .unwrap()
            .restore();
        assert_eq!(
            restored.rewards().map(f32::to_bits),
            mem.rewards().map(f32::to_bits)
        );
        assert!(matches!(restored.last_food(), Some(Food::Scavenge)));
        assert_eq!(counts, [2, 7, 0]);
        for bad in [
            r#"{"version":2,"rewards":[0,0,0],"last":null}"#,
            r#"{"version":1,"rewards":[2143289344,0,0],"last":null}"#,
            r#"{"version":1,"rewards":[0,0,0],"last":3}"#,
            r#"{"version":1,"rewards":[0,0,0],"last":2}"#,
        ] {
            assert!(serde_json::from_str::<DietSnapshot>(bad).is_err());
        }
    }
}

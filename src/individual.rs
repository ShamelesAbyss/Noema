//! Desktop Sanctuary identity. Neither a genome field nor an audio-routing handle.
use rand::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IndividualId([u8; 16]);

impl IndividualId {
    pub fn fresh() -> Self {
        loop {
            let bytes = rand::thread_rng().gen::<[u8; 16]>();
            if bytes != [0; 16] {
                return Self(bytes);
            }
        }
    }

    pub fn valid(self) -> bool {
        self.0 != [0; 16]
    }

    pub fn short(self) -> String {
        format!(
            "{:08X}",
            u32::from_be_bytes(self.0[..4].try_into().unwrap())
        )
    }
}

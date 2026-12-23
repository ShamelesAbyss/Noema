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

    #[cfg(target_os = "android")]
    pub(crate) fn biosphere(world_seed: u64, resident: u64) -> Self {
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&world_seed.to_be_bytes());
        bytes[8..].copy_from_slice(&resident.to_be_bytes());
        // Zero is the only reserved identity; remain stable over LOD transitions.
        if bytes == [0; 16] {
            bytes[0] = 1;
        }
        Self(bytes)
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

//! One versioned, bounded checkpoint for the simulated world, not user profiles.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

const SCHEMA: u32 = 1;
const GENERATOR: u32 = 1;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const LIVE: &str = "biosphere-v1.json";
const BACKUP: &str = "biosphere-v1.previous.json";

#[derive(Deserialize, Serialize)]
struct Envelope<T> {
    schema: u32,
    generator: u32,
    seed: u64,
    state: T,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn bounded(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.len() > MAX_BYTES {
        return Err(invalid("Invalid Biosphere checkpoint file"));
    }
    let mut b = Vec::with_capacity(meta.len() as usize);
    File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut b)?;
    if b.len() as u64 > MAX_BYTES {
        return Err(invalid("Biosphere checkpoint too large"));
    }
    Ok(b)
}

fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8], seed: u64) -> io::Result<T> {
    let e: Envelope<T> = serde_json::from_slice(bytes).map_err(io::Error::other)?;
    if e.schema != SCHEMA || e.generator != GENERATOR || e.seed != seed {
        return Err(invalid(
            "Biosphere checkpoint has a different seed or version",
        ));
    }
    Ok(e.state)
}

pub(crate) enum Open<T> {
    Fresh,
    Current(T),
    Recovered(T),
}

pub(crate) fn load<T: serde::de::DeserializeOwned>(root: &Path, seed: u64) -> io::Result<Open<T>> {
    let primary = bounded(&root.join(LIVE)).and_then(|b| decode(&b, seed));
    match primary {
        Ok(s) => Ok(Open::Current(s)),
        Err(primary_error) => match bounded(&root.join(BACKUP)).and_then(|b| decode(&b, seed)) {
            Ok(s) => Ok(Open::Recovered(s)),
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    && primary_error.kind() == io::ErrorKind::NotFound =>
            {
                Ok(Open::Fresh)
            }
            Err(_) => Err(primary_error),
        },
    }
}

fn replace(root: &Path, dest: &str, bytes: &[u8]) -> io::Result<()> {
    let nonce = ::rand::random::<u64>();
    let stage = root.join(format!(".{dest}.{nonce:016x}.pending"));
    let result = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&stage)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&stage, root.join(dest))?;
        #[cfg(unix)]
        File::open(root)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result
}

pub(crate) fn checkpoint<T: Serialize + serde::de::DeserializeOwned>(
    root: &Path,
    seed: u64,
    state: &T,
) -> io::Result<()> {
    let next = serde_json::to_vec(&Envelope {
        schema: SCHEMA,
        generator: GENERATOR,
        seed,
        state,
    })
    .map_err(io::Error::other)?;
    if next.len() as u64 > MAX_BYTES {
        return Err(invalid("Biosphere checkpoint too large"));
    }
    // Failed reads and foreign worlds are never silently replaced. Recovered
    // saves remain read-only until the UI offers an explicit recovery action.
    match bounded(&root.join(LIVE)) {
        Ok(current) => {
            decode::<T>(&current, seed)?;
            replace(root, BACKUP, &current)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if fs::symlink_metadata(root.join(BACKUP)).is_ok() {
                return Err(invalid(
                    "Recovery must be explicitly accepted before saving",
                ));
            }
        }
        Err(e) => return Err(e),
    }
    replace(root, LIVE, &next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_or_wrong_world_checkpoint_recovers_without_overwriting() {
        let root =
            std::env::temp_dir().join(format!("noema-bio-checkpoint-{}", ::rand::random::<u64>()));
        fs::create_dir(&root).unwrap();
        assert!(matches!(load::<u64>(&root, 41).unwrap(), Open::Fresh));
        checkpoint(&root, 41, &7_u64).unwrap();
        checkpoint(&root, 41, &8_u64).unwrap();
        assert!(matches!(load::<u64>(&root, 41).unwrap(), Open::Current(8)));
        assert!(load::<u64>(&root, 42).is_err());
        fs::write(root.join(LIVE), b"{truncated").unwrap();
        assert!(matches!(
            load::<u64>(&root, 41).unwrap(),
            Open::Recovered(7)
        ));
        assert!(checkpoint(&root, 41, &9_u64).is_err());
        assert_eq!(fs::read(root.join(LIVE)).unwrap(), b"{truncated");
        fs::remove_dir_all(root).unwrap();
    }
}

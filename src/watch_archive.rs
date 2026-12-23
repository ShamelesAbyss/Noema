//! Device-local seed allocation for the Android Living Jar entry point.
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

const LAST: &str = "living-jar-last-seed";
const DEFAULT_OLD_JAR: u64 = 41;
type Jar = (PathBuf, u64);

fn directory(files: &Path, seed: u64) -> PathBuf {
    files.join(format!("living-jar-{seed}"))
}

fn point_to(files: &Path, seed: u64) -> io::Result<()> {
    let tmp = files.join(format!(".{LAST}.{seed}.tmp"));
    let mut next = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result = (|| {
        writeln!(next, "{seed}")?;
        next.sync_all()?;
        fs::rename(&tmp, files.join(LAST))
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(target_os = "android")]
pub(crate) fn hatch(files: &Path) -> io::Result<Jar> {
    hatch_with(
        files,
        std::iter::repeat_with(::rand::random::<u64>).take(16),
    )
}

fn hatch_with(files: &Path, candidates: impl IntoIterator<Item = u64>) -> io::Result<Jar> {
    for seed in candidates {
        let base = directory(files, seed);
        match fs::create_dir(&base) {
            Ok(()) => {
                // Reserve the name atomically so a collision never opens an old world.
                // Initialization writes only inside our newly reserved private directory.
                let root = crate::aetherium::watch_session::initialize_root(&base, seed)?;
                point_to(files, seed)?;
                return Ok((root, seed));
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        ErrorKind::AlreadyExists,
        "No unused Living Jar seed",
    ))
}

#[cfg(target_os = "android")]
pub(crate) fn hatch_at(files: &Path, seed: u64) -> io::Result<Jar> {
    match hatch_with(files, [seed]) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => open(files, seed),
        other => other,
    }
}

#[cfg(target_os = "android")]
pub(crate) fn catalog(files: &Path) -> Vec<(u64, String)> {
    let mut entries = Vec::new();
    let Ok(children) = fs::read_dir(files) else {
        return entries;
    };
    for child in children.flatten().take(4096) {
        let name = child.file_name();
        let Some(seed) = name
            .to_str()
            .and_then(|n| n.strip_prefix("living-jar-"))
            .and_then(|n| n.parse::<u64>().ok())
        else {
            continue;
        };
        if existing(files, seed).is_ok() {
            let adjectives = ["Luminous", "Silent", "Wandering", "Ember", "Aural", "Deep"];
            let nouns = ["Canopy", "Delta", "Fen", "Basin", "Reach", "Bloom"];
            let naming = noema_core::SplitMix64::mix_u64(seed);
            entries.push((
                seed,
                format!(
                    "{} {}",
                    adjectives[naming as usize % adjectives.len()],
                    nouns[(naming >> 32) as usize % nouns.len()]
                ),
            ));
        }
    }
    entries.sort_unstable_by_key(|&(seed, _)| seed);
    entries
}

#[cfg(target_os = "android")]
pub(crate) fn open(files: &Path, seed: u64) -> io::Result<Jar> {
    let found = existing(files, seed)?;
    point_to(files, seed)?;
    Ok(found)
}

pub(crate) fn resume(files: &Path) -> io::Result<Jar> {
    let seed = match fs::read_to_string(files.join(LAST)) {
        Ok(value) => value
            .trim()
            .parse()
            .map_err(|_| io::Error::new(ErrorKind::InvalidData, "Invalid Living Jar seed"))?,
        Err(e) if e.kind() == ErrorKind::NotFound => DEFAULT_OLD_JAR,
        Err(e) => return Err(e),
    };
    existing(files, seed)
}

fn existing(files: &Path, seed: u64) -> io::Result<Jar> {
    let base = directory(files, seed);
    if !fs::symlink_metadata(&base)?.file_type().is_dir() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "Not a Living Jar"));
    }
    let root = crate::aetherium::watch_session::isolated_root(&base, seed)?;
    Ok((root, seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatches_skip_existing_world_and_resume_last_seed_without_changing_prior_map() {
        let tmp =
            std::env::temp_dir().join(format!("noema-jar-archive-{}", ::rand::random::<u64>()));
        fs::create_dir(&tmp).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let tmp = Cleanup(tmp);
        let files = tmp.0.as_path();
        assert_eq!(resume(files).unwrap_err().kind(), ErrorKind::NotFound);
        let a = hatch_with(files, [41]).unwrap();
        fs::write(a.0.join("canary"), b"untouched").unwrap();
        let b = hatch_with(files, [41, 771]).unwrap();
        assert_eq!(b.1, 771);
        assert_eq!(resume(files).unwrap(), b);
        assert_eq!(fs::read(a.0.join("canary")).unwrap(), b"untouched");
        let world_a = noema_core::aetherium::World::living(a.1);
        let world_b = noema_core::aetherium::World::living(b.1);
        assert_ne!(
            [world_a.river(0.), world_a.river(850.)],
            [world_b.river(0.), world_b.river(850.)]
        );
        assert_eq!(
            noema_core::aetherium::World::living(resume(files).unwrap().1).river(850.),
            world_b.river(850.)
        );
    }
}

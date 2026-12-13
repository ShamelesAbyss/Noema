//! Byte-preserving, deterministic snapshots of explicit noema-lab runs.
//! Same-directory hard-link publication is atomic create-not-replace. A
//! filesystem that cannot safely publish the staged file returns an error;
//! it never falls back to a partial copy or an overwriting rename.
use noema_core::SplitMix64;
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::{
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAGIC: &[u8; 8] = b"NOEMAS\x01\0";
const HEADER_BYTES: usize = 16;
const MAX_DESIGN: usize = 4096;
const MAX_REPORT: usize = 2 * 1024 * 1024;
const HASH_BYTES: usize = 32;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Design {
    initial_seed: u64,
    scenarios: u16,
    repeats: u8,
    epochs: u8,
}

#[derive(Deserialize)]
struct ReportIndex {
    schema: String,
    design: Design,
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    ordinal: u16,
    experiment: Experiment,
}
#[derive(Deserialize)]
struct Experiment {
    schema: String,
    config: noema_core::group_lab::GroupConfig,
}

pub(super) struct Archive {
    pub(super) design: Vec<u8>,
    pub(super) report: Vec<u8>,
    /// Digest of the versioned header, design, and report, excluding itself.
    pub(super) sha256: String,
}

fn malformed(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn validate(design_bytes: &[u8], report: &[u8]) -> io::Result<()> {
    if !(1..=MAX_DESIGN).contains(&design_bytes.len()) || !(1..=MAX_REPORT).contains(&report.len())
    {
        return Err(malformed("study payload outside size limits"));
    }
    let design: Design =
        serde_json::from_slice(design_bytes).map_err(|_| malformed("invalid study design JSON"))?;
    if !(1..=128).contains(&design.scenarios)
        || !(1..=32).contains(&design.repeats)
        || !(1..=16).contains(&design.epochs)
        || u32::from(design.scenarios) * u32::from(design.repeats) * u32::from(design.epochs)
            > 2_048
    {
        return Err(malformed("unbounded study design"));
    }
    let canonical = serde_json::to_vec(&design).map_err(io::Error::other)?;
    if canonical != design_bytes {
        return Err(malformed("study design JSON is not canonical"));
    }
    let report: ReportIndex =
        serde_json::from_slice(report).map_err(|_| malformed("invalid study report JSON"))?;
    if report.schema != "noema.multiverse.v1"
        || report.design != design
        || report.scenarios.len() != usize::from(design.scenarios)
    {
        return Err(malformed("study report does not match its design"));
    }
    let mut rng = SplitMix64::new(design.initial_seed);
    for (i, scenario) in report.scenarios.iter().enumerate() {
        let config = scenario.experiment.config;
        if scenario.experiment.schema != "noema.spatial-stations.v1"
            || usize::from(scenario.ordinal) != i
            || config.seed != rng.next_u64()
            || config.repeats != design.repeats
            || config.epochs != design.epochs
        {
            return Err(malformed("study report has invalid scenario indexing"));
        }
    }
    Ok(())
}

fn checksum(header: &[u8], design: &[u8], report: &[u8]) -> [u8; HASH_BYTES] {
    let mut hash = Context::new(&SHA256);
    for bytes in [header, design, report] {
        hash.update(bytes);
    }
    let mut array = [0; HASH_BYTES];
    array.copy_from_slice(hash.finish().as_ref());
    array
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut result, "{byte:02x}").expect("String accepts formatting");
    }
    result
}

struct Staged(PathBuf);
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn stage(parent: &Path) -> io::Result<(File, Staged)> {
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for _ in 0..64 {
        let serial = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(
            ".noema-study-{}-{tick:x}-{serial:x}.part",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, Staged(path))),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free staging name for study archive",
    ))
}

/// Create a new immutable-by-convention archive. The supplied canonical compact
/// design and the original report bytes are stored exactly, including newline
/// if present. Existing destination entries (including symlinks) are untouched.
pub(super) fn write_archive(path: &Path, design: &[u8], report: &[u8]) -> io::Result<String> {
    validate(design, report)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "study archive path must name a file",
        ));
    }
    if fs::symlink_metadata(path).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "study archive already exists",
        ));
    }
    let mut header = [0u8; HEADER_BYTES];
    header[..8].copy_from_slice(MAGIC);
    header[8..12].copy_from_slice(&(design.len() as u32).to_le_bytes());
    header[12..].copy_from_slice(&(report.len() as u32).to_le_bytes());
    let digest = checksum(&header, design, report);
    let (mut file, staging) = stage(parent)?;
    let result = (|| {
        file.write_all(&header)?;
        file.write_all(design)?;
        file.write_all(report)?;
        file.write_all(&digest)?;
        file.sync_all()
    })();
    drop(file);
    result?;
    // Unlike rename, this atomic final publication fails if path exists.
    fs::hard_link(&staging.0, path)?;
    Ok(hex(&digest))
}

pub(super) fn inspect(path: &Path) -> io::Result<Archive> {
    // Explicit regular files only: no sibling paths, extraction, or runtime
    // actions are derived from untrusted JSON.
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > (HEADER_BYTES + MAX_DESIGN + MAX_REPORT + HASH_BYTES) as u64
    {
        return Err(malformed("expected a bounded regular study archive"));
    }
    let mut file = File::open(path)?;
    let mut header = [0; HEADER_BYTES];
    file.read_exact(&mut header)?;
    if &header[..8] != MAGIC {
        return Err(malformed("unrecognized study archive format"));
    }
    let design_len = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
    let report_len = u32::from_le_bytes(header[12..].try_into().unwrap()) as usize;
    if !(1..=MAX_DESIGN).contains(&design_len)
        || !(1..=MAX_REPORT).contains(&report_len)
        || file.metadata()?.len() != (HEADER_BYTES + design_len + report_len + HASH_BYTES) as u64
    {
        return Err(malformed("invalid or truncated study archive frame"));
    }
    let mut design = vec![0; design_len];
    let mut report = vec![0; report_len];
    let mut expected = [0; HASH_BYTES];
    file.read_exact(&mut design)?;
    file.read_exact(&mut report)?;
    file.read_exact(&mut expected)?;
    if file.read(&mut [0])? != 0 || expected != checksum(&header, &design, &report) {
        return Err(malformed("study archive checksum mismatch"));
    }
    validate(&design, &report)?;
    Ok(Archive {
        design,
        report,
        sha256: hex(&expected),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let tick = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "noema-study-test-{}-{tick}-{}",
                std::process::id(),
                TEMP_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture() -> (Vec<u8>, Vec<u8>) {
        let seed = SplitMix64::new(99).next_u64();
        let design = Design {
            initial_seed: 99,
            scenarios: 1,
            repeats: 1,
            epochs: 1,
        };
        let experiment = noema_core::group_lab::run(noema_core::group_lab::GroupConfig {
            seed,
            repeats: 1,
            epochs: 1,
        })
        .unwrap();
        let report = json!({
            "schema":"noema.multiverse.v1", "design": design, "scenarios":[{"ordinal":0, "experiment":experiment}],
        });
        let mut report = serde_json::to_vec_pretty(&report).unwrap();
        report.push(b'\n');
        (serde_json::to_vec(&design).unwrap(), report)
    }

    #[test]
    fn immutable_exports_are_identical_and_existing_files_are_preserved() {
        let dir = TestDir::new();
        let a = dir.0.join("a.noema-study");
        let b = dir.0.join("b.noema-study");
        let (design, report) = fixture();
        let sha = write_archive(&a, &design, &report).unwrap();
        assert_eq!(
            write_archive(&a, &design, &report).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(write_archive(&b, &design, &report).unwrap(), sha);
        assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap());
        let roundtrip = inspect(&a).unwrap();
        assert_eq!(roundtrip.sha256, sha);
        assert_eq!(roundtrip.design, design);
        assert_eq!(roundtrip.report, report);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn concurrent_publishers_cannot_replace_the_winner() {
        let dir = TestDir::new();
        let path = dir.0.join("race.noema-study");
        let (design_a, bytes_a) = fixture();
        let (design_b, mut bytes_b) = fixture();
        // Different valid byte sequences and hence different framed hashes.
        bytes_b.push(b' ');
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| write_archive(&path, &design_a, &bytes_a));
            let b = scope.spawn(|| write_archive(&path, &design_b, &bytes_b));
            (a.join().unwrap(), b.join().unwrap())
        });
        let (winner, loser, report) = if a.is_ok() {
            (a, b, &bytes_a)
        } else {
            (b, a, &bytes_b)
        };
        assert_eq!(loser.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        let archive = inspect(&path).unwrap();
        assert_eq!(archive.sha256, winner.unwrap());
        assert_eq!(&archive.report, report);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn corrupt_truncated_and_mismatched_studies_fail_closed() {
        let dir = TestDir::new();
        let path = dir.0.join("study.noema-study");
        let (design, report) = fixture();
        write_archive(&path, &design, &report).unwrap();
        let exact = fs::read(&path).unwrap();
        fs::write(&path, &exact[..exact.len() - 1]).unwrap();
        assert!(inspect(&path).is_err());
        let mut tampered = exact;
        tampered[HEADER_BYTES] ^= 1;
        fs::write(&path, tampered).unwrap();
        assert!(inspect(&path).is_err());
        let bad = br#"{"initial_seed":10,"scenarios":1,"repeats":1,"epochs":1}"#;
        let replacement = dir.0.join("blocked.noema-study");
        assert!(write_archive(&replacement, bad, &report).is_err());
        assert!(!replacement.exists());
        // Passing checksum alone is not enough: a malformed payload with a
        // recomputed digest still must revalidate against its study design.
        let mut frame = [0u8; HEADER_BYTES];
        frame[..8].copy_from_slice(MAGIC);
        frame[8..12].copy_from_slice(&(bad.len() as u32).to_le_bytes());
        frame[12..].copy_from_slice(&(report.len() as u32).to_le_bytes());
        let digest = checksum(&frame, bad, &report);
        fs::write(&path, [&frame[..], bad, &report, &digest].concat()).unwrap();
        assert!(inspect(&path).is_err());
    }
}

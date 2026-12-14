//! Owner-selected originals only. The vault is unused until explicitly opened.
//! Records are local plaintext under OS file permissions, not an encrypted backup.
//! No indexing, external execution, media playback, or network code lives here.
use rand::{rngs::OsRng, RngCore};
use ring::digest::{digest, SHA256};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 8] = b"NMEM0001";
const MAX_RECORDS: usize = 128;
const MAX_SCANNED: usize = 1024;
const MAX_BYTES: usize = 24 * 1024 * 1024;
const MAX_TEXT: usize = 128 * 1024;
const MAX_LABEL: usize = 160;
const HEADER: usize = 55;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct MemoryId([u8; 16]);

impl fmt::Display for MemoryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl FromStr for MemoryId {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 32 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err("Invalid memory identifier.".into());
        }
        let mut id = [0; 16];
        for (i, b) in id.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16)
                .map_err(|_| "Invalid memory identifier.")?;
        }
        Ok(Self(id))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum MemoryKind {
    Text,
    Png,
    Jpeg,
    Wav,
    Flac,
    Ogg,
    Mp3,
    M4a,
}

impl MemoryKind {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Text => "txt",
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
        }
    }

    fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "txt" => Self::Text,
            "png" => Self::Png,
            "jpg" | "jpeg" => Self::Jpeg,
            "wav" => Self::Wav,
            "flac" => Self::Flac,
            "ogg" => Self::Ogg,
            "mp3" => Self::Mp3,
            "m4a" => Self::M4a,
            _ => return None,
        })
    }

    fn limit(self) -> usize {
        if self == Self::Text {
            MAX_TEXT
        } else {
            MAX_BYTES
        }
    }

    // Signature checks reject accidental mismatches, not malformed codec internals.
    fn recognises(self, b: &[u8]) -> bool {
        if b.is_empty() || b.len() > self.limit() {
            return false;
        }
        match self {
            Self::Text => std::str::from_utf8(b).is_ok_and(|s| {
                !s.trim().is_empty()
                    && !s
                        .chars()
                        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            }),
            Self::Png => b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR"),
            Self::Jpeg => b.starts_with(b"\xff\xd8\xff") && b.ends_with(b"\xff\xd9"),
            Self::Wav => b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WAVE"),
            Self::Flac => b.starts_with(b"fLaC") && b.len() >= 8,
            Self::Ogg => {
                b.starts_with(b"OggS")
                    && b.get(4) == Some(&0)
                    && (b.windows(8).take(256).any(|w| w == b"OpusHead")
                        || b.windows(7).take(256).any(|w| w == b"\x01vorbis"))
            }
            Self::Mp3 => {
                (b.starts_with(b"ID3") && b.len() >= 10)
                    || (b.len() >= 4 && b[0] == 0xff && b[1] & 0xe0 == 0xe0 && b[1] & 6 != 0)
            }
            Self::M4a => b.get(4..8) == Some(b"ftyp") && b.len() >= 16,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MemoryEntry {
    pub(crate) id: MemoryId,
    pub(crate) kind: MemoryKind,
    pub(crate) label: String,
    pub(crate) byte_len: u32,
    pub(crate) created_unix_s: u64,
}

#[derive(Default)]
pub(crate) struct ArchiveListing {
    pub(crate) entries: Vec<MemoryEntry>,
    pub(crate) skipped: usize,
}

pub(crate) struct MemoryArchive {
    root: PathBuf,
}

impl MemoryArchive {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Separate from NOEMA's --data-dir, companion bundle, and screenshots.
    pub(crate) fn default_private() -> Result<Self, String> {
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
        let base = base.ok_or("Cannot locate a private app data directory.")?;
        local_absolute(&base)?;
        Ok(Self::new(base.join("NOEMA").join("PrivateMemories")))
    }

    pub(crate) fn add_text(&self, label: &str, text: &str) -> Result<MemoryEntry, String> {
        self.store(label, MemoryKind::Text, text.as_bytes())
    }

    pub(crate) fn import_file(&self, source: &Path, label: &str) -> Result<MemoryEntry, String> {
        local_absolute(source)?;
        check_ancestors(source)?;
        let kind = source
            .extension()
            .and_then(|e| e.to_str())
            .and_then(MemoryKind::from_extension)
            .ok_or("Choose a TXT, PNG, JPEG, WAV, FLAC, OGG, MP3 or M4A file.")?;
        let file = open_regular(source)?;
        if file.metadata().map_err(io_error)?.len() > kind.limit() as u64 {
            return Err("The chosen file exceeds the archive size limit.".into());
        }
        let mut bytes = Vec::new();
        file.take(kind.limit() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        self.store(label, kind, &bytes)
    }

    pub(crate) fn list(&self) -> Result<ArchiveListing, String> {
        if !self.check_root(false)? {
            return Ok(ArchiveListing::default());
        }
        let mut result = ArchiveListing::default();
        for id in self.record_ids()? {
            match self.open_header(id) {
                Ok((e, _, _)) => result.entries.push(e),
                Err(_) => result.skipped += 1,
            }
        }
        result
            .entries
            .sort_by_key(|e| (std::cmp::Reverse(e.created_unix_s), e.id));
        Ok(result)
    }

    pub(crate) fn read(&self, id: MemoryId) -> Result<(MemoryEntry, Vec<u8>), String> {
        if !self.check_root(false)? {
            return Err("Private archive does not exist.".into());
        }
        let (entry, mut file, expected) = self.open_header(id)?;
        let mut bytes = Vec::with_capacity(entry.byte_len as usize);
        (&mut file)
            .take(u64::from(entry.byte_len) + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() != entry.byte_len as usize
            || digest(&SHA256, &bytes).as_ref() != expected
            || !entry.kind.recognises(&bytes)
        {
            return Err("Private memory is damaged or has changed.".into());
        }
        Ok((entry, bytes))
    }

    pub(crate) fn export(&self, id: MemoryId, destination: &Path) -> Result<(), String> {
        local_absolute(destination)?;
        check_ancestors(destination)?;
        let (entry, bytes) = self.read(id)?;
        if destination
            .extension()
            .and_then(|e| e.to_str())
            .and_then(MemoryKind::from_extension)
            != Some(entry.kind)
        {
            return Err(format!(
                "Choose a .{} destination for this original.",
                entry.kind.extension()
            ));
        }
        publish(destination, &[&bytes])
    }

    /// Explicit deletion of only the archive copy. Does not overwrite blocks or external backups.
    pub(crate) fn remove(&self, id: MemoryId) -> Result<(), String> {
        if !self.check_root(false)? {
            return Err("Private archive does not exist.".into());
        }
        let path = self.record_path(id);
        drop(open_regular(&path)?);
        fs::remove_file(path).map_err(io_error)
    }

    fn store(&self, label: &str, kind: MemoryKind, bytes: &[u8]) -> Result<MemoryEntry, String> {
        let label = label.trim();
        if !valid_label(label) {
            return Err("Use a short, nonempty label without control characters.".into());
        }
        if !kind.recognises(bytes) {
            return Err(
                "The original is empty, oversized, or does not match its supported format.".into(),
            );
        }
        self.check_root(true)?;
        if self.record_ids()?.len() >= MAX_RECORDS {
            return Err(
                "The private archive is full. Export or remove a copy before importing.".into(),
            );
        }
        let entry = MemoryEntry {
            id: random_id()?,
            kind,
            label: label.into(),
            byte_len: bytes.len() as u32,
            created_unix_s: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };
        let stamp = entry.created_unix_s.to_le_bytes();
        let lengths = [
            (label.len() as u16).to_le_bytes().as_slice(),
            entry.byte_len.to_le_bytes().as_slice(),
        ]
        .concat();
        let checksum = digest(&SHA256, bytes);
        publish(
            &self.record_path(entry.id),
            &[
                MAGIC,
                &[kind as u8],
                &stamp,
                &lengths,
                checksum.as_ref(),
                label.as_bytes(),
                bytes,
            ],
        )?;
        Ok(entry)
    }

    fn record_ids(&self) -> Result<Vec<MemoryId>, String> {
        let mut ids = Vec::new();
        for (count, next) in fs::read_dir(&self.root).map_err(io_error)?.enumerate() {
            if count >= MAX_SCANNED {
                return Err("Private archive directory contains too many entries.".into());
            }
            let next = next.map_err(io_error)?;
            if let Some(id) = next
                .file_name()
                .to_str()
                .and_then(|s| s.strip_suffix(".memory"))
                .and_then(|s| s.parse().ok())
            {
                ids.push(id);
            }
            if ids.len() > MAX_RECORDS {
                return Err("Private archive contains too many records.".into());
            }
        }
        Ok(ids)
    }

    fn record_path(&self, id: MemoryId) -> PathBuf {
        self.root.join(format!("{id}.memory"))
    }

    fn check_root(&self, create: bool) -> Result<bool, String> {
        local_absolute(&self.root)?;
        check_ancestors(&self.root)?;
        match fs::symlink_metadata(&self.root) {
            Ok(m) if m.is_dir() && !is_redirect(&m) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if m.permissions().mode() & 0o077 != 0 {
                        return Err(
                            "Private archive directory permissions must exclude other users."
                                .into(),
                        );
                    }
                }
                Ok(true)
            }
            Ok(_) => Err("Private archive path must be a regular directory, not a link.".into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !create {
                    return Ok(false);
                }
                let mut builder = fs::DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    builder.mode(0o700);
                }
                builder
                    .recursive(true)
                    .create(&self.root)
                    .map_err(io_error)?;
                if !self.check_root(false)? {
                    return Err("Private archive disappeared during creation.".into());
                }
                Ok(true)
            }
            Err(e) => Err(io_error(e)),
        }
    }

    fn open_header(&self, id: MemoryId) -> Result<(MemoryEntry, File, [u8; 32]), String> {
        let mut f = open_regular(&self.record_path(id))?;
        let mut h = [0; HEADER];
        f.read_exact(&mut h).map_err(io_error)?;
        if &h[..8] != MAGIC {
            return Err("Unknown private memory format.".into());
        }
        let kind = [
            MemoryKind::Text,
            MemoryKind::Png,
            MemoryKind::Jpeg,
            MemoryKind::Wav,
            MemoryKind::Flac,
            MemoryKind::Ogg,
            MemoryKind::Mp3,
            MemoryKind::M4a,
        ]
        .get(h[8] as usize)
        .copied()
        .ok_or("Invalid private memory type.")?;
        let created_unix_s = u64::from_le_bytes(h[9..17].try_into().unwrap());
        let label_size = u16::from_le_bytes(h[17..19].try_into().unwrap()) as usize;
        let byte_len = u32::from_le_bytes(h[19..23].try_into().unwrap());
        // Fixed fields end at byte 23; 32 additional bytes contain the digest.
        let expected: [u8; 32] = h[23..].try_into().unwrap();
        if label_size == 0
            || label_size > MAX_LABEL
            || byte_len == 0
            || byte_len as usize > kind.limit()
            || f.metadata().map_err(io_error)?.len()
                != HEADER as u64 + label_size as u64 + u64::from(byte_len)
        {
            return Err("Invalid private memory lengths.".into());
        }
        let mut label = vec![0; label_size];
        f.read_exact(&mut label).map_err(io_error)?;
        let label = String::from_utf8(label).map_err(|_| "Invalid private memory label.")?;
        if !valid_label(&label) {
            return Err("Invalid private memory label.".into());
        }
        Ok((
            MemoryEntry {
                id,
                kind,
                label,
                byte_len,
                created_unix_s,
            },
            f,
            expected,
        ))
    }
}

fn valid_label(label: &str) -> bool {
    !label.is_empty() && label.len() <= MAX_LABEL && !label.chars().any(char::is_control)
}

fn random_id() -> Result<MemoryId, String> {
    let mut data = [0; 16];
    OsRng
        .try_fill_bytes(&mut data)
        .map_err(|_| "Could not generate a private memory ID.")?;
    Ok(MemoryId(data))
}

fn io_error(e: io::Error) -> String {
    format!("Private file operation failed ({:?}).", e.kind())
}

fn local_absolute(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || path.components().any(|c| matches!(c, Component::ParentDir))
        || path.to_string_lossy().starts_with("//")
    {
        return Err("Choose an absolute local file path without parent traversal.".into());
    }
    #[cfg(windows)]
    if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return Err("Network, device, and extended Windows paths are not accepted.".into());
    }
    #[cfg(windows)]
    if path
        .components()
        .any(|c| matches!(c, Component::Normal(n) if n.to_string_lossy().contains(':')))
    {
        return Err("Alternate data streams are not accepted.".into());
    }
    Ok(())
}

fn is_redirect(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

fn check_ancestors(path: &Path) -> Result<(), String> {
    for parent in path.ancestors().skip(1).filter(|dir| dir.is_absolute()) {
        match fs::symlink_metadata(parent) {
            Ok(m) if m.is_dir() && !is_redirect(&m) => (),
            Ok(_) => return Err("The selected path passes through a link or non-directory.".into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(io_error(e)),
        }
    }
    Ok(())
}

fn open_regular(path: &Path) -> Result<File, String> {
    let m = fs::symlink_metadata(path).map_err(io_error)?;
    if !m.is_file() || is_redirect(&m) {
        return Err("Only regular local files are accepted.".into());
    }
    let file = File::open(path).map_err(io_error)?;
    if !file.metadata().map_err(io_error)?.is_file() {
        return Err("Only regular local files are accepted.".into());
    }
    Ok(file)
}

fn publish(destination: &Path, parts: &[&[u8]]) -> Result<(), String> {
    let staged = destination.with_file_name(format!(".noema-{}.tmp", random_id()?));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&staged).map_err(io_error)?;
    let written = parts
        .iter()
        .try_for_each(|p| file.write_all(p))
        .and_then(|()| file.sync_all());
    drop(file);
    let outcome = written.and_then(|()| fs::hard_link(&staged, destination));
    let _ = fs::remove_file(&staged);
    outcome.map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            "The existing file was not overwritten.".into()
        } else {
            io_error(e)
        }
    })?;
    #[cfg(unix)]
    if let Some(parent) = destination.parent() {
        File::open(parent)
            .and_then(|f| f.sync_all())
            .map_err(io_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("noema-memory-test-{}", random_id().unwrap()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn vault(&self) -> MemoryArchive {
            MemoryArchive::new(self.0.join("vault"))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn explicit_text_roundtrip_and_remove() {
        let tmp = Temp::new();
        let archive = tmp.vault();
        assert!(archive.list().unwrap().entries.is_empty());
        assert!(!archive.root.exists());
        let a = archive
            .add_text("  Test only  ", "Synthetic fixture.\n")
            .unwrap();
        let b = archive
            .add_text("Test only", "A separate fixture.")
            .unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(a.id.to_string().parse::<MemoryId>().unwrap(), a.id);
        assert_eq!(archive.list().unwrap().entries.len(), 2);
        assert_eq!(
            archive.read(a.id).unwrap(),
            (a, b"Synthetic fixture.\n".to_vec())
        );
        let id = b.id;
        archive.remove(id).unwrap();
        assert!(archive.read(id).is_err());
        assert_eq!(archive.list().unwrap().entries.len(), 1);
    }

    #[test]
    fn copies_opaque_local_file_and_never_overwrites_destination() {
        let tmp = Temp::new();
        let archive = tmp.vault();
        let source = tmp.0.join("placeholder.wav");
        let mut wav = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x02\0\0\0".to_vec();
        wav.extend_from_slice(&[0, 0]);
        fs::write(&source, &wav).unwrap();
        let record = archive.import_file(&source, "Silence fixture").unwrap();
        assert_eq!(record.kind, MemoryKind::Wav);
        let output = tmp.0.join("test-export.wav");
        archive.export(record.id, &output).unwrap();
        assert_eq!(fs::read(&output).unwrap(), wav);
        fs::write(&output, b"an existing file").unwrap();
        assert!(archive.export(record.id, &output).is_err());
        assert_eq!(fs::read(&output).unwrap(), b"an existing file");
        archive.remove(record.id).unwrap();
        assert_eq!(fs::read(&source).unwrap(), wav);
    }

    #[test]
    fn validates_local_paths_types_labels_and_sizes() {
        let tmp = Temp::new();
        let archive = tmp.vault();
        for path in [
            "https://example.invalid/test.wav",
            "../test.txt",
            "test.txt",
        ] {
            assert!(archive
                .import_file(Path::new(path), "Test fixture")
                .is_err());
        }
        assert!(archive
            .import_file(&tmp.0.join("../test.txt"), "Fixture")
            .is_err());
        assert!(archive.add_text("", "text").is_err());
        assert!(archive.add_text("label\n", "   ").is_err());
        assert!(archive.add_text("long", &"a".repeat(MAX_TEXT + 1)).is_err());
        assert!(archive.add_text("binary", "text\0content").is_err());
        assert!(archive.add_text("💜", "A Unicode text fixture.").is_ok());
        let wrong = tmp.0.join("not-an-image.png");
        fs::write(&wrong, b"plain text").unwrap();
        assert!(archive.import_file(&wrong, "Wrong format fixture").is_err());
        for id in ["../out", "1234", "ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ"] {
            assert!(id.parse::<MemoryId>().is_err());
        }
    }

    #[test]
    fn corrupted_record_is_not_loaded_or_silently_modified() {
        let tmp = Temp::new();
        let archive = tmp.vault();
        let a = archive.add_text("Test", "Plain text.").unwrap();
        let p = archive.record_path(a.id);
        let mut bytes = fs::read(&p).unwrap();
        *bytes.last_mut().unwrap() = b'!';
        fs::write(&p, &bytes).unwrap();
        assert!(archive.read(a.id).is_err());
        assert_eq!(fs::read(&p).unwrap(), bytes);
        fs::write(&p, b"incomplete").unwrap();
        assert_eq!(archive.list().unwrap().skipped, 1);
    }

    #[cfg(unix)]
    #[test]
    fn private_modes_and_symlink_rejection() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let tmp = Temp::new();
        let archive = tmp.vault();
        let a = archive.add_text("Test", "Fixture.").unwrap();
        assert_eq!(
            fs::metadata(&archive.root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(archive.record_path(a.id))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let fixture = tmp.0.join("source.txt");
        let link = tmp.0.join("link.txt");
        fs::write(&fixture, "Local synthetic fixture.").unwrap();
        symlink(&fixture, &link).unwrap();
        assert!(archive.import_file(&link, "Link fixture").is_err());
        assert!(archive.export(a.id, &link).is_err());
        let redirected = tmp.0.join("link-dir");
        symlink(&archive.root, &redirected).unwrap();
        assert!(MemoryArchive::new(redirected.clone()).list().is_err());
        assert!(archive.export(a.id, &redirected.join("copy.txt")).is_err());
    }
}

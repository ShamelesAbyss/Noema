use crate::{individual::IndividualId, refrain::Refrain, witness::Witness};
use noema_core::{format_hex_seed, SpecimenBundle};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualityPreset {
    Low,
    Balanced,
    High,
    Ultra,
}

impl QualityPreset {
    pub const ALL: [Self; 4] = [Self::Low, Self::Balanced, Self::High, Self::Ultra];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low (Eco)",
            Self::Balanced => "Balanced",
            Self::High => "High (Crisp)",
            Self::Ultra => "Ultra (1440p Luminous)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Balanced,
            Self::Balanced => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub fn glow_passes(self) -> bool {
        !matches!(self, Self::Low)
    }

    pub fn trail_limit(self) -> usize {
        match self {
            Self::Low => 4,
            Self::Balanced => 10,
            Self::High => 14,
            Self::Ultra => 18,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub quality: QualityPreset,
    pub master_volume: f32,
    pub muted: bool,
    pub minimal_hud: bool,
    pub max_organisms: usize,
    pub trail_opacity: f32,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub garden: crate::aeterna::GardenSettings,
}

fn default_ui_scale() -> f32 {
    1.2
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            quality: QualityPreset::High,
            master_volume: 0.78,
            muted: false,
            minimal_hud: false,
            max_organisms: 5,
            trail_opacity: 0.65,
            ui_scale: default_ui_scale(),
            garden: crate::aeterna::GardenSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedCollection {
    pub specimens: Vec<SpecimenBundle>,
    pub active_sanctuary: Vec<ActiveSpecimen>,
}

/// Flatten the historical bundle fields so older desktop builds can still
/// recover the DNA/profile. The optional identity never travels in a DNA export.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActiveSpecimen {
    #[serde(flatten)]
    pub bundle: SpecimenBundle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub individual_id: Option<IndividualId>,
    #[serde(default, skip_serializing_if = "Refrain::is_empty")]
    pub reply_evidence_v1: Refrain,
    #[serde(default, skip_serializing_if = "Witness::is_empty")]
    pub(crate) claim_evidence_v1: Witness,
}

impl ActiveSpecimen {
    pub(crate) fn new(
        bundle: SpecimenBundle,
        individual_id: IndividualId,
        reply_evidence_v1: Refrain,
        claim_evidence_v1: Witness,
    ) -> Self {
        Self {
            bundle,
            individual_id: Some(individual_id),
            reply_evidence_v1,
            claim_evidence_v1,
        }
    }
}

#[cfg(test)]
impl From<SpecimenBundle> for ActiveSpecimen {
    fn from(bundle: SpecimenBundle) -> Self {
        Self {
            bundle,
            individual_id: None,
            reply_evidence_v1: Refrain::default(),
            claim_evidence_v1: Witness::default(),
        }
    }
}

impl SavedCollection {
    fn validate_active_identities(
        &self,
    ) -> Result<std::collections::HashSet<IndividualId>, String> {
        let mut seen = std::collections::HashSet::new();
        for id in self
            .active_sanctuary
            .iter()
            .filter_map(|entry| entry.individual_id)
        {
            if !id.valid() || !seen.insert(id) {
                return Err("Invalid or duplicate individual identity".into());
            }
        }
        if self.active_sanctuary.iter().any(|a| {
            !a.reply_evidence_v1
                .validate(a.individual_id, a.bundle.profile.age_seconds)
        }) {
            return Err("Invalid persistent reply evidence".into());
        }
        if self.active_sanctuary.iter().any(|a| {
            !a.claim_evidence_v1
                .validate(a.individual_id, a.bundle.profile.age_seconds)
        }) {
            return Err("Invalid persistent claim evidence".into());
        }
        Ok(seen)
    }

    fn assign_legacy_identities(&mut self) -> Result<(), String> {
        let mut seen = self.validate_active_identities()?;
        for entry in &mut self.active_sanctuary {
            if entry.individual_id.is_none() {
                loop {
                    let id = IndividualId::fresh();
                    if seen.insert(id) {
                        entry.individual_id = Some(id);
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct PersistenceStore {
    root_dir: PathBuf,
    autosave: RefCell<AutosaveSlot>,
}

#[derive(Default)]
struct AutosaveSlot {
    active: Option<std::thread::JoinHandle<AutosaveReceipt>>,
    receipt: Option<AutosaveReceipt>,
}

pub(crate) struct AutosaveReceipt {
    pub(crate) world_error: Option<String>,
    pub(crate) storage_result: Result<(), String>,
}

impl Drop for PersistenceStore {
    fn drop(&mut self) {
        self.drain_autosave();
    }
}

/// One serial synthetic checkpoint in flight; there is no stale-work queue.
#[derive(Default)]
pub(crate) struct CheckpointWorker {
    active: Option<std::thread::JoinHandle<Result<CheckpointProof, String>>>,
}

#[derive(Serialize)]
pub(crate) struct CheckpointProof {
    pub(crate) frame: u32,
    world_clock: f32,
    world_ms: f64,
    collection_ms: f64,
    preferences_ms: f64,
    preferences_written: bool,
    total_ms: f64,
}

impl CheckpointWorker {
    pub(crate) fn schedule(
        &mut self,
        store: &PersistenceStore,
        frame: u32,
        world: crate::aetherium::Memory,
        collection: SavedCollection,
        settings: AppSettings,
        force_identical: bool,
    ) -> Result<bool, String> {
        let store = PersistenceStore::with_root(store.root_dir.clone());
        self.start(move || {
            store.measured_checkpoint(frame, &world, &collection, &settings, force_identical)
        })
    }

    fn start(
        &mut self,
        work: impl FnOnce() -> Result<CheckpointProof, String> + Send + 'static,
    ) -> Result<bool, String> {
        if self.active.is_some() {
            return Ok(false);
        }
        self.active = Some(
            std::thread::Builder::new()
                .name("noema-serial-checkpoint".into())
                .spawn(work)
                .map_err(|error| format!("Could not start checkpoint: {error}"))?,
        );
        Ok(true)
    }

    pub(crate) fn poll(&mut self) -> Result<Option<CheckpointProof>, String> {
        if self.active.as_ref().is_some_and(|job| job.is_finished()) {
            self.flush()
        } else {
            Ok(None)
        }
    }

    pub(crate) fn flush(&mut self) -> Result<Option<CheckpointProof>, String> {
        self.active
            .take()
            .map(|job| {
                job.join()
                    .map_err(|_| String::from("Checkpoint worker stopped unexpectedly"))?
            })
            .transpose()
    }
}

impl PersistenceStore {
    pub fn new() -> Self {
        Self::with_root(resolve_data_dir())
    }

    pub fn with_root(root_dir: PathBuf) -> Self {
        Self {
            root_dir,
            autosave: RefCell::default(),
        }
    }

    /// At most one owned snapshot is in flight. A busy tick leaves no queued
    /// copy: the caller can retry with fresh state on a later frame.
    pub(crate) fn try_autosave(
        &self,
        world: Option<&crate::aetherium::Memory>,
        collection: impl FnOnce() -> SavedCollection,
        settings: &AppSettings,
    ) -> Result<bool, String> {
        let mut slot = self.autosave.borrow_mut();
        if slot.active.is_some() || slot.receipt.is_some() {
            return Ok(false);
        }
        // A private handle with no active job lets the worker use exactly the
        // existing durable helpers without acquiring the UI-side barrier.
        let store = Self::with_root(self.root_dir.clone());
        let world = world.cloned();
        let collection = collection();
        let settings = settings.clone();
        slot.active = Some(
            std::thread::Builder::new()
                .name("noema-autosave".into())
                .spawn(move || AutosaveReceipt {
                    world_error: world.and_then(|state| store.save_aetherium(&state).err()),
                    storage_result: store
                        .save_collection(&collection)
                        .and_then(|()| store.save_settings(&settings)),
                })
                .map_err(|error| format!("Could not start autosave: {error}"))?,
        );
        Ok(true)
    }

    pub(crate) fn poll_autosave(&self) -> Option<AutosaveReceipt> {
        if self
            .autosave
            .borrow()
            .active
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            self.drain_autosave();
        }
        self.autosave.borrow_mut().receipt.take()
    }

    /// Manual work always follows an older background batch for this store.
    /// Preserve its outcome separately; a past world failure must not make
    /// an unrelated later settings write fail.
    pub(crate) fn drain_autosave(&self) {
        let mut slot = self.autosave.borrow_mut();
        if let Some(worker) = slot.active.take() {
            slot.receipt = Some(worker.join().unwrap_or_else(|_| AutosaveReceipt {
                world_error: None,
                storage_result: Err("Background autosave stopped unexpectedly".into()),
            }));
        }
    }

    /// Identical ordered durable operations in the inline and worker fixtures.
    /// Synthetic evidence aborts on the first failure; this is not the normal
    /// user's independent world and collection error-handling policy.
    pub(crate) fn measured_checkpoint(
        &self,
        frame: u32,
        world: &crate::aetherium::Memory,
        collection: &SavedCollection,
        settings: &AppSettings,
        force_identical: bool,
    ) -> Result<CheckpointProof, String> {
        let start = Instant::now();
        self.save_aetherium(world)?;
        let world_done = Instant::now();
        self.save_collection(collection)?;
        let collection_done = Instant::now();
        let preferences_written = self.save_settings_measured(settings, force_identical)?;
        let end = Instant::now();
        Ok(CheckpointProof {
            frame,
            world_clock: world.clock,
            world_ms: (world_done - start).as_secs_f64() * 1000.,
            collection_ms: (collection_done - world_done).as_secs_f64() * 1000.,
            preferences_ms: (end - collection_done).as_secs_f64() * 1000.,
            preferences_written,
            total_ms: (end - start).as_secs_f64() * 1000.,
        })
    }

    fn aetherium_backup(&self) -> PathBuf {
        self.root_dir.join("aetherium-v1.previous.json")
    }

    fn read_aetherium(path: &Path) -> Result<Option<(crate::aetherium::Memory, Vec<u8>)>, String> {
        if fs::symlink_metadata(path).is_ok_and(|m| m.len() > 4096) {
            return Err("AETHERIUM state exceeds size limit; retained unchanged".into());
        }
        let Some(raw) = read_optional(path)? else {
            return Ok(None);
        };
        if raw.len() > 4096 {
            return Err("AETHERIUM state exceeds size limit; retained unchanged".into());
        }
        let state: crate::aetherium::Memory = serde_json::from_slice(&raw)
            .map_err(|e| format!("Could not read AETHERIUM state: {e}"))?;
        if !state.valid() {
            return Err("Unknown or invalid AETHERIUM state; retained unchanged".into());
        }
        Ok(Some((state, raw)))
    }

    pub fn load_aetherium(&self) -> Result<crate::aetherium::Memory, String> {
        self.drain_autosave();
        if let Some((state, _)) = Self::read_aetherium(&self.root_dir.join("aetherium-v1.json"))? {
            Ok(state)
        } else {
            match fs::symlink_metadata(self.aetherium_backup()) {
                Ok(_) => Err("AETHERIUM primary missing; retained previous checkpoint".into()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Ok(crate::aetherium::Memory::default())
                }
                Err(e) => Err(format!("Could not check AETHERIUM recovery: {e}")),
            }
        }
    }

    pub fn load_aetherium_backup(&self) -> Result<Option<crate::aetherium::Memory>, String> {
        self.drain_autosave();
        Ok(Self::read_aetherium(&self.aetherium_backup())?.map(|(state, _)| state))
    }

    pub fn save_aetherium(&self, state: &crate::aetherium::Memory) -> Result<(), String> {
        self.drain_autosave();
        let path = self.root_dir.join("aetherium-v1.json");
        let prior = Self::read_aetherium(&path)?;
        if prior.is_none() {
            self.load_aetherium()?;
        }
        if !state.valid() {
            return Err("Invalid AETHERIUM state not saved".into());
        }
        let json = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        if json.len() > 4096 {
            return Err("AETHERIUM state exceeds save budget".into());
        }
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create world directory: {e}"))?;
        if let Some((_, previous)) = prior {
            if previous == json {
                return Ok(());
            }
            write_staged(&self.aetherium_backup(), &previous, false)?;
        }
        write_staged(&path, &json, false)
    }
    pub fn load_trail(&self) -> Result<crate::trail::Trail, String> {
        let path = self.root_dir.join("wikipedia-trail.json");
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > 8 * 1024 * 1024 {
                return Err("Wikipedia trail exceeds the local file budget.".into());
            }
        }
        match read_optional(&path)? {
            Some(bytes) => crate::trail::Trail::decode(&bytes),
            None => Ok(crate::trail::Trail::default()),
        }
    }

    pub fn save_trail(&self, trail: &crate::trail::Trail) -> Result<(), String> {
        self.load_trail()?;
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create data directory: {e}"))?;
        let json = serde_json::to_vec(trail)
            .map_err(|e| format!("Could not serialize Wikipedia trail: {e}"))?;
        write_staged(&self.root_dir.join("wikipedia-trail.json"), &json, false)
    }

    /// Create a fresh portable data folder; it is never applied to the running Sanctuary.
    pub fn snapshot(
        &self,
        settings: &AppSettings,
        collection: &SavedCollection,
        trail: &crate::trail::Trail,
    ) -> Result<PathBuf, String> {
        self.drain_autosave();
        self.load_collection()?;
        self.load_trail()?;
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let stem = format!(
            "sanctuary-{}-{}-{sequence}",
            unix_timestamp_now(),
            std::process::id()
        );
        let parent = self.root_dir.join("sanctuary-archives");
        fs::create_dir_all(&parent)
            .map_err(|e| format!("Could not create archive directory: {e}"))?;
        let staged = parent.join(format!("{stem}.partial"));
        let output = parent.join(stem);
        fs::create_dir(&staged).map_err(|e| format!("Could not reserve archive directory: {e}"))?;
        let snapshot = Self::with_root(staged.clone());
        snapshot.save_collection(collection)?;
        snapshot.save_settings(settings)?;
        snapshot.save_trail(trail)?;
        if fs::symlink_metadata(self.root_dir.join("aetherium-v1.json")).is_ok() {
            snapshot.save_aetherium(&self.load_aetherium()?)?;
        }
        let exports = self.exports_dir();
        let mut export_count = 0;
        let mut export_bytes = 0;
        if exports.is_dir() {
            fs::create_dir(snapshot.exports_dir())
                .map_err(|e| format!("Could not stage DNA exports: {e}"))?;
            for entry in
                fs::read_dir(&exports).map_err(|e| format!("Could not list DNA exports: {e}"))?
            {
                let entry = entry.map_err(|e| format!("Could not read DNA export listing: {e}"))?;
                let name = entry.file_name();
                if !name.to_string_lossy().ends_with(".noema.json") {
                    continue;
                }
                let metadata = fs::symlink_metadata(entry.path())
                    .map_err(|e| format!("Could not verify DNA export: {e}"))?;
                if !metadata.is_file() {
                    return Err("A DNA export isn't a regular file; archive left incomplete, original data kept.".into());
                }
                export_count += 1;
                export_bytes += metadata.len().min(128 * 1024 * 1024 + 1);
                if export_count > 4096 || export_bytes > 128 * 1024 * 1024 {
                    return Err("DNA exports exceed the archive budget; original data kept.".into());
                }
                fs::copy(entry.path(), snapshot.exports_dir().join(name))
                    .map_err(|e| format!("Could not copy a DNA export: {e}"))?;
            }
        }
        let marker = format!(
            "NOEMA Sanctuary snapshot v1\nOpen a second NOEMA session with --data-dir pointing at this folder.\nDNA export count: {export_count}\n"
        );
        write_staged(&staged.join("START-HERE.txt"), marker.as_bytes(), false)?;
        if output.exists() {
            return Err("An existing archive uses that name; original data kept.".into());
        }
        fs::rename(&staged, &output)
            .map_err(|e| format!("Could not finalize archive; original data kept: {e}"))?;
        Ok(output)
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.root_dir.join("exports")
    }

    pub fn screenshots_dir(&self) -> PathBuf {
        self.root_dir.join("screenshots")
    }

    pub fn load_settings(&self) -> AppSettings {
        self.drain_autosave();
        let path = self.root_dir.join("settings.json");
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return AppSettings {
                    garden: crate::aeterna::GardenSettings {
                        region_music: true,
                        region_volume: 0.65,
                        ..Default::default()
                    },
                    ..Default::default()
                };
            }
            Err(_) => return AppSettings::default(),
        };
        let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
        settings.master_volume = settings.master_volume.clamp(0.0, 1.0);
        settings.max_organisms = settings.max_organisms.clamp(1, 8);
        settings.trail_opacity = settings.trail_opacity.clamp(0.0, 1.0);
        settings.ui_scale = if settings.ui_scale.is_finite() {
            settings.ui_scale.clamp(0.8, 1.8)
        } else {
            default_ui_scale()
        };
        settings
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        self.save_settings_measured(settings, false).map(|_| ())
    }

    /// Returns whether a replacement was committed. Only the isolated live
    /// study forces unchanged bytes to be written as its historical control.
    pub(crate) fn save_settings_measured(
        &self,
        settings: &AppSettings,
        force_identical: bool,
    ) -> Result<bool, String> {
        self.drain_autosave();
        let json = serde_json::to_vec_pretty(settings)
            .map_err(|e| format!("Could not serialize settings: {e}"))?;
        // A corrupt or non-round-trippable candidate must not become a checkpoint.
        serde_json::from_slice::<AppSettings>(&json)
            .map_err(|e| format!("Invalid settings not saved: {e}"))?;
        let path = self.root_dir.join("settings.json");
        if let Some(old) = read_optional(&path)? {
            if !force_identical && old == json {
                return Ok(false);
            }
            serde_json::from_slice::<AppSettings>(&old)
                .map_err(|e| format!("Existing settings are unreadable; not overwritten: {e}"))?;
        }
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create settings directory: {e}"))?;
        write_staged(&path, &json, false)?;
        Ok(true)
    }

    fn collection_path(&self) -> PathBuf {
        self.root_dir.join("collection.json")
    }

    fn collection_backup_path(&self) -> PathBuf {
        self.root_dir.join("collection.json.bak")
    }

    fn read_collection_file(&self) -> Result<Option<Vec<u8>>, String> {
        let primary = self.collection_path();
        let backup = self.collection_backup_path();
        let raw = read_optional(&primary)
            .map_err(|e| format!("{e}. Collection left untouched; check {}", backup.display()))?;
        if raw.is_none() {
            match fs::symlink_metadata(&backup) {
                Ok(_) => {
                    return Err(format!(
                        "Collection file missing; backup retained at {}. Restore it before saving.",
                        backup.display()
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => {
                    return Err(format!(
                        "Cannot check collection backup {}: {e}",
                        backup.display()
                    ));
                }
            }
        }
        Ok(raw)
    }

    fn decode_collection(&self, raw: &[u8]) -> Result<SavedCollection, String> {
        let mut collection: SavedCollection = serde_json::from_slice(raw).map_err(|e| {
            format!(
                "Invalid collection {}; left untouched. Check backup {}: {e}",
                self.collection_path().display(),
                self.collection_backup_path().display()
            )
        })?;
        for bundle in collection.specimens.iter_mut().chain(
            collection
                .active_sanctuary
                .iter_mut()
                .map(|active| &mut active.bundle),
        ) {
            bundle.validate_and_migrate().map_err(|error| {
                format!(
                    "Collection {} left untouched: {error}",
                    self.collection_path().display()
                )
            })?;
        }
        collection.assign_legacy_identities().map_err(|error| {
            format!(
                "Collection {} left untouched: {error}",
                self.collection_path().display()
            )
        })?;
        Ok(collection)
    }

    pub fn load_collection(&self) -> Result<SavedCollection, String> {
        self.drain_autosave();
        let Some(raw) = self.read_collection_file()? else {
            return Ok(SavedCollection::default());
        };
        self.decode_collection(&raw)
    }

    pub fn save_collection(&self, collection: &SavedCollection) -> Result<(), String> {
        self.drain_autosave();
        collection.validate_active_identities()?;
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create data directory: {e}"))?;
        let json = serde_json::to_vec_pretty(collection)
            .map_err(|e| format!("Could not serialize collection: {e}"))?;
        if let Some(previous) = self.read_collection_file()? {
            self.decode_collection(&previous)?;
            if json == previous {
                return Ok(());
            }
            write_staged(&self.collection_backup_path(), &previous, false)?;
        }
        write_staged(&self.collection_path(), &json, false)
    }

    pub fn upsert_specimen(collection: &mut SavedCollection, bundle: SpecimenBundle) {
        if let Some(existing) = collection
            .specimens
            .iter_mut()
            .find(|b| b.genome.seed == bundle.genome.seed)
        {
            *existing = bundle;
        } else {
            collection.specimens.insert(0, bundle);
        }
    }

    pub fn insert_imported_specimen(
        collection: &mut SavedCollection,
        bundle: SpecimenBundle,
    ) -> Result<(), String> {
        if let Some(existing) = collection
            .specimens
            .iter()
            .find(|b| b.genome.seed == bundle.genome.seed)
        {
            if existing.genome == bundle.genome && existing.profile == bundle.profile {
                return Ok(());
            }
            return Err(format!(
                "DNA {} conflicts with a saved companion. Neither copy was overwritten.",
                bundle.seed_hex
            ));
        }
        collection.specimens.insert(0, bundle);
        Ok(())
    }

    pub fn export_bundle(&self, bundle: &SpecimenBundle) -> Result<PathBuf, String> {
        let dir = self.exports_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create exports dir: {e}"))?;
        let stem = format_hex_seed(bundle.genome.seed);
        let json = bundle.to_json_pretty()?;
        for version in 0..=9999 {
            let filename = if version == 0 {
                format!("{stem}.noema.json")
            } else {
                format!("{stem}-{version}.noema.json")
            };
            let path = dir.join(filename);
            if path.exists() {
                continue;
            }
            return write_staged(&path, json.as_bytes(), true).map(|()| path);
        }
        Err(format!(
            "Too many exports for seed {stem}; existing files were kept."
        ))
    }

    pub(crate) fn export_circuit(
        &self,
        seed: u64,
        data: &serde_json::Value,
    ) -> Result<PathBuf, String> {
        let dir = self.exports_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create exports dir: {e}"))?;
        let stem = format_hex_seed(seed);
        let bytes = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        for serial in 0..=9999 {
            let path = dir.join(format!("{stem}-{serial:04}.circuit.json"));
            if !path.exists() {
                return write_staged(&path, &bytes, true).map(|()| path);
            }
        }
        Err("Circuit atlas limit reached; existing files remain unchanged.".into())
    }

    pub(crate) fn export_experience(
        &self,
        archive: &noema_core::experience::Archive,
    ) -> Result<PathBuf, String> {
        let dir = self.root_dir.join("experience");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let bytes = archive.encode()?;
        for serial in 0..128 {
            let path = dir.join(format!(
                "{}-{serial:03}.experience.json",
                archive.seed_hex()
            ));
            if fs::symlink_metadata(&path).is_ok() {
                continue;
            }
            return write_staged(&path, &bytes, true).map(|()| path);
        }
        Err(
            "Experience archive limit reached for this genome; all previous versions were kept."
                .into(),
        )
    }

    pub(crate) fn review_experience(
        &self,
        genome: &noema_core::Genome,
    ) -> Result<noema_core::experience::Archive, String> {
        use noema_core::experience::{Archive, MAX_BYTES};
        let dir = self.root_dir.join("experience");
        let seed = format_hex_seed(genome.seed);
        for serial in (0..128).rev() {
            let path = dir.join(format!("{seed}-{serial:03}.experience.json"));
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.to_string()),
            };
            if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
                return Err(
                    "Experience archive is not a regular file or exceeds the byte budget.".into(),
                );
            }
            let mut bytes = Vec::new();
            fs::File::open(&path)
                .and_then(|file| file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            let archive = Archive::decode(&bytes)?;
            if !archive.matches_genome(genome) {
                return Err(
                    "Experience archive DNA differs from the active specimen; nothing was applied."
                        .into(),
                );
            }
            return Ok(archive);
        }
        Err(format!(
            "No experience archive for {seed} in {}",
            dir.display()
        ))
    }

    pub fn import_latest_export(&self) -> Result<SpecimenBundle, String> {
        let dir = self.exports_dir();
        let entries =
            fs::read_dir(&dir).map_err(|_| format!("No exports found in {}", dir.display()))?;
        let mut newest: Option<(SystemTime, PathBuf)> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".noema.json"))
            {
                if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                    continue;
                }
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                if newest
                    .as_ref()
                    .is_none_or(|(t, picked)| modified > *t || (modified == *t && path > *picked))
                {
                    newest = Some((modified, path));
                }
            }
        }
        let (_, path) =
            newest.ok_or_else(|| format!("No .noema.json files found in {}", dir.display()))?;
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        SpecimenBundle::from_json_str(&raw)
    }
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => Err(format!("{} is not a regular file", path.display())),
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|e| format!("Could not read {}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Could not inspect {}: {e}", path.display())),
    }
}

fn write_staged(path: &Path, bytes: &[u8], never_replace: bool) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("Invalid output path {}", path.display()))?;
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let staged = path.with_file_name(format!(
        ".{}.{}.{}.{sequence}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&staged)
        .map_err(|e| format!("Cannot stage {}: {e}", path.display()))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let installed = written.and_then(|()| {
        if never_replace {
            // A hard link makes publication atomic even when other processes export concurrently.
            // Unsupported filesystems fail closed instead of falling back to an overwriting rename.
            fs::hard_link(&staged, path)
        } else {
            fs::rename(&staged, path)
        }
    });
    let _ = fs::remove_file(&staged);
    installed.map_err(|e| format!("Could not commit {}: {e}", path.display()))?;
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        fs::File::open(parent)
            .and_then(|d| d.sync_all())
            .map_err(|e| format!("{} written, but directory sync failed: {e}", path.display()))?;
    }
    Ok(())
}

pub fn unix_timestamp_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn resolve_data_dir() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data-dir" {
            if let Some(path) = args.next().filter(|p| !p.trim().is_empty()) {
                return PathBuf::from(path);
            }
        }
    }

    default_data_dir()
}

#[cfg(target_os = "android")]
pub(crate) fn default_data_dir() -> PathBuf {
    crate::android_host::files_root().join("noema-desktop")
}

#[cfg(not(target_os = "android"))]
pub(crate) fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("NOEMA");
        }
    }

    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("noema");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local/share/noema");
        }
    }
    PathBuf::from(".noema_data")
}

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        macroquad::miniquad::window::clipboard_set(text);
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut child = Command::new("clip")
            .stdin(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Clipboard unavailable: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| format!("Clipboard write failed: {e}"))?;
        }
        let status = child
            .wait()
            .map_err(|e| format!("Clipboard process failed: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("Clipboard copy failed".to_string())
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        let tools: [(&str, &[&str]); 4] = [
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
            ("pbcopy", &[]),
        ];
        for (cmd, args) in tools {
            if let Ok(mut child) = Command::new(cmd).args(args).stdin(Stdio::piped()).spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().is_ok_and(|s| s.success()) {
                    return Ok(());
                }
            }
        }
        Err("No clipboard utility found".to_string())
    }
}

pub fn read_from_clipboard() -> Result<String, String> {
    #[cfg(target_os = "android")]
    {
        macroquad::miniquad::window::clipboard_get()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Clipboard empty".into())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Clipboard read failed: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            Err("Clipboard empty".to_string())
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        let tools: [(&str, &[&str]); 4] = [
            ("wl-paste", &[]),
            ("xclip", &["-selection", "clipboard", "-o"]),
            ("xsel", &["--clipboard", "--output"]),
            ("pbpaste", &[]),
        ];
        for (cmd, args) in tools {
            match Command::new(cmd).args(args).output() {
                Ok(out) if out.status.success() => {
                    return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
                }
                _ => {}
            }
        }
        Err("No clipboard utility found".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::{Genome, OrganismProfile};

    #[test]
    fn legacy_settings_keep_preferences_and_gain_readable_ui_scale() {
        let settings: AppSettings = serde_json::from_str(r#"{"quality":"Balanced","master_volume":0.3,"muted":true,"minimal_hud":false,"max_organisms":3,"trail_opacity":0.4}"#).unwrap();
        assert_eq!(settings.ui_scale, 1.2);
        assert_eq!(settings.quality, QualityPreset::Balanced);
        assert!(settings.muted);
    }

    #[test]
    fn stored_ui_scale_is_bounded_without_resetting_other_preferences() {
        let dir = std::env::temp_dir().join(format!(
            "noema_test_ui_scale_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = PersistenceStore::with_root(dir.clone());
        let mut settings = AppSettings {
            ui_scale: 8.0,
            muted: true,
            ..AppSettings::default()
        };
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.ui_scale, 1.8);
        assert!(loaded.muted);
        settings.ui_scale = 0.1;
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().ui_scale, 0.8);
        fs::remove_dir_all(dir).unwrap();
    }

    fn isolated_store(label: &str) -> (PersistenceStore, PathBuf) {
        let seq = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("noema-test-{label}-{}-{seq}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        (PersistenceStore::with_root(dir.clone()), dir)
    }

    #[test]
    fn identical_settings_do_not_replace_the_durable_checkpoint() {
        let (store, dir) = isolated_store("settings-no-duplicate-write");
        let mut settings = AppSettings::default();
        assert!(store.save_settings_measured(&settings, false).unwrap());
        let path = dir.join("settings.json");
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        file.set_times(fs::FileTimes::new().set_modified(past))
            .unwrap();
        drop(file);
        let old_stamp = fs::metadata(&path).unwrap().modified().unwrap();
        assert!(!store.save_settings_measured(&settings, false).unwrap());
        assert_eq!(old_stamp, fs::metadata(&path).unwrap().modified().unwrap());
        assert!(store.save_settings_measured(&settings, true).unwrap());
        assert_ne!(old_stamp, fs::metadata(&path).unwrap().modified().unwrap());

        settings.muted = !settings.muted;
        assert!(store.save_settings_measured(&settings, false).unwrap());
        assert_eq!(store.load_settings(), settings);
        fs::write(&path, b"{broken").unwrap();
        assert!(store.save_settings(&settings).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{broken");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn regional_score_is_a_fresh_install_default_not_a_migration_override() {
        let (store, dir) = isolated_store("first-run-sound");
        assert!(store.load_settings().garden.region_music);
        let saved = AppSettings {
            muted: true,
            ..AppSettings::default()
        };
        store.save_settings(&saved).unwrap();
        assert_eq!(store.load_settings(), saved);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn aetherium_state_is_separate_and_corrupt_world_is_never_overwritten() {
        let (store, dir) = isolated_store("aetherium");
        let mut expected = store.load_aetherium().unwrap();
        expected.advance(0.03);
        expected.field_disabled = true;
        store.save_aetherium(&expected).unwrap();
        assert!(store.load_aetherium().unwrap().field_disabled);
        assert_eq!(store.load_aetherium().unwrap().clock, expected.clock);
        assert!(!dir.join("collection.json").exists());
        let path = dir.join("aetherium-v1.json");
        let bad = b"{\"schema\":42}";
        fs::write(&path, bad).unwrap();
        assert!(store.save_aetherium(&expected).is_err());
        assert_eq!(fs::read(path).unwrap(), bad);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn aetherium_verified_recovery_keeps_both_previous_and_broken_primary() {
        let (store, dir) = isolated_store("aetherium-previous");
        let mut world = store.load_aetherium().unwrap();
        world.advance(0.03);
        store.save_aetherium(&world).unwrap();
        let first = world.clock;
        world.advance(0.03);
        store.save_aetherium(&world).unwrap();
        let backup = store.aetherium_backup();
        let good = fs::read(&backup).unwrap();
        store.save_aetherium(&world).unwrap();
        assert_eq!(store.load_aetherium_backup().unwrap().unwrap().clock, first);
        assert_eq!(fs::read(&backup).unwrap(), good);
        let primary = dir.join("aetherium-v1.json");
        let bad = b"{broken";
        fs::write(&primary, bad).unwrap();
        assert!(store.load_aetherium().is_err());
        assert!(store.save_aetherium(&world).is_err());
        assert_eq!(fs::read(&backup).unwrap(), good);
        assert_eq!(fs::read(&primary).unwrap(), bad);
        fs::remove_file(&primary).unwrap();
        assert!(store.save_aetherium(&world).is_err() && !primary.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checkpoint_poll_does_not_wait_or_queue_when_busy() {
        use std::sync::mpsc::channel;
        let (started, ready) = channel();
        let (unblock, blocked) = channel();
        let mut worker = CheckpointWorker::default();
        assert!(worker
            .start(move || {
                started.send(()).unwrap();
                blocked.recv().unwrap();
                Err("test write failure".into())
            })
            .unwrap());
        ready.recv().unwrap();
        assert!(worker.poll().unwrap().is_none());
        assert!(!worker
            .start(|| panic!("busy job must not be queued"))
            .unwrap());
        unblock.send(()).unwrap();
        assert_eq!(worker.flush().err().unwrap(), "test write failure");
        assert!(worker.flush().unwrap().is_none());
    }

    #[test]
    fn serial_checkpoint_preserves_manual_order_and_refuses_to_replace_corruption() {
        let (store, dir) = isolated_store("ordered-checkpoints");
        let mut world = store.load_aetherium().unwrap();
        world.advance(0.03);
        let first = world.clock;
        let mut worker = CheckpointWorker::default();
        let collection = SavedCollection::default();
        let settings = AppSettings::default();
        assert!(worker
            .schedule(
                &store,
                48,
                world.clone(),
                collection.clone(),
                settings.clone(),
                false
            )
            .unwrap());
        world.advance(0.03);
        let proof = worker.flush().unwrap().unwrap();
        assert_eq!(proof.frame, 48);
        assert_eq!(proof.world_clock, first);
        assert!(proof.preferences_written);
        assert_eq!(store.load_settings(), settings);
        store.save_aetherium(&world).unwrap();
        assert_eq!(store.load_aetherium().unwrap().clock, world.clock);
        assert_eq!(store.load_aetherium_backup().unwrap().unwrap().clock, first);
        let path = dir.join("aetherium-v1.json");
        fs::write(&path, b"{broken").unwrap();
        let before = fs::read(store.collection_path()).unwrap();
        let mut changed = collection;
        changed.specimens.push(specimen(7));
        assert!(worker
            .schedule(&store, 72, world, changed, settings, false)
            .unwrap());
        assert!(worker.flush().is_err());
        assert_eq!(fs::read(store.collection_path()).unwrap(), before);
        assert_eq!(fs::read(path).unwrap(), b"{broken");
        assert_eq!(store.load_aetherium_backup().unwrap().unwrap().clock, first);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn production_autosave_orders_explicit_writes_after_older_snapshots() {
        let (store, dir) = isolated_store("production-autosave-order");
        let mut world = store.load_aetherium().unwrap();
        world.advance(0.05);
        let saved_first = world.clock;
        let old_settings = store.load_settings();
        assert!(store
            .try_autosave(Some(&world), SavedCollection::default, &old_settings)
            .unwrap());
        assert!(!store
            .try_autosave(
                Some(&world),
                || panic!("busy scheduler must not clone"),
                &old_settings
            )
            .unwrap());
        let mut newer_settings = old_settings.clone();
        newer_settings.muted = !newer_settings.muted;
        store.save_settings(&newer_settings).unwrap();
        world.advance(0.05);
        store.save_aetherium(&world).unwrap();
        let newer_collection = SavedCollection {
            specimens: vec![specimen(5)],
            ..Default::default()
        };
        store.save_collection(&newer_collection).unwrap();
        let receipt = store.poll_autosave().unwrap();
        assert!(receipt.world_error.is_none() && receipt.storage_result.is_ok());
        assert!(store.poll_autosave().is_none());
        assert_eq!(store.load_settings(), newer_settings);
        assert_eq!(store.load_aetherium().unwrap().clock, world.clock);
        assert_eq!(
            store.load_aetherium_backup().unwrap().unwrap().clock,
            saved_first
        );
        assert_eq!(store.load_collection().unwrap().specimens.len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn production_autosave_reports_independent_failures_and_keeps_corrupt_files() {
        let (store, dir) = isolated_store("production-autosave-errors");
        let world = store.load_aetherium().unwrap();
        let mut settings = store.load_settings();
        let world_path = dir.join("aetherium-v1.json");
        fs::write(&world_path, b"{broken-world").unwrap();
        assert!(store
            .try_autosave(Some(&world), SavedCollection::default, &settings)
            .unwrap());
        store.drain_autosave();
        let receipt = store.poll_autosave().unwrap();
        assert!(receipt.world_error.is_some() && receipt.storage_result.is_ok());
        assert_eq!(fs::read(&world_path).unwrap(), b"{broken-world");
        let collection_path = store.collection_path();
        fs::write(&collection_path, b"{broken-collection").unwrap();
        let old_settings = settings.clone();
        settings.muted = !settings.muted;
        assert!(store
            .try_autosave(None, SavedCollection::default, &settings)
            .unwrap());
        store.drain_autosave();
        let receipt = store.poll_autosave().unwrap();
        assert!(receipt.world_error.is_none() && receipt.storage_result.is_err());
        assert_eq!(store.load_settings(), old_settings);
        assert_eq!(fs::read(&collection_path).unwrap(), b"{broken-collection");
        fs::remove_dir_all(dir).unwrap();
    }

    fn specimen(seed: u64) -> SpecimenBundle {
        let genome = Genome::from_seed(seed);
        let profile = OrganismProfile::new_for_genome(&genome, 1);
        SpecimenBundle::new(genome, profile)
    }

    #[test]
    fn corrupted_or_missing_primary_is_not_replaced_when_backup_exists() {
        let (store, dir) = isolated_store("collection-backup");
        let primary = store.collection_path();
        let backup = store.collection_backup_path();
        assert!(store.load_collection().unwrap().specimens.is_empty());

        let mut collection = SavedCollection::default();
        collection.specimens.push(specimen(4));
        store.save_collection(&collection).unwrap();
        assert!(!backup.exists());
        let original = fs::read(&primary).unwrap();
        // A no-op write must not rotate a useful backup.
        store.save_collection(&collection).unwrap();
        assert!(!backup.exists());

        collection.specimens.push(specimen(9));
        store.save_collection(&collection).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(store.load_collection().unwrap().specimens.len(), 2);

        let corrupt = b"{\"specimens\":";
        fs::write(&primary, corrupt).unwrap();
        assert!(store.load_collection().is_err());
        assert!(store.save_collection(&SavedCollection::default()).is_err());
        assert_eq!(fs::read(&primary).unwrap(), corrupt);
        assert_eq!(fs::read(&backup).unwrap(), original);
        fs::remove_file(&primary).unwrap();
        assert!(store.load_collection().is_err());
        assert!(store.save_collection(&SavedCollection::default()).is_err());
        assert!(!primary.exists());
        assert_eq!(fs::read(&backup).unwrap(), original);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_clone_identities_are_distinct_stable_and_not_in_dna_exports() {
        let (store, dir) = isolated_store("identity-legacy");
        let bundle = specimen(42);
        let legacy = SavedCollection {
            active_sanctuary: vec![bundle.clone().into(), bundle.clone().into()],
            ..SavedCollection::default()
        };
        let raw = serde_json::to_vec_pretty(&legacy).unwrap();
        fs::write(store.collection_path(), &raw).unwrap();
        let mut loaded = store.load_collection().unwrap();
        assert_eq!(fs::read(store.collection_path()).unwrap(), raw);
        let first = loaded.active_sanctuary[0].individual_id.unwrap();
        let second = loaded.active_sanctuary[1].individual_id.unwrap();
        assert_ne!(first, second);
        assert_eq!(loaded.active_sanctuary[0].bundle, bundle);
        assert_eq!(loaded.active_sanctuary[1].bundle, bundle);
        loaded.active_sanctuary.swap(0, 1);
        store.save_collection(&loaded).unwrap();
        assert_eq!(fs::read(store.collection_backup_path()).unwrap(), raw);
        let reload = store.load_collection().unwrap();
        assert_eq!(reload.active_sanctuary[0].individual_id, Some(second));
        assert_eq!(reload.active_sanctuary[1].individual_id, Some(first));
        assert!(!serde_json::to_string(&reload.active_sanctuary[1].bundle)
            .unwrap()
            .contains("individual_id"));
        loaded.active_sanctuary[1].individual_id = Some(second);
        assert!(store.save_collection(&loaded).is_err());
        let invalid = serde_json::to_vec_pretty(&loaded).unwrap();
        fs::write(store.collection_path(), &invalid).unwrap();
        assert!(store
            .load_collection()
            .unwrap_err()
            .contains("duplicate individual identity"));
        assert!(store.save_collection(&SavedCollection::default()).is_err());
        assert_eq!(fs::read(store.collection_path()).unwrap(), invalid);
        assert_eq!(fs::read(store.collection_backup_path()).unwrap(), raw);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn future_dna_blocks_autosave_without_touching_the_original_or_rotating_backup() {
        let (store, dir) = isolated_store("future-collection");
        for (label, version) in [("schema", 3), ("generator", 99)] {
            let mut bundle = specimen(42);
            if label == "schema" {
                bundle.schema = format!("noema.specimen.v{version}");
            } else {
                bundle.genome.generator_version = version;
            }
            let source = SavedCollection {
                active_sanctuary: vec![bundle.into()],
                ..SavedCollection::default()
            };
            let exact = serde_json::to_vec_pretty(&source).unwrap();
            fs::write(store.collection_path(), &exact).unwrap();
            assert!(store
                .load_collection()
                .err()
                .unwrap()
                .contains("Unsupported specimen"));
            assert!(store.save_collection(&SavedCollection::default()).is_err());
            assert_eq!(fs::read(store.collection_path()).unwrap(), exact);
            assert!(!store.collection_backup_path().exists());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn read_failures_do_not_override_the_collection_or_settings() {
        let (store, dir) = isolated_store("collection-read-failure");
        let primary = store.collection_path();
        fs::create_dir(&primary).unwrap();
        assert!(store.load_collection().is_err());
        assert!(store.save_collection(&SavedCollection::default()).is_err());
        assert!(primary.is_dir());
        let settings = dir.join("settings.json");
        fs::write(&settings, b"broken").unwrap();
        assert!(store.save_settings(&AppSettings::default()).is_err());
        assert_eq!(fs::read(&settings).unwrap(), b"broken");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn same_seed_exports_and_collection_imports_do_not_overwrite() {
        let (store, dir) = isolated_store("specimen-collision");
        let a = specimen(0xE011_FFFF_6FFF_E312);
        let mut b = a.clone();
        b.profile.custom_name = Some("An alternate profile".to_owned());
        let first_file = store.export_bundle(&a).unwrap();
        let second_file = store.export_bundle(&b).unwrap();
        assert_ne!(first_file, second_file);
        assert_eq!(
            SpecimenBundle::from_json_str(&fs::read_to_string(first_file).unwrap()).unwrap(),
            a
        );
        assert_eq!(
            SpecimenBundle::from_json_str(&fs::read_to_string(second_file).unwrap()).unwrap(),
            b
        );

        let mut collection = SavedCollection::default();
        PersistenceStore::insert_imported_specimen(&mut collection, a.clone()).unwrap();
        PersistenceStore::insert_imported_specimen(&mut collection, a.clone()).unwrap();
        assert!(PersistenceStore::insert_imported_specimen(&mut collection, b).is_err());
        assert_eq!(collection.specimens, vec![a]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn portable_snapshot_reopens_without_changing_original_files() {
        let (store, root) = isolated_store("portable-snapshot");
        let settings = AppSettings {
            muted: true,
            ..AppSettings::default()
        };
        let g = Genome::from_seed(137);
        let bundle = SpecimenBundle::new(g.clone(), OrganismProfile::new_for_genome(&g, 5));
        let mut state = SavedCollection::default();
        state.active_sanctuary.push(bundle.clone().into());
        store.save_collection(&state).unwrap();
        let dna = store.export_bundle(&bundle).unwrap();
        let dna_name = dna.file_name().unwrap().to_owned();
        let original_bytes = fs::read(store.collection_path()).unwrap();
        let path = store
            .snapshot(&settings, &state, &crate::trail::Trail::default())
            .unwrap();
        let archive = PersistenceStore::with_root(path.clone());
        assert_eq!(
            archive.load_collection().unwrap().active_sanctuary[0]
                .bundle
                .genome,
            bundle.genome
        );
        assert!(archive.load_settings().muted);
        assert_eq!(
            fs::read(dna).unwrap(),
            fs::read(archive.exports_dir().join(dna_name)).unwrap()
        );
        assert!(path.join("START-HERE.txt").exists());
        assert_eq!(fs::read(store.collection_path()).unwrap(), original_bytes);
        assert_ne!(
            store
                .snapshot(&settings, &state, &crate::trail::Trail::default())
                .unwrap(),
            path
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn persistence_roundtrips_settings_collection_and_exports() {
        let dir = std::env::temp_dir().join(format!("noema_test_persist_{}", unix_timestamp_now()));
        let _ = fs::remove_dir_all(&dir);
        let store = PersistenceStore::with_root(dir.clone());

        let settings = AppSettings {
            quality: QualityPreset::Ultra,
            master_volume: 0.42,
            muted: true,
            minimal_hud: true,
            max_organisms: 6,
            trail_opacity: 0.8,
            ui_scale: 1.4,
            garden: crate::aeterna::GardenSettings {
                reduced_motion: true,
                cue: 2,
                weather: crate::aeterna_audio::Weather::Rain,
                weather_only: true,
                region_music: true,
                region_volume: 0.4,
                region_music_nature: false,
                ..Default::default()
            },
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings(), settings);

        let genome = Genome::from_seed(0x1122_3344_5566_7788);
        let profile = OrganismProfile::new_for_genome(&genome, 1_765_000_000);
        let bundle = SpecimenBundle::new(genome.clone(), profile);

        let mut collection = SavedCollection::default();
        PersistenceStore::upsert_specimen(&mut collection, bundle.clone());
        collection.active_sanctuary.push(bundle.clone().into());
        store.save_collection(&collection).unwrap();

        let loaded = store.load_collection().unwrap();
        assert_eq!(loaded.specimens.len(), 1);
        assert_eq!(loaded.specimens[0].genome.seed, genome.seed);
        assert_eq!(loaded.active_sanctuary.len(), 1);

        let exported_path = store.export_bundle(&bundle).unwrap();
        assert!(exported_path.exists());
        let imported = store.import_latest_export().unwrap();
        assert_eq!(imported.genome, genome);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_world_autosave_reopens_without_changing_dna_or_garden_preferences() {
        let (store, dir) = isolated_store("symbiogenesis-legacy-roundtrip");
        let world_path = dir.join("aetherium-v1.json");
        let legacy_world =
            br#"{"schema":1,"seed":37,"clock":17.25,"visited":3,"field_disabled":true}"#;
        fs::write(&world_path, legacy_world).unwrap();

        let bundle = specimen(0x5359_4d42_494f);
        let legacy_collection = SavedCollection {
            specimens: vec![bundle.clone()],
            active_sanctuary: vec![bundle.clone().into(), bundle.clone().into()],
        };
        let legacy_collection_bytes = serde_json::to_vec_pretty(&legacy_collection).unwrap();
        fs::write(store.collection_path(), &legacy_collection_bytes).unwrap();
        let export_path = store.export_bundle(&bundle).unwrap();
        let export_bytes = fs::read(&export_path).unwrap();

        // This synthetic setting changes only local presentation, never a real memorial.
        let settings = AppSettings {
            muted: true,
            garden: crate::aeterna::GardenSettings {
                reduced_motion: true,
                weather: crate::aeterna_audio::Weather::Rain,
                ..Default::default()
            },
            ..AppSettings::default()
        };
        store.save_settings(&settings).unwrap();
        let settings_path = dir.join("settings.json");
        let settings_bytes = fs::read(&settings_path).unwrap();

        let mut world = store.load_aetherium().unwrap();
        let collection = store.load_collection().unwrap();
        assert_eq!(fs::read(&world_path).unwrap(), legacy_world);
        assert_eq!(
            fs::read(store.collection_path()).unwrap(),
            legacy_collection_bytes
        );
        let ids: Vec<_> = collection
            .active_sanctuary
            .iter()
            .map(|active| active.individual_id.unwrap())
            .collect();
        assert_ne!(ids[0], ids[1]);

        world.advance(0.02);
        assert!(world.record_site(907));
        assert!(store
            .try_autosave(Some(&world), || collection, &settings)
            .unwrap());
        store.drain_autosave();
        let receipt = store.poll_autosave().unwrap();
        assert!(receipt.world_error.is_none() && receipt.storage_result.is_ok());

        let reopened = PersistenceStore::with_root(dir.clone());
        let reopened_world = reopened.load_aetherium().unwrap();
        assert_eq!(reopened_world.seed, 37);
        assert_eq!(reopened_world.clock, world.clock);
        assert!(reopened_world.field_disabled && reopened_world.has_site(907));
        assert_eq!(serde_json::to_value(&reopened_world).unwrap()["visited"], 3);
        assert_eq!(fs::read(reopened.aetherium_backup()).unwrap(), legacy_world);
        let reopened_collection = reopened.load_collection().unwrap();
        assert_eq!(reopened_collection.specimens, vec![bundle.clone()]);
        assert_eq!(reopened_collection.active_sanctuary.len(), 2);
        for (active, id) in reopened_collection.active_sanctuary.iter().zip(ids) {
            assert_eq!(active.bundle, bundle);
            assert_eq!(active.individual_id, Some(id));
        }
        assert_eq!(fs::read(&export_path).unwrap(), export_bytes);
        assert_eq!(fs::read(&settings_path).unwrap(), settings_bytes);
        assert_eq!(reopened.load_settings(), settings);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn experience_versions_are_read_only_and_do_not_touch_saved_dna() {
        let (store, dir) = isolated_store("experience");
        let g = noema_core::microfauna::Form::Ant.generate(51);
        let mut journal = noema_core::experience::Journal::default();
        let first = store.export_experience(&journal.archive(&g, 10)).unwrap();
        let bytes = fs::read(&first).unwrap();
        journal.evidence(1, true, false);
        let second = store.export_experience(&journal.archive(&g, 11)).unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read(&first).unwrap(), bytes);
        assert_eq!(store.review_experience(&g).unwrap().observations().len(), 1);
        let mut conflict = g.clone();
        conflict.sonic.fm_ratio += 0.02;
        assert!(store.review_experience(&conflict).is_err());
        assert!(!dir.join("collection.json").exists());
        fs::write(&second, b"broken").unwrap();
        assert!(store.review_experience(&g).is_err());
        assert_eq!(fs::read(&second).unwrap(), b"broken");
        assert_eq!(fs::read(first).unwrap(), bytes);
        fs::remove_dir_all(dir).unwrap();
    }
}

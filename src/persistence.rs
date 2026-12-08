use noema_core::{format_hex_seed, SpecimenBundle};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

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
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedCollection {
    pub specimens: Vec<SpecimenBundle>,
    pub active_sanctuary: Vec<SpecimenBundle>,
}

pub struct PersistenceStore {
    root_dir: PathBuf,
}

impl PersistenceStore {
    pub fn new() -> Self {
        Self {
            root_dir: resolve_data_dir(),
        }
    }

    #[cfg(test)]
    pub fn with_root(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.root_dir.join("exports")
    }

    pub fn screenshots_dir(&self) -> PathBuf {
        self.root_dir.join("screenshots")
    }

    pub fn load_settings(&self) -> AppSettings {
        let path = self.root_dir.join("settings.json");
        let Ok(raw) = fs::read_to_string(path) else {
            return AppSettings::default();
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
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create settings directory: {e}"))?;
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Could not serialize settings: {e}"))?;
        fs::write(self.root_dir.join("settings.json"), json)
            .map_err(|e| format!("Could not write settings.json: {e}"))
    }

    pub fn load_collection(&self) -> SavedCollection {
        let path = self.root_dir.join("collection.json");
        let Ok(raw) = fs::read_to_string(path) else {
            return SavedCollection::default();
        };
        let mut col: SavedCollection = serde_json::from_str(&raw).unwrap_or_default();
        for b in col
            .specimens
            .iter_mut()
            .chain(col.active_sanctuary.iter_mut())
        {
            b.genome.migrate();
            b.genome.validate_bounds();
        }
        col
    }

    pub fn save_collection(&self, collection: &SavedCollection) -> Result<(), String> {
        fs::create_dir_all(&self.root_dir)
            .map_err(|e| format!("Could not create data directory: {e}"))?;
        let json = serde_json::to_string_pretty(collection)
            .map_err(|e| format!("Could not serialize collection: {e}"))?;
        fs::write(self.root_dir.join("collection.json"), json)
            .map_err(|e| format!("Could not write collection.json: {e}"))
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
            if collection.specimens.len() > 256 {
                collection.specimens.truncate(256);
            }
        }
    }

    pub fn export_bundle(&self, bundle: &SpecimenBundle) -> Result<PathBuf, String> {
        let dir = self.exports_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create exports dir: {e}"))?;
        let filename = format!("{}.noema.json", format_hex_seed(bundle.genome.seed));
        let path = dir.join(filename);
        let json = bundle.to_json_pretty()?;
        fs::write(&path, json).map_err(|e| format!("Failed to write export file: {e}"))?;
        Ok(path)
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
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                if newest.as_ref().is_none_or(|(t, _)| modified > *t) {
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

    #[cfg(not(target_os = "windows"))]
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

    #[cfg(not(target_os = "windows"))]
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
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings(), settings);

        let genome = Genome::from_seed(0x1122_3344_5566_7788);
        let profile = OrganismProfile::new_for_genome(&genome, 1_765_000_000);
        let bundle = SpecimenBundle::new(genome.clone(), profile);

        let mut collection = SavedCollection::default();
        PersistenceStore::upsert_specimen(&mut collection, bundle.clone());
        collection.active_sanctuary.push(bundle.clone());
        store.save_collection(&collection).unwrap();

        let loaded = store.load_collection();
        assert_eq!(loaded.specimens.len(), 1);
        assert_eq!(loaded.specimens[0].genome.seed, genome.seed);
        assert_eq!(loaded.active_sanctuary.len(), 1);

        let exported_path = store.export_bundle(&bundle).unwrap();
        assert!(exported_path.exists());
        let imported = store.import_latest_export().unwrap();
        assert_eq!(imported.genome, genome);

        let _ = fs::remove_dir_all(&dir);
    }
}

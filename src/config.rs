//! Persisted user preferences (editor and Java package settings).
//!
//! Settings live in a small JSON file in the platform's user configuration
//! directory. Every field is optional so missing values fall back to the
//! application defaults and older or partial files keep loading.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const APP_DIR: &str = "stark-code";
const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedSettings {
    pub editor_font_size: Option<u16>,
    pub editor_word_wrap: Option<bool>,
    pub java_toolchain: Option<String>,
    pub java_enabled: Option<bool>,
}

/// Location of the settings file for the current platform, if a home or
/// configuration directory can be determined.
pub fn settings_path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_DIR)
                .join(SETTINGS_FILE),
        )
    } else if cfg!(windows) {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|home| PathBuf::from(home).join("AppData").join("Roaming"))
        })?;
        Some(base.join(APP_DIR).join(SETTINGS_FILE))
    } else {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join(APP_DIR).join(SETTINGS_FILE))
    }
}

/// Read settings from `path`. Missing, unreadable or malformed files yield
/// `None` so the caller can fall back to defaults.
pub fn load_from(path: &Path) -> Option<PersistedSettings> {
    let contents = fs::read_to_string(path).ok()?;
    serde_json::from_str(&contents).ok()
}

/// Load the settings for the current user, falling back to defaults.
pub fn load() -> PersistedSettings {
    settings_path()
        .as_deref()
        .and_then(load_from)
        .unwrap_or_default()
}

/// Persist `settings` to `path`, creating parent directories as needed.
pub fn save_to(path: &Path, settings: &PersistedSettings) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// Save the settings for the current user. Errors are ignored: failing to
/// persist a preference should never interrupt editing.
pub fn save(settings: &PersistedSettings) {
    if let Some(path) = settings_path() {
        let _ = save_to(&path, settings);
    }
}

#[cfg(test)]
mod tests {
    use super::{PersistedSettings, load_from, save_to};

    #[test]
    fn settings_round_trip_through_a_file() {
        let directory = tempfile::tempdir().expect("create temp directory");
        let path = directory.path().join("nested").join("settings.json");
        let settings = PersistedSettings {
            editor_font_size: Some(17),
            editor_word_wrap: Some(false),
            java_toolchain: Some("/opt/jdk/bin/java".to_string()),
            java_enabled: Some(false),
        };

        save_to(&path, &settings).expect("save settings");
        assert_eq!(load_from(&path), Some(settings));
    }

    #[test]
    fn missing_or_partial_files_fall_back_to_defaults() {
        let directory = tempfile::tempdir().expect("create temp directory");
        let missing = directory.path().join("missing.json");
        assert_eq!(load_from(&missing), None);

        let partial = directory.path().join("partial.json");
        std::fs::write(&partial, r#"{ "editor_font_size": 18 }"#).expect("write partial settings");
        let loaded = load_from(&partial).expect("partial settings load");
        assert_eq!(loaded.editor_font_size, Some(18));
        assert_eq!(loaded.editor_word_wrap, None);
        assert_eq!(loaded.java_toolchain, None);
        assert_eq!(loaded.java_enabled, None);

        let malformed = directory.path().join("malformed.json");
        std::fs::write(&malformed, "not json").expect("write malformed settings");
        assert_eq!(load_from(&malformed), None);
    }
}

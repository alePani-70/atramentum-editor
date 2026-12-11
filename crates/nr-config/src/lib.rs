//! nr-config - Configuration management for Atramentum
//!
//! Manages user settings, key bindings, recent files, and session state.
//! Settings are stored in TOML files and support hot-reloading.

mod keybindings;
mod session;
mod settings;

pub use keybindings::{Action, KeyBindings, KeyChord};
pub use session::{DocumentState, Session};
pub use settings::{
    EditorSettings, FileSettings, SearchSettings, Settings, ThemeSettings, UISettings,
    UpdateSettings,
};

use std::path::{Path, PathBuf};
use tracing::{error, info, warn};

/// Manages all configuration for the editor
pub struct ConfigManager {
    /// User settings
    pub settings: Settings,
    /// Key bindings
    pub keybindings: KeyBindings,
    /// Current session
    pub session: Session,
    /// Configuration directory
    config_dir: PathBuf,
}

impl ConfigManager {
    /// Initialize configuration, loading from disk or using defaults
    pub fn new() -> Self {
        let config_dir = get_config_dir();

        // First run after the NotepadRust -> Atramentum rename: carry the old
        // settings, session, keybindings and user themes over.
        if let Some(legacy) = config_dir.parent().map(|p| p.join(LEGACY_CONFIG_DIR_NAME)) {
            migrate_legacy_config(&legacy, &config_dir);
        }

        // Ensure config directory exists
        if let Err(e) = std::fs::create_dir_all(&config_dir) {
            warn!("Failed to create config directory: {}", e);
        }

        let settings = Self::load_settings(&config_dir);
        let keybindings = Self::load_keybindings(&config_dir);
        let session = Self::load_session(&config_dir);

        info!("Configuration loaded from {:?}", config_dir);

        Self {
            settings,
            keybindings,
            session,
            config_dir,
        }
    }

    /// Save all configuration to disk
    pub fn save(&self) {
        if let Err(e) = self.save_settings() {
            error!("Failed to save settings: {}", e);
        }
        if let Err(e) = self.save_keybindings() {
            error!("Failed to save keybindings: {}", e);
        }
        if let Err(e) = self.save_session() {
            error!("Failed to save session: {}", e);
        }
    }

    /// Get the configuration directory path
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    // --- Private helpers ---

    fn load_settings(config_dir: &Path) -> Settings {
        let path = config_dir.join("settings.toml");
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match toml::from_str(&content) {
                    Ok(settings) => return settings,
                    Err(e) => warn!("Failed to parse settings.toml: {}", e),
                },
                Err(e) => warn!("Failed to read settings.toml: {}", e),
            }
        }
        Settings::default()
    }

    fn save_settings(&self) -> Result<(), ConfigError> {
        let path = self.config_dir.join("settings.toml");
        let content = toml::to_string_pretty(&self.settings)
            .map_err(|e| ConfigError::SerializeError(e.to_string()))?;
        write_atomic(&path, &content)
    }

    fn save_keybindings(&self) -> Result<(), ConfigError> {
        let path = self.config_dir.join("keybindings.toml");
        let content = toml::to_string_pretty(&self.keybindings)
            .map_err(|e| ConfigError::SerializeError(e.to_string()))?;
        write_atomic(&path, &content)
    }

    fn load_keybindings(config_dir: &Path) -> KeyBindings {
        let path = config_dir.join("keybindings.toml");
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match toml::from_str::<KeyBindings>(&content) {
                    Ok(mut kb) => {
                        kb.merge_missing_defaults();
                        return kb;
                    }
                    Err(e) => warn!("Failed to parse keybindings.toml: {}", e),
                },
                Err(e) => warn!("Failed to read keybindings.toml: {}", e),
            }
        }
        KeyBindings::default()
    }

    fn load_session(config_dir: &Path) -> Session {
        let path = config_dir.join("session.toml");
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match toml::from_str(&content) {
                    Ok(session) => return session,
                    Err(e) => warn!("Failed to parse session.toml: {}", e),
                },
                Err(e) => warn!("Failed to read session.toml: {}", e),
            }
        }
        Session::default()
    }

    fn save_session(&self) -> Result<(), ConfigError> {
        let path = self.config_dir.join("session.toml");
        let content = toml::to_string_pretty(&self.session)
            .map_err(|e| ConfigError::SerializeError(e.to_string()))?;
        write_atomic(&path, &content)
    }
}

/// Write a file atomically: write to a temp file in the same directory, then
/// rename over the target, so a crash mid-write cannot corrupt the config.
fn write_atomic(path: &Path, content: &str) -> Result<(), ConfigError> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| ConfigError::IoError(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| ConfigError::IoError(e.to_string()))?;
    Ok(())
}

impl Default for ConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Get the platform-specific configuration directory.
///
/// Falls back to a subdirectory of the system temp dir (never the process
/// working directory) when no platform config dir is available.
fn get_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(CONFIG_DIR_NAME)
}

/// Name of the configuration folder under `%APPDATA%`.
const CONFIG_DIR_NAME: &str = "Atramentum";
/// Folder used before the editor was renamed from NotepadRust.
const LEGACY_CONFIG_DIR_NAME: &str = "NotepadRust";
/// Runtime-only files that must not be carried over.
const MIGRATION_SKIP: &[&str] = &["instance.lock"];

/// Copy the legacy config folder to `new` if `new` doesn't exist yet.
///
/// The old folder is left untouched (an older build may still use it). If
/// the copy fails half-way, the partial new folder is removed so the next
/// launch retries. Returns true if a migration happened.
fn migrate_legacy_config(legacy: &Path, new: &Path) -> bool {
    if new.exists() || !legacy.is_dir() {
        return false;
    }
    match copy_dir_recursive(legacy, new) {
        Ok(()) => {
            info!("Migrated configuration from {:?} to {:?}", legacy, new);
            true
        }
        Err(e) => {
            warn!("Failed to migrate configuration from {:?}: {}", legacy, e);
            let _ = std::fs::remove_dir_all(new);
            false
        }
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if MIGRATION_SKIP.iter().any(|s| name == *s) {
            continue;
        }
        let target = dst.join(&name);
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_config_once() {
        let root = std::env::temp_dir().join(format!("nr-config-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let legacy = root.join("NotepadRust");
        let new = root.join("Atramentum");
        std::fs::create_dir_all(legacy.join("themes")).unwrap();
        std::fs::write(
            legacy.join("settings.toml"),
            "[editor]
font_size = 20.0
",
        )
        .unwrap();
        std::fs::write(legacy.join("themes").join("mine.toml"), "x").unwrap();
        std::fs::write(
            legacy.join("instance.lock"),
            "1
token
",
        )
        .unwrap();

        assert!(migrate_legacy_config(&legacy, &new));
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "[editor]
font_size = 20.0
"
        );
        assert!(new.join("themes").join("mine.toml").is_file());
        assert!(!new.join("instance.lock").exists());
        assert!(
            legacy.join("settings.toml").is_file(),
            "legacy folder is kept"
        );

        // Never overwrites an existing new folder.
        std::fs::write(legacy.join("settings.toml"), "changed").unwrap();
        assert!(!migrate_legacy_config(&legacy, &new));
        assert_ne!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "changed"
        );

        // Nothing to migrate.
        assert!(!migrate_legacy_config(
            &root.join("missing"),
            &root.join("other")
        ));
        assert!(!root.join("other").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn settings_partial_toml_uses_defaults() {
        // A settings file with a single key must not discard everything else.
        let s: Settings = toml::from_str("[editor]\nfont_size = 20.0\n").unwrap();
        assert_eq!(s.editor.font_size, 20.0);
        assert_eq!(s.editor.tab_size, 4); // default preserved
        assert!(s.ui.show_status_bar); // default preserved
        assert_eq!(s.theme.name, "Kraken's Nap");
    }

    #[test]
    fn settings_empty_toml_is_all_defaults() {
        let s: Settings = toml::from_str("").unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn session_partial_toml_uses_defaults() {
        let s: Session = toml::from_str("active_document = 2\n").unwrap();
        assert_eq!(s.active_document, 2);
        assert_eq!(s.version, "1.0");
        assert!(!s.sidebar_visible);
        assert!(s.open_documents.is_empty());
    }

    #[test]
    fn session_sidebar_hidden_when_missing_or_unreadable() {
        let dir = std::env::temp_dir().join(format!("nr-config-sidebar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.toml");

        // No session file at all
        std::fs::remove_file(&path).ok();
        assert!(!ConfigManager::load_session(&dir).sidebar_visible);

        // Corrupt / unparsable file
        std::fs::write(&path, "this is [not valid toml").unwrap();
        assert!(!ConfigManager::load_session(&dir).sidebar_visible);

        // Wrong type for the key itself
        std::fs::write(&path, "sidebar_visible = \"yes\"\n").unwrap();
        assert!(!ConfigManager::load_session(&dir).sidebar_visible);

        // Valid saved value is honoured
        std::fs::write(&path, "sidebar_visible = true\n").unwrap();
        assert!(ConfigManager::load_session(&dir).sidebar_visible);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn document_state_partial() {
        let d: DocumentState = toml::from_str("path = \"/tmp/a.rs\"\n").unwrap();
        assert_eq!(d.path, "/tmp/a.rs");
        assert_eq!(d.title, "Untitled");
        assert!(!d.modified);
    }

    #[test]
    fn write_atomic_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nr-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.toml");
        write_atomic(&path, "a = 1\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 1\n");
        // Overwrite existing file
        write_atomic(&path, "a = 2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 2\n");
        assert!(
            !dir.join("test.tmp").exists(),
            "temp file must be renamed away"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Configuration-related errors
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("IO error: {0}")]
    IoError(String),

    #[error("Serialization error: {0}")]
    SerializeError(String),
}

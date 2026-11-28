//! nr-theme - Theme engine for NotepadRust
//!
//! Manages syntax highlighting color schemes and UI theming.
//! Supports 13 built-in themes and custom user-defined themes.
//! Themes are loaded from TOML files and can be hot-swapped at runtime.

mod builtin_themes;
mod theme;

pub use theme::{EditorColors, SyntaxColors, Theme, UIColors};

use std::collections::HashMap;
use std::path::Path;
use tracing::info;

/// Manages all available themes and the active theme
pub struct ThemeManager {
    /// All loaded themes by name
    themes: HashMap<String, Theme>,
    /// Currently active theme name
    active: String,
}

impl ThemeManager {
    /// Create a new theme manager with built-in themes loaded
    pub fn new() -> Self {
        let mut themes = HashMap::new();

        // Load all built-in themes
        for theme in builtin_themes::all_builtin_themes() {
            let name = theme.name.clone();
            themes.insert(name, theme);
        }

        Self {
            themes,
            active: "Deep Sea".to_string(),
        }
    }

    /// Load a theme from a TOML file
    pub fn load_from_file(&mut self, path: &Path) -> Result<String, ThemeError> {
        let content =
            std::fs::read_to_string(path).map_err(|e| ThemeError::IoError(e.to_string()))?;

        let theme: Theme =
            toml::from_str(&content).map_err(|e| ThemeError::ParseError(e.to_string()))?;

        let name = theme.name.clone();
        info!("Loaded theme '{}' from {:?}", name, path);
        self.themes.insert(name.clone(), theme);
        Ok(name)
    }

    /// Get the currently active theme.
    ///
    /// Falls back to "Deep Sea", then "Dark+", then to any loaded theme, then
    /// (only for a completely empty manager) to a lazily-built default — never
    /// panics.
    pub fn active_theme(&self) -> &Theme {
        self.themes
            .get(&self.active)
            .or_else(|| self.themes.get("Deep Sea"))
            .or_else(|| self.themes.get("Dark+"))
            .or_else(|| self.themes.values().next())
            .unwrap_or_else(|| {
                static DEFAULT_THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
                DEFAULT_THEME.get_or_init(Theme::default)
            })
    }

    /// Get a theme by name
    pub fn get_theme(&self, name: &str) -> Option<&Theme> {
        self.themes.get(name)
    }

    /// Set the active theme by name
    pub fn set_active(&mut self, name: &str) -> Result<(), ThemeError> {
        if self.themes.contains_key(name) {
            info!("Switching to theme '{}'", name);
            self.active = name.to_string();
            Ok(())
        } else {
            Err(ThemeError::ThemeNotFound(name.to_string()))
        }
    }

    /// List all available theme names
    pub fn list_themes(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.themes.keys().map(|s| s.as_str()).collect();
        names.sort();
        names
    }

    /// Check if the active theme is dark
    pub fn is_dark(&self) -> bool {
        self.active_theme().is_dark
    }
}

impl Default for ThemeManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_themes_load() {
        let tm = ThemeManager::new();
        assert_eq!(tm.list_themes().len(), 18);
        assert_eq!(tm.active_theme().name, "Deep Sea");
    }

    #[test]
    fn doc_comment_and_builtin_type_colors_reachable() {
        let tm = ThemeManager::new();
        for name in tm.list_themes() {
            let t = tm.get_theme(name).unwrap();
            assert_eq!(
                t.syntax_color("comment.doc"),
                crate::theme::hex_to_color32(&t.syntax_colors.comment_doc).unwrap(),
                "{name}: comment.doc must map to the comment_doc field"
            );
            assert_eq!(
                t.syntax_color("type.builtin"),
                crate::theme::hex_to_color32(&t.syntax_colors.type_builtin).unwrap(),
                "{name}: type.builtin must map to the type_builtin field"
            );
        }
    }

    #[test]
    fn partial_theme_toml_uses_defaults() {
        // A user theme file missing most fields must still load.
        let t: Theme = toml::from_str("name = \"Minimal\"\nis_dark = true\n").unwrap();
        assert_eq!(t.name, "Minimal");
        assert!(t.is_dark);
        // Missing colors fall back through the accessor defaults.
        let _ = t.editor_bg_color();
        let _ = t.syntax_color("keyword");
    }
}

/// Errors that can occur in theme operations
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("Theme not found: {0}")]
    ThemeNotFound(String),

    #[error("Failed to parse theme: {0}")]
    ParseError(String),

    #[error("IO error: {0}")]
    IoError(String),
}

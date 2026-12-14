//! nr-theme - Theme engine for Atramentum
//!
//! Manages syntax highlighting color schemes and UI theming.
//! Supports 19 built-in themes and custom user-defined themes.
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
            active: "Kraken's Nap".to_string(),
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
    /// Falls back to "Kraken's Nap", then "Midnight Oil", then to any loaded theme, then
    /// (only for a completely empty manager) to a lazily-built default — never
    /// panics.
    pub fn active_theme(&self) -> &Theme {
        self.themes
            .get(&self.active)
            .or_else(|| self.themes.get("Kraken's Nap"))
            .or_else(|| self.themes.get("Midnight Oil"))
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

    /// Set the active theme by name.
    ///
    /// A built-in theme name from v0.4.2 or earlier (e.g. `"Deep Sea"`) that no loaded theme
    /// uses any more resolves to the built-in theme's new name, so settings
    /// saved by older versions keep the theme the user picked.
    pub fn set_active(&mut self, name: &str) -> Result<(), ThemeError> {
        let resolved = if self.themes.contains_key(name) {
            name
        } else {
            legacy_theme_name(name)
                .filter(|new| self.themes.contains_key(*new))
                .ok_or_else(|| ThemeError::ThemeNotFound(name.to_string()))?
        };
        info!("Switching to theme '{}'", resolved);
        self.active = resolved.to_string();
        Ok(())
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

/// Maps a built-in theme name used up to v0.4.2 to its current name.
///
/// "Inferno" maps to "Ember Latte" (the red-brown palette that carried the
/// Inferno name), not to the newer "Dragon's Breath".
pub fn legacy_theme_name(old: &str) -> Option<&'static str> {
    Some(match old {
        "Dark+" => "Midnight Oil",
        "Light+" => "Clotted Cream",
        "Pastel" => "Bubblegum Breeze",
        "Pastel Dreams" => "Unicorn Nap",
        "Solarized Dark" => "Moonlit Lagoon",
        "Solarized Light" => "Sandcastle Siesta",
        "Light Classic" => "Grandpa's Spreadsheet",
        "Warm Modern" => "Fireside Slippers",
        "GitHub Dark" => "Octopus Ink",
        "Catppuccin Mocha" => "Shrinking Violet",
        "Deep Sea" => "Kraken's Nap",
        "Inferno" => "Ember Latte",
        "Forest" => "Moss & Mischief",
        "Colorful" => "Parrot Party",
        "Gruvbox Dark" => "Burnt Toast",
        "Gruvbox Light" => "Grandma's Kitchen",
        "Tangerine Cream" => "Orange Panic",
        "Sunset Lantern" => "Firefly Dusk",
        _ => return None,
    })
}

impl Default for ThemeManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2 contrast ratio between two opaque colors.
    fn contrast(a: ecolor::Color32, b: ecolor::Color32) -> f32 {
        fn lum(c: ecolor::Color32) -> f32 {
            let ch = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        }
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Perceptual distance (CIE76 ΔE) between two opaque colors: 0 = identical,
    /// roughly 2.3 = just noticeable, < 24 = easy to confuse as syntax colors.
    fn delta_e(a: ecolor::Color32, b: ecolor::Color32) -> f32 {
        fn lab(c: ecolor::Color32) -> (f32, f32, f32) {
            let lin = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            let (r, g, b) = (lin(c.r()), lin(c.g()), lin(c.b()));
            let x = (r * 0.4124 + g * 0.3576 + b * 0.1805) / 0.95047;
            let y = r * 0.2126 + g * 0.7152 + b * 0.0722;
            let z = (r * 0.0193 + g * 0.1192 + b * 0.9505) / 1.08883;
            let f = |t: f32| {
                if t > 0.008856 {
                    t.powf(1.0 / 3.0)
                } else {
                    7.787 * t + 16.0 / 116.0
                }
            };
            let (x, y, z) = (f(x), f(y), f(z));
            (116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z))
        }
        let (la, aa, ba) = lab(a);
        let (lb, ab, bb) = lab(b);
        ((la - lb).powi(2) + (aa - ab).powi(2) + (ba - bb).powi(2)).sqrt()
    }

    /// Orange Panic keeps its palette exactly as designed (see
    /// Doc/Themes-Design.md), so it is exempt from the syntax and
    /// selection checks below.
    const PALETTE_EXEMPT: &str = "Orange Panic";

    /// The tokenizer emits only these six syntax token colors; a difference
    /// below ΔE 24 makes one token look like another at editor size, even when
    /// each color passes the contrast check on its own. Plain text is included
    /// so comments cannot drift into the code color again.
    #[test]
    fn emitted_syntax_colors_are_distinguishable() {
        const EMITTED: [&str; 6] = ["keyword", "comment", "string", "number", "type", "function"];
        let tm = ThemeManager::new();
        for name in tm.list_themes() {
            let t = tm.get_theme(name).unwrap();
            let mut colors: Vec<(&str, ecolor::Color32)> =
                EMITTED.iter().map(|k| (*k, t.syntax_color(k))).collect();
            colors.push(("text", t.editor_fg_color()));
            for i in 0..colors.len() {
                for j in (i + 1)..colors.len() {
                    let d = delta_e(colors[i].1, colors[j].1);
                    assert!(
                        d >= 24.0,
                        "{}: {} and {} are too close to tell apart (ΔE {:.1} < 24)",
                        t.name,
                        colors[i].0,
                        colors[j].0,
                        d
                    );
                }
            }
        }
    }

    #[test]
    fn syntax_colors_readable_on_paper_and_current_line() {
        let tm = ThemeManager::new();
        for name in tm.list_themes() {
            if name == PALETTE_EXEMPT {
                continue;
            }
            let t = tm.get_theme(name).unwrap();
            let paper = crate::theme::hex_to_color32(&t.editor_colors.background).unwrap();
            let line = crate::theme::hex_to_color32(&t.editor_colors.current_line_bg).unwrap();
            let syntax = toml::Value::try_from(&t.syntax_colors).unwrap();
            for (token, hex) in syntax.as_table().unwrap() {
                // Deprecated code is meant to look faded.
                if token == "deprecated" {
                    continue;
                }
                let ink = crate::theme::hex_to_color32(hex.as_str().unwrap()).unwrap();
                for (bg_name, bg) in [("paper", paper), ("current line", line)] {
                    let c = contrast(ink, bg);
                    assert!(c >= 4.5, "{name}: {token} on {bg_name} is {c:.2}:1");
                }
            }
        }
    }

    #[test]
    fn selection_and_caret_are_visible() {
        let tm = ThemeManager::new();
        for name in tm.list_themes() {
            let t = tm.get_theme(name).unwrap();
            let paper = crate::theme::hex_to_color32(&t.editor_colors.background).unwrap();
            let line = crate::theme::hex_to_color32(&t.editor_colors.current_line_bg).unwrap();
            let caret = t.cursor_color();
            assert!(contrast(caret, paper) >= 3.0, "{name}: caret on paper");
            assert!(
                contrast(caret, line) >= 3.0,
                "{name}: caret on current line"
            );
            let sel = t.selection_bg_color();
            match t.selection_fg_color() {
                // Selected text drawn in one color: the fill can be strong.
                Some(sel_fg) => {
                    let c = contrast(sel_fg, sel);
                    assert!(c >= 4.5, "{name}: selected text is {c:.2}:1");
                    if name != PALETTE_EXEMPT {
                        assert!(contrast(sel, paper) >= 3.0, "{name}: selection vs paper");
                        assert!(contrast(sel, line) >= 3.0, "{name}: selection vs line");
                    }
                }
                // Selected text keeps its syntax colors: the fill must be a
                // visible tint that every syntax color still reads on.
                None => {
                    assert!(contrast(sel, paper) >= 1.3, "{name}: selection too faint");
                    let syntax = toml::Value::try_from(&t.syntax_colors).unwrap();
                    for (token, hex) in syntax.as_table().unwrap() {
                        let ink = crate::theme::hex_to_color32(hex.as_str().unwrap()).unwrap();
                        let c = contrast(ink, sel);
                        assert!(c >= 3.0, "{name}: {token} on selection is {c:.2}:1");
                    }
                }
            }
        }
    }

    #[test]
    fn legacy_names_resolve_to_renamed_builtins() {
        let mut tm = ThemeManager::new();
        tm.set_active("Inferno").unwrap();
        assert_eq!(tm.active_theme().name, "Ember Latte");
        tm.set_active("Catppuccin Mocha").unwrap();
        assert_eq!(tm.active_theme().name, "Shrinking Violet");
        for old in [
            "Dark+",
            "Pastel",
            "Solarized Light",
            "Gruvbox Dark",
            "Tangerine Cream",
        ] {
            tm.set_active(old).unwrap();
            assert_eq!(
                Some(tm.active_theme().name.as_str()),
                legacy_theme_name(old)
            );
        }
        assert!(tm.set_active("No Such Theme").is_err());
    }

    #[test]
    fn builtin_themes_load() {
        let tm = ThemeManager::new();
        assert_eq!(tm.list_themes().len(), 19);
        assert_eq!(tm.active_theme().name, "Kraken's Nap");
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

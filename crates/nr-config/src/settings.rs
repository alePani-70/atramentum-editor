//! Settings data structures - editor, UI, search, LSP, and file preferences

use serde::{Deserialize, Serialize};

/// Top-level settings container
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    #[serde(rename = "editor")]
    pub editor: EditorSettings,
    #[serde(rename = "ui")]
    pub ui: UISettings,
    #[serde(rename = "theme")]
    pub theme: ThemeSettings,
    #[serde(rename = "search")]
    pub search: SearchSettings,
    #[serde(rename = "files")]
    pub files: FileSettings,
    #[serde(rename = "update")]
    pub update: UpdateSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: EditorSettings::default(),
            ui: UISettings::default(),
            theme: ThemeSettings::default(),
            search: SearchSettings::default(),
            files: FileSettings::default(),
            update: UpdateSettings::default(),
        }
    }
}

/// In-app update settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UpdateSettings {
    /// Check GitHub for a newer release at startup (at most once per day)
    pub auto_check: bool,
    /// Download and install updates found by the automatic check without
    /// asking; they take effect at the next restart
    pub auto_install: bool,
    /// Unix time (seconds) of the last successful check
    pub last_check_unix: u64,
    /// Version the user chose to skip; automatic checks don't offer it again
    pub skipped_version: Option<String>,
    /// Version downloaded but not installed yet (it needs administrator
    /// rights); offered again at the next start
    pub pending_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            auto_install: true,
            last_check_unix: 0,
            skipped_version: None,
            pending_version: None,
        }
    }
}

/// Editor behavior settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EditorSettings {
    /// Font family name
    pub font_family: String,
    /// Font size in points
    pub font_size: f32,
    /// Tab size (number of spaces)
    pub tab_size: usize,
    /// Use spaces instead of tabs
    pub use_spaces: bool,
    /// Word wrap mode: "off", "word", "character"
    pub word_wrap: String,
    /// Show line numbers
    pub line_numbers: bool,
    /// Highlight current line
    pub highlight_current_line: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: "Fira Code".to_string(),
            font_size: 14.0,
            tab_size: 4,
            use_spaces: true,
            word_wrap: "off".to_string(),
            line_numbers: true,
            highlight_current_line: true,
        }
    }
}

/// UI appearance settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UISettings {
    /// Show toolbar
    pub show_toolbar: bool,
    /// Show status bar
    pub show_status_bar: bool,
    /// Sidebar width in pixels
    pub sidebar_width: f32,
    /// Recent files limit
    pub recent_files_limit: usize,
    /// Tab size (display): "small", "medium", "large"
    pub tab_size: String,
    /// Show tab close buttons
    pub tab_close_buttons: bool,
    /// Multi-line tab bar when many tabs
    pub tab_multiline: bool,
    /// Open files launched from Explorer/CLI as tabs in the already-running
    /// window instead of starting a new one
    pub single_instance: bool,
}

impl Default for UISettings {
    fn default() -> Self {
        Self {
            show_toolbar: true,
            show_status_bar: true,
            sidebar_width: 240.0,
            recent_files_limit: 15,
            tab_size: "medium".to_string(),
            tab_close_buttons: true,
            tab_multiline: false,
            single_instance: true,
        }
    }
}

/// Theme settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThemeSettings {
    /// Active theme name
    pub name: String,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            name: "Kraken's Nap".to_string(),
        }
    }
}

/// Search behavior settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SearchSettings {
    /// Case sensitive by default
    pub case_sensitive: bool,
    /// Match whole words
    pub whole_word: bool,
    /// Use regular expressions
    pub use_regex: bool,
    /// Preserve case during replace
    pub preserve_case: bool,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            whole_word: false,
            use_regex: false,
            preserve_case: false,
        }
    }
}

/// File handling settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FileSettings {
    /// Default encoding for new files
    pub default_encoding: String,
    /// Default line ending
    pub default_line_ending: String,
}

impl Default for FileSettings {
    fn default() -> Self {
        Self {
            default_encoding: "utf-8".to_string(),
            default_line_ending: "lf".to_string(),
        }
    }
}

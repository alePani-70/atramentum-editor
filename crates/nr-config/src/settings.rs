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
    #[serde(rename = "lsp")]
    pub lsp: LSPSettings,
    #[serde(rename = "files")]
    pub files: FileSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: EditorSettings::default(),
            ui: UISettings::default(),
            theme: ThemeSettings::default(),
            search: SearchSettings::default(),
            lsp: LSPSettings::default(),
            files: FileSettings::default(),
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
    /// Show minimap
    pub minimap: bool,
    /// Highlight current line
    pub highlight_current_line: bool,
    /// Match brackets
    pub match_brackets: bool,
    /// Highlight occurrences of current word
    pub highlight_word: bool,
    /// Show whitespace characters
    pub show_whitespace: bool,
    /// Show indent guides
    pub indent_guides: bool,
    /// Auto-save enabled
    pub auto_save: bool,
    /// Auto-save interval in seconds
    pub auto_save_interval: u64,
    /// Scroll past the end of the document
    pub scroll_past_end: bool,
    /// Smooth scrolling
    pub smooth_scrolling: bool,
    /// Cursor style: "line", "block", "underline"
    pub cursor_style: String,
    /// Cursor blink enabled
    pub cursor_blink: bool,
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
            minimap: true,
            highlight_current_line: true,
            match_brackets: true,
            highlight_word: true,
            show_whitespace: false,
            indent_guides: true,
            auto_save: false,
            auto_save_interval: 30,
            scroll_past_end: true,
            smooth_scrolling: true,
            cursor_style: "line".to_string(),
            cursor_blink: true,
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
    /// Show sidebar
    pub show_sidebar: bool,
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
    /// Window width
    pub window_width: f32,
    /// Window height
    pub window_height: f32,
    /// Window maximized
    pub window_maximized: bool,
}

impl Default for UISettings {
    fn default() -> Self {
        Self {
            show_toolbar: true,
            show_status_bar: true,
            show_sidebar: true,
            sidebar_width: 240.0,
            recent_files_limit: 15,
            tab_size: "medium".to_string(),
            tab_close_buttons: true,
            tab_multiline: false,
            window_width: 1200.0,
            window_height: 800.0,
            window_maximized: false,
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
            name: "Deep Sea".to_string(),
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

/// Language Server Protocol settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LSPSettings {
    /// Enable LSP integration
    pub enabled: bool,
    /// Show diagnostics
    pub diagnostics_enabled: bool,
    /// Enable autocomplete
    pub auto_complete: bool,
    /// Enable hover information
    pub hover_enabled: bool,
    /// Enable go to definition
    pub goto_definition: bool,
    /// Format on save
    pub format_on_save: bool,
}

impl Default for LSPSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            diagnostics_enabled: true,
            auto_complete: true,
            hover_enabled: true,
            goto_definition: true,
            format_on_save: false,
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
    /// Create backup before saving
    pub backup_before_save: bool,
    /// Trim trailing whitespace on save
    pub trim_trailing_whitespace: bool,
    /// Ensure file ends with newline
    pub ensure_final_newline: bool,
    /// File size threshold for memory-mapped I/O (MB)
    pub mmap_threshold_mb: usize,
}

impl Default for FileSettings {
    fn default() -> Self {
        Self {
            default_encoding: "utf-8".to_string(),
            default_line_ending: "lf".to_string(),
            backup_before_save: false,
            trim_trailing_whitespace: false,
            ensure_final_newline: true,
            mmap_threshold_mb: 50,
        }
    }
}

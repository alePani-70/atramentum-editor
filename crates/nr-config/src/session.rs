//! Session management - persists editor state across restarts

use serde::{Deserialize, Serialize};

/// Persisted session state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Session {
    /// Version for migration
    pub version: String,
    /// Recently opened files
    pub recent_files: Vec<String>,
    /// Open documents (paths of currently open files)
    pub open_documents: Vec<DocumentState>,
    /// Index of the active document
    pub active_document: usize,
    /// Sidebar panel visibility
    pub sidebar_visible: bool,
    /// Sidebar width
    pub sidebar_width: f32,
    /// Active sidebar panel ("explorer", "search", "outline", "results")
    pub active_sidebar_panel: String,
    /// Opened folder path (empty if none)
    pub opened_folder: String,
    /// Expanded folders in the Explorer tree (absolute paths, excluding the root)
    pub expanded_folders: Vec<String>,
    /// Search file extensions filter (comma-separated)
    pub search_extensions: String,
    /// Window state
    pub window: WindowState,
}

/// State for a single open document
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DocumentState {
    /// File path (empty for untitled)
    pub path: String,
    /// Document title
    pub title: String,
    /// Cursor position (byte offset)
    pub cursor_position: usize,
    /// Scroll position (top visible line)
    pub scroll_line: usize,
    /// Whether document has unsaved changes
    pub modified: bool,
    /// Language ID override (empty for auto-detect)
    pub language_id: String,
}

/// Window geometry and state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowState {
    /// Window width
    pub width: f32,
    /// Window height
    pub height: f32,
    /// Window X position
    pub pos_x: f32,
    /// Window Y position
    pub pos_y: f32,
    /// Whether window is maximized
    pub maximized: bool,
}

impl Default for DocumentState {
    fn default() -> Self {
        Self {
            path: String::new(),
            title: "Untitled".to_string(),
            cursor_position: 0,
            scroll_line: 0,
            modified: false,
            language_id: String::new(),
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            version: "1.0".to_string(),
            recent_files: Vec::new(),
            open_documents: Vec::new(),
            active_document: 0,
            sidebar_visible: false,
            sidebar_width: 240.0,
            active_sidebar_panel: "explorer".to_string(),
            opened_folder: String::new(),
            expanded_folders: Vec::new(),
            search_extensions: String::new(),
            window: WindowState::default(),
        }
    }
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1200.0,
            height: 800.0,
            pos_x: 100.0,
            pos_y: 100.0,
            maximized: false,
        }
    }
}

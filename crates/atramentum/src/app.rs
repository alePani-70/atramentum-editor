//! Main application state and UI composition
//!
//! AtramentumApp is the central struct that manages all editor state
//! and coordinates between UI components. It implements egui's App trait.

use eframe::egui;
use nr_config::ConfigManager;
use nr_core::{Document, DocumentId};
use nr_theme::ThemeManager;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use crate::icons::Icons;

/// Sidebar panel types
#[derive(Debug, Clone, PartialEq)]
pub enum SidebarPanel {
    Explorer,
    Search,
    Outline,
    SearchResults,
}

/// Entry in the folder tree
#[derive(Debug, Clone)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

/// File types searched by find-in-files when the extensions field is left at
/// its default: the supported source files plus common plain-text files.
/// Users can add more types (e.g. `ini,gxp`) in the Find in Files dialog.
pub const DEFAULT_SEARCH_EXTENSIONS: &str = "rs,c,cc,cpp,cxx,h,hpp,java,cs,py,js,ts,jsx,tsx,json,yaml,yml,xml,toml,html,htm,css,md,go,php,rb,ari,spc,sp0,stg,gxp,txt,log,csv";

pub use crate::folder_search::SearchResultItem;
use crate::folder_search::SearchWorkerMsg;

/// Write bytes to a file atomically: write to a temporary sibling file first,
/// then rename over the target so a crash mid-write can't corrupt the file.
/// The temp file is removed on failure, and the original file's permissions
/// are copied onto the temp (best effort) so they survive the rename.
fn write_file_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.to_path_buf();
    let tmp_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!("{}.tmp", e))
        .unwrap_or_else(|| "tmp".to_string());
    tmp.set_extension(tmp_ext);

    let result = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, bytes)?;
        // Best-effort: keep the original file's permissions across the rename.
        if let Ok(meta) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        // Don't leave a stray temp file behind on failure.
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Severity of a toast notification; controls its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

/// A transient on-screen notification that auto-fades after a few seconds.
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub shown_at: std::time::Instant,
}

/// The main application state
pub struct AtramentumApp {
    /// Open documents by ID
    pub documents: HashMap<DocumentId, Document>,
    /// Document tab order
    pub tab_order: Vec<DocumentId>,
    /// Currently active document
    pub active_doc: Option<DocumentId>,
    /// Theme manager
    pub theme_manager: ThemeManager,
    /// Configuration manager
    pub config: ConfigManager,
    /// Sidebar visibility
    pub sidebar_visible: bool,
    /// Active sidebar panel
    pub sidebar_panel: SidebarPanel,
    /// Sidebar width
    pub sidebar_width: f32,
    /// Show find/replace bar
    pub find_visible: bool,
    /// Find query
    pub find_query: String,
    /// Replace query
    pub replace_query: String,
    /// History of find queries, newest first
    pub find_history: Vec<String>,
    /// Current index when recalling a previous find query
    pub find_history_index: Option<usize>,
    /// Go to line dialog
    pub goto_line_visible: bool,
    /// Go to line input
    pub goto_line_input: String,
    /// About dialog
    pub about_visible: bool,
    /// Preferences dialog
    pub preferences_visible: bool,
    /// New file counter for untitled documents
    untitled_counter: u32,
    /// Font size for editor
    pub font_size: f32,
    /// Clipboard for copy/paste (internal since we can't always use system clipboard)
    pub internal_clipboard: String,
    /// Status message
    pub status_message: String,
    /// Status message timeout
    status_timeout: f64,
    /// Whether toolbar is visible
    pub toolbar_visible: bool,
    /// Show line numbers
    pub show_line_numbers: bool,
    /// Show status bar
    pub show_status_bar: bool,
    /// Current line highlight
    pub highlight_current_line: bool,
    /// Word wrap
    pub word_wrap: bool,
    /// Whether the active (Markdown) document is showing the read-only
    /// rendered preview instead of the normal editor. Not persisted —
    /// always starts false. See `markdown_preview.rs`.
    pub markdown_preview_visible: bool,
    /// Cache used by the Markdown preview renderer (link-hook/image
    /// bookkeeping); created once and reused across frames and tabs.
    pub markdown_cache: egui_commonmark::CommonMarkCache,
    /// Revision-keyed cache of the fence-language-normalized rendering copy
    /// the Markdown preview shows, so `normalize_fence_languages` only re-runs
    /// when the document actually changes, not every frame. Same pattern as
    /// `find_text_cache`. Never the real document text.
    pub markdown_norm_cache: Option<(DocumentId, usize, String)>,
    /// Toolbar icon textures (loaded from ./icons/)
    pub icons: Option<Icons>,
    /// Opened folder/workspace
    pub opened_folder: Option<PathBuf>,
    /// Folder tree entries by parent path
    pub folder_entries: HashMap<PathBuf, Vec<TreeEntry>>,
    /// Expanded folders in the tree
    pub expanded_folders: HashSet<PathBuf>,
    /// Search file extensions filter (comma-separated)
    pub search_extensions: String,
    /// Directory searched by find-in-files (defaults to the opened folder)
    pub search_dir: String,
    /// Search subfolders (child directories) in find-in-files
    pub search_recursive: bool,
    /// Find in Files skips what .gitignore/.ignore exclude, plus hidden
    /// files and folders (ripgrep's default)
    pub search_skip_ignored: bool,
    /// Set when the Find in Files dialog opens, so its query field takes focus
    pub find_in_files_focus_query: bool,
    /// Find in Files treats the query as a regular expression
    pub search_use_regex: bool,
    /// Find in Files only matches whole words
    pub search_whole_word: bool,
    /// Why the last Find in Files request could not start (shown in the dialog)
    pub find_in_files_error: Option<String>,
    /// Find-in-files search results
    pub search_results: Vec<SearchResultItem>,
    /// Channel receiving messages from the background find-in-files worker
    search_rx: Option<mpsc::Receiver<SearchWorkerMsg>>,
    /// Flag asking the background worker to stop (new search / folder closed)
    search_cancel: Option<Arc<AtomicBool>>,
    /// Show find-in-files dialog
    pub find_in_files_visible: bool,
    /// Case-sensitive find (default false = case-insensitive)
    pub find_case_sensitive: bool,
    /// Cursor position when the find bar was opened — live typing searches from here
    pub find_origin: usize,
    /// Find bar was just shown (for one-time focus)
    pub find_bar_just_shown: bool,
    /// Editor had focus last frame (for focus reclamation)
    pub editor_had_focus: bool,
    /// Last time the cursor was active (typing or moving) — used to pause blinking
    pub cursor_last_active: f64,
    /// Close confirmation dialog visible
    pub close_confirm_visible: bool,
    /// Document pending close confirmation
    pub close_confirm_doc: Option<DocumentId>,
    /// Document formatter registry
    pub format_registry: nr_format::FormatRegistry,
    /// Transient toast notification overlay (auto-fades)
    pub toast: Option<Toast>,
    /// Filter query for the folder tree (type-to-filter)
    pub folder_filter_query: String,
    /// Cached paths matching the current folder filter query
    pub folder_filter_cache: Vec<PathBuf>,
    /// When the filter query last changed; the tree re-walk is debounced so a
    /// large folder is not re-scanned on every keystroke.
    pub folder_filter_dirty: Option<std::time::Instant>,
    /// Signal the editor to scroll to the cursor on the next frame (set by find_next/find_previous)
    pub scroll_to_cursor: bool,
    /// Cached syntax highlighter (rebuilt when the theme changes)
    pub highlighter: Option<crate::syntax_highlighter::SyntaxHighlighter>,
    /// Theme the cached highlighter was built from
    pub highlighter_theme: String,
    /// Cache for Document::max_line_chars, keyed by (document, revision)
    pub max_line_cache: Option<(DocumentId, usize, usize)>,
    /// Cache for the whole-document search text, keyed by (document, revision)
    find_text_cache: Option<(DocumentId, usize, String)>,
    /// Theme whose style was last applied to egui (avoids re-applying every frame)
    applied_theme_name: String,
    /// Theme active before the preferences dialog changed it (for Cancel revert)
    pub prefs_theme_backup: Option<String>,
    /// Settings editing copy while the preferences dialog is open
    pub prefs_settings_edit: Option<nr_config::Settings>,
    /// Receives files forwarded by later launches (single-instance mode)
    instance_server: Option<crate::single_instance::InstanceServer>,
    /// In-app update state (see update_dialog.rs)
    pub update: crate::update_dialog::UpdateState,
    /// A window close was requested while documents had unsaved changes
    quit_pending: bool,
    /// Close All was interrupted by a modified document; resume after the prompt
    close_all_pending: bool,
    /// Documents queued for a "file changed on disk" prompt
    reload_pending: VecDeque<DocumentId>,
    /// Document currently shown in the reload prompt
    pub reload_confirm_doc: Option<DocumentId>,
    /// Documents whose external deletion the user chose to keep in the editor
    deleted_ignored: HashSet<DocumentId>,
    /// Last time open files were polled for external changes
    last_file_check: std::time::Instant,
    /// Window focus state last frame (to re-check files when focus is regained)
    window_had_focus: bool,
}

/// Linear blend of two opaque colors: `t = 0` gives `a`, `t = 1` gives `b`.
fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Apply a theme change to a theme manager and persist the name in settings.
fn apply_theme_change(
    theme_manager: &mut ThemeManager,
    settings: &mut nr_config::Settings,
    name: &str,
) {
    if theme_manager.set_active(name).is_ok() {
        settings.theme.name = theme_manager.active_theme().name.clone();
    }
}

/// Session index of the active tab, counting only path-backed documents.
///
/// `Session::open_documents` skips untitled tabs, so the restore side indexes
/// into path-backed documents only; this computes the matching position.
fn session_active_index<I>(tabs: I, active: Option<DocumentId>) -> usize
where
    I: IntoIterator<Item = (DocumentId, bool)>,
{
    let Some(active) = active else {
        return 0;
    };
    tabs.into_iter()
        .filter(|(_, has_path)| *has_path)
        .position(|(id, _)| id == active)
        .unwrap_or(0)
}

/// Load user-defined themes from `<config_dir>/themes/*.toml`, logging and
/// skipping files that fail to parse.
fn load_user_themes(theme_manager: &mut ThemeManager, config_dir: &std::path::Path) {
    let themes_dir = config_dir.join("themes");
    let Ok(entries) = std::fs::read_dir(&themes_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            if let Err(e) = theme_manager.load_from_file(&path) {
                tracing::warn!("Skipping unreadable theme {:?}: {}", path, e);
            }
        }
    }
}

impl AtramentumApp {
    /// Create a new application instance
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_files: Vec<PathBuf>,
        instance_server: Option<crate::single_instance::InstanceServer>,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        let mut theme_manager = ThemeManager::new();
        let mut config = ConfigManager::new();
        load_user_themes(&mut theme_manager, config.config_dir());

        // Apply settings from config
        let font_size = config.settings.editor.font_size;
        // Visibility is restored from the session at the end of `new()`, after
        // the opened folder (which forces the sidebar visible) is reopened.
        let sidebar_visible = false;
        let sidebar_width = config.session.sidebar_width;
        let toolbar_visible = config.settings.ui.show_toolbar;
        let show_line_numbers = config.settings.editor.line_numbers;
        let show_status_bar = config.settings.ui.show_status_bar;
        let highlight_current_line = config.settings.editor.highlight_current_line;
        let word_wrap = config.settings.editor.word_wrap != "off";

        // Try to set active theme from config
        let mut tm = theme_manager;
        // A theme name from v0.4.2 or earlier resolves to its renamed built-in; store the
        // current name so the next save writes it.
        if tm.set_active(&config.settings.theme.name).is_ok() {
            config.settings.theme.name = tm.active_theme().name.clone();
        }

        let mut app = Self {
            documents: HashMap::new(),
            tab_order: Vec::new(),
            active_doc: None,
            theme_manager: tm,
            config,
            sidebar_visible,
            sidebar_panel: SidebarPanel::Explorer,
            sidebar_width,
            find_visible: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_history: Vec::new(),
            find_history_index: None,
            goto_line_visible: false,
            goto_line_input: String::new(),
            about_visible: false,
            preferences_visible: false,
            untitled_counter: 1,
            font_size,
            internal_clipboard: String::new(),
            status_message: "Ready".to_string(),
            status_timeout: 0.0,
            toolbar_visible,
            show_line_numbers,
            show_status_bar,
            highlight_current_line,
            word_wrap,
            markdown_preview_visible: false,
            markdown_cache: egui_commonmark::CommonMarkCache::default(),
            markdown_norm_cache: None,
            icons: Some(Icons::load_embedded(&cc.egui_ctx)),
            opened_folder: None,
            folder_entries: HashMap::new(),
            expanded_folders: HashSet::new(),
            search_extensions: DEFAULT_SEARCH_EXTENSIONS.to_string(),
            search_dir: String::new(),
            search_recursive: true,
            search_skip_ignored: true,
            find_in_files_focus_query: false,
            search_use_regex: false,
            search_whole_word: false,
            find_in_files_error: None,
            search_results: Vec::new(),
            search_rx: None,
            search_cancel: None,
            find_in_files_visible: false,
            find_case_sensitive: false,
            find_origin: 0,
            find_bar_just_shown: false,
            editor_had_focus: false,
            cursor_last_active: 0.0,
            close_confirm_visible: false,
            close_confirm_doc: None,
            format_registry: nr_format::FormatRegistry::with_builtins(),
            toast: None,
            folder_filter_query: String::new(),
            folder_filter_cache: Vec::new(),
            folder_filter_dirty: None,
            scroll_to_cursor: false,
            highlighter: None,
            highlighter_theme: String::new(),
            max_line_cache: None,
            find_text_cache: None,
            applied_theme_name: String::new(),
            prefs_theme_backup: None,
            prefs_settings_edit: None,
            instance_server,
            update: Default::default(),
            quit_pending: false,
            close_all_pending: false,
            reload_pending: VecDeque::new(),
            reload_confirm_doc: None,
            deleted_ignored: HashSet::new(),
            last_file_check: std::time::Instant::now(),
            window_had_focus: true,
        };

        // Create initial empty document
        app.new_document();
        let initial_doc_id = app.active_doc;

        // Restore open documents from session
        let session_docs = app.config.session.open_documents.clone();
        let mut restored_ids = Vec::new();
        for doc_state in &session_docs {
            if doc_state.path.is_empty() {
                continue;
            }
            let path = PathBuf::from(&doc_state.path);
            if path.exists() {
                if let Some(id) = app.open_file_path(path) {
                    if let Some(doc) = app.documents.get_mut(&id) {
                        if !doc_state.language_id.is_empty() {
                            doc.language_id = Some(doc_state.language_id.clone());
                        }
                        let cursor_pos =
                            doc.floor_char_boundary(doc_state.cursor_position.min(doc.len()));
                        doc.set_selections(vec![nr_core::Selection::at(cursor_pos)]);
                    }
                    restored_ids.push(id);
                }
            }
        }

        if !restored_ids.is_empty() {
            // Close the initial untitled document since we restored real files
            if let Some(id) = initial_doc_id {
                app.force_close_tab(id);
            }
            let active_idx = app
                .config
                .session
                .active_document
                .min(restored_ids.len() - 1);
            app.set_active_document(restored_ids[active_idx]);
        }

        // Open any files passed on the command line (e.g. from Windows
        // Explorer "Open With" or drag-and-drop onto the executable).
        let mut arg_ids = Vec::new();
        for path in initial_files {
            if let Some(id) = app.open_file_path(path) {
                arg_ids.push(id);
            }
        }
        if !arg_ids.is_empty() {
            // Close the initial untitled document if it is still open.
            if let Some(id) = initial_doc_id {
                if app.documents.contains_key(&id) {
                    app.force_close_tab(id);
                }
            }
            // Activate the last file that was opened from the command line.
            app.set_active_document(*arg_ids.last().unwrap());
        }

        // Restore sidebar panel
        app.sidebar_panel = match app.config.session.active_sidebar_panel.as_str() {
            "search" => SidebarPanel::Search,
            "outline" => SidebarPanel::Outline,
            "results" => SidebarPanel::SearchResults,
            _ => SidebarPanel::Explorer,
        };

        // Restore opened folder
        if !app.config.session.opened_folder.is_empty() {
            let folder_path = PathBuf::from(&app.config.session.opened_folder);
            if folder_path.exists() {
                app.open_folder(folder_path.clone());

                // Restore expanded subfolders. Parents are loaded before
                // children (shorter paths first); paths that vanished or
                // moved outside the root are skipped.
                let mut expanded: Vec<PathBuf> = app
                    .config
                    .session
                    .expanded_folders
                    .iter()
                    .map(PathBuf::from)
                    .filter(|p| p.starts_with(&folder_path) && p != &folder_path && p.is_dir())
                    .collect();
                expanded.sort_by_key(|p| p.components().count());
                for path in expanded {
                    app.load_folder_entries(&path);
                    app.expanded_folders.insert(path);
                }
            }
        }

        // Restore sidebar visibility. `open_folder` above forces it visible;
        // the user's last explicit choice (e.g. hidden via the close button)
        // takes precedence.
        app.sidebar_visible = app.config.session.sidebar_visible;

        // Restore search extensions
        // (a list saved before new default types were added is upgraded).
        if !app.config.session.search_extensions.is_empty() {
            app.search_extensions = crate::folder_search::upgrade_saved_extensions(
                &app.config.session.search_extensions,
                DEFAULT_SEARCH_EXTENSIONS,
            );
        }

        app
    }

    /// Add a file path to the recent files list
    fn add_to_recent_files(&mut self, path: &std::path::Path) {
        let path_str = path.to_string_lossy().to_string();
        // Remove if already exists
        self.config.session.recent_files.retain(|p| p != &path_str);
        // Add to front
        self.config.session.recent_files.insert(0, path_str);
        // Keep only last 15
        self.config.session.recent_files.truncate(15);
    }

    /// Create a new untitled document
    pub fn new_document(&mut self) {
        let mut doc = Document::new();
        doc.title = format!("Untitled-{}", self.untitled_counter);
        self.untitled_counter += 1;
        // Apply global editor settings
        doc.settings.use_spaces = self.config.settings.editor.use_spaces;
        doc.settings.tab_size = self.config.settings.editor.tab_size;

        let id = doc.id;
        self.documents.insert(id, doc);
        self.tab_order.push(id);
        self.active_doc = Some(id);

        self.set_status("New document created");
    }

    /// Open a file dialog and load the selected file
    pub fn open_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.open_file_path(path);
        }
    }

    /// Find an already-open document for `path`, comparing case-insensitively
    /// because Windows paths are case-insensitive.
    fn find_open_document(&self, path: &std::path::Path) -> Option<DocumentId> {
        let path_lower = path.to_string_lossy().to_lowercase();
        self.documents
            .values()
            .find(|d| {
                d.path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_lowercase() == path_lower)
                    .unwrap_or(false)
            })
            .map(|d| d.id)
    }

    /// Open a specific file path, returning the document ID
    pub fn open_file_path(&mut self, path: PathBuf) -> Option<DocumentId> {
        // Canonicalize so that paths from different sources (session vs. CLI) compare equal.
        let path = std::fs::canonicalize(&path).unwrap_or(path);

        // If the file is already open, just switch to its tab.
        if let Some(existing_id) = self.find_open_document(&path) {
            self.set_active_document(existing_id);
            return Some(existing_id);
        }

        match std::fs::read(&path) {
            Ok(bytes) => {
                let encoding = nr_core::EncodingDetector::detect(&bytes);
                let content = encoding
                    .decode_to_utf8(&bytes)
                    .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
                let mut doc = Document::from_text(&content, Some(path.clone()));
                doc.encoding = encoding;
                doc.disk_modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                // Apply global editor settings
                doc.settings.use_spaces = self.config.settings.editor.use_spaces;
                doc.settings.tab_size = self.config.settings.editor.tab_size;
                let id = doc.id;
                self.documents.insert(id, doc);
                self.tab_order.push(id);
                self.active_doc = Some(id);
                self.add_to_recent_files(&path);
                self.set_status(&format!("Opened: {}", self.documents[&id].title));
                Some(id)
            }
            Err(e) => {
                self.set_status(&format!("Error opening file: {}", e));
                None
            }
        }
    }

    /// Stop accepting files from other launches and remove the instance
    /// lock, so a process started now becomes the new primary.
    pub fn release_instance_server(&mut self) {
        self.instance_server = None;
    }

    /// Open files that a second launch handed to this (primary) instance.
    fn handle_forwarded_files(&mut self, ctx: &egui::Context) {
        let mut received = false;
        let mut last_id = None;
        while let Some(paths) = self.instance_server.as_ref().and_then(|s| s.try_recv()) {
            received = true;
            for path in paths {
                if let Some(id) = self.open_file_path(path) {
                    last_id = Some(id);
                }
            }
        }
        // Files handed over by Finder as Apple Events (macOS).
        #[cfg(target_os = "macos")]
        {
            let opened = crate::mac_open::take_pending();
            if !opened.is_empty() {
                received = true;
                for path in opened {
                    if let Some(id) = self.open_file_path(path) {
                        last_id = Some(id);
                    }
                }
            }
        }
        if let Some(id) = last_id {
            self.set_active_document(id);
        }
        if received {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// Open a folder dialog and set it as workspace
    pub fn open_folder_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.open_folder(folder);
        }
    }

    /// Open a specific folder as workspace
    pub fn open_folder(&mut self, path: PathBuf) {
        self.opened_folder = Some(path.clone());
        self.sidebar_visible = true;
        self.folder_entries.clear();
        self.expanded_folders.clear();
        self.search_results.clear();
        self.folder_filter_query.clear();
        self.folder_filter_cache.clear();
        self.folder_filter_dirty = None;
        self.expanded_folders.insert(path.clone());
        self.search_dir = path.to_string_lossy().to_string();
        self.cancel_search();
        self.load_folder_entries(&path);
        self.set_status(&format!("Opened folder: {}", path.display()));
    }

    /// Close the currently opened workspace folder
    pub fn close_folder(&mut self) {
        self.opened_folder = None;
        self.cancel_search();
        self.folder_entries.clear();
        self.expanded_folders.clear();
        self.search_results.clear();
        self.folder_filter_query.clear();
        self.folder_filter_cache.clear();
        self.folder_filter_dirty = None;
        self.sidebar_visible = false;
        self.set_status("Closed folder");
    }

    /// Load directory entries for a given path
    pub(crate) fn load_folder_entries(&mut self, path: &PathBuf) {
        let mut entries = Vec::new();
        if let Ok(reader) = std::fs::read_dir(path) {
            for entry in reader.flatten() {
                let file_type = entry.file_type();
                let is_dir = file_type.as_ref().map(|ft| ft.is_dir()).unwrap_or(false);
                let name = entry.file_name().to_string_lossy().to_string();
                // Skip hidden files/folders
                if name.starts_with('.') {
                    continue;
                }
                entries.push(TreeEntry {
                    path: entry.path(),
                    name,
                    is_dir,
                });
            }
        }
        // Sort directories first, then alphabetically case-insensitive
        entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        self.folder_entries.insert(path.clone(), entries);
    }

    /// Rebuild the folder filter cache for the current query using a filesystem walk
    pub fn rebuild_folder_filter_cache(&mut self) {
        self.folder_filter_cache.clear();
        let Some(ref root) = self.opened_folder else {
            return;
        };
        let query = self.folder_filter_query.to_lowercase();
        if query.is_empty() {
            return;
        }
        let root = root.clone();
        for entry in walkdir::WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') {
                continue;
            }
            if name.contains(&query) {
                self.folder_filter_cache.push(entry.path().to_path_buf());
            }
        }
        self.folder_filter_cache.sort_by(|a, b| {
            let a_n = a
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let b_n = b
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            a_n.cmp(&b_n)
        });
        self.folder_filter_cache.truncate(500);
    }

    /// Start a find-in-files search: validates the inputs, then spawns a
    /// background worker that streams matches into `search_results`.
    /// Returns why the search could not start, if it could not.
    pub fn search_in_folder(&mut self) -> Result<(), String> {
        if self.find_query.is_empty() {
            return Err("Enter a search query".to_string());
        }
        // Search directory: the one chosen in the dialog, falling back to the
        // opened workspace folder.
        let root = if !self.search_dir.is_empty() {
            PathBuf::from(&self.search_dir)
        } else if let Some(ref folder) = self.opened_folder {
            folder.clone()
        } else {
            return Err("No folder opened".to_string());
        };
        if !root.is_dir() {
            return Err(format!("Folder not found: {}", root.display()));
        }

        let pattern = self.find_query.clone();
        let mut extensions: Vec<String> = self
            .search_extensions
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        // An empty field means the default supported source/text file types.
        if extensions.is_empty() {
            extensions = DEFAULT_SEARCH_EXTENSIONS
                .split(',')
                .map(|s| s.to_string())
                .collect();
        }

        let options = nr_search::SearchOptions {
            case_sensitive: self.find_case_sensitive,
            use_regex: self.search_use_regex,
            whole_word: self.search_whole_word,
            ..Default::default()
        };
        // Reject an invalid regex up front: otherwise every file would fail
        // to match and the search would just report nothing.
        if let Err(e) = nr_search::SearchEngine::find_all("", &pattern, options) {
            return Err(e.to_string());
        }
        // "*" matches all files regardless of extension.
        let match_any = extensions.iter().any(|e| e == "*");

        // Cancel any in-flight search and clear stale results.
        self.cancel_search();
        self.search_results.clear();

        // Run the directory walk on a background worker thread (which fans
        // out to a thread pool); matches stream in over the channel (see
        // poll_search_worker) so the UI never blocks on a large project.
        let params = crate::folder_search::FolderSearchParams {
            root,
            pattern,
            extensions,
            match_any,
            options,
            recursive: self.search_recursive,
            skip_ignored: self.search_skip_ignored,
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.search_rx = Some(rx);
        self.search_cancel = Some(cancel.clone());
        std::thread::spawn(move || {
            crate::folder_search::run_folder_search(params, cancel, tx);
        });
        self.set_status("Searching...");
        Ok(())
    }

    /// Whether a background find-in-files search is currently running
    /// (used by the sidebar to show a "Searching…" indicator).
    pub fn is_search_running(&self) -> bool {
        self.search_rx.is_some()
    }

    /// Stop any in-flight background search: raise the worker's cancel flag
    /// and drop the receiver (the worker's sends then fail and it exits).
    fn cancel_search(&mut self) {
        if let Some(flag) = &self.search_cancel {
            flag.store(true, Ordering::Relaxed);
        }
        self.search_cancel = None;
        self.search_rx = None;
    }

    /// Drain messages from the background find-in-files worker: append
    /// streamed matches to `search_results` and finalize the status bar when
    /// the walk completes.
    fn poll_search_worker(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.search_rx.take() else {
            return;
        };
        let mut done = false;
        let mut summary = None;
        // Bound the per-frame work so a flood of matches can't spike frame
        // time; the rest arrive on subsequent frames. Each message holds
        // one file's matches.
        for _ in 0..200 {
            match rx.try_recv() {
                Ok(SearchWorkerMsg::Results(items)) => self.search_results.extend(items),
                Ok(SearchWorkerMsg::Done(s)) => {
                    summary = Some(s);
                    done = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                // Worker panicked or the sender was dropped: finalize anyway.
                Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.search_rx = None;
            self.search_cancel = None;
            // Files finish in any order on the worker threads: sort once at
            // the end so the list is grouped by file and stable.
            crate::folder_search::sort_results(&mut self.search_results);
            let count = self.search_results.len();
            match summary {
                Some(s) => self.set_status(&crate::folder_search::summary_text(&s, count)),
                None => self.set_status(&format!(
                    "Search stopped unexpectedly after {} matches",
                    count
                )),
            }
        } else {
            self.search_rx = Some(rx);
            self.status_message = format!("Searching... {} matches", self.search_results.len());
            // Keep repainting so results keep streaming in while idle.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Open a search result and jump to the matching line
    pub fn jump_to_search_result(&mut self, idx: usize) {
        let Some(result) = self.search_results.get(idx) else {
            return;
        };
        // Canonicalize so the comparison matches open_file_path's stored paths.
        let path =
            std::fs::canonicalize(&result.file_path).unwrap_or_else(|_| result.file_path.clone());
        let line = result.line;
        let column = result.column;

        let existing_id = self.find_open_document(&path);

        let doc_id = if let Some(id) = existing_id {
            self.set_active_document(id);
            Some(id)
        } else {
            self.open_file_path(path)
        };

        if let Some(id) = doc_id {
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.set_cursor_line_col(line.saturating_sub(1), column.saturating_sub(1));
            }
        }
    }

    /// Write a document to `path` and mark it saved: encode, atomic write,
    /// `mark_saved()`, refresh `disk_modified`. When `update_identity` is
    /// true (save-as), the document's path, title, and detected language are
    /// updated from `path`. Returns the document title on success.
    fn write_document(
        &mut self,
        id: DocumentId,
        path: &std::path::Path,
        update_identity: bool,
    ) -> Result<String, String> {
        let Some(doc) = self.documents.get_mut(&id) else {
            return Err("document not found".to_string());
        };
        let bytes = doc.encoding.encode_from_utf8(&doc.text());
        write_file_atomic(path, &bytes).map_err(|e| e.to_string())?;
        if update_identity {
            doc.path = Some(path.to_path_buf());
            doc.title = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Untitled")
                .to_string();
            // Re-detect the language from the new extension.
            doc.language_id = nr_core::detect_language_id(path);
        }
        doc.mark_saved();
        doc.disk_modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        Ok(doc.title.clone())
    }

    /// Save the active document
    pub fn save_file(&mut self) {
        let Some(id) = self.active_doc else { return };
        let Some(doc) = self.documents.get(&id) else {
            return;
        };
        let Some(path) = doc.path.clone() else {
            // No path yet — fall through to Save As.
            self.save_as_file();
            return;
        };
        match self.write_document(id, &path, false) {
            Ok(title) => self.set_status(&format!("Saved: {}", title)),
            Err(e) => self.set_status(&format!("Error saving: {}", e)),
        }
    }

    /// Save with a new filename
    pub fn save_as_file(&mut self) {
        let Some(id) = self.active_doc else { return };
        if !self.documents.contains_key(&id) {
            return;
        }
        if let Some(path) = rfd::FileDialog::new().save_file() {
            match self.write_document(id, &path, true) {
                Ok(title) => {
                    self.add_to_recent_files(&path);
                    self.set_status(&format!("Saved as: {}", title));
                }
                Err(e) => self.set_status(&format!("Error saving: {}", e)),
            }
        }
    }

    /// Save all documents that have unsaved changes.
    pub fn save_all_files(&mut self) {
        let ids: Vec<_> = self.tab_order.clone();
        let mut saved = 0usize;
        for id in ids {
            let modified = self.documents.get(&id).map_or(false, |d| d.is_modified());
            if modified && self.save_document_by_id(id) {
                saved += 1;
            }
        }
        self.set_status(&format!(
            "Saved {} document{}",
            saved,
            if saved == 1 { "" } else { "s" }
        ));
    }

    /// Save a specific document by ID. Returns true if saved successfully.
    pub fn save_document_by_id(&mut self, id: DocumentId) -> bool {
        if !self.documents.contains_key(&id) {
            return false;
        }
        let path_opt = self.documents.get(&id).and_then(|d| d.path.clone());

        if let Some(path) = path_opt {
            match self.write_document(id, &path, false) {
                Ok(title) => {
                    self.set_status(&format!("Saved: {}", title));
                    true
                }
                Err(e) => {
                    self.set_status(&format!("Error saving: {}", e));
                    false
                }
            }
        } else if let Some(path) = rfd::FileDialog::new().save_file() {
            // No path set — prompt for Save As
            match self.write_document(id, &path, true) {
                Ok(_) => {
                    self.add_to_recent_files(&path);
                    self.set_status(&format!("Saved: {}", path.display()));
                    true
                }
                Err(e) => {
                    self.set_status(&format!("Error saving: {}", e));
                    false
                }
            }
        } else {
            false
        }
    }

    /// Render the close confirmation dialog
    pub fn close_confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(doc_id) = self.close_confirm_doc else {
            return;
        };

        let doc_title = self
            .documents
            .get(&doc_id)
            .map(|d| d.title.clone())
            .unwrap_or_else(|| "Untitled".to_string());

        egui::Window::new("Save Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("Do you want to save changes to '{}' ?", doc_title));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("  Cancel  ").clicked() {
                            self.close_confirm_doc = None;
                            self.close_confirm_visible = false;
                            // Abort any pending quit / close-all operation
                            // (including a restart to install an update).
                            self.quit_pending = false;
                            self.update.restart = false;
                            self.close_all_pending = false;
                        }
                        if ui.button("Don't Save").clicked() {
                            self.force_close_tab(doc_id);
                            self.close_confirm_doc = None;
                            self.close_confirm_visible = false;
                            self.after_close_confirm(ctx);
                        }
                        if ui.button("   Save   ").clicked() {
                            if self.save_document_by_id(doc_id) {
                                self.force_close_tab(doc_id);
                                self.close_confirm_doc = None;
                                self.close_confirm_visible = false;
                                self.after_close_confirm(ctx);
                            }
                        }
                    });
                });
            });
    }

    /// Continue an interrupted quit or close-all operation after the user
    /// has responded to the close confirmation dialog.
    fn after_close_confirm(&mut self, ctx: &egui::Context) {
        if self.quit_pending {
            // Prompt for the next modified document, or quit if none remain.
            let next = self
                .tab_order
                .iter()
                .copied()
                .find(|id| self.documents.get(id).map_or(false, |d| d.is_modified()));
            if let Some(next_id) = next {
                self.set_active_document(next_id);
                self.close_confirm_doc = Some(next_id);
                self.close_confirm_visible = true;
            } else {
                self.quit_pending = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if self.close_all_pending {
            // Resume closing the remaining tabs (re-prompts on the next
            // modified document, or finishes and clears the flag).
            self.close_all_tabs();
        }
    }

    /// Close the active document tab
    pub fn close_active_tab(&mut self) {
        if let Some(id) = self.active_doc {
            self.close_tab(id);
        }
    }

    // --- External file change monitoring ---

    /// Poll open file-backed documents for external modifications.
    ///
    /// Behaviour (mirroring Visual Studio / Notepad++):
    /// - file changed & document has no local edits  -> reload silently
    /// - file changed & document has unsaved changes -> prompt Reload/Ignore
    /// - file deleted from disk                    -> prompt Keep/Close (once)
    fn check_external_file_changes(&mut self) {
        // Don't stack more checks while a prompt is already open.
        if self.reload_confirm_doc.is_some() {
            return;
        }
        let ids: Vec<_> = self.tab_order.clone();
        for id in ids {
            if self.reload_pending.contains(&id) {
                continue;
            }
            let Some(doc) = self.documents.get(&id) else {
                continue;
            };
            let Some(ref path) = doc.path else {
                continue;
            };
            let path = path.clone();
            let stored = doc.disk_modified;
            let is_dirty = doc.is_modified();
            let current = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            match current {
                Some(mtime) => {
                    // The file (re)appeared; it may be edited again after this.
                    self.deleted_ignored.remove(&id);
                    let changed = match stored {
                        // Baseline unknown (file reappeared after deletion):
                        // treat it as an external change.
                        None => true,
                        Some(old) => mtime != old,
                    };
                    if changed {
                        if is_dirty {
                            self.queue_reload_prompt(id);
                        } else {
                            self.reload_document_from_disk(id);
                        }
                    }
                }
                None => {
                    // File is missing (deleted or renamed externally). Prompt
                    // once; the user may choose to keep the buffer in memory.
                    if stored.is_some() && !self.deleted_ignored.contains(&id) {
                        self.queue_reload_prompt(id);
                    }
                }
            }
        }
        // Show the prompt for the first queued document, if any.
        self.pop_next_reload_prompt();
    }

    /// Queue a document for the "file changed on disk" prompt.
    fn queue_reload_prompt(&mut self, id: DocumentId) {
        if !self.reload_pending.contains(&id) {
            self.reload_pending.push_back(id);
        }
    }

    /// Show the next queued reload prompt, if none is currently open.
    fn pop_next_reload_prompt(&mut self) {
        if self.reload_confirm_doc.is_none() {
            self.reload_confirm_doc = self.reload_pending.pop_front();
            // Activate the tab so the user sees which file the prompt is about.
            if let Some(id) = self.reload_confirm_doc {
                self.set_active_document(id);
            }
        }
    }

    /// Reload a document's content from disk, preserving the cursor position
    /// (clamped to the new text) and keeping the reload undoable.
    fn reload_document_from_disk(&mut self, id: DocumentId) {
        let Some(doc) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(path) = doc.path.clone() else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                let encoding = nr_core::EncodingDetector::detect(&bytes);
                let content = encoding
                    .decode_to_utf8(&bytes)
                    .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
                let mut cursor = doc.primary_selection().cursor().min(content.len());
                while cursor > 0 && !content.is_char_boundary(cursor) {
                    cursor -= 1;
                }
                doc.encoding = encoding;
                doc.replace_whole_text(content);
                let cursor = cursor.min(doc.len());
                doc.set_selections(vec![nr_core::Selection::at(cursor)]);
                doc.mark_saved();
                doc.disk_modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                let title = doc.title.clone();
                self.scroll_to_cursor = true;
                self.set_status(&format!("Reloaded (changed on disk): {}", title));
            }
            Err(e) => {
                self.set_status(&format!("Error reloading file: {}", e));
            }
        }
    }

    /// Render the "file changed on disk" prompt (reload / ignore).
    pub fn reload_dialog(&mut self, ctx: &egui::Context) {
        let Some(doc_id) = self.reload_confirm_doc else {
            return;
        };
        let Some(doc) = self.documents.get(&doc_id) else {
            // Document vanished; move on to the next queued prompt.
            self.reload_confirm_doc = None;
            self.pop_next_reload_prompt();
            return;
        };
        let title = doc.title.clone();
        let is_dirty = doc.is_modified();
        let file_exists = doc.path.as_ref().map_or(false, |p| p.exists());

        egui::Window::new("File Changed on Disk")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                if file_exists {
                    if is_dirty {
                        ui.label(format!(
                            "'{}' has been modified outside Atramentum.\nReloading will discard your unsaved changes.",
                            title
                        ));
                    } else {
                        ui.label(format!(
                            "'{}' has been modified outside Atramentum.\nReload it from disk?",
                            title
                        ));
                    }
                } else {
                    ui.label(format!(
                        "'{}' has been deleted from disk.\nKeep it in the editor?",
                        title
                    ));
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if file_exists {
                            if ui.button("  Ignore  ").clicked() {
                                // Adopt the current mtime so we don't prompt
                                // again until the file changes once more.
                                if let Some(doc) = self.documents.get_mut(&doc_id) {
                                    if let Some(ref p) = doc.path {
                                        doc.disk_modified = std::fs::metadata(p)
                                            .and_then(|m| m.modified())
                                            .ok();
                                    }
                                }
                                self.reload_confirm_doc = None;
                                self.pop_next_reload_prompt();
                            }
                            if ui.button("  Reload  ").clicked() {
                                self.reload_document_from_disk(doc_id);
                                self.reload_confirm_doc = None;
                                self.pop_next_reload_prompt();
                            }
                        } else {
                            if ui.button("  Close Tab  ").clicked() {
                                self.force_close_tab(doc_id);
                                self.reload_confirm_doc = None;
                                self.pop_next_reload_prompt();
                            }
                            if ui.button("  Keep in Editor  ").clicked() {
                                if let Some(doc) = self.documents.get_mut(&doc_id) {
                                    doc.disk_modified = None;
                                }
                                self.deleted_ignored.insert(doc_id);
                                self.reload_confirm_doc = None;
                                self.pop_next_reload_prompt();
                            }
                        }
                    });
                });
            });
    }

    /// Close a specific tab without confirmation
    pub fn force_close_tab(&mut self, id: DocumentId) {
        let was_active = self.active_doc == Some(id);
        let closed_idx = self.tab_order.iter().position(|&tid| tid == id);
        self.documents.remove(&id);
        self.tab_order.retain(|&tid| tid != id);
        if self.max_line_cache.map_or(false, |(cid, _, _)| cid == id) {
            self.max_line_cache = None;
        }
        // Drop any pending file-change prompts for the closed document.
        self.reload_pending.retain(|&pid| pid != id);
        self.deleted_ignored.remove(&id);
        if self.reload_confirm_doc == Some(id) {
            self.reload_confirm_doc = None;
            self.pop_next_reload_prompt();
        }

        // Only change the active document if the closed tab was active;
        // activate the neighbor at the closed position.
        if was_active {
            if self.tab_order.is_empty() {
                self.active_doc = None;
                // Create a new empty document
                self.new_document();
            } else {
                let idx = closed_idx
                    .unwrap_or(self.tab_order.len())
                    .min(self.tab_order.len() - 1);
                self.active_doc = Some(self.tab_order[idx]);
            }
        }
    }

    /// Close a specific tab, showing confirmation if modified
    pub fn close_tab(&mut self, id: DocumentId) {
        if let Some(doc) = self.documents.get(&id) {
            if doc.is_modified() {
                self.close_confirm_doc = Some(id);
                self.close_confirm_visible = true;
                return;
            }
        }
        self.force_close_tab(id);
    }

    /// Close all tabs, prompting to save any modified documents.
    /// Stops at the first modified document and shows the confirmation dialog;
    /// the loop resumes automatically once the user responds (see
    /// after_close_confirm).
    pub fn close_all_tabs(&mut self) {
        let ids: Vec<_> = self.tab_order.clone();
        for id in ids {
            if !self.documents.contains_key(&id) {
                continue;
            }
            self.close_tab(id);
            if self.close_confirm_visible {
                // Interrupted by a modified document; after_close_confirm
                // resumes the loop once the user responds.
                self.close_all_pending = true;
                return;
            }
        }
        self.close_all_pending = false;
    }

    /// Set the active document
    pub fn set_active_document(&mut self, id: DocumentId) {
        if self.documents.contains_key(&id) {
            self.active_doc = Some(id);
        }
    }

    /// Get the active document
    pub fn active_document(&self) -> Option<&Document> {
        self.active_doc.and_then(|id| self.documents.get(&id))
    }

    /// Whether the Markdown preview should be drawn instead of the normal
    /// editor this frame: the toggle is on AND the active document is
    /// actually Markdown (so switching to a non-Markdown tab automatically
    /// falls back to the normal editor without needing to touch tab-switch
    /// code elsewhere).
    pub(crate) fn should_show_markdown_preview(&self) -> bool {
        self.markdown_preview_visible
            && self
                .active_document()
                .and_then(|d| d.language_id.as_deref())
                == Some("markdown")
    }

    /// Toggle the Markdown preview for the active document. No-op (and no
    /// status message) when the active document isn't Markdown — the menu
    /// and toolbar entries are already disabled in that case, so this is
    /// just a safety net for the keyboard shortcut.
    pub fn toggle_markdown_preview(&mut self) {
        if self
            .active_document()
            .and_then(|d| d.language_id.as_deref())
            == Some("markdown")
        {
            self.markdown_preview_visible = !self.markdown_preview_visible;
        }
    }

    /// Text of a document for searching, cloning the rope only when the
    /// document changed since the last search (keyed by revision).
    fn search_text(&mut self, id: DocumentId) -> Option<&str> {
        let rev = self.documents.get(&id)?.revision();
        let fresh =
            matches!(&self.find_text_cache, Some((cid, crev, _)) if *cid == id && *crev == rev);
        if !fresh {
            let text = self.documents.get(&id)?.text();
            self.find_text_cache = Some((id, rev, text));
        }
        self.find_text_cache.as_ref().map(|(_, _, t)| t.as_str())
    }

    /// Find next occurrence starting from `from`, wrapping to the document start if needed.
    fn find_next_from(&mut self, from: usize) {
        if self.find_query.is_empty() {
            return;
        }
        let Some(id) = self.active_doc else { return };
        if !self.documents.contains_key(&id) {
            return;
        }
        let query = self.find_query.clone();
        let options = nr_search::SearchOptions {
            case_sensitive: self.find_case_sensitive,
            ..Default::default()
        };
        let result = {
            let Some(text) = self.search_text(id) else {
                return;
            };
            // SearchEngine::find_next wraps around internally (wrap defaults to true).
            nr_search::SearchEngine::find_next(text, &query, from, options)
                .ok()
                .flatten()
        };
        if let Some(r) = result {
            // anchor=end, head=start so the cursor (head) sits at the start of the match.
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.set_selections(vec![nr_core::Selection::new(r.end, r.start)]);
            }
            self.scroll_to_cursor = true;
        }
    }

    /// Find next occurrence of the search query, advancing past the current selection.
    pub fn find_next(&mut self) {
        let from = self
            .active_doc
            .and_then(|id| self.documents.get(&id))
            .map(|doc| doc.primary_selection().end())
            .unwrap_or(0);
        self.find_next_from(from);
    }

    /// Re-run search from the position where the find bar was opened (used while typing).
    pub fn find_next_from_origin(&mut self) {
        let origin = self.find_origin;
        self.find_next_from(origin);
    }

    /// Find previous occurrence of the search query
    pub fn find_previous(&mut self) {
        if self.find_query.is_empty() {
            return;
        }
        let Some(id) = self.active_doc else { return };
        // Search before the start of the current selection so we don't re-find it.
        let Some(from) = self
            .documents
            .get(&id)
            .map(|doc| doc.primary_selection().start())
        else {
            return;
        };
        let query = self.find_query.clone();
        let options = nr_search::SearchOptions {
            case_sensitive: self.find_case_sensitive,
            forward: false,
            ..Default::default()
        };
        let result = {
            let Some(text) = self.search_text(id) else {
                return;
            };
            // SearchEngine::find_next wraps around internally (wrap defaults to true).
            nr_search::SearchEngine::find_next(text, &query, from, options)
                .ok()
                .flatten()
        };
        if let Some(r) = result {
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.set_selections(vec![nr_core::Selection::new(r.end, r.start)]);
            }
            self.scroll_to_cursor = true;
        }
    }

    /// Replace current selection if it matches the find query
    pub fn replace_current(&mut self) {
        let Some(id) = self.active_doc else { return };
        let Some(doc) = self.documents.get_mut(&id) else {
            return;
        };
        let sel = doc.primary_selection();
        if sel.has_selection() {
            let (start, end) = sel.range();
            let selected_text = doc.slice(start, end);
            let is_match = if self.find_case_sensitive {
                selected_text == self.find_query
            } else {
                selected_text.to_lowercase() == self.find_query.to_lowercase()
            };
            if is_match {
                doc.insert(&self.replace_query);
            }
        }
    }

    /// Replace all occurrences of the find query with the replace query
    pub fn replace_all(&mut self) {
        if self.find_query.is_empty() {
            return;
        }
        let Some(id) = self.active_doc else { return };
        if !self.documents.contains_key(&id) {
            return;
        }
        let query = self.find_query.clone();
        let replace = self.replace_query.clone();
        let options = nr_search::SearchOptions {
            case_sensitive: self.find_case_sensitive,
            ..Default::default()
        };
        let (new_text, count) = {
            let Some(text) = self.search_text(id) else {
                return;
            };
            let results = match nr_search::SearchEngine::find_all(text, &query, options) {
                Ok(r) if !r.is_empty() => r,
                _ => return,
            };
            let mut new_text = String::with_capacity(text.len());
            let mut last_end = 0;
            for r in &results {
                new_text.push_str(&text[last_end..r.start]);
                new_text.push_str(&replace);
                last_end = r.end;
            }
            new_text.push_str(&text[last_end..]);
            (new_text, results.len())
        };
        if let Some(doc) = self.documents.get_mut(&id) {
            doc.replace_whole_text(new_text);
        }
        self.set_status(&format!(
            "Replaced {} occurrence{}",
            count,
            if count == 1 { "" } else { "s" }
        ));
    }

    /// Format the active document using the registered formatter for its language.
    pub fn format_document(&mut self) {
        let Some(id) = self.active_doc else { return };
        let Some(doc) = self.documents.get(&id) else {
            return;
        };
        let lang_id = doc.language_id.clone().unwrap_or_default();
        let settings = nr_format::FormatSettings {
            indent_size: doc.settings.tab_size,
            use_tabs: !doc.settings.use_spaces,
        };
        let text = doc.text();

        match self.format_registry.get_for_language(&lang_id) {
            None => {
                let msg = format!(
                    "No formatter for language \"{}\"",
                    if lang_id.is_empty() {
                        "plain text"
                    } else {
                        &lang_id
                    }
                );
                self.set_status(&msg);
                self.show_toast(msg, ToastKind::Warning);
            }
            Some(fmt) => match fmt.format(&text, &settings) {
                Ok(formatted) => {
                    if formatted == text {
                        self.set_status("Already formatted");
                        self.show_toast("Already formatted", ToastKind::Info);
                    } else if let Some(doc) = self.documents.get_mut(&id) {
                        doc.replace_whole_text(formatted);
                        self.set_status("Document formatted");
                        self.show_toast("Document formatted", ToastKind::Success);
                    }
                }
                Err(e) => {
                    let msg = format!("Format error: {}", e);
                    self.set_status(&msg);
                    self.show_toast(msg, ToastKind::Error);
                }
            },
        }
    }

    /// Set status message with timeout
    pub fn set_status(&mut self, msg: &str) {
        self.status_message = msg.to_string();
        self.status_timeout = 5.0; // 5 seconds
    }

    /// Show a transient toast notification overlay (auto-fades after ~2s).
    pub fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            shown_at: std::time::Instant::now(),
        });
    }

    /// Render the toast overlay (if any) on top of everything else.
    fn render_toast(&mut self, ctx: &egui::Context) {
        const HOLD_SECS: f32 = 2.0;
        const FADE_SECS: f32 = 0.4;

        let (message, kind, elapsed) = match &self.toast {
            Some(t) => (
                t.message.clone(),
                t.kind,
                t.shown_at.elapsed().as_secs_f32(),
            ),
            None => return,
        };
        if elapsed > HOLD_SECS + FADE_SECS {
            self.toast = None;
            return;
        }
        let opacity = if elapsed > HOLD_SECS {
            1.0 - (elapsed - HOLD_SECS) / FADE_SECS
        } else {
            1.0
        };
        let bg = match kind {
            ToastKind::Success => self.theme_manager.active_theme().accent_color(),
            ToastKind::Info => egui::Color32::from_gray(110),
            ToastKind::Warning => egui::Color32::from_rgb(217, 145, 37),
            ToastKind::Error => egui::Color32::from_rgb(196, 64, 64),
        };

        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                // egui 0.24 has no Ui::set_opacity; fade by scaling color alpha.
                egui::Frame::none()
                    .fill(bg.linear_multiply(opacity))
                    .rounding(6.0)
                    .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&message)
                                .color(egui::Color32::WHITE.linear_multiply(opacity))
                                .strong()
                                .size(13.0),
                        );
                    });
            });

        // Keep repainting while the toast is visible so the fade animates.
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// Show the find/replace bar and focus the find field with an empty query.
    pub(crate) fn show_find_bar(&mut self) {
        self.find_query.clear();
        self.find_visible = true;
        self.find_bar_just_shown = true;
        self.find_history_index = None;
        // Remember cursor position so live-typing search always starts from here.
        self.find_origin = self
            .active_doc
            .and_then(|id| self.documents.get(&id))
            .map(|doc| doc.primary_selection().end())
            .unwrap_or(0);
    }

    /// Remember the current find query in the history list.
    pub(crate) fn commit_find_query(&mut self) {
        if self.find_query.is_empty() {
            return;
        }
        // Remove duplicates and add the latest query to the front.
        self.find_history.retain(|q| q != &self.find_query);
        self.find_history.insert(0, self.find_query.clone());
        self.find_history.truncate(20);
    }

    /// Cycle to the next theme
    pub fn next_theme(&mut self) {
        let themes = self.theme_manager.list_themes();
        let current = self.theme_manager.active_theme().name.clone();

        if let Some(idx) = themes.iter().position(|&t| t == current) {
            let next_idx = (idx + 1) % themes.len();
            let next_name = themes[next_idx].to_string();
            self.set_theme(&next_name);
            self.set_status(&format!("Theme: {}", next_name));
        }
    }

    /// Switch to a theme and persist the choice in settings.
    pub fn set_theme(&mut self, name: &str) {
        apply_theme_change(&mut self.theme_manager, &mut self.config.settings, name);
    }

    /// Update status timeout and handle global shortcuts
    pub fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Intercept a window close request while any document has unsaved
        // changes: cancel the close and prompt to save instead. Once all
        // prompts are answered, after_close_confirm re-issues the close.
        if ctx.input(|i| i.viewport().close_requested()) {
            let next = self
                .tab_order
                .iter()
                .copied()
                .find(|id| self.documents.get(id).map_or(false, |d| d.is_modified()));
            if let Some(id) = next {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.quit_pending = true;
                self.set_active_document(id);
                self.close_confirm_doc = Some(id);
                self.close_confirm_visible = true;
            }
        }

        // Open files forwarded by another launch and bring this window forward.
        self.handle_forwarded_files(ctx);

        // macOS: native global menu bar (muda). The in-window menu is hidden
        // on macOS (see menu_bar call above).
        #[cfg(target_os = "macos")]
        {
            crate::native_menu::sync(&self.native_menu_state());
            for id in crate::native_menu::poll() {
                self.handle_native_menu_id(ctx, &id);
            }
        }

        // Scheduled update check and update worker events.
        self.poll_updates(ctx);

        // Watch open files for external changes: poll at most once per second
        // (Notepad++-style), plus immediately when the window regains focus
        // (Visual Studio-style).
        let focused = ctx.input(|i| i.focused);
        let focus_regained = focused && !self.window_had_focus;
        self.window_had_focus = focused;
        if focus_regained || self.last_file_check.elapsed() >= std::time::Duration::from_secs(1) {
            self.last_file_check = std::time::Instant::now();
            self.check_external_file_changes();
        }
        // Keep the 1s poll alive while any file-backed document is open.
        if self.documents.values().any(|d| d.path.is_some()) {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }

        // Update status message timeout
        if self.status_timeout > 0.0 {
            self.status_timeout -= ctx.input(|i| i.stable_dt) as f64;
            if self.status_timeout <= 0.0 {
                self.status_message = "Ready".to_string();
            }
            // Keep repainting so the timeout actually expires while idle.
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        // Drain matches streamed by the background find-in-files worker.
        self.poll_search_worker(ctx);

        // Global keyboard shortcuts. Ignore key-repeat events so held keys
        // don't fire actions repeatedly.
        //
        // IMPORTANT — do NOT gate this block on `ctx.wants_keyboard_input()`.
        // That used to be here ("skip while a text field has keyboard focus
        // so typing isn't hijacked"), and it looked reasonable, but it broke
        // Ctrl+F/Ctrl+H/F3 entirely: `wants_keyboard_input()` is true whenever
        // *any* widget holds egui's keyboard focus, and the main editor is a
        // custom-drawn region (see editor_view.rs `editor_id`) that grabs
        // that same focus by default whenever nothing else has it. So with
        // the old gate, as soon as the cursor was in the document (the
        // normal case), this whole block — including opening the find bar —
        // silently did nothing. (The Edit menu's Find/F3 items call
        // `show_find_bar()`/`find_next()` directly and were unaffected, which
        // is why the menu worked but the shortcut didn't.) None of the keys
        // handled below ever produce literal text in a focused `TextEdit`
        // (they're Ctrl-chords, plus the modifier-free F3), so there is
        // nothing here to "hijack" and no gate is needed — this must keep
        // firing even while the find/replace field has focus, since that's
        // exactly how F3/Ctrl+F are supposed to behave while searching.
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                {
                    if let Some(action) = self.action_for_key_event(*key, modifiers) {
                        self.dispatch_action(action);
                    }
                }
            }
        });

        // Handle files dragged and dropped onto the window
        let dropped_files: Vec<egui::DroppedFile> = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped_files {
            if let Some(path) = file.path {
                if path.is_file() {
                    self.open_file_path(path);
                } else if path.is_dir() {
                    self.open_folder(path);
                }
            }
        }

        // Draw a visual hint when files are being dragged over the window
        self.draw_drop_overlay(ctx);
    }

    /// Draw a visual hint when files are being dragged over the window.
    fn draw_drop_overlay(&self, ctx: &egui::Context) {
        use egui::{Align2, Color32, Id, LayerId, Order, TextStyle};

        let hovered: Vec<egui::HoveredFile> = ctx.input(|i| i.raw.hovered_files.clone());
        if hovered.is_empty() {
            return;
        }

        let text = if hovered.len() == 1 {
            if let Some(path) = &hovered[0].path {
                format!("Open {}?", path.display())
            } else {
                "Open file?".to_owned()
            }
        } else {
            format!("Open {} files?", hovered.len())
        };

        let painter = ctx.layer_painter(LayerId::new(
            Order::Foreground,
            Id::new("file_drop_overlay"),
        ));
        let screen_rect = ctx.screen_rect();
        painter.rect_filled(screen_rect, 0.0, Color32::from_black_alpha(160));
        painter.text(
            screen_rect.center(),
            Align2::CENTER_CENTER,
            text,
            TextStyle::Heading.resolve(&ctx.style()),
            Color32::WHITE,
        );
    }
}

impl AtramentumApp {
    /// Apply the active theme to the egui visual style
    fn apply_theme_style(&mut self, ctx: &egui::Context) {
        let theme = self.theme_manager.active_theme();
        // Skip the (expensive) full style rebuild unless the theme changed.
        if self.applied_theme_name == theme.name {
            return;
        }
        self.applied_theme_name = theme.name.clone();
        ctx.set_style(themed_style(&ctx.style(), theme));
    }
}

/// Use Visual Studio's UI font (Segoe UI Regular) on Windows and register a
/// real italic monospace face for comments (Consolas Italic), so comments
/// don't need egui's aliased synthetic shear. The editor and line numbers
/// keep Hack. Missing font files fall back to egui's bundled faces.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    #[cfg(target_os = "windows")]
    {
        // %WINDIR% is C:\Windows on almost every install, but honour the
        // environment variable in case Windows lives on another drive.
        let fonts_dir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
            .join("Fonts");
        // Visual Studio uses Segoe UI Regular as its environment font.
        let path = fonts_dir.join("segoeui.ttf");
        match std::fs::read(&path) {
            Ok(bytes) => {
                tracing::info!("UI font: segoe_ui ({})", path.display());
                fonts
                    .font_data
                    .insert("segoe_ui".to_owned(), egui::FontData::from_owned(bytes));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "segoe_ui".to_owned());
            }
            Err(_) => tracing::warn!("No Segoe UI font found in {}", fonts_dir.display()),
        }
        if let Ok(bytes) = std::fs::read(fonts_dir.join("consolai.ttf")) {
            tracing::info!("Comment font: Consolas Italic");
            fonts.font_data.insert(
                "comment_italic".to_owned(),
                egui::FontData::from_owned(bytes),
            );
        }
    }

    #[cfg(target_os = "macos")]
    {
        // egui's bundled faces have ⌘ but not ⇧ ⌥ ⌃ ⌫: the system Keyboard
        // font supplies the modifier symbols the shortcut labels use.
        let path = std::path::Path::new("/System/Library/Fonts/Keyboard.ttf");
        match std::fs::read(path) {
            Ok(bytes) => {
                tracing::info!("Shortcut glyphs: {}", path.display());
                fonts
                    .font_data
                    .insert("mac_keys".to_owned(), egui::FontData::from_owned(bytes));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .push("mac_keys".to_owned());
            }
            Err(_) => tracing::warn!("No macOS Keyboard font at {}", path.display()),
        }
    }

    // Keep the family registered on every platform so `FontId` never points
    // at a missing family; Hack (the monospace fallback) makes comments
    // upright rather than synthesised when no italic face is installed.
    let mut comment_fonts = vec!["Hack".to_owned()];
    if fonts.font_data.contains_key("comment_italic") {
        comment_fonts.insert(0, "comment_italic".to_owned());
    }
    fonts.families.insert(
        egui::FontFamily::Name(crate::syntax_highlighter::COMMENT_FONT_FAMILY.into()),
        comment_fonts,
    );
    ctx.set_fonts(fonts);
}

/// Build the egui style for `theme` on top of `base` (fonts, spacing).
fn themed_style(base: &egui::Style, theme: &nr_theme::Theme) -> egui::Style {
    let mut style = base.clone();
    // Visual Studio's environment font is 9 pt Segoe UI, but 12 px read
    // too small in egui; 13 px is the readable step between 9 and 10 pt.
    // Keep the editor's own zoom separate; this only sizes the surrounding
    // interface (menus, dialogs, tabs, labels).
    for text_style in [egui::TextStyle::Body, egui::TextStyle::Button] {
        style
            .text_styles
            .insert(text_style, egui::FontId::proportional(13.0));
    }
    // Start from egui's base palette matching the theme. Only flipping
    // `dark_mode` would keep whatever palette eframe picked from the
    // Windows light/dark setting, so with Windows in light mode a dark
    // theme kept black `.strong()` labels, checkmarks and combo arrows.
    style.visuals = if theme.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let fg = theme.editor_fg_color();
    style.visuals.override_text_color = Some(fg);
    // Text drawn from widget strokes rather than `override_text_color`:
    // `RichText::strong()` uses `widgets.active.fg_stroke`, and glyphs
    // (checkmarks, arrows, radio dots) use each state's fg_stroke. Use the
    // theme's text color everywhere, a touch stronger for active/strong.
    let strong_fg = if theme.is_dark {
        lerp_color(fg, egui::Color32::WHITE, 0.35)
    } else {
        lerp_color(fg, egui::Color32::BLACK, 0.35)
    };
    for (w, color) in [
        (&mut style.visuals.widgets.noninteractive, fg),
        (&mut style.visuals.widgets.inactive, fg),
        (&mut style.visuals.widgets.hovered, strong_fg),
        (&mut style.visuals.widgets.active, strong_fg),
        (&mut style.visuals.widgets.open, strong_fg),
    ] {
        w.fg_stroke.color = color;
    }
    style.visuals.hyperlink_color = theme.accent_color();
    style.visuals.panel_fill = theme.ui_bg_color();
    style.visuals.window_fill = theme.ui_bg_color();
    // Input fields (find bar, dialogs) use the theme's input background so
    // they read as inset fields, clearly distinct from the dialog surface.
    style.visuals.extreme_bg_color = theme.input_bg_color();
    style.visuals.selection.bg_fill = theme.ui_selection_bg_color();
    // Egui's defaults here are subtle (1px focus outline, thin text caret) —
    // bump both so a focused field (e.g. the find/replace bar) is obviously
    // focused and obviously has a typing cursor in it.
    style.visuals.selection.stroke = egui::Stroke::new(2.0_f32, theme.accent_color());
    style.visuals.text_cursor = egui::Stroke::new(2.5_f32, theme.accent_color());

    // Widget styling: buttons get their own fill (clearly distinguishable
    // from the dialog/panel background by shade, not just by borders),
    // with visible hover and pressed states.
    let widget_bg = theme.button_bg_color();
    let hover_bg = theme.button_hover_bg_color();
    // Active/pressed: darker than the resting button (pressed-in feel)
    let active_bg = widget_bg.gamma_multiply(0.8);
    style.visuals.widgets.inactive.bg_fill = widget_bg;
    style.visuals.widgets.inactive.weak_bg_fill = widget_bg;
    style.visuals.widgets.noninteractive.bg_fill = theme.ui_bg_color();
    style.visuals.widgets.noninteractive.weak_bg_fill = theme.ui_bg_color();
    // Hovered: subtle background lift so interactive elements are discoverable
    style.visuals.widgets.hovered.bg_fill = hover_bg;
    style.visuals.widgets.hovered.weak_bg_fill = hover_bg;
    // Open dropdown: same as hovered
    style.visuals.widgets.open.bg_fill = hover_bg;
    style.visuals.widgets.open.weak_bg_fill = hover_bg;
    // Active/pressed: slightly different from hover (pressed-in feel)
    style.visuals.widgets.active.bg_fill = active_bg;
    style.visuals.widgets.active.weak_bg_fill = active_bg;
    style.visuals.faint_bg_color = theme.panel_bg_color();

    // Rounded corners for a modern feel
    style.visuals.window_rounding = egui::Rounding::same(8.0);
    style.visuals.menu_rounding = egui::Rounding::same(6.0);
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, theme.separator_color());
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.open.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(6.0);

    style
}

impl AtramentumApp {
    /// Build a frame for the sidebar with a clear right border
    fn sidebar_frame(&self) -> egui::Frame {
        let theme = self.theme_manager.active_theme();
        egui::Frame::none()
            .fill(theme.panel_bg_color())
            .inner_margin(egui::Margin::same(6.0))
            .stroke(egui::Stroke::new(1.0_f32, theme.separator_color()))
    }

    /// Build a frame for the status bar with its dedicated background color
    fn status_bar_frame(&self) -> egui::Frame {
        let theme = self.theme_manager.active_theme();
        egui::Frame::none()
            .fill(theme.status_bar_bg_color())
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .stroke(egui::Stroke::new(1.0_f32, theme.status_bar_border_color()))
    }

    /// Build a frame for the toolbar with the panel background
    fn toolbar_frame(&self) -> egui::Frame {
        let theme = self.theme_manager.active_theme();
        egui::Frame::none()
            .fill(theme.panel_bg_color())
            .inner_margin(egui::Margin::symmetric(6.0, 4.0))
            .stroke(egui::Stroke::new(1.0_f32, theme.toolbar_border_color()))
    }

    /// Build a frame for the tab bar with a clear bottom border
    fn tab_bar_frame(&self) -> egui::Frame {
        let theme = self.theme_manager.active_theme();
        egui::Frame::none()
            .fill(theme.ui_bg_color())
            .inner_margin(egui::Margin::same(0.0))
            .stroke(egui::Stroke::new(1.0_f32, theme.tab_border_color()))
    }
}

impl eframe::App for AtramentumApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Update logic
        self.update(ctx, frame);

        // Track window state for saving on exit
        let screen_rect = ctx.input(|i| i.screen_rect);
        self.config.session.window.width = screen_rect.width();
        self.config.session.window.height = screen_rect.height();
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            self.config.session.window.pos_x = rect.min.x;
            self.config.session.window.pos_y = rect.min.y;
        }
        if let Some(maximized) = ctx.input(|i| i.viewport().maximized) {
            self.config.session.window.maximized = maximized;
        }

        // Apply theme colors to egui style
        self.apply_theme_style(ctx);

        // Render menu bar
        #[cfg(not(target_os = "macos"))]
        self.menu_bar(ctx, frame);

        // Render toolbar
        if self.toolbar_visible {
            egui::TopBottomPanel::top("toolbar")
                .exact_height(36.0)
                .frame(self.toolbar_frame())
                .show(ctx, |ui| {
                    self.toolbar_content(ui);
                });
        }

        // Render find/replace bar
        if self.find_visible {
            self.find_replace_bar(ctx);
        }

        // Render find-in-files dialog
        if self.find_in_files_visible {
            self.find_in_files_dialog(ctx);
        }

        // Render go to line dialog
        if self.goto_line_visible {
            self.goto_line_dialog(ctx);
        }

        // Render about dialog
        if self.about_visible {
            self.about_dialog(ctx);
        }

        // Render preferences dialog
        if self.preferences_visible {
            self.preferences_dialog(ctx);
        }

        // Render close confirmation dialog
        if self.close_confirm_visible {
            self.close_confirm_dialog(ctx);
        }

        // Render update dialog
        self.update_dialog(ctx);

        // Render "file changed on disk" prompt
        if self.reload_confirm_doc.is_some() {
            self.reload_dialog(ctx);
        }

        // Render sidebar
        if self.sidebar_visible {
            let panel_response = egui::SidePanel::left("sidebar")
                .resizable(true)
                .default_width(self.sidebar_width)
                .width_range(150.0..=400.0)
                .frame(self.sidebar_frame())
                .show(ctx, |ui| {
                    self.sidebar_content(ui);
                });
            self.sidebar_width = panel_response.response.rect.width();
        }

        // Render status bar
        if self.show_status_bar {
            egui::TopBottomPanel::bottom("status_bar")
                .exact_height(26.0)
                .frame(self.status_bar_frame())
                .show(ctx, |ui| {
                    self.status_bar_content(ui);
                });
        }

        // Render tab bar
        egui::TopBottomPanel::top("tab_bar")
            .exact_height(30.0)
            .frame(self.tab_bar_frame())
            .show(ctx, |ui| {
                self.tab_bar_content(ui);
            });

        // Render main editor area
        egui::CentralPanel::default().show(ctx, |ui| {
            self.editor_area(ui);
        });

        // Render toast overlay on top of everything
        self.render_toast(ctx);
    }

    fn on_exit(&mut self, _ctx: Option<&eframe::glow::Context>) {
        // Persist open documents in tab order
        self.config.session.open_documents = self
            .tab_order
            .iter()
            .filter_map(|id| {
                let doc = self.documents.get(id)?;
                let path = doc.path.as_ref()?;
                Some(nr_config::DocumentState {
                    path: path.to_string_lossy().to_string(),
                    title: doc.title.clone(),
                    cursor_position: doc.primary_selection().cursor(),
                    scroll_line: 0,
                    modified: doc.is_modified(),
                    language_id: doc.language_id.clone().unwrap_or_default(),
                })
            })
            .collect();

        // Persist active document index. The restore side indexes into the
        // path-backed documents only (open_documents skips untitled tabs), so
        // the position must be computed among path-backed tabs as well.
        self.config.session.active_document = session_active_index(
            self.tab_order.iter().map(|id| {
                (
                    *id,
                    self.documents.get(id).map_or(false, |d| d.path.is_some()),
                )
            }),
            self.active_doc,
        );

        // Persist sidebar panel
        self.config.session.active_sidebar_panel = match self.sidebar_panel {
            SidebarPanel::Explorer => "explorer".to_string(),
            SidebarPanel::Search => "search".to_string(),
            SidebarPanel::Outline => "outline".to_string(),
            SidebarPanel::SearchResults => "results".to_string(),
        };

        // Persist opened folder
        self.config.session.opened_folder = self
            .opened_folder
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        // Persist expanded Explorer folders (root is implicit)
        let mut expanded: Vec<String> = self
            .expanded_folders
            .iter()
            .filter(|p| self.opened_folder.as_ref() != Some(*p))
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        expanded.sort();
        self.config.session.expanded_folders = expanded;

        // Persist search extensions
        self.config.session.search_extensions = self.search_extensions.clone();

        // Persist sidebar state
        self.config.session.sidebar_visible = self.sidebar_visible;
        self.config.session.sidebar_width = self.sidebar_width;

        // Persist view toggles changed via the View menu or keyboard actions
        // (word_wrap and the preferences dialog save immediately; these do not).
        self.config.settings.ui.show_toolbar = self.toolbar_visible;
        self.config.settings.ui.show_status_bar = self.show_status_bar;
        self.config.settings.editor.line_numbers = self.show_line_numbers;
        self.config.settings.editor.highlight_current_line = self.highlight_current_line;

        // Persist window state (tracked live in App::update)
        // already up-to-date in self.config.session.window

        // Save configuration on exit
        self.config.save();

        // Restarting after an update: start the new version.
        self.restart_after_update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nr_theme::ThemeManager;

    /// WCAG contrast ratio between two opaque colors.
    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        fn lum(c: egui::Color32) -> f32 {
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

    #[test]
    fn shortcut_modifier_glyphs_are_drawable() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let id = egui::FontId::proportional(13.0);
        let needed: &[char] = if cfg!(target_os = "macos") {
            &['⇧', '⌥', '⌃', '⌘']
        } else {
            &['⌘']
        };
        for ch in needed {
            assert!(
                ctx.fonts(|f| f.has_glyph(&id, *ch)),
                "U+{:04X} {ch:?} has no glyph: shortcut labels would lose it",
                *ch as u32
            );
        }
    }

    #[test]
    fn interface_text_is_13_px() {
        let base = egui::Style::default();
        let theme = ThemeManager::new().active_theme().clone();
        let style = themed_style(&base, &theme);
        for text_style in [egui::TextStyle::Body, egui::TextStyle::Button] {
            let font = &style.text_styles[&text_style];
            assert_eq!(font.size, 13.0, "{text_style:?} must be 13 px");
        }
    }

    #[test]
    fn every_theme_has_readable_label_text() {
        // Start from egui's light default, as when Windows is in light mode
        // (the case where dark themes used to keep black strong labels).
        let base = egui::Style::default();
        let manager = ThemeManager::new();
        let names = manager.list_themes();
        assert!(names.len() >= 19, "expected all built-in themes");
        for name in names {
            let theme = manager.get_theme(name).unwrap();
            let style = themed_style(&base, theme);
            let v = &style.visuals;
            let bg = v.window_fill;
            assert_eq!(v.dark_mode, theme.is_dark, "{}", theme.name);
            for (what, color) in [
                ("text", v.text_color()),
                ("strong text", v.strong_text_color()),
                ("label stroke", v.widgets.noninteractive.fg_stroke.color),
            ] {
                let c = contrast(color, bg);
                assert!(c >= 4.5, "{}: {what} contrast {c:.2} < 4.5", theme.name);
            }
            // Glyphs (checkmarks, arrows) sit on the button fill.
            let glyph = contrast(
                v.widgets.inactive.fg_stroke.color,
                v.widgets.inactive.bg_fill,
            );
            assert!(glyph >= 3.0, "{}: glyph contrast {glyph:.2}", theme.name);
        }
    }

    #[test]
    fn write_file_atomic_writes_and_cleans_up() {
        let dir =
            std::env::temp_dir().join(format!("atramentum-atomic-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // Success: content written, no temp file left behind.
        let target = dir.join("note.txt");
        write_file_atomic(&target, b"hello").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        assert!(!dir.join("note.txt.tmp").exists());

        // Overwrite an existing file still works.
        write_file_atomic(&target, b"world").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"world");
        assert!(!dir.join("note.txt.tmp").exists());

        // Failure: renaming over a directory fails; the temp file must be
        // cleaned up.
        let dir_target = dir.join("subdir");
        std::fs::create_dir_all(&dir_target).unwrap();
        assert!(write_file_atomic(&dir_target, b"nope").is_err());
        assert!(!dir.join("subdir.tmp").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_change_is_persisted_in_settings() {
        let mut theme_manager = ThemeManager::new();
        let mut settings = nr_config::Settings::default();
        let initial = settings.theme.name.clone();

        // Changing the theme through the helper should update both the manager
        // and the settings that will be saved to disk.
        apply_theme_change(&mut theme_manager, &mut settings, "Bubblegum Breeze");
        assert_eq!(theme_manager.active_theme().name, "Bubblegum Breeze");
        assert_eq!(settings.theme.name, "Bubblegum Breeze");

        // Invalid theme names leave both unchanged.
        apply_theme_change(&mut theme_manager, &mut settings, "DefinitelyMissing");
        assert_eq!(theme_manager.active_theme().name, "Bubblegum Breeze");
        assert_eq!(settings.theme.name, "Bubblegum Breeze");

        // The initial theme can be restored.
        apply_theme_change(&mut theme_manager, &mut settings, &initial);
        assert_eq!(theme_manager.active_theme().name, initial);
        assert_eq!(settings.theme.name, initial);
    }

    #[test]
    fn session_active_index_skips_untitled_tabs() {
        // Tabs: [untitled, file-a, file-b], active = file-b.
        // open_documents only contains file-a and file-b, so the session
        // index of file-b must be 1, not its tab position 2.
        let tabs = vec![
            (DocumentId(1), false),
            (DocumentId(2), true),
            (DocumentId(3), true),
        ];
        assert_eq!(session_active_index(tabs.clone(), Some(DocumentId(3))), 1);
        assert_eq!(session_active_index(tabs.clone(), Some(DocumentId(2))), 0);
        // Active tab is untitled (not restorable) or missing: fall back to 0.
        assert_eq!(session_active_index(tabs.clone(), Some(DocumentId(1))), 0);
        assert_eq!(session_active_index(tabs, None), 0);
    }

    #[test]
    fn user_themes_are_loaded_from_config_themes_dir() {
        // Unique temp dir per test run.
        let dir =
            std::env::temp_dir().join(format!("atramentum-theme-test-{}", std::process::id()));
        let themes_dir = dir.join("themes");
        std::fs::create_dir_all(&themes_dir).unwrap();
        std::fs::write(themes_dir.join("custom.toml"), "name = \"My Custom\"\n").unwrap();
        std::fs::write(themes_dir.join("not-a-theme.txt"), "name = \"Ignored\"\n").unwrap();
        std::fs::write(themes_dir.join("broken.toml"), "this is = [ not toml\n").unwrap();

        let mut theme_manager = ThemeManager::new();
        load_user_themes(&mut theme_manager, &dir);

        assert!(theme_manager.get_theme("My Custom").is_some());
        assert!(theme_manager.get_theme("Ignored").is_none());
        // Broken files are skipped, not fatal, and built-ins are untouched.
        assert!(theme_manager.get_theme("Kraken's Nap").is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// macOS global menu: state snapshot and click handling.
#[cfg(target_os = "macos")]
impl AtramentumApp {
    fn native_menu_state(&self) -> crate::native_menu::MenuState {
        let doc = self.active_document();
        crate::native_menu::MenuState {
            has_document: doc.is_some(),
            has_folder: self.opened_folder.is_some(),
            has_selection: doc
                .map(|d| d.selections().iter().any(|s| s.has_selection()))
                .unwrap_or(false),
            can_undo: doc.map(|d| d.can_undo()).unwrap_or(false),
            can_redo: doc.map(|d| d.can_redo()).unwrap_or(false),
            sidebar: self.sidebar_visible,
            toolbar: self.toolbar_visible,
            status_bar: self.show_status_bar,
            word_wrap: self.word_wrap,
            line_numbers: self.show_line_numbers,
            preview: self.markdown_preview_visible,
            has_preview_doc: doc
                .map(|d| d.language_id.as_deref() == Some("markdown"))
                .unwrap_or(false),
            recent: self.config.session.recent_files.clone(),
            themes: self
                .theme_manager
                .list_themes()
                .iter()
                .map(|t| t.to_string())
                .collect(),
            active_theme: self.theme_manager.active_theme().name.clone(),
            encoding: doc.map(|d| d.encoding.name().to_string()),
            language: doc.and_then(|d| d.language_id.clone()),
        }
    }

    fn handle_native_menu_id(&mut self, ctx: &egui::Context, id: &str) {
        use nr_config::Action;
        if let Some(rest) = id.strip_prefix("act:") {
            let action = match rest {
                "new" => Some(Action::NewFile),
                "open" => Some(Action::OpenFile),
                "open_folder" => Some(Action::OpenFolder),
                "save" => Some(Action::Save),
                "save_as" => Some(Action::SaveAs),
                "save_all" => Some(Action::SaveAll),
                "close" => Some(Action::CloseTab),
                "close_all" => Some(Action::CloseAll),
                "undo" => Some(Action::Undo),
                "redo" => Some(Action::Redo),
                "cut" => Some(Action::Cut),
                "copy" => Some(Action::Copy),
                "paste" => Some(Action::Paste),
                "delete" => Some(Action::Delete),
                "select_all" => Some(Action::SelectAll),
                "find" => Some(Action::Find),
                "find_next" => Some(Action::FindNext),
                "find_previous" => Some(Action::FindPrevious),
                "replace" => Some(Action::Replace),
                "goto" => Some(Action::GoToLine),
                "sidebar" => Some(Action::ToggleSidebar),
                "toolbar" => Some(Action::ToggleToolbar),
                "status_bar" => Some(Action::ToggleStatusBar),
                "word_wrap" => Some(Action::ToggleWordWrap),
                "line_numbers" => Some(Action::ToggleLineNumbers),
                "preview" => Some(Action::TogglePreview),
                "zoom_in" => Some(Action::ZoomIn),
                "zoom_out" => Some(Action::ZoomOut),
                "zoom_reset" => Some(Action::ZoomReset),
                "prefs" => Some(Action::ShowPreferences),
                _ => None,
            };
            if let Some(action) = action {
                self.dispatch_action(action);
                ctx.request_repaint();
                return;
            }
            match rest {
                // Go through the normal close flow so unsaved changes prompt.
                "exit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "format" => self.format_document(),
                "close_folder" => self.close_folder(),
                "settings_folder" => {
                    let path = self.config.config_dir().to_path_buf();
                    crate::editor_view::open_in_explorer(&path);
                }
                "check_updates" => self.check_for_updates_manual(ctx),
                "about" => self.about_visible = true,
                _ => {}
            }
        } else if let Some(idx) = id
            .strip_prefix("recent:")
            .and_then(|i| i.parse::<usize>().ok())
        {
            if let Some(path) = self.config.session.recent_files.get(idx).cloned() {
                if let Some(doc_id) = self.open_file_path(PathBuf::from(path)) {
                    self.set_active_document(doc_id);
                }
                ctx.request_repaint();
            }
        } else if let Some(idx) = id
            .strip_prefix("theme:")
            .and_then(|i| i.parse::<usize>().ok())
        {
            let themes: Vec<String> = self
                .theme_manager
                .list_themes()
                .iter()
                .map(|t| t.to_string())
                .collect();
            if let Some(name) = themes.get(idx).cloned() {
                self.set_theme(&name);
            }
        } else if let Some(name) = id.strip_prefix("enc:") {
            let enc = match name {
                "UTF-8" => Some(nr_core::Encoding::Utf8),
                "UTF-8 BOM" => Some(nr_core::Encoding::Utf8Bom),
                "UTF-16 LE" => Some(nr_core::Encoding::Utf16Le),
                "UTF-16 BE" => Some(nr_core::Encoding::Utf16Be),
                "Latin-1" => Some(nr_core::Encoding::Latin1),
                _ => None,
            };
            if let (Some(enc), Some(id)) = (enc, self.active_doc) {
                let current = self
                    .documents
                    .get(&id)
                    .map(|d| d.encoding.name() == enc.name());
                if current == Some(false) {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.encoding = enc;
                        doc.mark_modified();
                    }
                }
                self.set_status(&format!("Encoding set to: {name}"));
            }
        } else if let Some(lang) = id.strip_prefix("lang:") {
            if let Some(id) = self.active_doc {
                if let Some(doc) = self.documents.get_mut(&id) {
                    doc.language_id = Some(lang.to_string());
                }
            }
            self.set_status(&format!("Language: {lang}"));
        }
        ctx.request_repaint();
    }
}

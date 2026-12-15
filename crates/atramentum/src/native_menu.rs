//! macOS: the global menu bar, built with `muda` (NSMenu).
//!
//! The in-window egui menu is hidden on macOS; this module builds the same
//! tree as a native menu. Item ids encode what to do (`act:save`,
//! `enc:UTF-8`, `lang:rust`, `theme:2`, `recent:0`), which `app.rs` decodes
//! with [`poll`]. The menu is rebuilt whenever its visible state changes
//! (checked toggles, enabled items, recent files, theme list); that keeps the
//! build code in one place and avoids tracking item handles.

#![cfg(target_os = "macos")]

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::cell::RefCell;

// muda's items are `Rc<...>`-based: not Send, so thread-local (the menu is
// only touched from the UI thread).
thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
    static LAST_SIGNATURE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Everything that changes how the menu looks.
#[derive(Default, Clone)]
pub struct MenuState {
    pub has_document: bool,
    pub has_folder: bool,
    pub has_selection: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub sidebar: bool,
    pub toolbar: bool,
    pub status_bar: bool,
    pub word_wrap: bool,
    pub line_numbers: bool,
    pub preview: bool,
    pub has_preview_doc: bool,
    pub recent: Vec<String>,
    pub themes: Vec<String>,
    pub active_theme: String,
    pub encoding: Option<String>,
    pub language: Option<String>,
}

impl MenuState {
    fn signature(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:?}|{:?}|{}|{:?}|{:?}",
            self.has_document,
            self.has_folder,
            self.has_selection,
            self.can_undo,
            self.can_redo,
            self.sidebar,
            self.toolbar,
            self.status_bar,
            self.word_wrap,
            self.line_numbers,
            self.preview,
            self.has_preview_doc,
            self.recent,
            self.themes,
            self.active_theme,
            self.encoding,
            self.language
        )
    }
}

fn cmd(key: char) -> Option<Accelerator> {
    Some(Accelerator::new(Modifiers::META, key_code(key)))
}
fn cmd_shift(key: char) -> Option<Accelerator> {
    Some(Accelerator::new(
        Modifiers::META | Modifiers::SHIFT,
        key_code(key),
    ))
}
fn opt_shift(key: char) -> Option<Accelerator> {
    Some(Accelerator::new(
        Modifiers::ALT | Modifiers::SHIFT,
        key_code(key),
    ))
}

fn key_code(key: char) -> Code {
    match key {
        'A' => Code::KeyA,
        'C' => Code::KeyC,
        'F' => Code::KeyF,
        'G' => Code::KeyG,
        'H' => Code::KeyH,
        'L' => Code::KeyL,
        'N' => Code::KeyN,
        'O' => Code::KeyO,
        'S' => Code::KeyS,
        'V' => Code::KeyV,
        'W' => Code::KeyW,
        'X' => Code::KeyX,
        'Z' => Code::KeyZ,
        ',' => Code::Comma,
        '=' => Code::Equal,
        '-' => Code::Minus,
        '0' => Code::Digit0,
        _ => Code::KeyA,
    }
}

fn item(id: &str, label: &str, enabled: bool, accel: Option<Accelerator>) -> MenuItem {
    MenuItem::with_id(id, label, enabled, accel)
}

fn sep() -> PredefinedMenuItem {
    PredefinedMenuItem::separator()
}

fn build(s: &MenuState) -> Menu {
    let menu = Menu::new();

    // ---- File ----
    let file = Submenu::new("File", true);
    let _ = file.append_items(&[
        &item("act:new", "New", true, cmd('N')),
        &item("act:open", "Open…", true, cmd('O')),
        &item("act:open_folder", "Open Folder…", true, cmd_shift('O')),
        &sep(),
        &item("act:save", "Save", s.has_document, cmd('S')),
        &item("act:save_as", "Save As…", s.has_document, cmd_shift('S')),
        &item("act:save_all", "Save All", s.has_document, None),
        &sep(),
        &item("act:close", "Close", s.has_document, cmd('W')),
        &item("act:close_all", "Close All", !s.recent.is_empty(), None),
        &item("act:close_folder", "Close Folder", s.has_folder, None),
        &sep(),
    ]);
    let recent = Submenu::new("Open Recent", !s.recent.is_empty());
    for (i, path) in s.recent.iter().enumerate() {
        let label = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .to_string();
        recent
            .append(&item(&format!("recent:{i}"), &label, true, None))
            .ok();
    }
    file.append(&recent).ok();
    let _ = file.append_items(&[&sep(), &item("act:exit", "Quit", true, cmd('Q'))]);
    menu.append(&file).ok();

    // ---- Edit ----
    let edit = Submenu::new("Edit", true);
    let _ = edit.append_items(&[
        &item("act:undo", "Undo", s.can_undo, cmd('Z')),
        &item("act:redo", "Redo", s.can_redo, cmd_shift('Z')),
        &sep(),
        &item("act:cut", "Cut", s.has_selection, cmd('X')),
        &item("act:copy", "Copy", s.has_selection, cmd('C')),
        &item("act:paste", "Paste", s.has_document, cmd('V')),
        &item("act:delete", "Delete", s.has_selection, None),
        &sep(),
        &item(
            "act:format",
            "Format Document",
            s.has_document,
            opt_shift('F'),
        ),
        &item("act:select_all", "Select All", s.has_document, cmd('A')),
    ]);
    menu.append(&edit).ok();

    // ---- Search ----
    let search = Submenu::new("Search", true);
    let _ = search.append_items(&[
        &item("act:find", "Find…", s.has_document, cmd('F')),
        &item("act:find_next", "Find Next", s.has_document, None),
        &item("act:find_previous", "Find Previous", s.has_document, None),
        &item("act:replace", "Replace…", s.has_document, cmd('H')),
        &sep(),
        &item("act:goto", "Go To…", s.has_document, cmd('G')),
    ]);
    menu.append(&search).ok();

    // ---- View ----
    let view = Submenu::new("View", true);
    let _ = view.append_items(&[
        &CheckMenuItem::with_id("act:sidebar", "Sidebar", true, s.sidebar, cmd_shift('L')),
        &CheckMenuItem::with_id("act:toolbar", "Toolbar", true, s.toolbar, None),
        &CheckMenuItem::with_id("act:status_bar", "Status Bar", true, s.status_bar, None),
        &CheckMenuItem::with_id("act:word_wrap", "Word Wrap", true, s.word_wrap, None),
        &CheckMenuItem::with_id(
            "act:line_numbers",
            "Line Numbers",
            true,
            s.line_numbers,
            None,
        ),
        &CheckMenuItem::with_id(
            "act:preview",
            "Markdown Preview",
            s.has_preview_doc,
            s.preview,
            None,
        ),
        &sep(),
        &item("act:zoom_in", "Zoom In", true, cmd('=')),
        &item("act:zoom_out", "Zoom Out", true, cmd('-')),
        &item("act:zoom_reset", "Reset Zoom", true, cmd('0')),
        &sep(),
    ]);
    let themes = Submenu::new("Theme", true);
    for (i, name) in s.themes.iter().enumerate() {
        themes
            .append(&CheckMenuItem::with_id(
                format!("theme:{i}"),
                name,
                true,
                *name == s.active_theme,
                None,
            ))
            .ok();
    }
    view.append(&themes).ok();
    menu.append(&view).ok();

    // ---- Encoding ----
    let encoding = Submenu::new("Encoding", s.has_document);
    for name in ["UTF-8", "UTF-8 BOM", "UTF-16 LE", "UTF-16 BE", "Latin-1"] {
        encoding
            .append(&CheckMenuItem::with_id(
                format!("enc:{name}"),
                name,
                true,
                s.encoding.as_deref() == Some(name),
                None,
            ))
            .ok();
    }
    menu.append(&encoding).ok();

    // ---- Language ----
    let language = Submenu::new("Language", s.has_document);
    let groups: [(&str, &[&str]); 3] = [
        (
            "Programming",
            &[
                "Rust",
                "Java",
                "C#",
                "C++",
                "C",
                "Python",
                "JavaScript",
                "TypeScript",
                "Go",
                "PHP",
                "Prolog",
                "StringTemplate",
                "GeneXus",
            ],
        ),
        ("Data", &["JSON", "YAML", "XML", "TOML", "SQL"]),
        ("Markup", &["HTML", "CSS", "Markdown"]),
    ];
    for (group_name, langs) in groups {
        let group = Submenu::new(group_name, true);
        for lang in langs {
            let checked = s
                .language
                .as_deref()
                .map(|l| l.eq_ignore_ascii_case(lang))
                .unwrap_or(false);
            group
                .append(&CheckMenuItem::with_id(
                    format!("lang:{}", lang.to_lowercase()),
                    *lang,
                    true,
                    checked,
                    None,
                ))
                .ok();
        }
        language.append(&group).ok();
    }
    menu.append(&language).ok();

    // ---- Settings ----
    let settings = Submenu::new("Settings", true);
    let _ = settings.append_items(&[
        &item("act:prefs", "Preferences…", true, cmd(',')),
        &sep(),
        &item("act:settings_folder", "Open Settings Folder", true, None),
    ]);
    menu.append(&settings).ok();

    // ---- Help ----
    let help = Submenu::new("Help", true);
    let _ = help.append_items(&[
        &item("act:check_updates", "Check for Updates…", true, None),
        &sep(),
        &item("act:about", "About Atramentum", true, None),
    ]);
    menu.append(&help).ok();

    menu
}

/// Build (or rebuild) the menu if the visible state changed.
pub fn sync(state: &MenuState) {
    let sig = state.signature();
    let changed = LAST_SIGNATURE.with(|last| last.borrow().as_deref() != Some(sig.as_str()));
    if !changed {
        return;
    }
    let menu = build(state);
    menu.init_for_nsapp();
    MENU.with(|slot| *slot.borrow_mut() = Some(menu));
    LAST_SIGNATURE.with(|last| *last.borrow_mut() = Some(sig));
}

/// Menu item ids clicked since the last call.
pub fn poll() -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        out.push(event.id.0.to_string());
    }
    out
}

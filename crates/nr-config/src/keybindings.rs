//! Key bindings system - maps keyboard input to editor actions

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A keyboard shortcut (single key combination)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// Modifier keys (ctrl, alt, shift, cmd/super)
    pub modifiers: Vec<String>,
    /// Main key
    pub key: String,
}

impl KeyChord {
    /// Parse a key chord from a string like "Ctrl+Shift+S".
    ///
    /// Modifiers are normalized to canonical casing and order
    /// (Ctrl, Alt, Shift, Super), so "ctrl+s", "Shift+Ctrl+S" and
    /// "Ctrl+Shift+S" all denote the same chord. A trailing empty segment
    /// denotes the literal '+' key: "Ctrl++" = Ctrl + '+'.
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split('+').map(|p| p.trim()).collect();

        // Split off the key: normally the last segment, but a trailing empty
        // segment (from "...++") means the key is the literal '+'.
        let (modifier_parts, key) = if parts.len() >= 2 && parts.last() == Some(&"") {
            (&parts[..parts.len() - 1], "+".to_string())
        } else {
            let key = parts.last()?.to_string();
            (&parts[..parts.len() - 1], key)
        };

        if key.is_empty() {
            return None;
        }
        // Normalize single-letter keys to uppercase so "ctrl+s" == "Ctrl+S".
        let key = if key.chars().count() == 1 {
            key.to_uppercase()
        } else {
            key
        };

        let mut modifiers: Vec<&'static str> = Vec::new();
        for m in modifier_parts {
            if m.is_empty() {
                continue;
            }
            let canon = match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => "Ctrl",
                "alt" => "Alt",
                "shift" => "Shift",
                "cmd" | "super" | "meta" | "win" => "Super",
                _ => return None, // unknown modifier
            };
            modifiers.push(canon);
        }
        modifiers.sort_by_key(|m| match *m {
            "Ctrl" => 0,
            "Alt" => 1,
            "Shift" => 2,
            "Super" => 3,
            _ => 4,
        });
        modifiers.dedup();

        Some(Self {
            modifiers: modifiers.iter().map(|s| s.to_string()).collect(),
            key,
        })
    }

    /// Format as a canonical display string (round-trips through `parse`).
    pub fn format(&self) -> String {
        let mut parts = self.modifiers.clone();
        parts.push(self.key.clone());
        parts.join("+")
    }
}

/// Editor actions that can be bound to keys
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Action {
    // File operations
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    CloseAll,
    Exit,

    // Edit operations
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,

    // Search
    Find,
    FindNext,
    FindPrevious,
    Replace,
    GoToLine,
    FindInFiles,

    // View
    ToggleSidebar,
    ToggleToolbar,
    ToggleStatusBar,
    ToggleWordWrap,
    ToggleLineNumbers,
    TogglePreview,
    ZoomIn,
    ZoomOut,
    ZoomReset,

    // Movement
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    MoveWordLeft,
    MoveWordRight,
    MoveLineStart,
    MoveLineEnd,
    MoveDocStart,
    MoveDocEnd,
    PageUp,
    PageDown,

    // Selection
    SelectLeft,
    SelectRight,
    SelectUp,
    SelectDown,
    SelectWordLeft,
    SelectWordRight,
    SelectLineStart,
    SelectLineEnd,
    SelectAllText,

    // Editing
    InsertNewline,
    InsertTab,
    Backspace,
    DeleteForward,
    ToggleComment,
    DuplicateLine,
    DeleteLine,
    MoveLineUp,
    MoveLineDown,

    // Misc
    ShowCommandPalette,
    ShowPreferences,
    ToggleFullscreen,

    // Unbound
    None,
}

impl Action {
    /// Get the human-readable name for this action
    pub fn display_name(&self) -> &'static str {
        match self {
            Action::NewFile => "New File",
            Action::OpenFile => "Open File",
            Action::OpenFolder => "Open Folder",
            Action::Save => "Save",
            Action::SaveAs => "Save As",
            Action::SaveAll => "Save All",
            Action::CloseTab => "Close Tab",
            Action::CloseAll => "Close All",
            Action::Exit => "Exit",
            Action::Undo => "Undo",
            Action::Redo => "Redo",
            Action::Cut => "Cut",
            Action::Copy => "Copy",
            Action::Paste => "Paste",
            Action::Delete => "Delete",
            Action::SelectAll => "Select All",
            Action::Find => "Find",
            Action::FindNext => "Find Next",
            Action::FindPrevious => "Find Previous",
            Action::Replace => "Replace",
            Action::GoToLine => "Go to Line",
            Action::FindInFiles => "Find in Files",
            Action::ToggleSidebar => "Toggle Sidebar",
            Action::ToggleToolbar => "Toggle Toolbar",
            Action::ToggleStatusBar => "Toggle Status Bar",
            Action::ToggleWordWrap => "Toggle Word Wrap",
            Action::ToggleLineNumbers => "Toggle Line Numbers",
            Action::TogglePreview => "Toggle Markdown Preview",
            Action::ZoomIn => "Zoom In",
            Action::ZoomOut => "Zoom Out",
            Action::ZoomReset => "Reset Zoom",
            Action::MoveLeft => "Move Left",
            Action::MoveRight => "Move Right",
            Action::MoveUp => "Move Up",
            Action::MoveDown => "Move Down",
            Action::MoveWordLeft => "Move Word Left",
            Action::MoveWordRight => "Move Word Right",
            Action::MoveLineStart => "Move to Line Start",
            Action::MoveLineEnd => "Move to Line End",
            Action::MoveDocStart => "Move to Document Start",
            Action::MoveDocEnd => "Move to Document End",
            Action::PageUp => "Page Up",
            Action::PageDown => "Page Down",
            Action::SelectLeft => "Select Left",
            Action::SelectRight => "Select Right",
            Action::SelectUp => "Select Up",
            Action::SelectDown => "Select Down",
            Action::SelectWordLeft => "Select Word Left",
            Action::SelectWordRight => "Select Word Right",
            Action::SelectLineStart => "Select to Line Start",
            Action::SelectLineEnd => "Select to Line End",
            Action::SelectAllText => "Select All Text",
            Action::InsertNewline => "Insert Newline",
            Action::InsertTab => "Insert Tab",
            Action::Backspace => "Backspace",
            Action::DeleteForward => "Delete Forward",
            Action::ToggleComment => "Toggle Comment",
            Action::DuplicateLine => "Duplicate Line",
            Action::DeleteLine => "Delete Line",
            Action::MoveLineUp => "Move Line Up",
            Action::MoveLineDown => "Move Line Down",
            Action::ShowCommandPalette => "Command Palette",
            Action::ShowPreferences => "Preferences",
            Action::ToggleFullscreen => "Toggle Fullscreen",
            Action::None => "None",
        }
    }
}

/// Key bindings configuration - maps key chords to actions
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KeyBindings {
    /// Map from key chord string (e.g., "Ctrl+S") to action
    pub bindings: HashMap<String, Action>,
}

impl KeyBindings {
    /// Create with default bindings
    pub fn with_defaults() -> Self {
        let mut bindings = HashMap::new();

        // File
        bindings.insert("Ctrl+N".to_string(), Action::NewFile);
        bindings.insert("Ctrl+O".to_string(), Action::OpenFile);
        bindings.insert("Ctrl+Shift+O".to_string(), Action::OpenFolder);
        bindings.insert("Ctrl+S".to_string(), Action::Save);
        bindings.insert("Ctrl+Shift+S".to_string(), Action::SaveAs);
        bindings.insert("Ctrl+W".to_string(), Action::CloseTab);

        // Edit
        bindings.insert("Ctrl+Z".to_string(), Action::Undo);
        bindings.insert("Ctrl+Y".to_string(), Action::Redo);
        bindings.insert("Ctrl+Shift+Z".to_string(), Action::Redo);
        bindings.insert("Ctrl+X".to_string(), Action::Cut);
        bindings.insert("Ctrl+C".to_string(), Action::Copy);
        bindings.insert("Ctrl+V".to_string(), Action::Paste);
        bindings.insert("Ctrl+A".to_string(), Action::SelectAll);

        // Search
        bindings.insert("Ctrl+F".to_string(), Action::Find);
        bindings.insert("Ctrl+H".to_string(), Action::Replace);
        bindings.insert("F3".to_string(), Action::FindNext);
        bindings.insert("Shift+F3".to_string(), Action::FindPrevious);
        bindings.insert("Ctrl+G".to_string(), Action::GoToLine);
        bindings.insert("Ctrl+Shift+F".to_string(), Action::FindInFiles);

        // View
        bindings.insert("Ctrl+Shift+L".to_string(), Action::ToggleSidebar);
        bindings.insert("Ctrl+Shift+V".to_string(), Action::TogglePreview);
        bindings.insert("Ctrl+=".to_string(), Action::ZoomIn);
        bindings.insert("Ctrl++".to_string(), Action::ZoomIn);
        bindings.insert("Ctrl+-".to_string(), Action::ZoomOut);
        bindings.insert("Ctrl+0".to_string(), Action::ZoomReset);

        // Editing
        bindings.insert("Ctrl+D".to_string(), Action::DuplicateLine);
        bindings.insert("Ctrl+Shift+K".to_string(), Action::DeleteLine);
        bindings.insert("Alt+Up".to_string(), Action::MoveLineUp);
        bindings.insert("Alt+Down".to_string(), Action::MoveLineDown);

        Self { bindings }
    }

    /// Add default bindings for any action the loaded config doesn't bind
    /// to any key yet, without disturbing anything the user already has.
    ///
    /// A `keybindings.toml` saved by an older version of the app has no
    /// entry for actions introduced since — this fills those in from
    /// `with_defaults()` so a new action's shortcut works immediately for
    /// existing installs, instead of only for a fresh config. A default is
    /// only added when both its chord is free (not already claimed by some
    /// other action) and its action isn't already bound to a different
    /// chord (i.e. the user hasn't customized it away) — so this can never
    /// override an explicit user choice.
    pub fn merge_missing_defaults(&mut self) {
        for (chord, action) in KeyBindings::with_defaults().bindings {
            let chord_taken = self.bindings.contains_key(&chord);
            let action_bound = self.bindings.values().any(|a| *a == action);
            if !chord_taken && !action_bound {
                self.bindings.insert(chord, action);
            }
        }
    }

    /// Look up an action for a key chord. The chord string is normalized
    /// first, so "ctrl+s", "Shift+Ctrl+S", etc. match canonical entries.
    pub fn get_action(&self, chord: &str) -> Option<&Action> {
        if let Some(parsed) = KeyChord::parse(chord) {
            if let Some(action) = self.bindings.get(&parsed.format()) {
                return Some(action);
            }
        }
        self.bindings.get(chord)
    }

    /// Look up the chord an action is currently bound to, if any. Inverse
    /// of `get_action`. Used for shortcut hints in the UI so they stay
    /// correct when the user rebinds keys (a hardcoded hint would lie).
    pub fn chord_for_action(&self, action: Action) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(_, a)| **a == action)
            .map(|(chord, _)| chord.as_str())
    }
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self::with_defaults()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_plus_key() {
        let chord = KeyChord::parse("Ctrl++").unwrap();
        assert_eq!(chord.key, "+");
        assert_eq!(chord.modifiers, vec!["Ctrl".to_string()]);
        assert_eq!(chord.format(), "Ctrl++");
        // Round-trip
        assert_eq!(KeyChord::parse(&chord.format()).unwrap(), chord);
    }

    #[test]
    fn parse_normalizes_case_and_order() {
        let a = KeyChord::parse("ctrl+s").unwrap();
        let b = KeyChord::parse("Ctrl+S").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.format(), "Ctrl+S");

        let c = KeyChord::parse("Shift+Ctrl+S").unwrap();
        assert_eq!(c.format(), "Ctrl+Shift+S");
        assert_eq!(c, KeyChord::parse("ctrl+shift+s").unwrap());
    }

    #[test]
    fn parse_modifier_aliases() {
        assert_eq!(KeyChord::parse("Control+A").unwrap().format(), "Ctrl+A");
        assert_eq!(KeyChord::parse("Cmd+Q").unwrap().format(), "Super+Q");
    }

    #[test]
    fn parse_rejects_empty_key_and_unknown_modifier() {
        assert!(KeyChord::parse("").is_none());
        assert!(KeyChord::parse("Hyper+A").is_none());
    }

    #[test]
    fn get_action_normalizes_lookup() {
        let kb = KeyBindings::with_defaults();
        assert_eq!(kb.get_action("ctrl+s"), Some(&Action::Save));
        assert_eq!(kb.get_action("shift+ctrl+s"), Some(&Action::SaveAs));
        assert_eq!(kb.get_action("Ctrl++"), Some(&Action::ZoomIn));
    }

    #[test]
    fn merge_missing_defaults_adds_unbound_action() {
        // Simulates a keybindings.toml saved by an older build: it has no
        // entry at all for an action introduced since (here, TogglePreview
        // stands in for "some action added after this file was written").
        let mut kb = KeyBindings {
            bindings: HashMap::new(),
        };
        kb.bindings.insert("Ctrl+S".to_string(), Action::Save);
        kb.merge_missing_defaults();
        assert_eq!(kb.get_action("Ctrl+Shift+V"), Some(&Action::TogglePreview));
        // Existing binding is untouched.
        assert_eq!(kb.get_action("Ctrl+S"), Some(&Action::Save));
    }

    #[test]
    fn merge_missing_defaults_respects_user_customization() {
        // User rebound TogglePreview's action to a different chord, and
        // separately bound the default chord to something else entirely.
        // Neither customization should be overwritten by the merge.
        let mut kb = KeyBindings {
            bindings: HashMap::new(),
        };
        kb.bindings
            .insert("Ctrl+Alt+P".to_string(), Action::TogglePreview);
        kb.bindings
            .insert("Ctrl+Shift+V".to_string(), Action::ShowCommandPalette);
        kb.merge_missing_defaults();
        assert_eq!(
            kb.get_action("Ctrl+Alt+P"),
            Some(&Action::TogglePreview),
            "user's custom binding for the action must survive"
        );
        assert_eq!(
            kb.get_action("Ctrl+Shift+V"),
            Some(&Action::ShowCommandPalette),
            "the default chord, already claimed by something else, must not be reassigned"
        );
    }

    #[test]
    fn chord_for_action_reflects_current_binding() {
        let mut kb = KeyBindings::with_defaults();
        assert_eq!(
            kb.chord_for_action(Action::TogglePreview),
            Some("Ctrl+Shift+V")
        );
        // After a rebind the new chord is reported — this is what keeps
        // shortcut hints in the UI honest.
        kb.bindings.retain(|_, a| *a != Action::TogglePreview);
        kb.bindings
            .insert("Ctrl+Alt+P".to_string(), Action::TogglePreview);
        assert_eq!(
            kb.chord_for_action(Action::TogglePreview),
            Some("Ctrl+Alt+P")
        );
        assert_eq!(
            kb.chord_for_action(Action::FindInFiles),
            Some("Ctrl+Shift+F")
        );
    }
}

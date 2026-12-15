//! Platform conventions: which modifier is the "primary" one, what Option/Cmd
//! mean while editing text, and how a shortcut chord is printed.
//!
//! Keybindings are stored with a portable spelling (`Ctrl+S`) where `Ctrl`
//! means *the primary shortcut modifier of this OS* — Command on macOS, Ctrl
//! elsewhere. Everything that has to differ per platform is decided here and
//! nowhere else.

pub const IS_MAC: bool = cfg!(target_os = "macos");

/// Is the primary shortcut modifier held? Cmd on macOS, Ctrl elsewhere.
/// The physical Ctrl key on macOS is **not** a shortcut modifier (it is used
/// for Emacs-style editing), so it must not trigger `Ctrl+S`-style bindings.
pub fn is_primary(ctrl: bool, command: bool) -> bool {
    if IS_MAC {
        command
    } else {
        ctrl
    }
}

/// How far one arrow key moves the caret.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Char,
    Word,
    Line,
}

/// Arrow-plus-modifier meaning. macOS: ⌘ = line, ⌥ = word (⌘↑/↓ and ⌘←/→ map
/// to the line/document moves users expect); elsewhere Ctrl = word.
pub fn step(ctrl: bool, alt: bool, command: bool) -> Step {
    if IS_MAC {
        if command && !alt {
            Step::Line
        } else if alt && !command {
            Step::Word
        } else {
            Step::Char
        }
    } else if ctrl {
        Step::Word
    } else {
        Step::Char
    }
}

/// What Backspace/Delete removes. Windows keeps its existing Ctrl /
/// Ctrl+Shift behaviour; macOS uses ⌥ (word) and ⌘ (to line edge).
#[derive(Debug, PartialEq, Eq)]
pub enum DeleteUnit {
    Char,
    Word,
    Line,
}

pub fn delete_unit(ctrl: bool, alt: bool, command: bool, shift: bool) -> DeleteUnit {
    if IS_MAC {
        if command {
            DeleteUnit::Line
        } else if alt {
            DeleteUnit::Word
        } else {
            DeleteUnit::Char
        }
    } else if ctrl && shift {
        DeleteUnit::Line
    } else if ctrl {
        DeleteUnit::Word
    } else {
        DeleteUnit::Char
    }
}

/// Print a stored chord the way this platform writes it: `Ctrl+Shift+V`
/// becomes `⇧⌘V` on macOS and stays as is elsewhere.
pub fn shortcut_label(chord: &str) -> String {
    if !IS_MAC {
        return chord.to_string();
    }
    let mut parts: Vec<&str> = chord.split('+').collect();
    let key = parts.pop().unwrap_or("");
    let alt = parts.contains(&"Alt");
    let shift = parts.contains(&"Shift");
    // `Ctrl` is Command when it is the shortcut modifier (`Ctrl+S` → ⌘S), but
    // next to Alt it means the literal Control key (`Ctrl+Alt+F` → ⌃⌥F).
    let ctrl = parts.contains(&"Ctrl") && alt;
    let cmd = parts.contains(&"Cmd") || (parts.contains(&"Ctrl") && !alt);
    let mut out = String::new();
    // Apple's canonical order: Control, Option, Shift, Command.
    if ctrl {
        out.push('⌃');
    }
    if alt {
        out.push('⌥');
    }
    if shift {
        out.push('⇧');
    }
    if cmd {
        out.push('⌘');
    }
    out.push_str(match key {
        "Plus" => "+",
        "Minus" => "-",
        other => other,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_modifier_is_command_on_mac_and_ctrl_elsewhere() {
        if IS_MAC {
            assert!(is_primary(false, true));
            assert!(!is_primary(true, false));
        } else {
            assert!(is_primary(true, false));
        }
    }

    #[test]
    fn arrow_steps_follow_platform_convention() {
        if IS_MAC {
            assert_eq!(step(false, false, true), Step::Line);
            assert_eq!(step(false, true, false), Step::Word);
            assert_eq!(step(false, false, false), Step::Char);
        } else {
            assert_eq!(step(true, false, false), Step::Word);
            assert_eq!(step(false, false, false), Step::Char);
        }
    }

    #[test]
    fn delete_units_follow_platform_convention() {
        if IS_MAC {
            assert_eq!(delete_unit(false, false, true, false), DeleteUnit::Line);
            assert_eq!(delete_unit(false, true, false, false), DeleteUnit::Word);
            assert_eq!(delete_unit(false, false, false, false), DeleteUnit::Char);
        } else {
            assert_eq!(delete_unit(true, false, false, true), DeleteUnit::Line);
            assert_eq!(delete_unit(true, false, false, false), DeleteUnit::Word);
            assert_eq!(delete_unit(false, false, false, false), DeleteUnit::Char);
        }
    }

    #[test]
    fn shortcut_labels_use_glyphs_only_on_mac() {
        let label = shortcut_label("Ctrl+Shift+V");
        if IS_MAC {
            assert_eq!(label, "⇧⌘V");
            assert_eq!(shortcut_label("Ctrl+S"), "⌘S");
            assert_eq!(shortcut_label("Ctrl+Alt+F"), "⌃⌥F");
            assert_eq!(shortcut_label("Alt+Shift+F"), "⌥⇧F");
        } else {
            assert_eq!(label, "Ctrl+Shift+V");
        }
    }
}

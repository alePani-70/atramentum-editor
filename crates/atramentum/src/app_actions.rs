//! Action dispatch - maps configured key bindings to editor behavior.
//!
//! This module centralizes the handling of `nr_config::Action` values so the
//! global shortcut handler can be driven by the user's keybindings instead of
//! a hardcoded list of egui keys.

use crate::app::AtramentumApp;
use eframe::egui;
use nr_config::Action;

impl AtramentumApp {
    /// Convert an egui key event into a configured action, if any.
    pub fn action_for_key_event(
        &self,
        key: egui::Key,
        modifiers: &egui::Modifiers,
    ) -> Option<Action> {
        let key_name = egui_key_name(key)?;
        let mut parts = Vec::new();
        // "Ctrl" in a stored chord means the primary shortcut modifier: Command
        // on macOS, Ctrl elsewhere. The physical Ctrl key on macOS is only the
        // Emacs-style editing modifier and must not fire Ctrl+S-style actions.
        if crate::platform::is_primary(modifiers.ctrl, modifiers.command) {
            parts.push("Ctrl");
        }
        if modifiers.alt {
            parts.push("Alt");
        }
        if modifiers.shift {
            parts.push("Shift");
        }
        let chord = if parts.is_empty() {
            key_name
        } else {
            format!("{}+{}", parts.join("+"), key_name)
        };
        self.config.keybindings.get_action(&chord).cloned()
    }

    /// Execute a single editor action.
    pub fn dispatch_action(&mut self, action: Action) {
        use nr_config::Action;

        match action {
            Action::None => {}

            // File
            Action::NewFile => self.new_document(),
            Action::OpenFile => self.open_file(),
            Action::OpenFolder => self.open_folder_dialog(),
            Action::Save => self.save_file(),
            Action::SaveAs => self.save_as_file(),
            Action::SaveAll => self.save_all_files(),
            Action::CloseTab => self.close_active_tab(),
            Action::CloseAll => self.close_all_tabs(),
            Action::Exit => {}

            // Edit
            Action::Undo => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.undo();
                    }
                }
            }
            Action::Redo => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.redo();
                    }
                }
            }
            Action::Cut => self.cut(),
            Action::Copy => self.copy(),
            Action::Paste => self.paste(),
            Action::Delete => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.delete_forward();
                    }
                }
            }
            Action::SelectAll => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        let len = doc.len();
                        doc.set_selections(vec![nr_core::Selection::new(0, len)]);
                    }
                }
            }

            // Search
            Action::Find => self.show_find_bar(),
            Action::Replace => self.show_find_bar(),
            Action::FindNext => self.find_next(),
            Action::FindPrevious => self.find_previous(),
            Action::GoToLine => self.goto_line_visible = true,
            Action::FindInFiles => {
                // Default the search directory to the opened folder.
                if self.search_dir.is_empty() {
                    if let Some(ref folder) = self.opened_folder {
                        self.search_dir = folder.to_string_lossy().to_string();
                    }
                }
                self.find_in_files_visible = true;
                self.find_in_files_focus_query = true;
                self.find_in_files_error = None;
            }

            // View
            Action::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                self.config.session.sidebar_visible = self.sidebar_visible;
                self.config.save();
            }
            Action::ToggleToolbar => self.toolbar_visible = !self.toolbar_visible,
            Action::ToggleStatusBar => self.show_status_bar = !self.show_status_bar,
            Action::ToggleWordWrap => {
                self.word_wrap = !self.word_wrap;
                self.config.settings.editor.word_wrap = if self.word_wrap {
                    "word".to_string()
                } else {
                    "off".to_string()
                };
                self.config.save();
            }
            Action::ToggleLineNumbers => self.show_line_numbers = !self.show_line_numbers,
            Action::TogglePreview => self.toggle_markdown_preview(),
            Action::ZoomIn => self.font_size = (self.font_size + 1.0).min(72.0),
            Action::ZoomOut => self.font_size = (self.font_size - 1.0).max(6.0),
            Action::ZoomReset => self.font_size = self.config.settings.editor.font_size,

            // Movement (unbound by default, but honour user bindings)
            Action::MoveLeft => self.move_cursor(nr_core::Movement::Left, false),
            Action::MoveRight => self.move_cursor(nr_core::Movement::Right, false),
            Action::MoveUp => self.move_cursor(nr_core::Movement::Up, false),
            Action::MoveDown => self.move_cursor(nr_core::Movement::Down, false),
            Action::MoveWordLeft => self.move_cursor(nr_core::Movement::WordLeft, false),
            Action::MoveWordRight => self.move_cursor(nr_core::Movement::WordRight, false),
            Action::MoveLineStart => self.move_cursor(nr_core::Movement::Home, false),
            Action::MoveLineEnd => self.move_cursor(nr_core::Movement::End, false),
            Action::MoveDocStart => self.move_cursor(nr_core::Movement::DocumentStart, false),
            Action::MoveDocEnd => self.move_cursor(nr_core::Movement::DocumentEnd, false),
            Action::PageUp => self.move_cursor(nr_core::Movement::PageUp, false),
            Action::PageDown => self.move_cursor(nr_core::Movement::PageDown, false),

            // Selection
            Action::SelectLeft => self.move_cursor(nr_core::Movement::Left, true),
            Action::SelectRight => self.move_cursor(nr_core::Movement::Right, true),
            Action::SelectUp => self.move_cursor(nr_core::Movement::Up, true),
            Action::SelectDown => self.move_cursor(nr_core::Movement::Down, true),
            Action::SelectWordLeft => self.move_cursor(nr_core::Movement::WordLeft, true),
            Action::SelectWordRight => self.move_cursor(nr_core::Movement::WordRight, true),
            Action::SelectLineStart => self.move_cursor(nr_core::Movement::Home, true),
            Action::SelectLineEnd => self.move_cursor(nr_core::Movement::End, true),
            Action::SelectAllText => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        let len = doc.len();
                        doc.set_selections(vec![nr_core::Selection::new(0, len)]);
                    }
                }
            }

            // Editing
            Action::InsertNewline => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.insert_newline();
                    }
                }
            }
            Action::InsertTab => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        if doc.settings.use_spaces {
                            let spaces = " ".repeat(doc.settings.tab_size);
                            doc.insert(&spaces);
                        } else {
                            doc.insert("\t");
                        }
                    }
                }
            }
            Action::Backspace => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.backspace();
                    }
                }
            }
            Action::DeleteForward => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.delete_forward();
                    }
                }
            }
            Action::ToggleComment => self.toggle_comment(),
            Action::DuplicateLine => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.duplicate_line();
                    }
                }
            }
            Action::DeleteLine => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.delete_line();
                    }
                }
            }
            Action::MoveLineUp => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.move_line_up();
                    }
                }
            }
            Action::MoveLineDown => {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.move_line_down();
                    }
                }
            }

            // Misc
            Action::ShowCommandPalette => {}
            Action::ShowPreferences => self.preferences_visible = true,
            Action::ToggleFullscreen => {}
        }
    }

    /// Helper to move the primary cursor or extend the selection.
    fn move_cursor(&mut self, movement: nr_core::Movement, extend_selection: bool) {
        if let Some(id) = self.active_doc {
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.move_cursor(movement, extend_selection);
            }
        }
    }

    /// Toggle a line comment at the current line / selection.
    fn toggle_comment(&mut self) {
        if let Some(id) = self.active_doc {
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.toggle_comment();
            }
        }
    }
}

/// Map an egui key to the key name used by `nr_config::KeyChord`.
fn egui_key_name(key: egui::Key) -> Option<String> {
    use egui::Key;
    let name = match key {
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",

        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",

        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::F13 => "F13",
        Key::F14 => "F14",
        Key::F15 => "F15",
        Key::F16 => "F16",
        Key::F17 => "F17",
        Key::F18 => "F18",
        Key::F19 => "F19",
        Key::F20 => "F20",

        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",

        Key::Escape => "Escape",
        Key::Tab => "Tab",
        Key::Backspace => "Backspace",
        Key::Enter => "Enter",
        Key::Space => "Space",
        Key::Insert => "Insert",
        Key::Delete => "Delete",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",

        Key::PlusEquals => "+",
        Key::Minus => "-",
    };
    Some(name.to_string())
}

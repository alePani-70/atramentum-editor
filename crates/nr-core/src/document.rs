//! Document module - represents an open file with all its state
//!
//! A Document contains the text content (stored in a Rope), cursor selections,
//! undo/redo history, file metadata (path, encoding, line endings), and
//! modification status. It is the central data structure for each open tab.

use ropey::Rope;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::transaction::Transaction;
use crate::{next_document_id, Encoding, History, LineEnding, Selection};

/// Unique identifier for a document
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocumentId(pub u64);

impl Default for DocumentId {
    fn default() -> Self {
        next_document_id()
    }
}

/// Settings that can vary per document
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentSettings {
    /// Number of spaces per tab
    pub tab_size: usize,
    /// Use spaces instead of tabs
    pub use_spaces: bool,
    /// Word wrap mode: "off", "word", "character"
    pub word_wrap: String,
    /// Show line numbers
    pub show_line_numbers: bool,
    /// Highlight the current line
    pub highlight_current_line: bool,
}

impl Default for DocumentSettings {
    fn default() -> Self {
        Self {
            tab_size: 4,
            use_spaces: true,
            word_wrap: "off".to_string(),
            show_line_numbers: true,
            highlight_current_line: true,
        }
    }
}

/// Represents an open document in the editor
///
/// Each open file (or untitled buffer) has one Document instance.
/// The text content is stored in a Rope for efficient editing operations.
pub struct Document {
    /// Unique document identifier
    pub id: DocumentId,
    /// The rope containing the document text
    rope: Rope,
    /// Undo/redo history
    history: History,
    /// Current selections (supports multiple cursors)
    selections: Vec<Selection>,
    /// File path (None for untitled documents)
    pub path: Option<PathBuf>,
    /// File encoding
    pub encoding: Encoding,
    /// Line ending style
    pub line_ending: LineEnding,
    /// Whether the document has unsaved changes
    modified: bool,
    /// Last saved revision number
    last_saved_rev: usize,
    /// Document-specific settings
    pub settings: DocumentSettings,
    /// Cached line count (invalidated on edit)
    line_count: usize,
    /// Document title (filename or "Untitled")
    pub title: String,
    /// Language ID for syntax highlighting (e.g., "rust", "java", "cpp")
    pub language_id: Option<String>,
    /// Whether the document is currently being saved
    pub is_saving: bool,
    /// Modification time of the file on disk when it was last loaded/saved by
    /// us. Used to detect external changes. `None` for untitled documents or
    /// when the file is missing from disk.
    pub disk_modified: Option<std::time::SystemTime>,
    /// Number of lines PageUp/PageDown move; the GUI sets this from the
    /// visible viewport height (defaults to `DEFAULT_PAGE_LINES`).
    page_lines: usize,
}

/// Detect the language ID for a file path based on its extension.
///
/// Returns `None` when the path has no extension; unknown extensions map to
/// the lowercased extension itself (same behaviour as `Document::from_text`).
pub fn detect_language_id(path: &std::path::Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| match ext.to_lowercase().as_str() {
            "rs" => "rust".to_string(),
            "java" => "java".to_string(),
            "cs" => "c_sharp".to_string(),
            "cpp" | "cc" | "cxx" => "cpp".to_string(),
            "c" => "c".to_string(),
            "py" => "python".to_string(),
            "js" => "javascript".to_string(),
            "ts" => "typescript".to_string(),
            "json" => "json".to_string(),
            "yaml" | "yml" => "yaml".to_string(),
            "xml" => "xml".to_string(),
            "toml" => "toml".to_string(),
            "html" | "htm" => "html".to_string(),
            "css" => "css".to_string(),
            "md" => "markdown".to_string(),
            "ari" | "spc" | "sp0" => "prolog".to_string(),
            "go" => "go".to_string(),
            "php" => "php".to_string(),
            "rb" => "ruby".to_string(),
            // StringTemplate group files (GeneXus / ANTLR templates)
            "stg" => "stringtemplate".to_string(),
            // GeneXus property definitions
            "gxp" => "genexus".to_string(),
            _ => ext.to_lowercase(),
        })
}

impl Document {
    /// Default number of lines PageUp/PageDown move when the GUI has not
    /// supplied the actual viewport height.
    const DEFAULT_PAGE_LINES: usize = 25;

    /// Create a new empty document (untitled)
    pub fn new() -> Self {
        let rope = Rope::new();
        let line_count = rope.len_lines();
        Self {
            id: next_document_id(),
            rope,
            history: History::new(),
            selections: vec![Selection::default()],
            path: None,
            encoding: Encoding::Utf8,
            line_ending: LineEnding::Lf,
            modified: false,
            last_saved_rev: 0,
            settings: DocumentSettings::default(),
            line_count,
            title: "Untitled".to_string(),
            language_id: None,
            is_saving: false,
            disk_modified: None,
            page_lines: Self::DEFAULT_PAGE_LINES,
        }
    }

    /// Create a document from text (for opening files)
    pub fn from_text(text: &str, path: Option<PathBuf>) -> Self {
        let mut doc = Self::new();
        doc.rope = Rope::from_str(text);
        doc.line_count = doc.rope.len_lines();
        doc.path = path.clone();

        // Set title from filename
        if let Some(ref p) = path {
            doc.title = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Untitled")
                .to_string();

            // Detect language from extension
            doc.language_id = detect_language_id(p);
        }

        // Detect line endings
        doc.line_ending = LineEnding::detect(text);

        doc
    }

    // --- Text Access ---

    /// Get the entire text content as a string
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// Get a slice of text by byte range.
    ///
    /// Non-char-boundary offsets are floored to the previous boundary so this
    /// never panics on misaligned byte indices.
    pub fn slice(&self, start: usize, end: usize) -> String {
        let start = self.floor_char_boundary(start.min(self.len()));
        let end = self.floor_char_boundary(end.min(self.len()).max(start));
        let char_start = self.rope.byte_to_char(start);
        let char_end = self.rope.byte_to_char(end);
        self.rope.slice(char_start..char_end).to_string()
    }

    /// Number of chars in the byte range `[start, end)`.
    ///
    /// O(log n) via ropey's tracked char counts — no allocation, unlike
    /// `slice(start, end).chars().count()`. Non-char-boundary offsets are
    /// floored like `slice`.
    pub fn slice_char_count(&self, start: usize, end: usize) -> usize {
        let start = self.floor_char_boundary(start.min(self.len()));
        let end = self.floor_char_boundary(end.min(self.len()).max(start));
        self.rope.byte_to_char(end) - self.rope.byte_to_char(start)
    }

    /// Get a line of text by line index (0-based)
    pub fn line(&self, line_idx: usize) -> String {
        if line_idx < self.rope.len_lines() {
            self.rope.line(line_idx).to_string()
        } else {
            String::new()
        }
    }

    /// Get the total number of lines
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// Get the total length in bytes
    pub fn len(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Check if the document is empty
    pub fn is_empty(&self) -> bool {
        self.rope.len_bytes() == 0
    }

    /// Return the longest visible line length in chars (excludes trailing newlines).
    /// Uses the rope lines iterator to avoid per-line String allocations.
    pub fn max_line_chars(&self) -> usize {
        self.rope
            .lines()
            .map(|slice| {
                let mut count = slice.len_chars();
                while count > 0 {
                    let c = slice.char(count - 1);
                    if c == '\n' || c == '\r' {
                        count -= 1;
                    } else {
                        break;
                    }
                }
                count
            })
            .max()
            .unwrap_or(0)
    }

    // --- Editing Operations ---

    /// Insert text at the current cursor position(s)
    /// If a selection exists, it is deleted first (replacement behavior)
    pub fn insert(&mut self, text: &str) {
        let mut transaction = Transaction::new();

        // Sort selections by position (reverse order to maintain indices)
        let mut sorted: Vec<(usize, usize, Option<String>)> = self
            .selections
            .iter()
            .enumerate()
            .map(|(idx, sel)| {
                if sel.has_selection() {
                    let (start, end) = sel.range();
                    let deleted = self.slice(start, end);
                    (idx, start, Some(deleted))
                } else {
                    (idx, sel.cursor(), None)
                }
            })
            .collect();
        sorted.sort_by_key(|(_, pos, _)| std::cmp::Reverse(*pos));

        for (idx, pos, deleted) in sorted {
            // Delete selection if present
            if let Some(deleted_text) = deleted {
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from: pos,
                    to: pos + deleted_text.len(),
                    deleted_text,
                });
            }
            transaction.add_operation(crate::transaction::Operation::Insert {
                at: pos,
                text: text.to_string(),
            });
            // Update selection to be after the inserted text
            self.selections[idx] = Selection::at(pos + text.len());
        }

        self.apply_transaction(transaction);
    }

    /// Insert a single character
    pub fn insert_char(&mut self, ch: char) {
        let mut buf = [0; 4];
        let s = ch.encode_utf8(&mut buf);
        self.insert(s);
    }

    /// Delete the selected text or the character before cursor (backspace)
    pub fn backspace(&mut self) {
        let mut transaction = Transaction::new();

        // Process selections in reverse order to maintain index validity
        let mut sorted: Vec<(usize, Selection)> =
            self.selections.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, sel)| std::cmp::Reverse(sel.start()));

        for (idx, sel) in sorted {
            if sel.has_selection() {
                // Delete selected range
                let (start, end) = sel.range();
                let deleted_text = self.slice(start, end);
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from: start,
                    to: end,
                    deleted_text,
                });
                self.selections[idx] = Selection::at(start);
            } else {
                // Delete character before cursor
                let pos = sel.cursor();
                if pos > 0 {
                    // Find character boundary
                    let char_start = self.prev_char_boundary(pos);
                    let deleted_text = self.slice(char_start, pos);
                    transaction.add_operation(crate::transaction::Operation::Delete {
                        from: char_start,
                        to: pos,
                        deleted_text,
                    });
                    self.selections[idx] = Selection::at(char_start);
                }
            }
        }

        self.apply_transaction(transaction);
    }

    /// Delete the character after cursor (delete key)
    pub fn delete_forward(&mut self) {
        let mut transaction = Transaction::new();

        // Process selections in reverse order to maintain index validity
        let mut sorted: Vec<(usize, Selection)> =
            self.selections.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, sel)| std::cmp::Reverse(sel.start()));

        for (idx, sel) in sorted {
            if sel.has_selection() {
                let (start, end) = sel.range();
                let deleted_text = self.slice(start, end);
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from: start,
                    to: end,
                    deleted_text,
                });
                self.selections[idx] = Selection::at(start);
            } else {
                let pos = sel.cursor();
                if pos < self.len() {
                    let char_end = self.next_char_boundary(pos);
                    let deleted_text = self.slice(pos, char_end);
                    transaction.add_operation(crate::transaction::Operation::Delete {
                        from: pos,
                        to: char_end,
                        deleted_text,
                    });
                }
            }
        }

        self.apply_transaction(transaction);
    }

    /// Helper: delete selected ranges, or compute a delete range via `range_fn` when there is no selection.
    fn delete_with<F>(&mut self, mut range_fn: F)
    where
        F: FnMut(&Self, usize) -> Option<(usize, usize)>,
    {
        let mut transaction = Transaction::new();
        let mut sorted: Vec<(usize, Selection)> =
            self.selections.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, sel)| std::cmp::Reverse(sel.start()));

        for (idx, sel) in sorted {
            if sel.has_selection() {
                let (start, end) = sel.range();
                let deleted_text = self.slice(start, end);
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from: start,
                    to: end,
                    deleted_text,
                });
                self.selections[idx] = Selection::at(start);
            } else if let Some((from, to)) = range_fn(self, sel.cursor()) {
                let deleted_text = self.slice(from, to);
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from,
                    to,
                    deleted_text,
                });
                self.selections[idx] = Selection::at(from);
            }
        }

        self.apply_transaction(transaction);
    }

    /// Delete the word before the cursor (Ctrl+Backspace)
    pub fn delete_word_left(&mut self) {
        self.delete_with(|doc, pos| {
            if pos > 0 {
                let word_start = doc.prev_word_boundary(pos);
                Some((word_start, pos))
            } else {
                None
            }
        });
    }

    /// Delete the word after the cursor (Ctrl+Delete)
    pub fn delete_word_right(&mut self) {
        self.delete_with(|doc, pos| {
            if pos < doc.len() {
                let word_end = doc.next_word_boundary(pos);
                Some((pos, word_end))
            } else {
                None
            }
        });
    }

    /// Delete from cursor to the start of the line (Ctrl+Shift+Backspace)
    pub fn delete_to_line_start(&mut self) {
        self.delete_with(|doc, pos| {
            let line = doc.rope.byte_to_line(pos);
            let line_start = doc.rope.line_to_byte(line);
            if pos > line_start {
                Some((line_start, pos))
            } else {
                None
            }
        });
    }

    /// Delete from cursor to the end of the line content (Ctrl+Shift+Delete)
    pub fn delete_to_line_end(&mut self) {
        self.delete_with(|doc, pos| {
            let line = doc.rope.byte_to_line(pos);
            let line_start = doc.rope.line_to_byte(line);
            let line_text = doc.line(line);
            let display_len = line_text
                .trim_end_matches('\n')
                .trim_end_matches('\r')
                .len();
            let content_end = line_start + display_len;
            if pos < content_end {
                Some((pos, content_end))
            } else {
                None
            }
        });
    }

    /// Duplicate the current line (Ctrl+D)
    pub fn duplicate_line(&mut self) {
        if self.selections.is_empty() {
            return;
        }
        let pos = self.selections[0].cursor();
        let line = self.rope.byte_to_line(pos);
        let line_start = self.rope.line_to_byte(line);
        let line_text = self.line(line);

        // If the line has no trailing newline (last line of the document),
        // prepend one so the copy lands on its own line instead of merging.
        let insert_at = line_start + line_text.len();
        let insert_text = if line_text.ends_with('\n') || line_text.ends_with('\r') {
            line_text
        } else {
            format!("{}{}", self.line_ending.as_str(), line_text)
        };

        let mut transaction = Transaction::new();
        transaction.add_operation(crate::transaction::Operation::Insert {
            at: insert_at,
            text: insert_text,
        });
        self.apply_transaction(transaction);
    }

    /// Delete the current line (Ctrl+Shift+K)
    pub fn delete_line(&mut self) {
        if self.selections.is_empty() {
            return;
        }
        let pos = self.selections[0].cursor();
        let line = self.rope.byte_to_line(pos);
        let line_start = self.rope.line_to_byte(line);
        let line_text = self.line(line);

        let mut transaction = Transaction::new();
        transaction.add_operation(crate::transaction::Operation::Delete {
            from: line_start,
            to: line_start + line_text.len(),
            deleted_text: line_text,
        });
        self.apply_transaction(transaction);

        let new_line = line.min(self.line_count().saturating_sub(1));
        let new_pos = self.rope.line_to_byte(new_line);
        self.selections = vec![Selection::at(new_pos)];
    }

    /// Toggle a line comment for the current line or selected lines (Ctrl+/).
    pub fn toggle_comment(&mut self) {
        if self.selections.is_empty() {
            return;
        }
        let prefix = match self.language_id.as_deref() {
            Some("python") | Some("yaml") | Some("toml") | Some("sh") | Some("bash")
            | Some("ini") | Some("conf") => "# ",
            Some("html") | Some("xml") | Some("svg") => "<!-- ",
            Some("lua") | Some("sql") => "-- ",
            _ => "// ",
        };
        let prefix_trim = prefix.trim_end();
        let prefix_len = prefix.len();
        let trim_len = prefix_trim.len();

        let mut transaction = Transaction::new();
        let mut sorted: Vec<(usize, Selection)> =
            self.selections.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, sel)| std::cmp::Reverse(sel.start()));

        for (idx, sel) in sorted {
            let (start, end) = sel.range();
            let start_line = self.rope.byte_to_line(start);
            let end_line = self.rope.byte_to_line(end.max(start));
            let mut new_cursor = start;
            let mut changed = false;

            for line in (start_line..=end_line).rev() {
                let line_start = self.rope.line_to_byte(line);
                let line_text = self.line(line);
                let display = line_text.trim_end_matches(['\n', '\r']);
                if display.is_empty() {
                    continue;
                }
                let leading_ws = display
                    .bytes()
                    .take_while(|b| b.is_ascii_whitespace())
                    .count();
                let after_ws = line_start + leading_ws;

                if display[leading_ws..].starts_with(prefix_trim) {
                    let rest = &display[leading_ws + trim_len..];
                    let has_space = rest.starts_with(' ');
                    let delete_len = trim_len + if has_space { 1 } else { 0 };
                    let deleted_text = self.slice(after_ws, after_ws + delete_len);
                    transaction.add_operation(crate::transaction::Operation::Delete {
                        from: after_ws,
                        to: after_ws + delete_len,
                        deleted_text,
                    });
                    if line == start_line {
                        new_cursor = new_cursor.saturating_sub(delete_len);
                    }
                    changed = true;
                } else {
                    transaction.add_operation(crate::transaction::Operation::Insert {
                        at: after_ws,
                        text: prefix.to_string(),
                    });
                    if line == start_line {
                        new_cursor += prefix_len;
                    }
                    changed = true;
                }
            }

            if changed {
                self.selections[idx] = Selection::at(new_cursor);
            }
        }

        if !transaction.is_empty() {
            self.apply_transaction(transaction);
        }
    }

    /// Replace the entire document content as a single undoable transaction.
    pub fn replace_whole_text(&mut self, new_text: String) {
        let old_text = self.text();
        let old_len = old_text.len();
        let mut transaction = Transaction::new();
        transaction.add_operation(crate::transaction::Operation::Replace {
            from: 0,
            to: old_len,
            old_text,
            text: new_text,
        });
        self.apply_transaction(transaction);
        self.selections = vec![Selection::at(0)];
    }

    /// Move the current line up (Alt+Up)
    pub fn move_line_up(&mut self) {
        if self.selections.is_empty() {
            return;
        }
        let pos = self.selections[0].cursor();
        let line = self.rope.byte_to_line(pos);
        if line == 0 {
            return;
        }

        let line_start = self.rope.line_to_byte(line);
        let line_text = self.line(line);
        let prev_line_start = self.rope.line_to_byte(line - 1);
        let prev_line_text = self.line(line - 1);
        let cursor_offset = pos - line_start;

        // Swap the two lines as a single Replace so a missing trailing
        // newline on the last line cannot merge them.
        let (prev_content, prev_eol) = split_eol(&prev_line_text);
        let (cur_content, cur_eol) = split_eol(&line_text);
        let sep = if prev_eol.is_empty() {
            self.line_ending.as_str()
        } else {
            prev_eol
        };
        let new_text = format!("{}{}{}{}", cur_content, sep, prev_content, cur_eol);

        let mut transaction = Transaction::new();
        transaction.add_operation(crate::transaction::Operation::Replace {
            from: prev_line_start,
            to: line_start + line_text.len(),
            old_text: format!("{}{}", prev_line_text, line_text),
            text: new_text,
        });
        self.apply_transaction(transaction);

        let new_pos = prev_line_start + cursor_offset.min(cur_content.len());
        self.selections = vec![Selection::at(self.floor_char_boundary(new_pos))];
    }

    /// Move the current line down (Alt+Down)
    pub fn move_line_down(&mut self) {
        if self.selections.is_empty() {
            return;
        }
        let pos = self.selections[0].cursor();
        let line = self.rope.byte_to_line(pos);
        if line + 1 >= self.line_count() {
            return;
        }

        let line_start = self.rope.line_to_byte(line);
        let line_text = self.line(line);
        let next_line_start = self.rope.line_to_byte(line + 1);
        let next_line_text = self.line(line + 1);
        let cursor_offset = pos - line_start;

        // Swap the two lines as a single Replace so a missing trailing
        // newline on the last line cannot merge them.
        let (cur_content, cur_eol) = split_eol(&line_text);
        let (next_content, next_eol) = split_eol(&next_line_text);
        let sep = if cur_eol.is_empty() {
            self.line_ending.as_str()
        } else {
            cur_eol
        };
        let new_text = format!("{}{}{}{}", next_content, sep, cur_content, next_eol);
        let moved_line_start = line_start + next_content.len() + sep.len();

        let mut transaction = Transaction::new();
        transaction.add_operation(crate::transaction::Operation::Replace {
            from: line_start,
            to: next_line_start + next_line_text.len(),
            old_text: format!("{}{}", line_text, next_line_text),
            text: new_text,
        });
        self.apply_transaction(transaction);

        let new_pos = moved_line_start + cursor_offset.min(cur_content.len());
        self.selections = vec![Selection::at(self.floor_char_boundary(new_pos))];
    }

    /// Insert a newline (Enter key)
    pub fn insert_newline(&mut self) {
        let line_ending_str = self.line_ending.as_str();

        let mut transaction = Transaction::new();

        // Process selections in reverse order to maintain index validity
        let mut sorted: Vec<(usize, Selection)> =
            self.selections.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, sel)| std::cmp::Reverse(sel.start()));

        for (idx, sel) in sorted {
            let pos = sel.cursor();

            // Get current line's indent
            let current_line_idx = self.rope.byte_to_line(pos);
            let current_line = self.line(current_line_idx);
            let indent: String = current_line
                .chars()
                .take_while(|c| c.is_whitespace() && *c != '\n' && *c != '\r')
                .collect();

            // Check if we should add extra indent
            let trimmed = current_line.trim();
            let extra_indent: String =
                if trimmed.ends_with('{') || trimmed.ends_with(':') || trimmed.ends_with('(') {
                    if self.settings.use_spaces {
                        " ".repeat(self.settings.tab_size)
                    } else {
                        "	".to_string()
                    }
                } else {
                    String::new()
                };

            // If there's a selection, delete it first
            if sel.has_selection() {
                let (start, end) = sel.range();
                let deleted_text = self.slice(start, end);
                transaction.add_operation(crate::transaction::Operation::Delete {
                    from: start,
                    to: end,
                    deleted_text,
                });
                let insert_text = format!("{}{}{}", line_ending_str, indent, extra_indent);
                transaction.add_operation(crate::transaction::Operation::Insert {
                    at: start,
                    text: insert_text.clone(),
                });
                self.selections[idx] = Selection::at(start + insert_text.len());
            } else {
                let insert_text = format!("{}{}{}", line_ending_str, indent, extra_indent);
                transaction.add_operation(crate::transaction::Operation::Insert {
                    at: pos,
                    text: insert_text.clone(),
                });
                self.selections[idx] = Selection::at(pos + insert_text.len());
            }
        }

        self.apply_transaction(transaction);
    }

    /// Set how many lines PageUp/PageDown move (called by the GUI with the
    /// number of visible rows in the editor viewport).
    pub fn set_page_lines(&mut self, lines: usize) {
        self.page_lines = lines.max(1);
    }

    /// Move cursor in a direction
    pub fn move_cursor(&mut self, movement: Movement, extend_selection: bool) {
        let positions: Vec<usize> = self.selections.iter().map(|s| s.cursor()).collect();
        let mut new_positions = Vec::with_capacity(positions.len());

        for current in positions {
            let new_pos = match movement {
                Movement::Left => self.prev_char_boundary(current),
                Movement::Right => self.next_char_boundary(current),
                Movement::Up => self.move_vertically(current, -1),
                Movement::Down => self.move_vertically(current, 1),
                Movement::Home => self.line_start(current),
                Movement::End => self.line_end(current),
                Movement::PageUp => self.move_vertically(current, -(self.page_lines as isize)),
                Movement::PageDown => self.move_vertically(current, self.page_lines as isize),
                Movement::DocumentStart => 0,
                Movement::DocumentEnd => self.len(),
                Movement::WordLeft => self.prev_word_boundary(current),
                Movement::WordRight => self.next_word_boundary(current),
            };
            new_positions.push(new_pos);
        }

        for (i, new_pos) in new_positions.into_iter().enumerate() {
            if extend_selection {
                self.selections[i].set_head(new_pos);
            } else {
                self.selections[i] = Selection::at(new_pos);
            }
        }
    }

    // --- Selection ---

    /// Get the current selections
    pub fn selections(&self) -> &[Selection] {
        &self.selections
    }

    /// Get the primary cursor position as (line, column in Unicode chars).
    pub fn cursor_line_col(&self) -> (usize, usize) {
        let cursor = self.floor_char_boundary(self.primary_selection().cursor());
        let line = self.rope.byte_to_line(cursor);
        let line_start_byte = self.rope.line_to_byte(line);
        let col = self.rope.byte_to_char(cursor) - self.rope.byte_to_char(line_start_byte);
        (line, col)
    }

    /// Get the primary cursor position as (line, column in UTF-8 bytes).
    /// Unlike [`cursor_line_col`](Self::cursor_line_col), which returns the
    /// column in Unicode characters, this returns a byte offset from the start
    /// of the line, matching the byte-based row geometry (`Row::start_byte` /
    /// `Row::end_byte`) used by renderers.
    pub fn cursor_line_byte_col(&self) -> (usize, usize) {
        let cursor = self.floor_char_boundary(self.primary_selection().cursor());
        let line = self.rope.byte_to_line(cursor);
        let line_start_byte = self.rope.line_to_byte(line);
        (line, cursor - line_start_byte)
    }

    /// Set the primary cursor to a line and column position
    pub fn set_cursor_line_col(&mut self, line: usize, col: usize) {
        let line = line.min(self.line_count.saturating_sub(1));
        let line_start = self.rope.line_to_byte(line);
        let line_text = self.line(line);
        let display_len = line_text
            .trim_end_matches('\n')
            .trim_end_matches('\r')
            .len();
        let col = col.min(display_len);
        // Snap to a valid UTF-8 character boundary (click-to-col uses byte offsets
        // derived from pixel measurements that may land inside a multibyte char).
        let col = {
            let mut c = col;
            while c > 0 && !line_text.is_char_boundary(c) {
                c -= 1;
            }
            c
        };
        let pos = line_start + col;
        self.selections = vec![Selection::at(pos)];
    }

    /// Get the byte offset at the start of a line
    pub fn line_start_byte(&self, line_idx: usize) -> usize {
        self.rope.line_to_byte(line_idx)
    }

    /// Update the head of the primary selection without changing the anchor
    pub fn set_primary_head(&mut self, pos: usize) {
        if let Some(sel) = self.selections.first_mut() {
            sel.set_head(pos);
        }
    }

    /// Set selections
    pub fn set_selections(&mut self, selections: Vec<Selection>) {
        self.selections = selections;
    }

    /// Get the primary selection
    pub fn primary_selection(&self) -> &Selection {
        &self.selections[0]
    }

    // --- Undo/Redo ---

    /// Undo the last transaction
    pub fn undo(&mut self) {
        if let Some(inverse) = self.history.undo() {
            self.apply_raw_transaction(&inverse);
            self.modified = self.history.current_revision() != self.last_saved_rev;
            self.clamp_selections();
        }
    }

    /// Redo the last undone transaction
    pub fn redo(&mut self) {
        if let Some(transaction) = self.history.redo() {
            self.apply_raw_transaction(&transaction);
            self.modified = self.history.current_revision() != self.last_saved_rev;
            self.clamp_selections();
        }
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    // --- State ---

    /// Check if the document has unsaved changes
    pub fn is_modified(&self) -> bool {
        self.modified
    }

    /// Current document revision (increments with each undoable change).
    /// Useful as a cheap dirty signal for caches.
    pub fn revision(&self) -> usize {
        self.history.current_revision()
    }

    /// Mark the document as saved
    pub fn mark_saved(&mut self) {
        self.modified = false;
        self.last_saved_rev = self.history.current_revision();
    }

    /// Mark the document as modified without a content change.
    ///
    /// Used for non-content changes that still require a re-save, such as an
    /// encoding or line-ending conversion.
    pub fn mark_modified(&mut self) {
        self.modified = true;
    }

    /// Get the document title for display
    pub fn display_title(&self) -> String {
        if self.is_modified() {
            format!("{} *", self.title)
        } else {
            self.title.clone()
        }
    }

    // --- Internal ---

    /// Clamp all selection endpoints to valid rope byte positions.
    /// Called after undo/redo when the rope may have shrunk.
    fn clamp_selections(&mut self) {
        let len = self.rope.len_bytes();
        for sel in &mut self.selections {
            let head = sel.head().min(len);
            let anchor = sel.anchor().min(len);
            *sel = Selection::new(anchor, head);
        }
    }

    /// Apply a transaction and record it in history
    fn apply_transaction(&mut self, transaction: Transaction) {
        if transaction.is_empty() {
            return;
        }

        self.apply_raw_transaction(&transaction);
        self.history.push_grouped(transaction);
        self.modified = self.history.current_revision() != self.last_saved_rev;
    }

    /// Apply a transaction to the rope without recording history
    ///
    /// IMPORTANT: ropey uses char indices (not byte offsets) for insert/remove.
    /// We store byte offsets in Selection/Transaction for public API consistency,
    /// so we convert byte offsets -> char indices before calling ropey methods.
    ///
    /// Operations must be added to the transaction in reverse position order
    /// (highest byte index first) so that applying them forward maintains
    /// index validity across multiple cursors.
    fn apply_raw_transaction(&mut self, transaction: &Transaction) {
        for op in transaction.operations() {
            match op {
                crate::transaction::Operation::Insert { at, text } => {
                    // Convert byte offset to char index for ropey
                    let char_idx = self.rope.byte_to_char(*at);
                    self.rope.insert(char_idx, text);
                }
                crate::transaction::Operation::Delete {
                    from,
                    to,
                    deleted_text: _,
                } => {
                    // Convert byte offsets to char indices for ropey
                    let char_from = self.rope.byte_to_char(*from);
                    let char_to = self.rope.byte_to_char(*to);
                    if char_from < char_to {
                        self.rope.remove(char_from..char_to);
                    }
                }
                crate::transaction::Operation::Replace {
                    from,
                    to,
                    old_text: _,
                    text,
                } => {
                    // Convert byte offsets to char indices for ropey
                    let char_from = self.rope.byte_to_char(*from);
                    let char_to = self.rope.byte_to_char(*to);
                    if char_from < char_to {
                        self.rope.remove(char_from..char_to);
                    }
                    self.rope.insert(char_from, text);
                }
            }
        }

        self.line_count = self.rope.len_lines();
    }

    // --- Helper methods for cursor movement ---

    fn prev_char_boundary(&self, pos: usize) -> usize {
        if pos == 0 {
            return 0;
        }
        // Walk backward at most 4 bytes to find the start of the previous UTF-8 character.
        // Continuation bytes have pattern 10xx_xxxx (0x80..=0xBF); any other byte is a start.
        let mut p = pos - 1;
        loop {
            if (self.rope.byte(p) & 0xC0) != 0x80 {
                return p;
            }
            if p == 0 {
                return 0;
            }
            p -= 1;
        }
    }

    /// Floor `pos` to the nearest char boundary at or before it.
    /// If `pos` is already a boundary (or at the doc end) it is returned unchanged.
    /// Floor a byte offset to the previous UTF-8 char boundary.
    ///
    /// Public so session restore and other offset-clamping callers cannot
    /// place a cursor inside a multibyte character.
    pub fn floor_char_boundary(&self, pos: usize) -> usize {
        if pos == 0 || pos >= self.len() {
            return pos;
        }
        // The byte at a boundary is never a UTF-8 continuation byte.
        if (self.rope.byte(pos) & 0xC0) != 0x80 {
            return pos;
        }
        self.prev_char_boundary(pos)
    }

    fn next_char_boundary(&self, pos: usize) -> usize {
        if pos >= self.len() {
            return self.len();
        }
        let ch = self.rope.byte_to_char(pos);
        self.rope.char_to_byte(ch + 1).min(self.len())
    }

    fn move_vertically(&self, pos: usize, lines: isize) -> usize {
        let current_line = self.rope.byte_to_line(pos);
        let new_line = if lines < 0 {
            current_line.saturating_sub((-lines) as usize)
        } else {
            (current_line + lines as usize).min(self.line_count.saturating_sub(1))
        };

        // Try to maintain the same visual column, clamped to the display length
        // (excluding line-ending bytes so the cursor never lands on \n or \r).
        let line_start = self.rope.line_to_byte(new_line);
        let display_len = self
            .line(new_line)
            .trim_end_matches('\n')
            .trim_end_matches('\r')
            .len();
        let col = pos - self.rope.line_to_byte(current_line);
        let new_pos = line_start + display_len.min(col);
        // Snap to a valid UTF-8 boundary so later rope byte_to_char calls don't panic.
        self.floor_char_boundary(new_pos)
    }

    fn line_start(&self, pos: usize) -> usize {
        let line = self.rope.byte_to_line(pos);
        self.rope.line_to_byte(line)
    }

    fn line_end(&self, pos: usize) -> usize {
        let line = self.rope.byte_to_line(pos);
        let line_start = self.rope.line_to_byte(line);
        // Strip both \n and \r so the cursor sits after the last visible character
        // on CRLF lines (not on the \r).
        let display_len = self
            .line(line)
            .trim_end_matches('\n')
            .trim_end_matches('\r')
            .len();
        line_start + display_len
    }

    fn prev_word_boundary(&self, pos: usize) -> usize {
        fn is_word_char(ch: char) -> bool {
            ch.is_alphanumeric() || ch == '_'
        }

        if pos == 0 {
            return 0;
        }

        // Walk the rope backwards without allocating whole-document Strings.
        let char_idx = self.rope.byte_to_char(pos);
        let mut iter = self.rope.chars_at(char_idx);
        let mut byte_pos = pos;

        // Peek at the character before the cursor.
        let first = match iter.prev() {
            Some(ch) => {
                byte_pos -= ch.len_utf8();
                ch
            }
            None => return 0,
        };

        if is_word_char(first) {
            // Cursor is inside or at the end of a word: move to its start.
            while let Some(ch) = iter.prev() {
                if !is_word_char(ch) {
                    return byte_pos;
                }
                byte_pos -= ch.len_utf8();
            }
            return 0;
        }

        // Cursor is on a separator: skip the separator run, then the previous
        // word; return the start of that word.
        let mut found_word = false;
        while let Some(ch) = iter.prev() {
            if is_word_char(ch) {
                byte_pos -= ch.len_utf8();
                found_word = true;
                break;
            }
            byte_pos -= ch.len_utf8();
        }
        if !found_word {
            return 0;
        }
        while let Some(ch) = iter.prev() {
            if !is_word_char(ch) {
                return byte_pos;
            }
            byte_pos -= ch.len_utf8();
        }
        0
    }

    fn next_word_boundary(&self, pos: usize) -> usize {
        fn is_word_char(ch: char) -> bool {
            ch.is_alphanumeric() || ch == '_'
        }

        if pos >= self.len() {
            return self.len();
        }

        // Walk the rope forwards without allocating whole-document Strings.
        let char_idx = self.rope.byte_to_char(pos);
        let mut iter = self.rope.chars_at(char_idx);
        let mut byte_pos = pos;

        let first = match iter.next() {
            Some(ch) => ch,
            None => return self.len(),
        };

        if is_word_char(first) {
            // Cursor is inside or at the start of a word: skip to its end.
            byte_pos += first.len_utf8();
            for ch in iter.by_ref() {
                if !is_word_char(ch) {
                    byte_pos += ch.len_utf8();
                    break;
                }
                byte_pos += ch.len_utf8();
            }
        } else {
            byte_pos += first.len_utf8();
        }

        // Skip the separator run and return the start of the next word.
        for ch in iter {
            if is_word_char(ch) {
                return byte_pos;
            }
            byte_pos += ch.len_utf8();
        }
        self.len()
    }

    /// Return `(word_start, word_end)` byte offsets for the word that contains
    /// byte offset `pos`. If `pos` is on a non-word character both values equal
    /// `pos` (empty range). Word characters are alphanumerics and `_`.
    pub fn word_range_at(&self, pos: usize) -> (usize, usize) {
        fn is_word(ch: char) -> bool {
            ch.is_alphanumeric() || ch == '_'
        }
        let doc_len = self.len();
        if pos >= doc_len {
            return (pos, pos);
        }
        let char_idx = self.rope.byte_to_char(pos);
        if !is_word(self.rope.char(char_idx)) {
            return (pos, pos);
        }
        // Walk the rope in both directions without allocating Strings.
        let mut word_start = pos;
        let mut back = self.rope.chars_at(char_idx);
        while let Some(ch) = back.prev() {
            if !is_word(ch) {
                break;
            }
            word_start -= ch.len_utf8();
        }
        let mut word_end = pos;
        let mut fwd = self.rope.chars_at(char_idx);
        for ch in &mut fwd {
            if !is_word(ch) {
                break;
            }
            word_end += ch.len_utf8();
        }
        (word_start, word_end)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// Split a line into its content and trailing line-ending sequence.
fn split_eol(s: &str) -> (&str, &str) {
    if let Some(stripped) = s.strip_suffix("\r\n") {
        (stripped, "\r\n")
    } else if let Some(stripped) = s.strip_suffix('\n') {
        (stripped, "\n")
    } else if let Some(stripped) = s.strip_suffix('\r') {
        (stripped, "\r")
    } else {
        (s, "")
    }
}

/// Represents a cursor movement direction
#[derive(Debug, Clone, Copy)]
pub enum Movement {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    DocumentStart,
    DocumentEnd,
    WordLeft,
    WordRight,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_char_count_matches_slice_chars_count() {
        let mut doc = Document::new();
        doc.insert("héllo wörld, 你好");
        let len = doc.len();
        // Whole range, mid range (multi-byte), empty range, clamped range.
        for (start, end) in [(0, len), (1, 8), (4, 4), (len - 2, len + 100)] {
            let expected = doc.slice(start, end).chars().count();
            assert_eq!(
                doc.slice_char_count(start, end),
                expected,
                "({start}, {end})"
            );
        }
    }

    #[test]
    fn mark_modified_flags_dirty_without_content_change() {
        let mut doc = Document::new();
        doc.mark_saved();
        assert!(!doc.is_modified());
        // A non-content change (e.g. encoding conversion) still needs a save.
        doc.mark_modified();
        assert!(doc.is_modified());
    }

    #[test]
    fn test_detect_language_id() {
        use std::path::Path;
        assert_eq!(
            detect_language_id(Path::new("foo.rs")),
            Some("rust".to_string())
        );
        // Case-insensitive extension matching
        assert_eq!(
            detect_language_id(Path::new("foo.RS")),
            Some("rust".to_string())
        );
        // No extension -> None
        assert_eq!(detect_language_id(Path::new("Makefile")), None);
        // Unknown extension maps to the lowercased extension itself
        assert_eq!(
            detect_language_id(Path::new("x.WeIrD")),
            Some("weird".to_string())
        );
        // DSLs: StringTemplate group files and GeneXus property definitions.
        // .gxp matching is case-insensitive (e.g. GENERAL.GXP).
        assert_eq!(
            detect_language_id(Path::new("GrpcService.stg")),
            Some("stringtemplate".to_string())
        );
        assert_eq!(
            detect_language_id(Path::new("GENERAL.GXP")),
            Some("genexus".to_string())
        );
    }

    #[test]
    fn test_insert_over_selection_replaces_text() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::new(6, 11)]); // select "world"
        doc.insert("rust");
        assert_eq!(doc.text(), "hello rust");
        assert_eq!(doc.primary_selection().cursor(), 10);
    }

    #[test]
    fn test_backspace_after_paste() {
        let mut doc = Document::from_text("hello", None);
        doc.set_selections(vec![Selection::at(doc.len())]);
        doc.insert(" world");
        assert_eq!(doc.text(), "hello world");
        doc.backspace();
        assert_eq!(doc.text(), "hello worl");
    }

    #[test]
    fn test_paste_over_multibyte_selection_then_backspace() {
        let mut doc = Document::from_text("héllo", None);
        assert_eq!(doc.len(), 6, "héllo is 6 bytes");
        doc.set_selections(vec![Selection::new(1, 3)]); // select "é" (2 bytes)
        doc.insert("a");
        assert_eq!(
            doc.text(),
            "hallo",
            "Expected hallo after replacing é with a"
        );
        doc.backspace();
        assert_eq!(doc.text(), "hllo");
    }

    #[test]
    fn test_backspace_multibyte_char() {
        let mut doc = Document::from_text("é", None);
        doc.set_selections(vec![Selection::at(doc.len())]);
        doc.backspace();
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn test_undo_redo_after_insert() {
        let mut doc = Document::from_text("abc", None);
        doc.set_selections(vec![Selection::new(1, 2)]); // select "b"
        doc.insert("X");
        assert_eq!(doc.text(), "aXc");
        doc.undo();
        assert_eq!(doc.text(), "abc");
        doc.redo();
        assert_eq!(doc.text(), "aXc");
    }

    #[test]
    fn test_undo_clears_modified_flag() {
        let mut doc = Document::from_text("abc", None);
        assert!(!doc.is_modified());

        doc.set_selections(vec![Selection::at(3)]);
        doc.insert("d");
        assert!(doc.is_modified());

        doc.undo();
        assert_eq!(doc.text(), "abc");
        assert!(!doc.is_modified(), "undo should restore unmodified state");

        doc.redo();
        assert_eq!(doc.text(), "abcd");
        assert!(doc.is_modified(), "redo should restore modified state");
    }

    #[test]
    fn test_delete_forward_over_selection() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::new(6, 11)]); // select "world"
        doc.delete_forward();
        assert_eq!(doc.text(), "hello ");
    }

    #[test]
    fn test_insert_newline_basic() {
        let mut doc = Document::from_text("fn main() {}", None);
        doc.set_selections(vec![Selection::at(10)]); // cursor before `{`
        doc.insert_newline();
        assert_eq!(doc.text(), "fn main() \n{}");
    }

    #[test]
    fn test_prev_word_boundary_basic() {
        let doc = Document::from_text("hello world", None);
        // Cursor at end -> start of "world"
        assert_eq!(doc.prev_word_boundary(11), 6);
        // Cursor at start of "world" -> start of "hello"
        assert_eq!(doc.prev_word_boundary(6), 0);
        // Cursor inside "world" -> start of "world"
        assert_eq!(doc.prev_word_boundary(8), 6);
    }

    #[test]
    fn test_next_word_boundary_basic() {
        let doc = Document::from_text("hello world", None);
        // Cursor at start -> start of "world"
        assert_eq!(doc.next_word_boundary(0), 6);
        // Cursor at start of "world" -> end of string
        assert_eq!(doc.next_word_boundary(6), 11);
        // Cursor inside "hello" -> start of "world"
        assert_eq!(doc.next_word_boundary(3), 6);
    }

    #[test]
    fn test_move_cursor_word_left() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::at(11)]); // end
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 6);
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 0);
    }

    #[test]
    fn test_move_cursor_word_right() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.move_cursor(Movement::WordRight, false);
        assert_eq!(doc.primary_selection().cursor(), 6);
        doc.move_cursor(Movement::WordRight, false);
        assert_eq!(doc.primary_selection().cursor(), 11);
    }

    #[test]
    fn test_delete_word_left() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::at(11)]); // end
        doc.delete_word_left();
        assert_eq!(doc.text(), "hello ");
        doc.delete_word_left();
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn test_delete_word_right() {
        let mut doc = Document::from_text("hello world", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.delete_word_right();
        assert_eq!(doc.text(), "world");
        doc.set_selections(vec![Selection::at(0)]);
        doc.delete_word_right();
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn test_prev_word_boundary_multibyte() {
        let doc = Document::from_text("héllo world", None);
        // héllo world: h(1b), é(2b), l(1b), l(1b), o(1b), sp(1b), w(1b), o(1b), r(1b), l(1b), d(1b)
        // bytes: 0, 1-2, 3, 4, 5, 6, 7, 8, 9, 10, 11. Total = 12 bytes, 11 chars
        // Cursor at end (byte 12) -> should go to start of "world" (byte 7)
        assert_eq!(doc.prev_word_boundary(12), 7);
        // Cursor at start of "world" (byte 7) -> start of document
        assert_eq!(doc.prev_word_boundary(7), 0);
        // Cursor inside "héllo" (byte 3, after é) -> start of document
        assert_eq!(doc.prev_word_boundary(3), 0);
    }

    #[test]
    fn test_next_word_boundary_multibyte() {
        let doc = Document::from_text("héllo world", None);
        // Cursor at start (byte 0) -> start of "world" (byte 7)
        assert_eq!(doc.next_word_boundary(0), 7);
        // Cursor at start of "world" (byte 7) -> end of string (byte 12)
        assert_eq!(doc.next_word_boundary(7), 12);
        // Cursor inside "héllo" (byte 3, after é) -> start of "world" (byte 7)
        assert_eq!(doc.next_word_boundary(3), 7);
    }

    #[test]
    fn test_move_cursor_word_left_multibyte() {
        let mut doc = Document::from_text("héllo world", None);
        doc.set_selections(vec![Selection::at(12)]); // end
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 7);
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 0);
    }

    #[test]
    fn test_move_cursor_word_right_multibyte() {
        let mut doc = Document::from_text("héllo world", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.move_cursor(Movement::WordRight, false);
        assert_eq!(doc.primary_selection().cursor(), 7);
        doc.move_cursor(Movement::WordRight, false);
        assert_eq!(doc.primary_selection().cursor(), 12);
    }

    #[test]
    fn test_prev_word_boundary_with_punctuation() {
        let doc = Document::from_text("foo.bar", None);
        // Cursor at end -> start of "bar"
        assert_eq!(doc.prev_word_boundary(7), 4);
        // Cursor at start of "bar" -> start of "foo"
        assert_eq!(doc.prev_word_boundary(4), 0);
        // Cursor inside "bar" -> start of "bar"
        assert_eq!(doc.prev_word_boundary(6), 4);

        let doc2 = Document::from_text("foo)bar", None);
        assert_eq!(doc2.prev_word_boundary(7), 4);
        assert_eq!(doc2.prev_word_boundary(4), 0);
    }

    #[test]
    fn test_next_word_boundary_with_punctuation() {
        let doc = Document::from_text("foo.bar", None);
        // Cursor at start -> start of "bar"
        assert_eq!(doc.next_word_boundary(0), 4);
        // Cursor at start of "bar" -> end of string
        assert_eq!(doc.next_word_boundary(4), 7);
        // Cursor before '.' -> start of "bar"
        assert_eq!(doc.next_word_boundary(3), 4);

        let doc2 = Document::from_text("foo)bar", None);
        assert_eq!(doc2.next_word_boundary(0), 4);
        assert_eq!(doc2.next_word_boundary(3), 4);
    }

    #[test]
    fn test_duplicate_last_line_without_newline() {
        let mut doc = Document::from_text("foo\nbar", None);
        doc.set_selections(vec![Selection::at(5)]); // on "bar" (no trailing \n)
        doc.duplicate_line();
        assert_eq!(doc.text(), "foo\nbar\nbar");
    }

    #[test]
    fn test_duplicate_line_with_newline() {
        let mut doc = Document::from_text("foo\nbar\n", None);
        doc.set_selections(vec![Selection::at(1)]); // on "foo"
        doc.duplicate_line();
        assert_eq!(doc.text(), "foo\nfoo\nbar\n");
    }

    #[test]
    fn test_move_line_down_into_last_line_without_newline() {
        let mut doc = Document::from_text("a\nb", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.move_line_down();
        assert_eq!(doc.text(), "b\na");
        // cursor follows the moved line
        assert_eq!(doc.primary_selection().cursor(), 2);
    }

    #[test]
    fn test_move_last_line_up_without_newline() {
        let mut doc = Document::from_text("a\nb", None);
        doc.set_selections(vec![Selection::at(3)]); // on "b"
        doc.move_line_up();
        assert_eq!(doc.text(), "b\na");
        assert_eq!(doc.primary_selection().cursor(), 1);
    }

    #[test]
    fn test_move_line_down_with_newlines() {
        let mut doc = Document::from_text("a\nb\nc\n", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.move_line_down();
        assert_eq!(doc.text(), "b\na\nc\n");
    }

    #[test]
    fn test_move_line_up_down_roundtrip_undo() {
        let mut doc = Document::from_text("one\ntwo\nthree", None);
        doc.set_selections(vec![Selection::at(5)]); // "two"
        doc.move_line_down();
        assert_eq!(doc.text(), "one\nthree\ntwo");
        doc.undo();
        assert_eq!(doc.text(), "one\ntwo\nthree");
        doc.set_selections(vec![Selection::at(5)]);
        doc.move_line_up();
        assert_eq!(doc.text(), "two\none\nthree");
        doc.undo();
        assert_eq!(doc.text(), "one\ntwo\nthree");
    }

    #[test]
    fn test_undo_grouping_typing() {
        let mut doc = Document::from_text("", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.insert("a");
        doc.insert("b");
        doc.insert("c");
        assert_eq!(doc.text(), "abc");
        // Grouped: a single undo restores the empty document
        doc.undo();
        assert_eq!(doc.text(), "");
        assert!(!doc.is_modified(), "undo of grouped typing clears modified");
        doc.redo();
        assert_eq!(doc.text(), "abc");
    }

    #[test]
    fn test_undo_grouping_separate_groups() {
        let mut doc = Document::from_text("", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.insert("a");
        // Non-adjacent insert starts a new group
        doc.set_selections(vec![Selection::at(0)]);
        doc.insert("b");
        assert_eq!(doc.text(), "ba");
        doc.undo();
        assert_eq!(doc.text(), "a");
        doc.undo();
        assert_eq!(doc.text(), "");
        assert!(!doc.can_undo());
    }

    #[test]
    fn test_word_range_at() {
        let doc = Document::from_text("foo bar_baz qux", None);
        assert_eq!(doc.word_range_at(0), (0, 3));
        assert_eq!(doc.word_range_at(5), (4, 11)); // "bar_baz"
        assert_eq!(doc.word_range_at(3), (3, 3)); // on separator
        assert_eq!(doc.word_range_at(15), (15, 15)); // at end
        let doc = Document::from_text("héllo wörld", None);
        assert_eq!(doc.word_range_at(1), (0, 6)); // é is 2 bytes
    }

    #[test]
    fn test_word_navigation_with_punctuation() {
        let mut doc = Document::from_text("self.documents.get(id)", None);
        doc.set_selections(vec![Selection::at(doc.len())]);
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 19); // start of "id"
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 15); // start of "get"
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 5); // start of "documents"
        doc.move_cursor(Movement::WordLeft, false);
        assert_eq!(doc.primary_selection().cursor(), 0); // start of "self"
    }

    #[test]
    fn test_move_vertically_snaps_to_char_boundary() {
        // Line 0: "a" (byte 0), line 1: "é" (bytes 2-3). Moving down from
        // the end of line 0 must not land inside the two-byte "é".
        let mut doc = Document::from_text("a\né", None);
        doc.set_selections(vec![Selection::at(1)]);
        doc.move_cursor(Movement::Down, false);
        assert_eq!(doc.primary_selection().cursor(), 2);
    }

    #[test]
    fn test_move_line_down_with_multibyte_line() {
        // Regression test: moving a multibyte line down must not panic and must
        // leave the cursor on a valid char boundary.
        let mut doc = Document::from_text("a\n🎉", None);
        doc.set_selections(vec![Selection::at(1)]); // end of "a"
        doc.move_line_down();
        assert_eq!(doc.primary_selection().cursor(), 6); // end of document
        assert_eq!(doc.text(), "🎉\na");
    }

    #[test]
    fn test_insert_newline_uses_settings_indent() {
        let mut doc = Document::from_text("fn main() {", None);
        doc.settings.use_spaces = false;
        doc.settings.tab_size = 4;
        doc.set_selections(vec![Selection::at(doc.len() - 1)]); // before {
        doc.insert_newline();
        assert_eq!(doc.text(), "fn main() \n\t{");

        let mut doc2 = Document::from_text("fn main() {", None);
        doc2.settings.use_spaces = true;
        doc2.settings.tab_size = 2;
        doc2.set_selections(vec![Selection::at(doc2.len() - 1)]);
        doc2.insert_newline();
        assert_eq!(doc2.text(), "fn main() \n  {");
    }

    #[test]
    fn test_slice_floors_non_boundary_offsets() {
        let doc = Document::from_text("héllo", None); // é occupies bytes 1-2
                                                      // Byte 2 is inside "é"; slice must floor both ends and return "é".
        assert_eq!(doc.slice(1, 3), "é");
        // End before start is clamped to an empty range.
        assert_eq!(doc.slice(2, 1), "");
    }

    #[test]
    fn test_floor_char_boundary() {
        let doc = Document::from_text("héllo", None); // é occupies bytes 1-2
        assert_eq!(doc.floor_char_boundary(0), 0);
        assert_eq!(doc.floor_char_boundary(2), 1); // inside é floors to its start
        assert_eq!(doc.floor_char_boundary(3), 3); // after é is a boundary
        assert_eq!(doc.floor_char_boundary(doc.len()), doc.len()); // end of document
    }

    #[test]
    fn test_cursor_line_col_is_char_column() {
        let mut doc = Document::from_text("héllo", None);
        doc.set_selections(vec![Selection::at(3)]); // after "él"
        let (line, col) = doc.cursor_line_col();
        assert_eq!(line, 0);
        assert_eq!(col, 2); // 'h', 'é'
    }

    #[test]
    fn test_cursor_line_byte_col_is_byte_column() {
        let mut doc = Document::from_text("héllo", None); // é occupies bytes 1-2
        doc.set_selections(vec![Selection::at(3)]); // after "hé" in bytes
        let (line, col) = doc.cursor_line_byte_col();
        assert_eq!(line, 0);
        assert_eq!(col, 3); // 'h' (1 byte) + 'é' (2 bytes)
    }

    #[test]
    fn test_page_up_down_uses_configured_page_lines() {
        let text: String = (0..100).map(|i| format!("line{}\n", i)).collect();
        let mut doc = Document::from_text(&text, None);
        doc.set_selections(vec![Selection::at(doc.len())]); // last line

        doc.set_page_lines(10);
        doc.move_cursor(Movement::PageUp, false);
        let (line, _) = doc.cursor_line_col();
        assert_eq!(line, 90); // cursor starts on line 100 (after trailing \n)

        doc.move_cursor(Movement::PageDown, false);
        let (line, _) = doc.cursor_line_col();
        assert_eq!(line, 100);

        // Zero/one is clamped to at least one line.
        doc.set_page_lines(0);
        doc.move_cursor(Movement::PageUp, false);
        let (line, _) = doc.cursor_line_col();
        assert_eq!(line, 99);
    }

    #[test]
    fn test_toggle_comment_basic() {
        let mut doc = Document::from_text("hello\nworld", None);
        doc.set_selections(vec![Selection::at(0)]);
        doc.toggle_comment();
        assert_eq!(doc.text(), "// hello\nworld");
        doc.toggle_comment();
        assert_eq!(doc.text(), "hello\nworld");
    }

    #[test]
    fn test_toggle_comment_respects_language() {
        let mut doc = Document::from_text("print('hi')", None);
        doc.language_id = Some("python".to_string());
        doc.set_selections(vec![Selection::at(0)]);
        doc.toggle_comment();
        assert_eq!(doc.text(), "# print('hi')");
    }
}

//! nr-core - Core document engine for NotepadRust
//!
//! This crate provides the fundamental text editing primitives:
//! - Document: represents an open file with all its state
//! - Rope: efficient text storage (via ropey crate)
//! - Selection: cursor and multi-cursor support
//! - Transaction: undo/redo system
//! - History: command history management
//! - Encoding: text encoding detection and conversion

mod document;
mod encoding;
mod history;
mod line_ending;
mod selection;
mod transaction;

pub use document::{detect_language_id, Document, DocumentId, DocumentSettings, Movement};
pub use encoding::{Encoding, EncodingDetector};
pub use history::History;
pub use line_ending::LineEnding;
pub use selection::{Cursor, Direction, Selection};
pub use transaction::{Operation, Transaction};

use std::sync::atomic::{AtomicU64, Ordering};

/// Generates unique document IDs
static DOCUMENT_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Create a new unique document ID
pub fn next_document_id() -> DocumentId {
    DocumentId(DOCUMENT_ID_COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Position in a document (line and column)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// A range of text in a document
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    pub start: usize, // byte offset
    pub end: usize,   // byte offset
}

impl TextRange {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn contains(&self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }
}

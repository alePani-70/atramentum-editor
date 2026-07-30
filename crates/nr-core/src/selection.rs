//! Selection module - cursor and multi-cursor support
//!
//! A Selection represents a range of text with a direction.
//! When anchor == head, it's a single cursor position.
//! When anchor != head, it's a text selection for copy/paste/delete.

/// Represents the direction of a selection
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,  // head >= anchor
    Backward, // head < anchor
}

/// A text selection with anchor (fixed) and head (moving/cursor) positions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// The fixed end of the selection (where selection started)
    anchor: usize,
    /// The moving end of the selection (cursor position)
    head: usize,
}

/// A cursor position in the document
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    pub position: usize, // byte offset
}

impl Selection {
    /// Create a cursor (no selection) at the given position
    pub fn at(position: usize) -> Self {
        Self {
            anchor: position,
            head: position,
        }
    }

    /// Create a selection with given anchor and head
    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    /// The fixed end (anchor)
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The moving end (head/cursor)
    pub fn head(&self) -> usize {
        self.head
    }

    /// The cursor position (same as head)
    pub fn cursor(&self) -> usize {
        self.head
    }

    /// Set the anchor position
    pub fn set_anchor(&mut self, pos: usize) {
        self.anchor = pos;
    }

    /// Set the head (cursor) position
    pub fn set_head(&mut self, pos: usize) {
        self.head = pos;
    }

    /// Set both positions to the same value (collapse to cursor)
    pub fn collapse(&mut self, pos: usize) {
        self.anchor = pos;
        self.head = pos;
    }

    /// Whether this is just a cursor (no selected text)
    pub fn is_cursor(&self) -> bool {
        self.anchor == self.head
    }

    /// Whether this selection has a range (not just a cursor)
    pub fn has_selection(&self) -> bool {
        self.anchor != self.head
    }

    /// The start of the selection (min of anchor/head)
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }

    /// The end of the selection (max of anchor/head)
    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }

    /// Get the selection range as (start, end) tuple
    pub fn range(&self) -> (usize, usize) {
        (self.start(), self.end())
    }

    /// The direction of the selection
    pub fn direction(&self) -> Direction {
        if self.head >= self.anchor {
            Direction::Forward
        } else {
            Direction::Backward
        }
    }

    /// Get the selected text length in bytes
    pub fn len(&self) -> usize {
        self.end() - self.start()
    }

    /// Check if the selection is empty (just a cursor)
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Check if a byte offset is within this selection
    pub fn contains(&self, offset: usize) -> bool {
        self.start() <= offset && offset < self.end()
    }

    /// Merge another selection into this one (union)
    pub fn merge(&mut self, other: &Selection) {
        let new_start = self.start().min(other.start());
        let new_end = self.end().max(other.end());
        self.anchor = new_start;
        self.head = new_end;
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self::at(0)
    }
}

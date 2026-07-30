//! Transaction module - undo/redo system
//!
//! A Transaction represents an atomic set of editing operations.
//! Transactions are invertible: applying the inverse undoes the change.
//! The History stores a stack of transactions for undo/redo support.

use serde::{Deserialize, Serialize};

/// A single editing operation (insert, delete, or replace)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Operation {
    /// Insert text at a byte position
    Insert { at: usize, text: String },
    /// Delete text in a byte range (stores deleted text for undo)
    Delete {
        from: usize,
        to: usize,
        deleted_text: String,
    },
    /// Replace text in a byte range with new text
    Replace {
        from: usize,
        to: usize,
        old_text: String,
        text: String,
    },
}

/// A Transaction is a group of operations applied atomically.
/// It can be inverted to produce an undo transaction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    operations: Vec<Operation>,
}

impl Transaction {
    /// Create a new empty transaction
    pub fn new() -> Self {
        Self {
            operations: Vec::new(),
        }
    }

    /// Add an operation to this transaction
    pub fn add_operation(&mut self, op: Operation) {
        self.operations.push(op);
    }

    /// Get all operations in this transaction
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// Check if the transaction has no operations
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    /// Create the inverse transaction (for undo)
    pub fn inverse(&self) -> Self {
        let mut inverse = Transaction::new();

        // Reverse the operations and invert each one
        for op in self.operations.iter().rev() {
            let inv_op = match op.clone() {
                Operation::Insert { at, text } => Operation::Delete {
                    from: at,
                    to: at + text.len(),
                    deleted_text: String::new(),
                },
                Operation::Delete {
                    from,
                    to: _,
                    deleted_text,
                } => Operation::Insert {
                    at: from,
                    text: deleted_text,
                },
                Operation::Replace {
                    from,
                    to: _,
                    old_text,
                    text,
                } => Operation::Replace {
                    from,
                    // After forward Replace, `text` occupies [from, from+text.len()).
                    // Undo must remove exactly those bytes and restore old_text.
                    to: from + text.len(),
                    old_text: text,
                    text: old_text,
                },
            };
            inverse.add_operation(inv_op);
        }

        inverse
    }

    /// Merge another transaction into this one (for grouping consecutive edits)
    pub fn merge(&mut self, other: &Transaction) {
        self.operations.extend(other.operations.iter().cloned());
    }

    /// If this transaction is a single Insert of exactly one character,
    /// return its position and text.
    pub fn as_single_char_insert(&self) -> Option<(usize, &str)> {
        if self.operations.len() == 1 {
            if let Operation::Insert { at, text } = &self.operations[0] {
                if text.chars().count() == 1 {
                    return Some((*at, text.as_str()));
                }
            }
        }
        None
    }

    /// Append a single-character insert to this transaction if it consists of
    /// a single Insert ending exactly at `at`. Returns true when merged.
    pub fn append_char_insert(&mut self, at: usize, text: &str) -> bool {
        if self.operations.len() == 1 {
            if let Operation::Insert { at: a, text: t } = &mut self.operations[0] {
                if *a + t.len() == at {
                    t.push_str(text);
                    return true;
                }
            }
        }
        false
    }
}

impl Default for Transaction {
    fn default() -> Self {
        Self::new()
    }
}

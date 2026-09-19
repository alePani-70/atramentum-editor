//! History module - manages undo/redo stacks
//!
//! Stores a stack of transactions for undo and redo.
//! Groups consecutive small transactions (like character insertions)
//! into undo groups based on time threshold.

use crate::Transaction;
use std::time::{Duration, Instant};

/// Time threshold for grouping consecutive edits into a single undo
const UNDO_GROUP_TIMEOUT_MS: u64 = 5000; // 5 seconds
/// Maximum number of transactions kept in the undo stack.
const MAX_UNDO_ENTRIES: usize = 1000;

/// Manages the undo/redo history for a document
pub struct History {
    /// Stack of applied transactions (for undo)
    undo_stack: Vec<Transaction>,
    /// Stack of undone transactions (for redo)
    redo_stack: Vec<Transaction>,
    /// Current revision number (increments with each transaction)
    revision: usize,
    /// Timestamp of the last edit
    last_edit_time: Option<Instant>,
}

impl History {
    /// Create a new empty history
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            revision: 0,
            last_edit_time: None,
        }
    }

    /// Push a new transaction onto the undo stack
    ///
    /// This clears the redo stack (new edits invalidate redo history)
    pub fn push(&mut self, transaction: Transaction) {
        self.redo_stack.clear();
        self.undo_stack.push(transaction);
        self.trim_undo_stack();
        self.revision += 1;
        self.last_edit_time = Some(Instant::now());
    }

    /// Push a transaction, merging it into the previous undo entry when both
    /// are adjacent single-character inserts within the grouping time window
    /// (so typing a word undoes in one step).
    ///
    /// A merge does NOT increment the revision: undoing the merged group
    /// returns to the exact revision (and modified state) from before the
    /// group started.
    pub fn push_grouped(&mut self, transaction: Transaction) {
        let can_group = self.should_group();
        self.redo_stack.clear();
        self.last_edit_time = Some(Instant::now());

        if can_group {
            if let Some((at, text)) = transaction.as_single_char_insert() {
                if let Some(top) = self.undo_stack.last_mut() {
                    if top.append_char_insert(at, text) {
                        return; // merged; revision unchanged
                    }
                }
            }
        }

        self.undo_stack.push(transaction);
        self.trim_undo_stack();
        self.revision += 1;
    }

    /// Pop the last transaction for undo
    ///
    /// Returns the transaction to apply as inverse, and pushes it to redo stack.
    pub fn undo(&mut self) -> Option<Transaction> {
        if let Some(txn) = self.undo_stack.pop() {
            let inverse = txn.inverse();
            self.redo_stack.push(txn);
            self.revision -= 1;
            Some(inverse)
        } else {
            None
        }
    }

    /// Pop the last undone transaction for redo
    pub fn redo(&mut self) -> Option<Transaction> {
        if let Some(txn) = self.redo_stack.pop() {
            self.undo_stack.push(txn.clone());
            self.revision += 1;
            Some(txn)
        } else {
            None
        }
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Get the current revision number
    pub fn current_revision(&self) -> usize {
        self.revision
    }

    /// Drop the oldest entries if the undo stack exceeds the size limit.
    fn trim_undo_stack(&mut self) {
        if self.undo_stack.len() > MAX_UNDO_ENTRIES {
            let drop = self.undo_stack.len() - MAX_UNDO_ENTRIES;
            self.undo_stack.drain(..drop);
        }
    }

    /// Check if we should group this edit with the previous one
    pub fn should_group(&self) -> bool {
        match self.last_edit_time {
            Some(time) => {
                let elapsed = time.elapsed();
                elapsed < Duration::from_millis(UNDO_GROUP_TIMEOUT_MS)
            }
            None => false,
        }
    }

    /// Clear all history
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = 0;
        self.last_edit_time = None;
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_undo_stack_is_capped() {
        let mut history = History::new();
        for i in 0..MAX_UNDO_ENTRIES + 50 {
            let mut txn = Transaction::new();
            txn.add_operation(crate::Operation::Insert {
                at: i,
                text: "a".to_string(),
            });
            history.push(txn);
        }
        assert_eq!(history.undo_stack.len(), MAX_UNDO_ENTRIES);
        assert!(history.can_undo());
    }

    #[test]
    fn test_clear_resets_revision() {
        let mut history = History::new();
        let mut txn = Transaction::new();
        txn.add_operation(crate::Operation::Insert {
            at: 0,
            text: "a".to_string(),
        });
        history.push(txn);
        assert_eq!(history.current_revision(), 1);

        history.clear();
        assert_eq!(history.current_revision(), 0);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
    }
}

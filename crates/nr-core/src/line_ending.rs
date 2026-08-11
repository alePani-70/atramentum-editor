//! Line Ending module - handles different line ending styles
//!
//! Supports CRLF (Windows), LF (Unix/macOS), and CR (classic Mac).
//! Auto-detects from file content and normalizes internally to LF.

use serde::{Deserialize, Serialize};

/// Line ending style variants
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnding {
    /// \n - Unix/Linux/macOS
    Lf,
    /// \r\n - Windows
    Crlf,
    /// \r - Classic Mac OS
    Cr,
}

impl LineEnding {
    /// Get the line ending as a string
    pub fn as_str(&self) -> &'static str {
        match self {
            LineEnding::Lf => "\n",
            LineEnding::Crlf => "\r\n",
            LineEnding::Cr => "\r",
        }
    }

    /// Get the display name
    pub fn name(&self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::Crlf => "CRLF",
            LineEnding::Cr => "CR",
        }
    }

    /// Detect line ending from text content
    ///
    /// Counts occurrences of each style and returns the most common.
    /// Defaults to LF if no line endings are found.
    pub fn detect(text: &str) -> Self {
        let mut crlf_count = 0;
        let mut lf_count = 0;
        let mut cr_count = 0;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\r' {
                if chars.peek() == Some(&'\n') {
                    crlf_count += 1;
                    chars.next();
                } else {
                    cr_count += 1;
                }
            } else if c == '\n' {
                lf_count += 1;
            }
        }

        if crlf_count > lf_count && crlf_count > cr_count {
            LineEnding::Crlf
        } else if cr_count > lf_count && cr_count > crlf_count {
            LineEnding::Cr
        } else {
            LineEnding::Lf
        }
    }

    /// Convert text from this line ending to another
    pub fn convert(text: &str, from: LineEnding, to: LineEnding) -> String {
        if from == to {
            return text.to_string();
        }

        // Normalize to LF first, then convert to target
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");

        match to {
            LineEnding::Lf => normalized,
            LineEnding::Crlf => normalized.replace('\n', "\r\n"),
            LineEnding::Cr => normalized.replace('\n', "\r"),
        }
    }

    /// Normalize text to LF (for internal storage)
    pub fn normalize_to_lf(text: &str) -> String {
        text.replace("\r\n", "\n").replace('\r', "\n")
    }
}

impl Default for LineEnding {
    fn default() -> Self {
        LineEnding::Lf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_mixed_endings() {
        assert_eq!(LineEnding::detect("a\nb\nc"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("a\r\nb\r\nc"), LineEnding::Crlf);
        assert_eq!(LineEnding::detect("a\rb\rc"), LineEnding::Cr);
        assert_eq!(LineEnding::detect("a\r\nb\r\nc\n"), LineEnding::Crlf);
        assert_eq!(LineEnding::detect(""), LineEnding::Lf);
    }
}

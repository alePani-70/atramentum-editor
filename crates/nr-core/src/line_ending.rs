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

    /// Maximum number of bytes scanned by `detect`; line endings are uniform
    /// enough in practice that sampling the head of the file is sufficient.
    const DETECT_SAMPLE_BYTES: usize = 64 * 1024;

    /// Detect line ending from text content
    ///
    /// Counts occurrences of each style and returns the most common.
    /// Defaults to LF if no line endings are found. Only the first
    /// `DETECT_SAMPLE_BYTES` bytes are scanned so huge files are not touched
    /// in full.
    pub fn detect(text: &str) -> Self {
        let mut crlf_count = 0;
        let mut lf_count = 0;
        let mut cr_count = 0;
        // Scan only the head of the file, snapped back to a char boundary.
        let sample_end = if text.len() > Self::DETECT_SAMPLE_BYTES {
            let mut end = Self::DETECT_SAMPLE_BYTES;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            end
        } else {
            text.len()
        };
        let sample = &text[..sample_end];
        let mut chars = sample.chars().peekable();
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

    #[test]
    fn test_detect_samples_only_first_bytes() {
        // A huge CRLF file whose tail (past the sample window) is LF-only must
        // still be detected as CRLF — and the tail must not influence the count.
        let mut text = "a\r\n".repeat(LineEnding::DETECT_SAMPLE_BYTES / 3 + 1);
        text.push_str(&"b\n".repeat(LineEnding::DETECT_SAMPLE_BYTES));
        assert_eq!(LineEnding::detect(&text), LineEnding::Crlf);

        // Detection must not split a multibyte char at the sample boundary.
        let mut text = "é".repeat(LineEnding::DETECT_SAMPLE_BYTES / 2);
        text.push_str("\r\ntail");
        let _ = LineEnding::detect(&text); // must not panic
    }
}

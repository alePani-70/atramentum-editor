//! nr-search - Search and replace engine for Atramentum
//!
//! Provides literal string matching (case-sensitive, plus a Unicode-aware
//! case-insensitive comparator) and regex search. Handles both
//! single-document and project-wide search.

use regex::Regex;
use std::cell::RefCell;

/// Search options controlling case sensitivity, regex mode, etc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchOptions {
    /// Case-sensitive search
    pub case_sensitive: bool,
    /// Match whole words only
    pub whole_word: bool,
    /// Use regular expressions
    pub use_regex: bool,
    /// Search direction
    pub forward: bool,
    /// Wrap around to start/end
    pub wrap: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            whole_word: false,
            use_regex: false,
            forward: true,
            wrap: true,
        }
    }
}

/// A single search match result
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    /// Start byte offset of the match
    pub start: usize,
    /// End byte offset of the match
    pub end: usize,
    /// Matched text
    pub matched_text: String,
    /// Line number (1-based)
    pub line: usize,
    /// Column number (1-based)
    pub column: usize,
}

/// Word characters for whole-word matching (alphanumeric or '_').
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Check whole-word boundaries without assuming 1-byte characters.
fn whole_word_ok(text: &str, start: usize, end: usize) -> bool {
    let start_ok = text[..start]
        .chars()
        .next_back()
        .map_or(true, |c| !is_word_char(c));
    let end_ok = text[end..]
        .chars()
        .next()
        .map_or(true, |c| !is_word_char(c));
    start_ok && end_ok
}

/// Clamp an offset to a valid char boundary (moving left).
fn floor_boundary(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Lowercase-expansion of the pattern, as a char sequence.
fn folded_pattern(pattern: &str) -> Vec<char> {
    pattern.chars().flat_map(char::to_lowercase).collect()
}

/// Try to match the folded pattern starting at byte offset `s` in `text`,
/// comparing `char::to_lowercase()` sequences. Returns the end offset in the
/// ORIGINAL text (so offsets are always valid for slicing `text`).
fn try_match_insensitive(text: &str, s: usize, pat: &[char]) -> Option<usize> {
    let mut pi = 0;
    for (j, c) in text[s..].char_indices() {
        if pi == pat.len() {
            return Some(s + j);
        }
        for lc in c.to_lowercase() {
            if pi < pat.len() {
                if lc != pat[pi] {
                    return None;
                }
                pi += 1;
            }
            // If the pattern is exhausted mid-expansion (e.g. 'İ' → "i\u{307}")
            // the match still extends to the end of this original char.
        }
    }
    if pi == pat.len() {
        Some(text.len())
    } else {
        None
    }
}

/// Call `f(start, end)` for each literal match with `start >= from`.
/// Offsets are always valid byte offsets into `text`. Stops when `f` returns false.
fn for_each_literal_match_from(
    text: &str,
    pattern: &str,
    case_sensitive: bool,
    from: usize,
    mut f: impl FnMut(usize, usize) -> bool,
) {
    if case_sensitive {
        for (i, m) in text[from..].match_indices(pattern) {
            if !f(from + i, from + i + m.len()) {
                break;
            }
        }
    } else {
        let pat = folded_pattern(pattern);
        if pat.is_empty() {
            return;
        }
        let mut pos = from;
        while pos < text.len() {
            // Candidate starts must be char boundaries.
            let s = match text[pos..].char_indices().next() {
                Some((0, _)) => pos,
                _ => break,
            };
            match try_match_insensitive(text, s, &pat) {
                Some(end) => {
                    if !f(s, end) {
                        break;
                    }
                    // Non-overlapping: continue after the match end.
                    pos = if end > s { end } else { s + 1 };
                }
                None => {
                    // Advance to the next char boundary.
                    pos += text[s..].chars().next().map_or(1, |c| c.len_utf8());
                }
            }
        }
    }
}

/// Search engine for finding text in documents
pub struct SearchEngine;

impl SearchEngine {
    /// Find all occurrences of a pattern in text
    pub fn find_all(
        text: &str,
        pattern: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchResult>, SearchError> {
        if pattern.is_empty() {
            return Ok(Vec::new());
        }

        if options.use_regex {
            Self::find_all_regex(text, pattern, options)
        } else {
            Self::find_all_literal(text, pattern, options)
        }
    }

    /// Find the next occurrence after a given position.
    ///
    /// Streaming: does not build the full result set. Honors
    /// `SearchOptions.wrap` by falling back to the first/last match in the
    /// document when no match is found in the search direction.
    pub fn find_next(
        text: &str,
        pattern: &str,
        from: usize,
        options: SearchOptions,
    ) -> Result<Option<SearchResult>, SearchError> {
        if pattern.is_empty() {
            return Ok(None);
        }
        let from = floor_boundary(text, from);

        let found: Option<(usize, usize)> = if options.use_regex {
            let regex = Self::get_regex(pattern, options.case_sensitive, options.whole_word)?;
            if options.forward {
                regex
                    .find_at(text, from)
                    .map(|m| (m.start(), m.end()))
                    .or_else(|| {
                        if options.wrap {
                            regex.find(text).map(|m| (m.start(), m.end()))
                        } else {
                            None
                        }
                    })
            } else {
                let mut last = None;
                for m in regex.find_iter(text) {
                    if m.end() <= from {
                        last = Some((m.start(), m.end()));
                    } else {
                        break;
                    }
                }
                last.or_else(|| {
                    if options.wrap {
                        regex.find_iter(text).last().map(|m| (m.start(), m.end()))
                    } else {
                        None
                    }
                })
            }
        } else if options.forward {
            let mut found = None;
            for_each_literal_match_from(text, pattern, options.case_sensitive, from, |s, e| {
                if !options.whole_word || whole_word_ok(text, s, e) {
                    found = Some((s, e));
                    return false;
                }
                true
            });
            if found.is_none() && options.wrap && from > 0 {
                for_each_literal_match_from(text, pattern, options.case_sensitive, 0, |s, e| {
                    if !options.whole_word || whole_word_ok(text, s, e) {
                        found = Some((s, e));
                        return false;
                    }
                    true
                });
            }
            found
        } else {
            // Backward: last match ending at or before `from`.
            let mut found = None;
            if options.case_sensitive {
                // Scan right-to-left so the search stops at the nearest hit
                // instead of rescanning the document from offset 0.
                for (i, m) in text[..from].rmatch_indices(pattern) {
                    let (s, e) = (i, i + m.len());
                    if !options.whole_word || whole_word_ok(text, s, e) {
                        found = Some((s, e));
                        break;
                    }
                }
                if found.is_none() && options.wrap {
                    // Wrap to the last match in the document.
                    for (i, m) in text.rmatch_indices(pattern) {
                        let (s, e) = (i, i + m.len());
                        if !options.whole_word || whole_word_ok(text, s, e) {
                            found = Some((s, e));
                            break;
                        }
                    }
                }
            } else {
                // The case-insensitive comparator has no reverse variant, so
                // this path still scans forward from 0.
                for_each_literal_match_from(text, pattern, options.case_sensitive, 0, |s, e| {
                    if e > from {
                        return false;
                    }
                    if !options.whole_word || whole_word_ok(text, s, e) {
                        found = Some((s, e));
                    }
                    true
                });
                if found.is_none() && options.wrap {
                    // Wrap to the last match in the document.
                    for_each_literal_match_from(
                        text,
                        pattern,
                        options.case_sensitive,
                        0,
                        |s, e| {
                            if !options.whole_word || whole_word_ok(text, s, e) {
                                found = Some((s, e));
                            }
                            true
                        },
                    );
                }
            }
            found
        };

        Ok(found.map(|(start, end)| {
            let (line, column) = byte_offset_to_line_col(text, start);
            SearchResult {
                start,
                end,
                matched_text: text[start..end].to_string(),
                line,
                column,
            }
        }))
    }

    // --- Private methods ---

    fn find_all_literal(
        text: &str,
        pattern: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchResult>, SearchError> {
        let mut results = Vec::new();
        let mut line = 1;
        let mut col = 1;
        let mut last_pos = 0;

        for_each_literal_match_from(
            text,
            pattern,
            options.case_sensitive,
            0,
            |match_start, match_end| {
                // Check whole word boundary
                if options.whole_word && !whole_word_ok(text, match_start, match_end) {
                    return true;
                }

                // Single-pass line/col tracking
                for (_, ch) in text[last_pos..match_start].char_indices() {
                    if ch == '\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                }
                last_pos = match_start;

                results.push(SearchResult {
                    start: match_start,
                    end: match_end,
                    matched_text: text[match_start..match_end].to_string(),
                    line,
                    column: col,
                });
                true
            },
        );

        Ok(results)
    }

    /// Compile (or fetch from cache) the regex for the given pattern/options.
    ///
    /// When `whole_word` is set the pattern is wrapped in `\b(?:...)\b` so
    /// regex mode honors the same whole-word semantics as literal search.
    fn get_regex(
        pattern: &str,
        case_sensitive: bool,
        whole_word: bool,
    ) -> Result<Regex, SearchError> {
        /// Keeps a handful of recent regexes so alternating between two
        /// patterns (e.g. find + find-in-files) does not recompile each time.
        const REGEX_CACHE_MAX: usize = 8;
        type Key = (String, bool, bool);
        thread_local! {
            static REGEX_CACHE: RefCell<std::collections::HashMap<Key, Regex>> =
                RefCell::new(std::collections::HashMap::new());
        }
        let key: Key = (pattern.to_string(), case_sensitive, whole_word);
        if let Some(re) = REGEX_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
            return Ok(re);
        }
        let body = if whole_word {
            format!(r"\b(?:{})\b", pattern)
        } else {
            pattern.to_string()
        };
        // `m`: ^ and $ match at every line start/end (grep semantics), not
        // only at the ends of the text. `R`: a line ends at \n or \r\n, so
        // `foo$` also matches in CRLF files.
        let flags = if case_sensitive { "(?mR)" } else { "(?mRi)" };
        let re = Regex::new(&format!("{}{}", flags, body))
            .map_err(|e| SearchError::InvalidRegex(e.to_string()))?;
        REGEX_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= REGEX_CACHE_MAX {
                cache.clear();
            }
            cache.insert(key, re.clone());
        });
        Ok(re)
    }

    fn find_all_regex(
        text: &str,
        pattern: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchResult>, SearchError> {
        let regex = Self::get_regex(pattern, options.case_sensitive, options.whole_word)?;

        let mut results = Vec::new();
        let mut line = 1;
        let mut col = 1;
        let mut last_pos = 0;

        for mat in regex.find_iter(text) {
            // Incremental single-pass line/col tracking (avoids O(n) per match)
            for (_, ch) in text[last_pos..mat.start()].char_indices() {
                if ch == '\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
            }
            last_pos = mat.start();

            results.push(SearchResult {
                start: mat.start(),
                end: mat.end(),
                matched_text: mat.as_str().to_string(),
                line,
                column: col,
            });
        }

        Ok(results)
    }
}

/// Convert a byte offset to (line, column) - both 1-based
fn byte_offset_to_line_col(text: &str, offset: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;

    for (i, ch) in text.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }

    (line, col)
}

/// Search-related errors
#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("Invalid regular expression: {0}")]
    InvalidRegex(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ci() -> SearchOptions {
        SearchOptions {
            case_sensitive: false,
            ..Default::default()
        }
    }

    #[test]
    fn test_case_insensitive_ascii() {
        let results = SearchEngine::find_all("HELLO hello Hello", "hello", ci()).unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].matched_text, "HELLO");
        assert_eq!(results[0].start, 0);
        assert_eq!(results[1].start, 6);
        assert_eq!(results[2].start, 12);
    }

    #[test]
    fn test_case_insensitive_unicode_length_changing() {
        // 'İ' (U+0130, 2 bytes) lowercases to "i\u{307}" (3 bytes): a
        // lowercased-copy search would shift every later offset.
        let results = SearchEngine::find_all("İ x", "x", ci()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_text, "x");
        assert_eq!(results[0].start, 3);
        assert_eq!(results[0].end, 4);

        // Pattern matching the length-changing char itself.
        let results = SearchEngine::find_all("İ", "i", ci()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_text, "İ");
        assert_eq!(results[0].start, 0);
        assert_eq!(results[0].end, 2);
    }

    #[test]
    fn test_case_insensitive_unicode_offsets_after_special_char() {
        let text = "İ hello İ hello";
        let results = SearchEngine::find_all(text, "hello", ci()).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].matched_text, "hello");
        assert_eq!(results[1].matched_text, "hello");
        assert_eq!(&text[results[1].start..results[1].end], "hello");
    }

    #[test]
    fn test_case_sensitive_unchanged() {
        let opts = SearchOptions {
            case_sensitive: true,
            ..Default::default()
        };
        let results = SearchEngine::find_all("Hello hello", "hello", opts).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].start, 6);
    }

    #[test]
    fn test_whole_word_multibyte_neighbor_no_panic() {
        let opts = SearchOptions {
            whole_word: true,
            case_sensitive: true,
            ..Default::default()
        };
        let results = SearchEngine::find_all("é foo", "foo", opts).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_text, "foo");
    }

    #[test]
    fn test_whole_word_underscore_is_word_char() {
        let opts = SearchOptions {
            whole_word: true,
            case_sensitive: true,
            ..Default::default()
        };
        assert_eq!(
            SearchEngine::find_all("foo_bar", "foo", opts)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            SearchEngine::find_all("foo bar", "foo", opts)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn test_find_next_forward() {
        let opts = SearchOptions {
            forward: true,
            wrap: false,
            ..Default::default()
        };
        let r = SearchEngine::find_next("one two one", "one", 1, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 8);
        assert!(SearchEngine::find_next("one two one", "one", 9, opts)
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_find_next_wraps() {
        let opts = SearchOptions {
            forward: true,
            wrap: true,
            ..Default::default()
        };
        let r = SearchEngine::find_next("one two one", "one", 9, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 0, "wrap should return the first match");

        let back = SearchOptions {
            forward: false,
            wrap: true,
            ..Default::default()
        };
        // Backward search finds matches with end <= from
        let r = SearchEngine::find_next("one two one", "one", 3, back)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 0);
        // from inside/before the first match → wrap to the last match
        let r = SearchEngine::find_next("one two one", "one", 1, back)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 8);
        let r = SearchEngine::find_next("one two one", "one", 0, back)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 8);
    }

    #[test]
    fn test_find_next_backward() {
        let opts = SearchOptions {
            forward: false,
            wrap: false,
            ..Default::default()
        };
        let r = SearchEngine::find_next("one two one", "one", 8, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 0);
        let r = SearchEngine::find_next("one two one", "one", 11, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 8);
    }

    #[test]
    fn test_find_next_backward_case_sensitive() {
        let opts = SearchOptions {
            case_sensitive: true,
            forward: false,
            wrap: false,
            ..Default::default()
        };
        // Nearest match before the cursor, not the first match in the document.
        let r = SearchEngine::find_next("ab x ab x ab", "ab", 9, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 5);

        // Whole-word filtering walks further left past non-word hits.
        let ww = SearchOptions {
            whole_word: true,
            ..opts
        };
        let r = SearchEngine::find_next("cat scatter cat", "cat", 15, ww)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 12);
        let r = SearchEngine::find_next("cat scatter", "cat", 11, ww)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 0);

        // Wrap returns the rightmost match.
        let wrap = SearchOptions { wrap: true, ..opts };
        let r = SearchEngine::find_next("ab x ab", "ab", 0, wrap)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 5);
    }

    #[test]
    fn test_find_next_case_insensitive_unicode() {
        let r = SearchEngine::find_next("İ x İ x", "x", 0, ci())
            .unwrap()
            .unwrap();
        assert_eq!(r.matched_text, "x");
        let r2 = SearchEngine::find_next("İ x İ x", "x", r.end, ci())
            .unwrap()
            .unwrap();
        assert_eq!(r2.matched_text, "x");
        assert!(r2.start > r.start);
    }

    #[test]
    fn test_line_col_tracking() {
        let results = SearchEngine::find_all("ab\ncd\nab", "ab", ci()).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!((results[0].line, results[0].column), (1, 1));
        assert_eq!((results[1].line, results[1].column), (3, 1));
    }

    #[test]
    fn test_regex_whole_word() {
        let opts = SearchOptions {
            use_regex: true,
            whole_word: true,
            case_sensitive: true,
            ..Default::default()
        };
        // Without whole-word, "cat" also matches inside "scatter".
        let results = SearchEngine::find_all("cat scatter cat", "cat", opts).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].start, 0);
        assert_eq!(results[1].start, 12);

        // Alternation must be grouped so \b applies to the whole pattern.
        let results = SearchEngine::find_all("cat dog catalogue", "cat|dog", opts).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].matched_text, "cat");
        assert_eq!(results[1].matched_text, "dog");

        // find_next honors it too.
        let r = SearchEngine::find_next("scatter cat", "cat", 0, opts)
            .unwrap()
            .unwrap();
        assert_eq!(r.start, 8);
    }

    #[test]
    fn test_regex_line_col_incremental() {
        let opts = SearchOptions {
            use_regex: true,
            case_sensitive: true,
            ..Default::default()
        };
        let results = SearchEngine::find_all("a1\nb2\nc3", r"\d", opts).unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!((results[0].line, results[0].column), (1, 2));
        assert_eq!((results[1].line, results[1].column), (2, 2));
        assert_eq!((results[2].line, results[2].column), (3, 2));
    }

    #[test]
    fn test_regex_invalid_returns_error() {
        let opts = SearchOptions {
            use_regex: true,
            ..Default::default()
        };
        assert!(SearchEngine::find_all("text", "(", opts).is_err());
    }

    #[test]
    fn test_empty_pattern() {
        assert!(SearchEngine::find_all("text", "", ci()).unwrap().is_empty());
        assert!(SearchEngine::find_next("text", "", 0, ci())
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_overlapping_not_reported() {
        // match_indices semantics: non-overlapping
        let opts = SearchOptions {
            case_sensitive: true,
            ..Default::default()
        };
        assert_eq!(SearchEngine::find_all("aaa", "aa", opts).unwrap().len(), 1);
        assert_eq!(SearchEngine::find_all("aaa", "aa", ci()).unwrap().len(), 1);
    }
}

#[cfg(test)]
mod regex_line_anchor_tests {
    use super::*;

    fn regex_opts() -> SearchOptions {
        SearchOptions {
            use_regex: true,
            case_sensitive: true,
            ..Default::default()
        }
    }

    #[test]
    fn caret_and_dollar_match_at_every_line_including_crlf() {
        let text = "fn a()\r\nlet x\r\nfn b()\r\n";
        let starts = SearchEngine::find_all(text, "^fn", regex_opts()).unwrap();
        assert_eq!(
            starts.iter().map(|m| m.line).collect::<Vec<_>>(),
            vec![1, 3]
        );
        let ends = SearchEngine::find_all(text, r"\)$", regex_opts()).unwrap();
        assert_eq!(ends.iter().map(|m| m.line).collect::<Vec<_>>(), vec![1, 3]);
        // A match never swallows the \r of a CRLF line ending.
        let whole = SearchEngine::find_all(text, "^let.*$", regex_opts()).unwrap();
        assert_eq!(whole[0].matched_text, "let x");
    }
}

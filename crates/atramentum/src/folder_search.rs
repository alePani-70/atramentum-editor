//! Find in Files: the background folder search.
//!
//! The walk uses the `ignore` crate (ripgrep's directory walker): it visits
//! files on several threads at once and can skip what `.gitignore` / `.ignore`
//! files exclude, plus hidden files and folders such as `.git`. Each file is
//! decoded with the same encoding detection the editor uses when it opens a
//! file, and matched with the same engine as the Find bar (`nr_search`), so a
//! result's line and column are exactly where the editor will put the caret.
//!
//! Matches stream to the UI one file at a time. Files that cannot be searched
//! (binary, too large, unreadable) are counted and reported, never silently
//! dropped.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

/// Maximum matches collected. Keeps the sidebar list and memory bounded on
/// huge folders; hitting the cap is reported in the status bar.
pub const MAX_SEARCH_RESULTS: usize = 10_000;

/// Files larger than this are skipped (and counted). Generous enough for big
/// logs and generated sources; the whole file is held in memory while it is
/// searched.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Folders that are never worth searching, even with ignore rules off.
const VCS_DIRS: &[&str] = &[".git", ".svn", ".hg"];

/// A single find-in-files match.
#[derive(Debug, Clone)]
pub struct SearchResultItem {
    pub file_path: PathBuf,
    pub file_name: String,
    pub line: usize,
    pub column: usize,
    pub line_content: String,
}

/// What to search for and where.
#[derive(Debug, Clone)]
pub struct FolderSearchParams {
    pub root: PathBuf,
    pub pattern: String,
    /// Lowercase extensions without the dot. Ignored when `match_any`.
    pub extensions: Vec<String>,
    /// Search every file regardless of extension ("*").
    pub match_any: bool,
    pub options: nr_search::SearchOptions,
    pub recursive: bool,
    /// Honour .gitignore/.ignore files and skip hidden files and folders.
    pub skip_ignored: bool,
}

/// Totals reported when the search ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchSummary {
    pub capped: bool,
    pub files_searched: usize,
    pub files_with_matches: usize,
    pub skipped_binary: usize,
    pub skipped_large: usize,
    pub unreadable: usize,
}

/// Message from the background worker to the UI thread.
pub enum SearchWorkerMsg {
    /// All matches of one file, in file order.
    Results(Vec<SearchResultItem>),
    /// The walk finished (or was cancelled).
    Done(SearchSummary),
}

/// Why a file produced no searchable text.
#[derive(Debug, PartialEq, Eq)]
enum FileSkip {
    Binary,
    TooLarge,
    Unreadable,
}

#[derive(Default)]
struct Counters {
    matches: AtomicUsize,
    files_searched: AtomicUsize,
    files_with_matches: AtomicUsize,
    skipped_binary: AtomicUsize,
    skipped_large: AtomicUsize,
    unreadable: AtomicUsize,
    capped: AtomicBool,
}

/// Run a folder search on the calling thread (call it from a worker thread).
/// Streams results over `tx`, stops early when `cancel` is raised or the
/// receiver is dropped, and always ends with a `Done` message.
pub fn run_folder_search(
    params: FolderSearchParams,
    cancel: Arc<AtomicBool>,
    tx: mpsc::Sender<SearchWorkerMsg>,
) {
    let counters = Arc::new(Counters::default());
    let params = Arc::new(params);

    let skip = params.skip_ignored;
    let mut builder = ignore::WalkBuilder::new(&params.root);
    builder
        .max_depth(if params.recursive { None } else { Some(1) })
        .follow_links(false)
        .hidden(skip)
        .ignore(skip)
        .git_ignore(skip)
        .git_global(skip)
        .git_exclude(skip)
        .parents(skip)
        .threads(0)
        .filter_entry(|e| {
            let is_dir = e.file_type().map_or(false, |t| t.is_dir());
            !(is_dir && e.depth() > 0 && VCS_DIRS.iter().any(|d| e.file_name() == *d))
        });

    builder.build_parallel().run(|| {
        let tx = tx.clone();
        let cancel = cancel.clone();
        let counters = counters.clone();
        let params = params.clone();
        Box::new(move |entry| {
            use ignore::WalkState;
            if cancel.load(Ordering::Relaxed) || counters.capped.load(Ordering::Relaxed) {
                return WalkState::Quit;
            }
            let entry = match entry {
                Ok(e) => e,
                // Unreadable folder entry (permissions, broken link...).
                Err(_) => {
                    counters.unreadable.fetch_add(1, Ordering::Relaxed);
                    return WalkState::Continue;
                }
            };
            if !entry.file_type().map_or(false, |t| t.is_file()) {
                return WalkState::Continue;
            }
            let path = entry.path();
            if !params.match_any && !extension_matches(path, &params.extensions) {
                return WalkState::Continue;
            }

            let text = match read_text(path) {
                Ok(t) => t,
                Err(skip) => {
                    let c = match skip {
                        FileSkip::Binary => &counters.skipped_binary,
                        FileSkip::TooLarge => &counters.skipped_large,
                        FileSkip::Unreadable => &counters.unreadable,
                    };
                    c.fetch_add(1, Ordering::Relaxed);
                    return WalkState::Continue;
                }
            };
            counters.files_searched.fetch_add(1, Ordering::Relaxed);

            let mut items = search_text(path, &text, &params.pattern, params.options);
            if items.is_empty() {
                return WalkState::Continue;
            }

            // Reserve room under the cap atomically so parallel threads
            // together never exceed MAX_SEARCH_RESULTS.
            let before = counters.matches.fetch_add(items.len(), Ordering::Relaxed);
            if before >= MAX_SEARCH_RESULTS {
                counters.capped.store(true, Ordering::Relaxed);
                return WalkState::Quit;
            }
            let room = MAX_SEARCH_RESULTS - before;
            if items.len() > room {
                items.truncate(room);
                counters.capped.store(true, Ordering::Relaxed);
            }
            counters.files_with_matches.fetch_add(1, Ordering::Relaxed);
            if tx.send(SearchWorkerMsg::Results(items)).is_err() {
                // Receiver dropped: the search was cancelled or the app quit.
                return WalkState::Quit;
            }
            if counters.capped.load(Ordering::Relaxed) {
                WalkState::Quit
            } else {
                WalkState::Continue
            }
        })
    });

    let summary = SearchSummary {
        capped: counters.capped.load(Ordering::Relaxed),
        files_searched: counters.files_searched.load(Ordering::Relaxed),
        files_with_matches: counters.files_with_matches.load(Ordering::Relaxed),
        skipped_binary: counters.skipped_binary.load(Ordering::Relaxed),
        skipped_large: counters.skipped_large.load(Ordering::Relaxed),
        unreadable: counters.unreadable.load(Ordering::Relaxed),
    };
    let _ = tx.send(SearchWorkerMsg::Done(summary));
}

fn extension_matches(path: &Path, extensions: &[String]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| extensions.iter().any(|x| x.eq_ignore_ascii_case(ext)))
        .unwrap_or(false)
}

/// How much of a file is checked for NUL bytes to decide it is binary (the
/// same heuristic and size git uses).
const BINARY_SNIFF_BYTES: usize = 8000;

/// Read a file as text the same way the editor opens it: detect the encoding
/// (UTF-8, UTF-8 BOM, UTF-16/32, Windows-1252) and decode. A file that is not
/// UTF-16/32 and has a NUL byte near its start is treated as binary; a stray
/// NUL further in does not hide a text file from the search.
fn read_text(path: &Path) -> Result<String, FileSkip> {
    use nr_core::{Encoding, EncodingDetector};

    let len = std::fs::metadata(path)
        .map_err(|_| FileSkip::Unreadable)?
        .len();
    if len > MAX_FILE_BYTES {
        return Err(FileSkip::TooLarge);
    }
    let bytes = std::fs::read(path).map_err(|_| FileSkip::Unreadable)?;
    let encoding = EncodingDetector::detect(&bytes);
    let wide = matches!(
        encoding,
        Encoding::Utf16Le | Encoding::Utf16Be | Encoding::Utf32Le | Encoding::Utf32Be
    );
    if !wide && bytes[..bytes.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
        return Err(FileSkip::Binary);
    }
    encoding.decode_to_utf8(&bytes).ok_or(FileSkip::Unreadable)
}

/// Longest line text kept for the results list (in chars); minified files
/// can have megabyte-long lines.
const MAX_LINE_PREVIEW_CHARS: usize = 400;

/// Find all matches of `pattern` in `text`, one result per match.
fn search_text(
    path: &Path,
    text: &str,
    pattern: &str,
    options: nr_search::SearchOptions,
) -> Vec<SearchResultItem> {
    let Ok(matches) = nr_search::SearchEngine::find_all(text, pattern, options) else {
        return Vec::new();
    };
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    matches
        .into_iter()
        // A regex that can match empty text (`a*`, `^`) would otherwise
        // "match" at every position; only non-empty matches are results.
        .filter(|m| m.end > m.start)
        .map(|m| {
            let line_start = text[..m.start].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[m.end..].find('\n').map_or(text.len(), |i| m.end + i);
            let line = text[line_start..line_end].trim();
            let line_content = if line.chars().count() > MAX_LINE_PREVIEW_CHARS {
                let mut s: String = line.chars().take(MAX_LINE_PREVIEW_CHARS).collect();
                s.push('…');
                s
            } else {
                line.to_string()
            };
            SearchResultItem {
                file_path: path.to_path_buf(),
                file_name: file_name.clone(),
                line: m.line,
                column: m.column,
                line_content,
            }
        })
        .collect()
}

/// Sort results by file path, then position, so the list is stable no matter
/// which thread finished first.
pub fn sort_results(results: &mut [SearchResultItem]) {
    results.sort_by(|a, b| {
        a.file_path
            .cmp(&b.file_path)
            .then(a.line.cmp(&b.line))
            .then(a.column.cmp(&b.column))
    });
}

/// Status-bar text for a finished search.
pub fn summary_text(summary: &SearchSummary, matches: usize) -> String {
    let mut s = format!(
        "Found {} match{} in {} file{} ({} searched)",
        matches,
        if matches == 1 { "" } else { "es" },
        summary.files_with_matches,
        if summary.files_with_matches == 1 {
            ""
        } else {
            "s"
        },
        summary.files_searched,
    );
    if summary.capped {
        s.push_str(&format!(", capped at {}", MAX_SEARCH_RESULTS));
    }
    let mut skipped = Vec::new();
    if summary.skipped_binary > 0 {
        skipped.push(format!("{} binary", summary.skipped_binary));
    }
    if summary.skipped_large > 0 {
        skipped.push(format!(
            "{} over {} MB",
            summary.skipped_large,
            MAX_FILE_BYTES / (1024 * 1024)
        ));
    }
    if summary.unreadable > 0 {
        skipped.push(format!("{} unreadable", summary.unreadable));
    }
    if !skipped.is_empty() {
        s.push_str(&format!("; skipped {}", skipped.join(", ")));
    }
    s
}

/// The saved extension list predates types added to the defaults later
/// (e.g. `txt`, `stg`, `gxp`). If it only lists default types, it was never
/// customized beyond an old default, so use the current default instead.
pub fn upgrade_saved_extensions(saved: &str, current_default: &str) -> String {
    let defaults: Vec<&str> = current_default.split(',').collect();
    let only_defaults = saved
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .all(|e| defaults.iter().any(|d| d.eq_ignore_ascii_case(e)));
    if only_defaults {
        current_default.to_string()
    } else {
        saved.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty temp folder for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("atramentum-search-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn params(root: &Path, pattern: &str) -> FolderSearchParams {
        FolderSearchParams {
            root: root.to_path_buf(),
            pattern: pattern.to_string(),
            extensions: vec!["txt".into(), "rs".into()],
            match_any: false,
            options: Default::default(),
            recursive: true,
            skip_ignored: true,
        }
    }

    fn run(p: FolderSearchParams) -> (Vec<SearchResultItem>, SearchSummary) {
        let (tx, rx) = mpsc::channel();
        run_folder_search(p, Arc::new(AtomicBool::new(false)), tx);
        let mut results = Vec::new();
        let mut summary = None;
        for msg in rx {
            match msg {
                SearchWorkerMsg::Results(r) => results.extend(r),
                SearchWorkerMsg::Done(s) => summary = Some(s),
            }
        }
        sort_results(&mut results);
        (results, summary.expect("worker must always send Done"))
    }

    #[test]
    fn finds_matches_in_nested_folders_with_exact_positions() {
        let dir = temp_dir("nested");
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("one.txt"), "hello\nsay Hello there\n").unwrap();
        std::fs::write(dir.join("a/b/two.rs"), "fn x() {}\n// HELLO\n").unwrap();
        std::fs::write(dir.join("a/skip.bin"), "hello").unwrap();

        let (results, summary) = run(params(&dir, "hello"));
        let found: Vec<(String, usize, usize)> = results
            .iter()
            .map(|r| (r.file_name.clone(), r.line, r.column))
            .collect();
        assert_eq!(
            found,
            vec![
                ("two.rs".to_string(), 2, 4),
                ("one.txt".to_string(), 1, 1),
                ("one.txt".to_string(), 2, 5),
            ]
        );
        assert_eq!(summary.files_with_matches, 2);
        assert_eq!(summary.files_searched, 2);
        assert!(!summary.capped);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_recursive_only_searches_top_level() {
        let dir = temp_dir("flat");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("top.txt"), "needle").unwrap();
        std::fs::write(dir.join("sub/deep.txt"), "needle").unwrap();
        let mut p = params(&dir, "needle");
        p.recursive = false;
        let (results, _) = run(p);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].file_name, "top.txt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_utf8_files_are_decoded_not_skipped() {
        let dir = temp_dir("enc");
        // Windows-1252 "café needle" (0xE9 = é) — invalid as UTF-8.
        std::fs::write(dir.join("ansi.txt"), b"caf\xe9 needle\n").unwrap();
        // UTF-16 LE with BOM.
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "x\nthe needle".encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(dir.join("wide.txt"), utf16).unwrap();
        // UTF-8 with BOM: column must not count the BOM.
        std::fs::write(dir.join("bom.txt"), b"\xEF\xBB\xBFneedle").unwrap();

        let (results, summary) = run(params(&dir, "needle"));
        let found: Vec<(String, usize, usize, String)> = results
            .iter()
            .map(|r| {
                (
                    r.file_name.clone(),
                    r.line,
                    r.column,
                    r.line_content.clone(),
                )
            })
            .collect();
        assert_eq!(
            found,
            vec![
                ("ansi.txt".into(), 1, 6, "café needle".into()),
                ("bom.txt".into(), 1, 1, "needle".into()),
                ("wide.txt".into(), 2, 5, "the needle".into()),
            ]
        );
        assert_eq!(summary.skipped_binary, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn binary_files_are_counted_as_skipped() {
        let dir = temp_dir("bin");
        std::fs::write(dir.join("data.txt"), b"needle\0\x01\x02\x03needle").unwrap();
        let (results, summary) = run(params(&dir, "needle"));
        assert!(results.is_empty());
        assert_eq!(summary.skipped_binary, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stray_nul_far_into_a_text_file_does_not_make_it_binary() {
        let dir = temp_dir("latenul");
        let mut bytes = "filler line\n".repeat(1000).into_bytes();
        bytes.extend_from_slice(b"x\0y\nneedle\n");
        std::fs::write(dir.join("big.txt"), bytes).unwrap();
        let (results, summary) = run(params(&dir, "needle"));
        assert_eq!(summary.skipped_binary, 0);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].line, 1002);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignore_rules_and_vcs_folders() {
        let dir = temp_dir("ignore");
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        std::fs::write(dir.join(".ignore"), "target/\n").unwrap();
        std::fs::write(dir.join("src.txt"), "needle").unwrap();
        std::fs::write(dir.join("target/out.txt"), "needle").unwrap();
        std::fs::write(dir.join(".git/HEAD.txt"), "needle").unwrap();
        std::fs::write(dir.join(".hidden/h.txt"), "needle").unwrap();

        let (results, _) = run(params(&dir, "needle"));
        let names: Vec<&str> = results.iter().map(|r| r.file_name.as_str()).collect();
        assert_eq!(names, vec!["src.txt"]);

        // Rules off: ignored and hidden files are searched, .git never is.
        let mut p = params(&dir, "needle");
        p.skip_ignored = false;
        let (results, _) = run(p);
        let mut names: Vec<&str> = results.iter().map(|r| r.file_name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["h.txt", "out.txt", "src.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn match_any_searches_every_extension() {
        let dir = temp_dir("any");
        std::fs::write(dir.join("a.custom"), "needle").unwrap();
        std::fs::write(dir.join("noext"), "needle").unwrap();
        let mut p = params(&dir, "needle");
        let (results, _) = run(p.clone());
        assert!(results.is_empty());
        p.match_any = true;
        let (results, _) = run(p);
        assert_eq!(results.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn results_are_capped_exactly() {
        let dir = temp_dir("cap");
        let line = "needle\n".repeat(MAX_SEARCH_RESULTS / 4 + 1);
        for i in 0..5 {
            std::fs::write(dir.join(format!("f{i}.txt")), &line).unwrap();
        }
        let (results, summary) = run(params(&dir, "needle"));
        assert_eq!(results.len(), MAX_SEARCH_RESULTS);
        assert!(summary.capped);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelled_search_still_reports_done() {
        let dir = temp_dir("cancel");
        std::fs::write(dir.join("a.txt"), "needle").unwrap();
        let (tx, rx) = mpsc::channel();
        run_folder_search(params(&dir, "needle"), Arc::new(AtomicBool::new(true)), tx);
        let msgs: Vec<_> = rx.iter().collect();
        assert!(matches!(msgs.last(), Some(SearchWorkerMsg::Done(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn regex_search_uses_line_anchors_and_skips_empty_matches() {
        let dir = temp_dir("regex");
        std::fs::write(
            dir.join("a.rs"),
            "fn one() {}\r\n  fn indented() {}\r\nfn two() {}\r\n",
        )
        .unwrap();
        let mut p = params(&dir, r"^fn \w+");
        p.options.use_regex = true;
        let (results, _) = run(p.clone());
        let found: Vec<(usize, usize)> = results.iter().map(|r| (r.line, r.column)).collect();
        assert_eq!(found, vec![(1, 1), (3, 1)]);

        // `x*` matches empty text everywhere; there are no x's, so no results.
        p.pattern = "x*".into();
        let (results, _) = run(p);
        assert!(results.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn whole_word_search_in_files() {
        let dir = temp_dir("word");
        std::fs::write(dir.join("a.txt"), "id idx id_2 (id)\nmyid id\n").unwrap();
        let mut p = params(&dir, "id");
        p.options.whole_word = true;
        let (results, _) = run(p.clone());
        let found: Vec<(usize, usize)> = results.iter().map(|r| (r.line, r.column)).collect();
        assert_eq!(found, vec![(1, 1), (1, 14), (2, 6)]);
        // Regex mode follows exactly the same rule.
        p.options.use_regex = true;
        let (regex_results, _) = run(p);
        let regex_found: Vec<(usize, usize)> =
            regex_results.iter().map(|r| (r.line, r.column)).collect();
        assert_eq!(regex_found, found);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_extensions_upgrade_only_when_uncustomized() {
        let current = "rs,txt,stg,gxp";
        assert_eq!(upgrade_saved_extensions("rs,txt", current), current);
        assert_eq!(upgrade_saved_extensions("rs, ini", current), "rs, ini");
        assert_eq!(upgrade_saved_extensions("*", current), "*");
    }

    #[test]
    fn summary_mentions_skipped_files() {
        let s = SearchSummary {
            files_searched: 10,
            files_with_matches: 2,
            skipped_binary: 1,
            skipped_large: 1,
            ..Default::default()
        };
        assert_eq!(
            summary_text(&s, 3),
            "Found 3 matches in 2 files (10 searched); skipped 1 binary, 1 over 64 MB"
        );
    }
}

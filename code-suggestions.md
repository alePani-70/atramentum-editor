# NotepadRust — Code Review Findings (Revised)

> Bugs, hidden correctness issues, performance problems, dead code, and
> simplification opportunities found during a line-by-line review of the codebase.
> Items are grouped by crate and tagged by severity. Line numbers refer to the
> version of the code reviewed (August 2026).
>
> **This revision was produced after the v0.2.0 work.** Each item now has a status
> badge: `FIXED`, `PARTIALLY FIXED`, or `STILL PENDING`. Resolved items have been
> moved to the bottom for easy scanning of active work.

## Quick stats

| Status | Count |
|--------|-------|
| FIXED | 53 |
| PARTIALLY FIXED | 1 |
| KNOWN LIMITATION (documented, no fix) | 1 |
| STILL PENDING | 0 |

## Highest-priority items still pending

All actionable items are resolved. Two remain open by design:

1. **#19 (PARTIALLY FIXED)** — backward literal search was fixed; line-column
   conversion is still O(n) per call.
2. **#48 (KNOWN LIMITATION)** — the syntax highlighter is per-line; block
   comments/unterminated strings only colour the line where they start.
   Documented in code.

---

## Active Findings (Pending or Partially Pending)

### Severity legend

- **HIGH** — correctness bug, data loss, or crash risk.
- **MEDIUM** — user-visible defect, performance regression, or maintainability issue.
- **LOW** — minor polish, dead code, or future cleanup.

---

## `nr-core`

### 3. Undo history `clear` does not reset `revision` (FIXED)

> **Fixed:** `History::clear` now resets `revision` to 0. Test
> `test_clear_resets_revision` added.

- **File:** `crates/nr-core/src/history.rs`
- **Lines:** whole file, `History::clear` (~136-140)

The undo stack now has a cap (`MAX_UNDO_ENTRIES = 1000`, enforced by `trim_undo_stack`).
However, `History::clear` clears both stacks and `last_edit_time` but does **not**
reset `revision` to 0, which can leave the `modified` flag inconsistent.
(`History::clear` appears unused outside of tests, so impact is low.)

**Suggested fix:** add `self.revision = 0;` inside `clear`.

---

### 6. PageUp/PageDown move a fixed 25 lines (FIXED)

> **Fixed:** `Document` now has a `page_lines` field (default 25) with
> `set_page_lines()`; the editor sets it every frame from the real viewport
> height (`response.rect.height() / line_height`). Test
> `test_page_up_down_uses_configured_page_lines` added.

- **File:** `crates/nr-core/src/document.rs`
- **Lines:** ~122-124

```rust
const PAGE_LINES: isize = 25; // until the GUI can supply the actual viewport height
```

The constant was changed from 20 to 25, but it is still hard-coded. Should use the
actual viewport height once the editor exposes it.

---

### 8. `LineEnding::detect` still scans the whole file (FIXED)

> **Fixed:** the triple scan was already a single pass; `detect` now samples
> only the first 64 KB (snapped back to a char boundary). Test
> `test_detect_samples_only_first_bytes` added.

- **File:** `crates/nr-core/src/line_ending.rs`
- **Lines:** ~42-58

The triple `matches(...).count()` scan was replaced with a single pass using
`chars().peekable()`. However, it still scans the **entire** text; for very large
files this could be limited to the first N KB.

---

## `nr-config`

### 12. Many settings fields are dead (FIXED)

> **Fixed:** removed the unread fields from `EditorSettings`
> (`match_brackets`, `highlight_word`, `show_whitespace`, `indent_guides`,
> `auto_save`, `auto_save_interval`, `scroll_past_end`, `smooth_scrolling`,
> `cursor_style`, `cursor_blink`) and `FileSettings` (`backup_before_save`,
> `trim_trailing_whitespace`, `ensure_final_newline`, `mmap_threshold_mb`).
> Old config files still load (serde ignores unknown keys).

- **File:** `crates/nr-config/src/settings.rs`

`LSPSettings` and `EditorSettings::minimap` have been removed. The following
fields still exist but are not read by the GUI:

`EditorSettings`: `match_brackets`, `highlight_word`, `show_whitespace`,
`indent_guides`, `auto_save`, `auto_save_interval`, `scroll_past_end`,
`smooth_scrolling`, `cursor_style`, `cursor_blink`.

`FileSettings`: `backup_before_save`, `trim_trailing_whitespace`,
`ensure_final_newline`, `mmap_threshold_mb`.

**Suggested fix:** either implement the features or remove the fields to avoid
confusion.

---

### 13. `UISettings` duplicates window geometry (FIXED)

> **Fixed:** removed `window_width`/`window_height`/`window_maximized` from
> `UISettings`; `Session.window` is the single source of truth.

- **File:** `crates/nr-config/src/settings.rs`, `crates/nr-config/src/session.rs`

`UISettings` has `window_width`, `window_height`, `window_maximized`, but the
GUI reads the same values from `Session.window` and never touches `UISettings`.
Remove the unused duplicate fields.

---

### 14. `ConfigError::ParseError` is never constructed (FIXED)

> **Fixed:** dead variant removed; parse failures are logged with `warn!`.

- **File:** `crates/nr-config/src/lib.rs`
- **Line:** ~226

Dead variant. It is still defined but never constructed; parse failures are
logged with `warn!` instead.

---

## `nr-theme`

### 15. Theme files from disk are never loaded (FIXED)

> **Fixed:** `NotepadRustApp::new` now loads user themes from
> `<config_dir>/themes/*.toml` via `ThemeManager::load_from_file` (helper
> `load_user_themes`), skipping unreadable files with a warning. Test
> `user_themes_are_loaded_from_config_themes_dir` added. `assets/themes/`
> remains empty (user themes live in the config dir).

- **File:** `crates/nr-theme/src/lib.rs`
- **Method:** `load_from_file`

`ThemeManager::load_from_file` is public, but the GUI never calls it and
`assets/themes/` is empty. The "custom user-defined themes" feature is not
wired up.

---

### 16. Built-in themes are verbose, hand-written struct literals (FIXED)

> **Fixed:** the 13 themes now live as TOML assets under
> `crates/nr-theme/assets/themes/`, embedded via `include_str!` and parsed with
> `toml::from_str`. The assets were generated by serializing the old structs,
> and a one-off equality test verified parsed == legacy before the ~1,100-line
> `builtin_themes.rs` literals were deleted. Invariant test
> `all_builtin_themes_load_with_unique_names` remains.

- **File:** `crates/nr-theme/src/builtin_themes.rs`

Thirteen themes are still defined as ~1,100 lines of repetitive `Theme { ... }`
literals. Consider storing themes as TOML/JSON assets and loading them at compile
time with `include_str!(...)`/`toml::from_str`, or generating the code with a macro.

---

### 17. Colour accessors re-parse hex strings every call (FIXED)

> **Fixed:** `hex_to_color32` now memoizes parsed colors in a thread-local
> map (misses allocate once; hits are a lookup). Test
> `hex_to_color32_parses_and_caches_consistently` added. Storing `Color32`
> directly in `Theme` was rejected as too invasive (breaks TOML format and
> `Clone`/`PartialEq`).

- **File:** `crates/nr-theme/src/theme.rs`

Every `editor_bg_color()` etc. still calls `hex_to_color32` on the stored `String`.
The highlighter caches some of these, but UI panels call the accessors each frame.
Caching parsed `Color32` values inside `Theme` would avoid repeated parsing.

---

## `nr-search`

### 18. Crate documentation falsely claims SIMD acceleration (FIXED)

> **Fixed:** the module doc now describes what the code actually does
> (literal matching + Unicode-aware case-insensitive comparator + regex).
> The unused `memchr` and `tracing` dependencies were removed from
> `nr-search/Cargo.toml`.

- **File:** `crates/nr-search/src/lib.rs`
- **Line:** ~3

The module comment still says "SIMD-accelerated literal string matching". In reality
literal search uses `str::match_indices` and the case-insensitive path is a
naïve per-character lowercase comparison. The `memchr` crate is a dependency but
is never used.

**Suggested fix:** update the comment, or switch to `memchr`/`aho-corasick`.

---

### 19. Backward literal search and line-column conversion are O(n) per call (PARTIALLY FIXED)

> **Improved:** backward **case-sensitive** literal search now scans
> right-to-left with `rmatch_indices`, stopping at the nearest hit instead of
> rescanning from offset 0 (wrap path likewise). Test
> `test_find_next_backward_case_sensitive` added. Still open: the
> case-insensitive backward path scans from 0 (no reverse case-fold matcher),
> and `byte_offset_to_line_col` remains O(offset) per `find_next` call — a
> line-start index or caller-side cache would be needed to fix that.

- **File:** `crates/nr-search/src/lib.rs`
- **Lines:** `find_next` backward branch (~246-257, ~268), `byte_offset_to_line_col` (~382-399)

`find_next` backward still scans from offset 0 every time, and every returned
result still recomputes line/column from the start of the document.
`find_all_literal`/`find_all_regex` were improved to use incremental single-pass
line/col tracking, so the all-results path is no longer O(n²).

**Suggested fix:** keep a small cache of `(text_ptr, line, col)` for the most
recent query, or pre-compute a line-start index.

---

### 20. `whole_word` is ignored in regex mode (FIXED)

> **Fixed:** `get_regex` now takes `whole_word` and wraps the pattern in
> `\b(?:...)\b` (grouped so alternations work); both `find_next` and
> `find_all_regex` honor it. Test `test_regex_whole_word` added.

- **File:** `crates/nr-search/src/lib.rs`
- **Lines:** `find_next` regex branch (~191-223), `find_all_regex` (~344-378)

When `use_regex == true`, the `whole_word` flag is not applied. Users who
turn on regex + whole word get whole-word matches only by luck.

**Suggested fix:** wrap the regex in `\b...\b` when `whole_word` is enabled,
or document the limitation.

---

### 21. Regex cache only holds one entry (FIXED)

> **Fixed:** the thread-local regex cache is now a small `HashMap` keyed by
> `(pattern, case_sensitive, whole_word)` holding up to 8 entries (cleared
> when full), so alternating patterns no longer recompile every call.

- **File:** `crates/nr-search/src/lib.rs`
- **Lines:** ~322-342 (`get_regex`)

A thread-local stores a single `(pattern, case_sensitive, Regex)` tuple.
Alternating between two patterns recompiles each time.

---

### 22. `FindInFilesResult` / `FileMatch` are dead types (FIXED)

> **Fixed:** both structs removed; nothing constructed or returned them.

- **File:** `crates/nr-search/src/lib.rs`
- **Lines:** ~402-421

The structs are still defined but no function returns them.

---

## `nr-format`

### 23. JSON formatter re-orders object keys (HIGH — FIXED)

> **Fixed:** enabled the `preserve_order` feature on `serde_json` so objects
> keep their original key order instead of being sorted alphabetically. Renamed
> and strengthened `formats_simple_object` to assert order. All 19 nr-format
> tests pass.

- **File:** `crates/nr-format/src/json.rs`
- **Lines:** ~22-42

`serde_json::Value` uses a `BTreeMap` for objects unless the `preserve_order`
feature is enabled. Formatting JSON therefore sorts object keys alphabetically,
which is a behavioural change many users would consider data corruption.
`crates/nr-format/Cargo.toml` does not enable `preserve_order`.

**Suggested fix:** enable the `preserve_order` feature on `serde_json`, or
pretty-print from the raw input using a streaming parser.

---

### 24. XML formatter does not validate tag matching (FIXED)

> **Fixed:** `render` keeps a stack of open tag names; a `Close` token whose
> name doesn't match the innermost open element (or that has no open element)
> now returns `FormatError::ParseError`. Unclosed trailing elements are still
> tolerated intentionally (unclosed `<script>` treats the rest as raw text —
> existing behavior). Test `mismatched_closing_tag_errors` added.

- **File:** `crates/nr-format/src/xml.rs`
- **Lines:** renderer `Token::Close` branch (~344-350)

```rust
Token::Close(name) => {
    depth = depth.saturating_sub(1);
    ...
}
```

The renderer decrements depth regardless of whether the closing tag name
matches the corresponding opening tag. Malformed XML is reformatted silently
instead of returning an error.

**Suggested fix:** maintain a stack of open tag names and return a parse error
on mismatch.

---

### 25. `flatten_text` handling of leading whitespace (FIXED — verified behavior)

- **File:** `crates/nr-format/src/xml.rs`
- **Lines:** ~291-311

**Resolution:** Traced and pinned with tests (`flatten_text_newline_whitespace_rules`):
a newline swallows the whitespace run *after* it and joins with a single space;
whitespace *before* the newline is preserved, and all callers `.trim()` the
result, so `"  \n  "` formats to empty text as intended. No code change needed.

---

## `notepad-rust` GUI

### 28. "Close All" tab context menu discards unsaved changes (HIGH — FIXED)

> **Fixed:** the tab-strip "Close All" context menu now calls
> `close_all_tabs()`, which routes each tab through `close_tab` and its
> save-confirmation flow (same as the File menu). (Not unit-tested: the change
> is egui menu wiring; `close_all_tabs` itself is exercised by the app.)
> All 112 workspace tests pass.

- **File:** `crates/notepad-rust/src/editor_view.rs`
- **Lines:** ~186-190

```rust
if ui.button("Close All").clicked() {
    self.documents.clear();
    self.tab_order.clear();
    self.new_document();
    ui.close_menu();
}
```

This bypasses the save-prompt logic and clears all documents unconditionally.
Use `self.close_all_tabs()` instead (the File-menu "Close All" already does this).

---

### 29. Session-restore cursor can land on a non-char boundary (HIGH — FIXED)

> **Fixed:** the restore path now floors the clamped cursor offset with
> `Document::floor_char_boundary` (now public). Test
> `test_floor_char_boundary` added in nr-core.

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~282-283

```rust
let cursor_pos = doc_state.cursor_position.min(doc.len());
doc.set_selections(vec![nr_core::Selection::at(cursor_pos)]);
```

If the file changed on disk between sessions, the saved byte offset can be
mid-UTF-8-char after clamping to `doc.len()`.

**Suggested fix:** snap `cursor_pos` to a char boundary before building the
selection.

---

### 30. Saved active-document index is wrong when untitled tabs exist (FIXED)

- **Files:** save at `crates/notepad-rust/src/app.rs` (~1701-1705), restore at
  ~295-300

**Resolution:** `on_exit` now computes the active index via the new
`session_active_index` helper, which counts only path-backed tabs — matching
the filtered `open_documents` list the restore side indexes into. Untitled or
missing active tabs fall back to 0. Covered by
`session_active_index_skips_untitled_tabs`.

---

### 31. Window maximized state is never saved (FIXED)

- **Files:** `crates/notepad-rust/src/main.rs` (~65-67), `crates/notepad-rust/src/app.rs`

**Resolution:** applied the suggested fix — `App::update` now reads
`ctx.input(|i| i.viewport().maximized)` and stores it into
`config.session.window.maximized` alongside the existing width/height/pos
tracking, so a maximized window restarts maximized.

---

### 34. Find-in-files ignores case-sensitivity toggle (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`
- **Line:** ~538

**Resolution:** applied the suggested fix — `search_in_folder` now builds
`SearchOptions { case_sensitive: self.find_case_sensitive, ..Default::default() }`,
so Ctrl+Shift+F honors the find bar's case-sensitivity toggle.

---

### 35. Jump-to-search-result path compare is case-sensitive (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~624-632

**Resolution:** applied the suggested fix — added a shared
`find_open_document(&path)` helper using the lowercase comparison, now used by
both `open_file_path` and `jump_to_search_result`, so a case mismatch can no
longer open the same file in a second tab.

---

### 36. Encoding change does not mark document modified (FIXED)

- **File:** `crates/notepad-rust/src/menu_bar.rs`
- **Lines:** ~303-307

**Resolution:** added `Document::mark_modified()` in nr-core for non-content
changes that still require a re-save. The Encoding menu now calls it whenever
the picked encoding differs from the current one, so the tab shows the
dirty indicator and closing prompts. Covered by
`mark_modified_flags_dirty_without_content_change`.

---

### 37. Language menu "C++" does not highlight (FIXED)

- **Files:** `crates/notepad-rust/src/menu_bar.rs` (~335),
  `crates/notepad-rust/src/syntax_highlighter.rs` (~610, ~958)

**Resolution:** the highlighter keyword/type tables now match `"c++"` in
addition to `"cpp"` (both match sites). This also repairs sessions saved with
`language_id = "c++"`. Covered by
`cpp_language_id_matches_cpp_keywords_and_types`.

Note: the menu also offers PHP/TOML/CSS/Markdown, which have no highlighter
table at all — a separate gap not tracked here.

---

### 38. Go To Line dialog UX issues (FIXED)

- **File:** `crates/notepad-rust/src/app_toolbars.rs`
- **Lines:** ~449-478

**Resolution:** the input now auto-focuses when the dialog opens (requests
focus while no widget holds it), Enter confirms via the standard
`lost_focus + Enter pressed` pattern, and the input is cleared whenever the
dialog closes (Go or Cancel). The jump logic was hoisted out of the UI
closure unchanged.

---

### 40. View toggles are not persisted (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`

**Resolution:** `on_exit` now writes `toolbar_visible`, `show_status_bar`,
`show_line_numbers`, and `highlight_current_line` back into
`config.settings` before `config.save()`, covering both the View-menu toggles
and the keyboard actions in one place. (`highlight_current_line` is only
editable via Preferences, which already saved; the write-back keeps it
consistent regardless.)

---

### 41. Per-frame performance: highlighter cache allocates per line (FIXED)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~71-79

**Resolution:** the cache is now nested (`language -> line -> tokens`) with
`String` keys borrowed as `&str`, so cache hits allocate nothing. The cap is
applied per language, so one language overflowing no longer discards other
languages' hot entries. Covered by `tokens_for_returns_cached_rc_per_language`.

**Suggested fix:** key by a cheap hash (e.g. `u64` from `DefaultHasher`) or by
`language` + borrowed `&str`; use an LRU eviction policy.

---

### 42. Per-frame performance: token text clones and full layout (FIXED — verified, no change needed)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~101-105

**Resolution:** verified against the egui 0.24.1 sources: `Fonts::layout_job`
is memoized ("The implementation uses memoization so repeated calls are
cheap") and `Painter::layout` funnels into it, so egui already caches galleys
keyed by exactly `(text, font, color, wrap_width)` — the cache this item
suggests adding would duplicate egui's. The `token.text.clone()` is required
because `LayoutJob` owns a `String`. Added a code comment documenting this so
the pattern is not re-flagged. No behavior change.

---

### 43. Per-keystroke performance: whole-document clone for find (FIXED)

- **Files:** `crates/notepad-rust/src/app.rs` (~1153, ~1196, ~1242, ~1275)

**Resolution:** added a `find_text_cache: Option<(DocumentId, usize, String)>`
keyed by `(document, revision)` (same pattern as the existing
`max_line_cache`). `find_next_from`, `find_previous`, and `replace_all` now
use the new `search_text(id)` helper, so find-as-you-type only re-clones the
rope when the document actually changed. (`History::clear` — the only way a
revision could collide — is never called in app code, so `(id, revision)` is
a safe key.) `format_document` still clones per call: it is a deliberate,
user-triggered action, not a per-keystroke path.

---

### 44. Per-frame performance: selection char count scans the selection every frame (FIXED)

- **File:** `crates/notepad-rust/src/status_bar.rs`
- **Line:** ~22-24

**Resolution:** better than caching — added `Document::slice_char_count` in
nr-core, which computes the count from ropey's tracked char metadata
(O(log n), no allocation, no scan), and the status bar now uses it. Covered
by `slice_char_count_matches_slice_chars_count`.

---

### 45. Folder filter walks the whole tree on every keystroke (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~487-502 (`rebuild_folder_filter_cache`)

**Resolution:** applied the debounce part of the suggested fix — query changes
now only set a `folder_filter_dirty` timestamp, and the tree walk runs once
the query has been idle for 200 ms (`request_repaint_after` guarantees a
frame at the deadline). The walk itself remains on the UI thread; moving it
to a worker would be a larger change and is not needed at current scale.

---

### 46. Find-in-files is synchronous and unbounded (FIXED — capped; still synchronous)

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~538-605 (`search_in_folder`)

**Resolution:** results are now capped at `MAX_SEARCH_RESULTS` (1000); the
walk stops at the cap and the status line notes "(capped at 1000)". This
bounds the worst-case search time and result-list rendering. The search
itself remains on the UI thread: it is only triggered by an explicit Search
action (not per keystroke) and already skips files > 1 MB; a worker-thread +
progress/cancel UI would be a much larger change.

---

### 47. Syntax highlighter: `//` treated as comment in every language (FIXED)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~221

**Resolution:** the `//` comment branch is now gated on languages that
actually use `//` (rust, java, c-family, js/ts, go, php). Plain text such as
`http://x` no longer gets the tail coloured as a comment. Covered by
`slash_slash_comment_only_in_supported_languages`.

---

### 48. Syntax highlighter: no cross-line state (KNOWN LIMITATION — documented, no fix)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~246-254

**Resolution:** confirmed as a design limitation of the per-line tokenizer
rather than a bug. A proper fix needs revision-keyed per-line end-state
tracking and line-0-to-viewport rescans — a new architecture, not a patch.
Documented at the block-comment branch in code and left as-is per the
minimal-change rule.

---

### 49. Syntax highlighter: number lexer over-consumes (FIXED)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~317-329

**Resolution:** the flat char class was replaced by a `match_number_len`
scanner that understands 0x/0b/0o radices, `_` separators, and one fractional
part (dot consumed only when followed by a digit). `123abc` now tokenizes as
`123` + `abc`, `0xFFz` as `0xFF` + `z`, and `1.foo` keeps its dot outside
the number. Covered by `number_lexer_stops_at_non_numeric_letters`.

---

### 50. Syntax highlighter: Markdown `#` mid-line becomes comment (FIXED)

- **File:** `crates/notepad-rust/src/syntax_highlighter.rs`
- **Lines:** ~150-167, ~222-223

**Resolution:** removed `"markdown"` from the generic `#`-comment language
list. The line-start ATX header branch (keyword colouring) still handles `#`
at column 0; a mid-line `#` now renders as plain text. Covered by
`markdown_hash_mid_line_is_not_a_comment`.

---

### 51. Unused dependencies in GUI crate (FIXED)

- **File:** `crates/notepad-rust/Cargo.toml`

**Resolution:** verified no code anywhere in the workspace references them,
then removed `cosmic-text`, `fontdue`, `tokio`, `ignore`, and `chrono` from
the GUI crate, plus the now-unreferenced `tokio`/`chrono` workspace
definitions. Full workspace test run is green.

---

### 52. Duplicated save logic (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~656-788

**Resolution:** added a single `write_document(id, path, update_identity)`
helper doing encode → atomic-write → `mark_saved()` → refresh
`disk_modified` (plus path/title/language updates for save-as). `save_file`,
`save_as_file`, and both branches of `save_document_by_id` now call it; the
status messages and recent-files behavior are unchanged.

---

### 53. `write_file_atomic` temp naming and cleanup (FIXED)

- **File:** `crates/notepad-rust/src/app.rs`
- **Lines:** ~43-53

**Resolution:** the temp file is now removed when any step fails, and the
original file's permissions are copied onto the temp (best effort) so they
survive the rename. The sibling `target.ext.tmp` naming is kept — it is
required for same-volume atomic rename. Covered by
`write_file_atomic_writes_and_cleans_up`.

---

### 54. CLI args assumed to be file paths (FIXED)

- **File:** `crates/notepad-rust/src/main.rs`
- **Line:** ~78-79

**Resolution:** added a small `parse_cli_args`: `-h`/`--help` and
`-V`/`--version` print and exit, unknown `--flags` are ignored instead of
opened as documents, and `--` forces the rest to be file paths. No new
dependency. Covered by `cli_plain_paths_are_opened`,
`cli_flags_are_not_opened_as_files`, and `cli_double_dash_forces_file_paths`.

---

### 55. AltGr text input may be lost on Windows (FIXED — verified against egui-winit)

- **File:** `crates/notepad-rust/src/editor_view.rs`
- **Lines:** ~819-825

**Resolution:** verified in the egui-winit 0.24.1 sources: `Event::Text` is
only emitted for printable characters (`is_printable_char`), and only macOS
Cmd combos are suppressed — so on Windows an AltGr (Ctrl+Alt) keystroke DOES
produce a Text event and the old `!ctrl && !alt` guard dropped it. The guard
now only blocks Ctrl/Cmd *without* Alt, so AltGr characters insert normally.
Recommend a quick manual sanity check on an AltGr layout (e.g. German
AltGr+Q → @).

---

# Resolved Findings

These items have been addressed and are kept here for historical reference.

### 1. Cursor can land on a non-UTF-8 boundary after vertical moves (FIXED)

- **File:** `crates/nr-core/src/document.rs`
- **Lines:** `move_vertically` (~1029-1031), `move_line_up/down` (~640, ~682)

`move_vertically` now floors the resulting byte position with
`floor_char_boundary(new_pos)`. Both `move_line_up` and `move_line_down` wrap
the result similarly. Regression tests added.

---

### 2. UTF-32 encoded files cannot be reopened correctly (FIXED)

- **File:** `crates/nr-core/src/encoding.rs`
- **Lines:** `Utf32Le`/`Utf32Be` encode/decode paths (~102-106, ~121-125, ~196-209)

`encode_from_utf8` now prepends the correct BOM for both UTF-32 LE and BE.
`decode_to_utf8` uses `char::from_u32(...).collect::<Option<String>>()` and
returns `None` on invalid scalar values instead of silently dropping them.
Tests added.

---

### 4. `apply_transaction` clones the whole transaction (FIXED)

- **File:** `crates/nr-core/src/document.rs`
- **Line:** ~913-921

Now calls `self.apply_raw_transaction(&transaction);` by reference, then moves
the original into `self.history.push_grouped(transaction);`.

---

### 5. `insert_newline` hard-codes a 4-space extra indent (FIXED)

- **File:** `crates/nr-core/src/document.rs`
- **Lines:** ~709-718

Auto-indent now uses `DocumentSettings`:
```rust
if self.settings.use_spaces { " ".repeat(self.settings.tab_size) } else { "\t".to_string() }
```

---

### 7. `slice(start, end)` panics on non-boundary inputs (FIXED)

- **File:** `crates/nr-core/src/document.rs`
- **Lines:** ~185-191

`slice` now floors/clamps start/end with `floor_char_boundary` before calling
`byte_to_char`. Test `test_slice_floors_non_boundary_offsets` added.

---

### 9. Status-bar column is a byte column, not a character column (FIXED)

- **File:** `crates/nr-core/src/document.rs`
- **Lines:** ~787-794 (`cursor_line_col`)

`cursor_line_col` now returns `(line, col)` where `col` is a Unicode character
column (`self.rope.byte_to_char(cursor) - self.rope.byte_to_char(line_start_byte)`).
`status_bar.rs` displays it directly.

---

### 10. Windows-1252 decoder maps undefined bytes to C1 controls (FIXED)

- **File:** `crates/nr-core/src/encoding.rs`
- **Lines:** ~161

Undefined bytes `0x81`, `0x8D`, `0x8F`, `0x90`, `0x9D` now map to `U+FFFD`.

---

### 11. The whole keybindings system is unused by the GUI (FIXED)

- **Files:** `crates/notepad-rust/src/app_actions.rs` (new),
  `crates/notepad-rust/src/app.rs` (~1426-1428),
  `crates/nr-config/src/keybindings.rs`

New `app_actions.rs` module resolves egui key events into chord strings and
calls `config.keybindings.get_action(&chord)`. `app.rs` routes every key event
through this dispatcher. Most global shortcuts now honor configured bindings.
(Caveat: low-level editor typing/arrows/backspace in `editor_view.rs` remain
hard-coded egui key matches.)

---

### 26. Preferences dialog discards edits every frame (FIXED)

- **File:** `crates/notepad-rust/src/app_toolbars.rs`
- **Lines:** ~505-510

`app_toolbars.rs` now stores a persistent `prefs_settings_edit` copy while the
dialog is open and commits it only on OK.

---

### 27. Theme changes are not persisted (FIXED)

- **Files:** `crates/notepad-rust/src/app.rs`, `crates/notepad-rust/src/menu_bar.rs`,
  `crates/notepad-rust/src/app_toolbars.rs`, `crates/notepad-rust/src/status_bar.rs`

Added `NotepadRustApp::set_theme` / `apply_theme_change`; all theme-switch paths
(menu, status-bar cycler, preferences OK) now update
`config.settings.theme.name` and save.

---

### 32. Advertised shortcuts are not implemented (FIXED)

- **Files:** `crates/notepad-rust/src/menu_bar.rs`, `crates/notepad-rust/src/app_actions.rs`,
  `crates/nr-config/src/keybindings.rs`

Actions `ToggleSidebar`, `ZoomIn`, `ZoomOut`, `ZoomReset` exist and have default
keybindings (including `Ctrl+Shift+L`, `Ctrl+=`/`Ctrl++`, `Ctrl+-`, `Ctrl+0`).
The global shortcut dispatcher routes them; zoom adjusts `font_size` and
persists the value via `config.settings.editor.font_size`.

---

### 33. "Copy Full Path" only writes the internal clipboard (FIXED)

- **Files:** `crates/notepad-rust/src/menu_bar.rs`, `crates/notepad-rust/src/editor_view.rs`,
  `crates/notepad-rust/src/sidebar.rs`

Shared helper `NotepadRustApp::copy_to_clipboard` now writes to the system
clipboard via `arboard`, with an internal fallback. Both "Copy Full Path" and
"Copy Path" context-menu items use it.

---

### 39. `word_wrap` and `show_minimap` toggles are dead (FIXED)

- **Files:** `crates/notepad-rust/src/editor_view.rs`, `crates/notepad-rust/src/app.rs`,
  `crates/notepad-rust/src/menu_bar.rs`

Word wrap is now implemented (`build_rows`/`wrap_line_rows`). The View-menu
toggle flips `word_wrap`, writes `config.settings.editor.word_wrap`, and saves.
The minimap option has been removed from app state, `DocumentSettings`, and the
View menu entirely.

---

# Summary of highest-priority pending fixes

1. Make the tab-strip "Close All" context menu use `close_all_tabs()` so it prompts for unsaved changes.
2. Enable `preserve_order` on `serde_json` or rewrite the JSON formatter.
3. Snap session-restore cursors to char boundaries.
4. Fix `whole_word` in regex search mode.
5. Make find-in-files respect the case-sensitivity toggle.
6. Persist `show_toolbar`, `show_status_bar`, `show_line_numbers`, and `highlight_current_line` across restarts.
7. Add a `find_open_document(&path)` helper used consistently (case-insensitive path comparison).
8. Normalize the language menu "C++" entry to `"cpp"`.
9. Fix Go To Line dialog UX (focus, Enter to confirm, clear input).
10. Make encoding changes mark the document modified.

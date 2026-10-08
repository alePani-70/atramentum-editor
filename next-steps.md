# NotepadRust — Next Steps

> Status snapshot after the code-review fix pass plus the tab-UX feature work
> (branch `master`). **All 55 items in `code-suggestions.md` are resolved** —
> there is no pending fix work. This file records what remains open by design,
> what needs manual verification, and optional follow-up ideas discovered along
> the way.

## Current state

- Full workspace test run green (nr-core 57, nr-format 21, nr-search 17,
  nr-config 10, nr-theme 5, GUI 19).
- `code-suggestions.md` quick stats: 53 FIXED, 1 PARTIALLY FIXED (#19),
  1 KNOWN LIMITATION (#48), 0 STILL PENDING.
- Features added after the fix pass: tab hover tooltip with the full file
  path, tab context-menu **Copy Path** / **Explore Folder** (disabled for
  unsaved docs), `display_path` helper stripping the Windows `\\?\` verbatim
  prefix, and PHP/TOML/CSS syntax-highlighting tables.

## Open by design (not bugs, deliberate non-fixes)

1. **#19 (PARTIALLY FIXED)** — backward literal search was fixed
   (`rmatch_indices`); line-to-column conversion in nr-core/nr-search is still
   O(n) per call. Only worth fixing if profiling shows it matters.
2. **#48 (KNOWN LIMITATION)** — the syntax highlighter is per-line with no
   cross-line state, so block comments (`/* … */`) and unterminated strings
   only colour the line where they start. Documented in code. A real fix means
   revision-keyed per-line end-state tracking — a new architecture, not a
   patch.

## Needs manual runtime verification

- **#55 AltGr input** — fix verified against egui-winit 0.24.1 sources
  (`Event::Text` is only emitted for printable characters; the guard now only
  blocks Ctrl/Cmd *without* Alt). Sanity-check on a physical AltGr layout,
  e.g. German keyboard: `AltGr+Q` → `@`, `AltGr+7` → `{`.
- **#31 window maximized restore** — maximize the window, close, reopen:
  it should restart maximized.
- **#38 Go To Line dialog** — open with Ctrl+G: input should be focused,
  Enter should jump, reopening should show an empty field.
- **#45 folder filter debounce** — type quickly in the sidebar filter on a
  large folder: UI should stay responsive, results appear ~200 ms after
  typing stops.
- **Tab tooltip / Copy Path / Explore Folder** — hover a tab: tooltip shows
  the plain full path (`C:\...`, no `\\?\` prefix). Right-click a tab: Copy
  Path puts the full path on the clipboard, Explore Folder opens File
  Explorer at the file's folder. Both greyed out on an untitled tab.

## Optional follow-up ideas (found during the pass, intentionally not done)

- ~~Missing highlighter tables~~ — DONE (`php_toml_css_tables` test): PHP,
  TOML, and CSS keyword/type tables added; TOML/PHP `#` comments enabled.
  Markdown needs no word table — its constructs (headers, quotes, lists) are
  line-start markers already handled by the tokenizer.
- ~~**#46 remainder**: find-in-files is capped (1000 matches) but still runs on
  the UI thread.~~ — DONE: the walk runs on a worker thread (`run_folder_search`
  in `app.rs`), matches stream over an `mpsc` channel into `search_results`
  (drained 200/frame in `poll_search_worker`), with a cancel flag and a
  "Searching... N matches" status/sidebar indicator.
- **#19 remainder**: see above.
- **`futures` / `uuid` workspace deps**: declared in the root
  `Cargo.toml [workspace.dependencies]`; check whether any crate actually
  uses them (same cleanup pattern as #51).

## Find-in-files: search backend options

Since 2026-10-07 the walk runs on a background worker thread
(`run_folder_search` in `app.rs`) with streaming results over an `mpsc`
channel — the UI never blocks. The traversal itself is still single-threaded
`walkdir` + the in-process `nr_search` engine. If search ever needs to go
faster or smarter, these are the options, in order of increasing effort:

1. **Keep `walkdir` + `nr_search` (current).** Zero new dependencies; matching
   semantics are identical to the editor's Find bar (same engine, same
   case/word/regex options). Downsides: no gitignore awareness (we search
   `target/`, `node_modules/`, `.git/` unless the user narrows the directory),
   single-threaded, and our hand-rolled binary heuristic (`\0` sniff + 1 MB
   cap) instead of a proper one.
2. **Migrate the traversal to the `ignore` crate** (ripgrep's own directory-
   walking library — <https://docs.rs/ignore>). Recommended next step if
   anything changes. Advantages:
   - **Respects `.gitignore` / `.ignore` / global gitignore / hidden-file
     rules out of the box** — the single biggest UX win; searches stop
     drowning in `target/` and `node_modules/`.
   - **Built-in binary detection** (NUL-byte sniffing, no extension guessing),
     replacing our `\0` + 1 MB heuristics.
   - **`WalkBuilder` is API-compatible in spirit with `walkdir`** (same
     `max_depth` knob for the recursive toggle), so the migration is mostly a
     swap inside `run_folder_search` — the channel protocol, cancel flag, and
     UI code stay untouched.
   - **Built-in glob overrides** (`overrides`) could replace our
     comma-separated extension list with real globs (e.g. `*.rs,*.toml` or
     `!*.lock`), and file-type matching (`types`) could reuse ripgrep's
     curated type table instead of `DEFAULT_SEARCH_EXTENSIONS`.
   - **Optional parallelism**: `WalkParallel` would give per-file searching
     on multiple threads later without architectural change.
   - Pure Rust, maintained by BurntSushi, no bundled binaries, tiny dep tree —
     unlike shelling out to `rg`.
   Caveats: gitignore semantics can *surprise* users who expect "search
   everything" (make it a dialog toggle, or `WalkBuilder::git_ignore(false)`
   by default and opt-in); keep `nr_search` as the matcher so Find-bar and
   find-in-files semantics don't diverge (using `rg` as the matcher too would
   mean translating our option set into `rg` flags and owning a second regex
   dialect).
3. **Shell out to the ripgrep binary (`rg --json`).** Maximum raw throughput
   for free, but requires shipping a per-OS binary in the release zip,
   parsing another process's output, and translating options into CLI flags.
   Only worth it if profiling on real user projects shows option 2 is the
   bottleneck.
4. **Custom parallel engine (Zed-style).** Full control (first-match
   prioritization, editor-native exclusion rules) but re-implementing
   ripgrep's parallelism and literal fast paths. Not justified at this scale.

## Workflow conventions used during the fix pass

- One commit per fix, message style:
  `crate: description (review item #N)` — `code-suggestions.md` staged with
  each fix commit.
- Tests added only where the fix is unit-testable (helper extraction pattern
  for GUI logic that needs an app instance).
- Commands: `cargo test --workspace`, `cargo test -p <crate>`,
  `cargo check -p notepad-rust`.
- PowerShell quirks: `cargo ... 2>&1 | Select-String ...` reports exit code 1
  even on success (stderr redirect) — judge by the `test result:` lines, not
  the exit code.

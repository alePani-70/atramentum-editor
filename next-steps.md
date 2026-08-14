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
- **#46 remainder**: find-in-files is capped (1000 matches) but still runs on
  the UI thread. If large-project searches feel slow, move the walk to a
  worker thread with a channel + progress/cancel UI.
- **#19 remainder**: see above.
- **`futures` / `uuid` workspace deps**: declared in the root
  `Cargo.toml [workspace.dependencies]`; check whether any crate actually
  uses them (same cleanup pattern as #51).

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

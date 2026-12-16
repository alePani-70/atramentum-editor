# Split view / two files side by side — design plan

Status: **planned, not implemented** (study 2026-12-16, against v0.7.3).

Goal: show two documents at once in the editor area (like Visual Studio / VS Code),
including dragging a tab from the tab bar into the editor to split or move it into a pane.

## Feasibility

Feasible with no external crates and no blockers. The editor UI split itself is small;
the cost is that the app currently assumes a single focused editor everywhere.

Current constraints found in the code:

- `AtramentumApp.active_doc` is global and appears in ~86 places (menus, toolbar, actions,
  status bar, sidebar outline, find, session restore). Keep it as the **focused pane's doc**
  so existing commands continue to work.
- `editor_view::editor_area` is ~680 lines and mixes layout, `ScrollArea`, focus, input,
  selection, rendering and auto-scroll. It uses one `editor_id`, one scroll area and
  app-global state.
- Global per-editor state to make pane-aware: `editor_had_focus`, `scroll_to_cursor`,
  `markdown_preview_visible`, and the theme highlighter take/restore.
- `max_line_cache` holds one `(doc_id, revision, value)` entry; alternating two panes with
  different docs would recompute it every frame. Make it per-document (2–4 entries).
- `nr_core::Document` owns text, cursor and selection. Two panes showing the same document
  would share caret/selection and show it in both panes. Independent carets per pane would
  require moving selection state out of `Document` into per-pane view state (avoid in v1).
- `nr_config::Session` already uses `#[serde(default)]`; new split fields can be added
  without breaking old session files.
- egui 0.24 has **no** drag-and-drop helpers (`dnd_drag_source` does not exist). Tab drag
  needs a manual implementation with `Sense::click_and_drag`, a ghost overlay and drop zones.
  `ScrollArea::id_source` is available and must be set per pane.

## Proposed model (v1: two panes)

- `PaneId`: 0 or 1.
- `PaneState`: `doc: Option<DocumentId>`, `preview: bool`, `scroll_to_cursor: bool`.
- `SplitState`: `panes: [PaneState; 2]`, `axis: Horizontal | Vertical`, `ratio: f32`,
  `active_pane: PaneId`.
- Invariant: `active_doc == panes[active_pane].doc`.
- Single view = secondary pane empty (or `split = None`). Collapse automatically when a pane
  has no document left to show.

Same document in both panes: **allowed in v1** (useful when splitting the current file).
Text edits and cursor are shared; scrolling is independent per pane. Note the shared-caret
limitation in release notes; independent carets would be a later `nr-core` refactor.

## UX

- View menu: **Split Right**, **Split Down**, **Unsplit**, exposed as `Action` variants so
  shortcuts are configurable. Default suggestion: `Ctrl+\` (VS Code's split right), optional
  shortcuts for down/unsplit.
- Tab bar stays global (one row, all open tabs). The focused pane's doc gets the normal active
  tab style; the other pane's doc gets a subtle "also visible here" marker.
- Clicking a tab assigns it to the active pane. If that doc is already in the other pane,
  focus the other pane instead (or allow duplicate; pick one deliberately).
- Clicking a pane focuses it: sets `active_pane`, `active_doc`, and its egui focus.
- Only the focused pane processes keyboard input, auto-scroll and the editor context menu.
- Drag & drop:
  - Tabs become draggable (separate drag sense from click/right-click; preserve the raw
    right-button context-menu handler and the full-path tooltip test).
  - While dragging: draw a ghost label under the pointer; compute drop target from pointer
    position over the editor area.
  - Drop zones: single view → left half = dragged doc left / current doc right, right half =
    current doc left / dragged doc right; split view → each pane is a drop target. If vertical
    split is enabled, top/bottom thirds/edges additionally choose the split axis.
  - Paint a translucent overlay with border on the target before release.
  - Release commits the split/assignment; release outside cancels.

## File impact

- `app.rs`: pane/split state, assign/focus helpers, `set_active_document` updates the active
  pane; `force_close_tab` clears panes and collapses; session save/restore; per-doc cache.
- `editor_view.rs`: split `editor_area` into layout + `editor_pane(ui, pane_id, doc_id)`;
  unique focus id and `ScrollArea::id_source`; per-pane focus/scroll state; only focused pane
  handles input; per-pane preview; keep tab menu/tooltip behavior.
- `app_actions.rs`, `menu_bar.rs`: split/unsplit actions; existing actions keep using
  `active_doc` (focused pane).
- `status_bar.rs`, `sidebar.rs`, `folder_search.rs`: use `active_document()`; outline/status
  follow the focused pane.
- `markdown_preview.rs`: pass pane/doc; preview flag lives on the pane.
- `nr-config/src/keybindings.rs`: new `Action` variants + shortcut defaults.
- `nr-config/src/session.rs`: optional `split` data (axis, ratio, active pane, pane doc paths),
  restore after documents load and drop entries for files no longer open.
- Optional new module `split_view.rs` for pane layout, drop zones and drag state.

## Focus and input details (highest regression risk)

- Both panes must not call `handle_editor_input`. Give each editor a unique id
  (`pane_id`), and only the focused pane runs input. Default focus goes to the active pane's
  editor when nothing else has focus.
- Clicking a pane must update `active_pane` and `active_doc` before context-menu actions
  (Cut/Copy/Paste currently call methods that read `active_doc`).
- `editor_had_focus` and `scroll_to_cursor` become per-pane arrays; auto-scroll only moves the
  pane where the cursor moved.
- Both panes render the shared highlighter; take/restore it per pane call, or pass it as a
  borrow. Ensure `max_line_cache` changes do not thrash.

## Persistence

- Old sessions load with no split (defaults) — add serde tests with old TOML.
- New session fields store `axis`, `ratio`, `active_pane`, and the path (not index) of the
  secondary pane document; restore only if the file is still open.
- Existing `scroll_line` persistence is a stub (always 0); split restore can ignore scroll at
  first, then store real top-line values if desired.

## Tests

Reuse the headless harness based on `AtramentumApp::new_with_ctx` and `RawInput`:

1. Split layout paints both documents' text; two distinct scroll areas/ids.
2. Text input only changes the focused pane's document; both panes share edits for the same
   document.
3. Clicking the right pane sets `active_doc` and status/menu target.
4. Closing a document in the secondary pane collapses the split; closing the focused doc picks
   the neighbor and keeps the invariant.
5. View menu Split Right/Down and Unsplit change the layout state.
6. Drag tab to right/left drop zone creates the expected panes; dropping outside cancels.
7. Old session TOML still parses; new split session round-trips.
8. Existing `tab_context_menu_opens_on_right_click` and tooltip behavior stay green.

## Phases and estimate

0. **Spike (0.5 day):** two panes rendering two docs with separate ids/scroll/focus, no DnD.
   Validate egui 0.24 layout and headless tests before refactoring input.
1. **Core split (1–2 days):** state model, View menu/actions/shortcuts, `editor_pane` refactor,
   focus/input rules, close/collapse, session fields.
2. **Drag & drop (1 day):** draggable tab, ghost, drop zones/overlay, assignment logic.
3. **Hardening (0.5–1 day):** tests, large files, same-doc panes, cleanup, release.

Total: **3–5 working days**, roughly 800–1,100 LOC including tests.

## Open decisions before implementation

- Horizontal-only MVP vs horizontal + vertical in phase 1 (vertical drop zones add little
  code if the layout already takes an axis).
- Clicking a tab whose doc is already in the other pane: focus that pane vs duplicate it.
- Dragging the only tab (current active doc) into the editor when no other tabs exist:
  duplicate/mirror it, or require a second open tab.
- Keep the single global tab strip (recommended, simpler) vs per-pane tab strips (closer to
  VS Code, much larger UI change).

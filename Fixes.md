Minor fixes

- Buttons on the toolbar must have a tooltip
- Some of the toolbar buttons fail and crash the app ( <- ) for instance ,
- Add open recent list for recently open files
- When opening the app for the first time the cursor is at the beggining of the open file but typing does nothing, until you click the open file again and then you type.
- the View submenu in the toolbar is misaligned

---

## Fixed: Ctrl+F / Find / Replace focus handling

Symptom: Ctrl+F appeared to do nothing (or the find bar showed but the
document kept typing focus); F3/Enter didn't reliably repeat a search; the
document's blinking caret stayed visible while typing in the find field, and
stayed hidden in the document after leaving it; Tab/Enter/Ctrl+Enter didn't
move between Find and Replace the way a find/replace bar normally would.

Root cause: `app.rs`'s global keyboard-shortcut handler gated the whole
Ctrl+F/Ctrl+H/F3 block on `ctx.wants_keyboard_input()`, intending to avoid
hijacking typing in a text field. But that egui call returns true whenever
*any* widget holds keyboard focus — including the main editor, which is a
custom-drawn region that grabs egui's keyboard focus by default whenever
nothing else has it. So the guard was true almost all the time (whenever the
cursor was in the document, the normal case), and Ctrl+F silently did nothing.
The Edit menu's Find item worked because it calls `show_find_bar()` directly,
bypassing the broken guard — which is why "the menu works but the shortcut
doesn't" was the visible symptom.

Changes made (see inline comments at each site for the full reasoning):

- `crates/notepad-rust/src/app.rs` — removed the `ctx.wants_keyboard_input()`
  gate around the global shortcut block. None of the shortcuts handled there
  (Ctrl-chords, plus modifier-free F3) ever produce literal text in a focused
  `TextEdit`, so there was nothing to protect against, and the gate is what
  broke Ctrl+F/Ctrl+H/F3 while the editor had focus.
- `crates/notepad-rust/src/editor_view.rs` — the document's custom blinking
  caret was painted unconditionally (based only on cursor position, with no
  check on actual keyboard focus). It now only draws while the editor itself
  genuinely holds egui focus (`editor_has_input_focus`, computed from real
  focus state) — not while the find/replace field has focus, and correctly
  reappearing as soon as the user clicks back into the document even if the
  find bar is still open.
- `crates/notepad-rust/src/app_toolbars.rs` (`find_replace_bar`):
  - The find field's caret now blinks white for visibility (egui 0.24's
    built-in caret is solid, not blinking, and used the app's blue accent
    color which read as "not obviously a text cursor").
  - The focus-outline stroke and text-cursor stroke were bumped from egui's
    default 1px/2px to a thicker, theme-accented (find field: white) style so
    a focused field is unmistakable.
  - Tab in the find field now jumps straight to the Replace field (skipping
    the Aa/Find Next/Find Prev buttons that sit between them in tab order).
  - Enter in the Replace field now reliably does a single replace — it had
    the same `has_focus()`-only bug as the original Ctrl+F issue (egui
    releases a `TextEdit`'s focus internally on Enter, so checking only
    `has_focus()` after that point sees it as already unfocused).
  - Ctrl+Enter now runs Replace All from either the Find or Replace field.

Verified interactively (build + manual run) for: Ctrl+F opening the bar and
focusing it while the editor had focus; typing in the find field without the
document stealing focus back; F3/Shift+F3 and Enter repeating the search from
the find field; the document caret hiding while the find field is focused and
reappearing when focus returns to the document; Tab moving Find → Replace;
Enter doing a single replace; Ctrl+Enter doing Replace All.

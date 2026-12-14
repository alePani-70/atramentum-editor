# Theme design notes

This document explains how Atramentum's 19 built-in themes are built, the
colour choices behind each one, and the limits that the theme system and the
individual palettes have. For how to pick or write a theme, see
[Themes.md](Themes.md).

All contrast figures are WCAG 2 contrast ratios. Syntax colours are measured
against both the editor background and the current-line highlight, because
the line you are editing is the one you read most closely. The usual targets are **4.5:1** for normal text and
**3:1** for large text and non-text marks such as cursors and borders.

---

## How a theme reaches the screen

A theme is a TOML file with three colour tables: `[ui]`, `[editor]` and
`[syntax]`. It also has an `is_dark` flag. The built-in themes are compiled
into the executable, so they cannot be lost or edited by accident.

The UI is drawn with egui. Theme colours are mapped onto egui's style like
this:

| egui element | Theme colour |
|---|---|
| Base palette | `is_dark` picks egui's dark or light defaults first |
| All label and menu text | editor `foreground` |
| Bold text, hovered and pressed widgets | `foreground` mixed 35% toward white (dark themes) or black (light themes) |
| Window and panel background | ui `background` |
| Sidebar and faint backgrounds | `panel_background` |
| Text fields (find bar, dialogs) | `input_bg` |
| Buttons: resting / hovered / pressed | `button_bg` / `button_hover_bg` / `button_bg` darkened to 80% |
| Focus outline and text caret in fields | `accent` (2 px outline, 2.5 px caret) |
| Selected text in fields and lists | ui `selection_bg` |
| Editor caret | ui `cursor` |
| Editor selection | editor `selection_bg`, with the selected text redrawn in `selection_fg` |
| Links | `accent` |
| Window borders and separators | `separator` |

Corner rounding is fixed (8 px for windows, 6 px for menus and buttons) and
is the same for every theme. Interface text (menus, dialogs, tabs, labels)
uses **Segoe UI Regular at 13 px** on Windows when `segoeui.ttf` is
available — Visual Studio's environment font (9 pt), bumped one pixel
because 12 px read too small in egui — and falls back to egui's
bundled Ubuntu-Light elsewhere. The editor and line numbers keep Hack
(egui's monospace); comments use a real italic monospace face (Consolas
Italic when `consolai.ttf` is present) instead of egui's synthetic shear,
which scales the glyph quads off the pixel grid and looks aliased.

---

## Limitations of the theme system

These apply to every theme, built-in or custom.

1. **One text colour for the whole interface.** Menus, dialogs and labels all
   use the editor's `foreground`. A theme cannot give the sidebar a different
   text colour from the editor.
2. **Derived shades are computed, not chosen.** Bold text, hover text and the
   pressed-button fill are calculated from other colours, so a theme cannot
   set them directly.
3. **`is_dark` must match the background.** It picks egui's base palette,
   which supplies everything a theme does not override. A dark background
   marked `is_dark = false` gives black text on dark surfaces.
4. **The accent colour does two jobs.** It is the focus outline and the
   typing caret in text fields, and it is also the decorative accent. A soft
   pastel accent looks pleasant but makes the caret hard to see, so the
   built-in light themes use a deeper accent.
5. **Selected text loses its syntax colours.** When a theme sets
   `selection_fg`, all selected text is drawn in that one colour. This lets
   the selection be a strong, unmistakable fill. Leave `selection_fg` empty
   to keep the syntax colours instead; then the selection fill has to stay
   pale enough for every syntax colour to remain readable on it.
6. **Some fields are not used yet.** The theme format defines these
   fields, but the current version of the app does not read them, so
   changing them has no visible effect:
   `panel_border`, `button_fg`, `input_fg`, `input_border`, `indent_guide`,
   `indent_guide_active`, `bookmark_bg`, `fold_indicator`, `error_fg`,
   `warning_fg`, `info_fg`, `success_fg`, `gutter_bg`, `match_bracket_bg`,
   `highlight_word_bg`. The built-in themes still fill them in, so they are
   ready when the editor starts using them.
7. **Colours only.** A theme cannot change fonts, sizes, spacing, rounding or
   icons.
8. **Buttons stand out by shade alone.** Buttons have no border, so they are
   told apart from the dialog background only by fill colour. On light
   themes that difference is small: the button and background are only
   1.07:1 to 1.5:1 apart.
9. **What the tests guarantee.** Automated tests check every built-in theme:
   - interface text reaches 4.5:1, and checkbox and arrow marks reach 3:1
   - the editor caret reaches 3:1 on the background and the current line
   - every syntax colour except *deprecated* reaches 4.5:1 on the background
     and the current line
   - the six syntax colours the tokenizer actually emits (keyword, comment,
     string, number, type, function) and the plain text colour are at least
     ΔE 24 apart from each other, so no two token kinds read as the same colour
   - selection, in one of two styles:
     - **Strong fill with `selection_fg`:** the fill reaches 3:1 against
       the background and the current line, and selected text reaches 4.5:1
       on it.
     - **Light tint without `selection_fg`:** selected text keeps its syntax
       colours. The tint must be visible (1.3:1) and every syntax colour must
       reach 3:1 on it.

   Orange Panic is exempt from the syntax check and from the 3:1 fill rule
   (see below). Custom themes are not checked.

---

## Shared conventions

Most themes follow these rules, so switching themes keeps the code readable
in a familiar way:

- **Keywords** get the boldest or most saturated hue in the palette.
- **Strings** get a contrasting hue, often green, yellow or teal, so they
  stand out from code.
- **Functions** are lighter or softer than keywords. They are read often and
  should not shout.
- **Comments** are the quietest colour, aiming just above 4.5:1 so they are
  readable but recede.
- **Deprecated code** is deliberately below 4.5:1 (2.7–5.1:1 across themes),
  because it is meant to look faded.
- **Selection** is usually a mid-tone of the theme's main hue, at least 3:1
  from both the background and the current line, with selected text in
  white, black or the theme's text colour. Grandpa's Spreadsheet is the
  exception: it keeps the classic light-blue tint and syntax colours.
- **Line numbers** reach 4.5:1, since they are text you read.

---

## The themes

### Dark themes

**Kraken's Nap** *(default)*: deep navy (`#0e1c26`) with sea-green keywords
(`#4fd1a5`), amber strings, coral numbers and lavender function names. It is the
default because it is calm, high-contrast (13.8:1 text) and every syntax
colour stays above 5.5:1 even on the current line. It is the most evenly
readable theme.

**Midnight Oil**: a port of the classic VS Code "Dark+" palette: charcoal
`#1e1e1e`, pink-purple keywords, peach strings, amber numbers and pale yellow
function names. It is kept close to the original for familiarity: the status bar
keeps the classic `#007acc` blue, while the interactive accent is a brighter
`#409bd9`, and comments are lifted slightly so they stay readable on the
current line.

**Octopus Ink**: inspired by GitHub's dark theme: near-black blue
(`#0d1117`), coral keywords, light-blue strings, lavender function names and
an azure accent. It has very high text contrast (16:1).

**Shrinking Violet**: a port of the Catppuccin Mocha palette: indigo-grey
base (`#1e1e2e`) with pastel violet keywords and accent, mint strings, and
periwinkle function names. Everything is pastel, so it is soft on the eyes
while staying above 5.8:1.

**Moonlit Lagoon**: based on Ethan Schoonover's Solarized Dark. Solarized
uses one set of accent colours for both its dark and light versions, and its
body text is intentionally low-contrast. To keep that narrow, even look, the
text and all syntax colours were lifted together, just enough to reach 4.5:1
on the teal current line. It is still the dimmest dark theme: keep it for
long, relaxed sessions rather than bright rooms.

**Burnt Toast**: based on Pavel Pertsev's Gruvbox Dark: warm grey `#282828`,
tomato keywords, olive-green strings and a mustard accent. The keywords were
lightened so control flow stays visible on the current line.

**Fireside Slippers**: warm brown-black with caramel keywords, sage strings,
a teal number colour and dusty-pink function names as cool landmarks. It is muted by design; its
olive comments were lifted so they survive the brown line highlight.

**Moss & Mischief**: olive-black (`#1b1d15`) with moss-green keywords, gold
strings, terracotta numbers, sage-teal types (`#4f9f8a`), sky-blue function
names and a brass accent. The forest palette spreads across more of the hue
circle so no two tokens share a shade.

**Ember Latte**: smouldering dark brown (`#1c0f0b`) with coral-red keywords,
apricot strings and butter-yellow function names. The status bar is
burnt-orange. It is warm rather than fiery, which is why it no longer holds
the Inferno name.

**Dragon's Breath**: the true red theme, designed from scratch:

- **Base:** deep crimson (`#240607`). It is dark enough that body text
  reaches 16.3:1 but still reads as red, not black.
- **Chrome:** a blood-red status bar (`#c8161d`) with cream text (5.3:1),
  and maroon tabs and buttons.
- **Two-step heat scale:** keywords are red-orange (`#ff5c38`), types and the
  accent are flame orange (`#ff8c1a`), strings are molten yellow (`#ffd23f`)
  and function names are pistachio green. Hotter colours mark structure, and
  brighter yellows mark content. Numbers are a light peach (`#ffd0a0`), so
  they don't blur into the orange types.
- **Cursor:** yellow, so it can never be confused with the red background.
- **Error colour:** a pink-red (`#ff4d6d`) instead of a pure red, so errors
  stay distinct from the red keywords.

The trade-off is that red, orange and yellow are close together, so telling
tokens apart relies more on brightness than on hue. It is also the theme
most affected by red-green colour blindness, where the reds and oranges
merge.

**Firefly Dusk**: plum-charcoal (`#1e1824`) with hot-pink keywords, mint
strings, sky-blue function names and a coral accent. It is the dark
companion to Orange Panic and uses the same hue family.

### Light themes

**Clotted Cream**: warm cream paper (`#faf7f0`) with indigo keywords,
brick-red strings, teal types, olive function names and light-blue
comments (`#266896`) with berry numbers (`#8a3f5f`), so the green/teal
family no longer doubles as the comment colour. The tan (`#c4a882`) stays on
the status bar, while the interactive accent is a darker bronze
(`#7f613d`) so the caret in text fields is easy to see.

**Grandpa's Spreadsheet**: classic Visual Studio light: white background,
blue keywords, dark-red strings and green comments. The familiar light
cyan used for types and line numbers was deepened to teal (`#227189`), since
the original was only 3.6:1. The selection deliberately stays the classic
light blue (`#add6ff`) and selected text keeps its syntax colours, as in
Visual Studio. The tint is subtle (1.5:1 from the background), and the
weakest syntax colour on it, comments, is 3.4:1.

**Sandcastle Siesta**: based on Solarized Light. It uses the same accent
colours as Moonlit Lagoon, darkened so that every syntax colour reaches
4.5:1 on the current line. Solarized's beige selection was almost identical
to the background, so it uses a strong blue-green selection (`#366b73`) with
white selected text instead.

**Grandma's Kitchen**: based on Gruvbox Light: butter-yellow parchment
(`#fbf1c7`), oxblood keywords, olive strings, plum numbers and a brown
accent. Its accents were darkened so the warm line tint doesn't wash them
out.

**Unicorn Nap**: pale sky-blue (`#e8f4fd`) with orchid keywords, rust
strings, leaf-green function names and berry comments (`#8a3f6a`) that echo
the pink toolbar buttons. The pastel character comes from the background;
the inks are rich enough to stay readable on the blue current line.

**Bubblegum Breeze**: pink-white (`#fdf0f4`) with violet keywords, rose
strings, blue types, rust numbers and amber function names; comments are
the same sage green (`#3e6d4e`) as the toolbar buttons. Baby blue stays as a large-area fill (the
status bar), but every syntax colour was given more depth and the
interactive accent is a denim blue (`#406b92`). The selection is a clear
blue (`#3568a8`) with white selected text (5.7:1). Earlier versions had
2.3:1 comments and a nearly invisible text-field caret.

**Parrot Party**: mint-green paper (`#e8f7e6`) with **blue body text**
(`#0057e6`), burnt-orange keywords, emerald strings, magenta types and brown
numbers. It is
meant to be loud and playful, but its inks are now deep enough to read:
macros use aubergine (`#784678`) to separate them from the orange keywords.
The selection is a deep, saturated green (`#1d7044`) with white selected
text (6.1:1), echoing the theme's emerald strings.

**Orange Panic**: near-white cream with pink keywords, emerald strings, blue
function names and a tangerine accent. Its palette is kept exactly as
designed, so the golden type colour (`#e69f00`) is only 2.2:1, the accent is
2.6:1. Two colours did change:
- **Selection:** a tangerine (`#f59a5c`) to match the theme, with selected
  text in the theme's dark ink (`#231f20`, 7.5:1). The fill is only about
  2:1 from the cream background. That is visible, but below the 3:1 used
  elsewhere.
- **Editor caret:** deepened slightly (`#e36d2a`) so it reaches 3:1. Because
  the caret and the selection are both orange, the caret is hard to see
  when it sits at the edge of a selection.

It is the one built-in theme exempt from the syntax check and the 3:1
selection-fill rule.

---

## Contrast summary

"Text", "Comments" and "Accent" are measured against the editor background.
"Lowest syntax" is the weakest token colour, not counting *deprecated*, on
either the background or the current line. "Selection" is the selection
fill against the background or the current line, whichever is closer.
"Selected text" is the `selection_fg` colour on the selection fill.

| Theme | Kind | Text | Comments | Lowest syntax | Selection | Selected text | Accent | Meets 4.5:1? |
|---|---|---|---|---|---|---|---|---|
| Kraken's Nap | dark | 13.8 | 7.1 | 5.5 (error) | 3.1 | 4.9 | 7.9 | ✅ |
| Midnight Oil | dark | 11.2 | 5.6 | 4.6 (string regex) | 3.0 | 4.5 | 5.5 | ✅ |
| Octopus Ink | dark | 16.0 | 6.2 | 5.2 (error) | 3.0 | 4.8 | 7.5 | ✅ |
| Shrinking Violet | dark | 11.3 | 5.4 | 4.6 (comment) | 3.1 | 4.6 | 8.1 | ✅ |
| Moonlit Lagoon | dark | 5.2 | 5.6 | 4.5 (operator) | 3.0 | 4.9 | 5.3 | ✅ |
| Burnt Toast | dark | 10.7 | 5.3 | 4.7 (comment) | 3.0 | 4.8 | 8.7 | ✅ |
| Fireside Slippers | dark | 11.2 | 5.6 | 4.6 (error) | 3.0 | 4.8 | 5.7 | ✅ |
| Moss & Mischief | dark | 12.4 | 6.6 | 4.5 (error) | 3.0 | 4.9 | 7.5 | ✅ |
| Ember Latte | dark | 14.8 | 6.9 | 5.0 (string regex) | 3.0 | 5.7 | 7.2 | ✅ |
| Dragon's Breath | dark | 16.3 | 5.8 | 5.4 (comment) | 3.0 | 5.0 | 8.2 | ✅ |
| Firefly Dusk | dark | 16.4 | 6.7 | 5.8 (escape) | 3.0 | 5.0 | 7.6 | ✅ |
| Clotted Cream | light | 8.9 | 5.6 | 4.5 (error) | 3.1 | 5.4 | 5.3 | ✅ |
| Grandpa's Spreadsheet | light | 16.7 | 5.1 | 4.5 (comment) | 1.3 | syntax colours (≥ 3.4) | 5.2 | ✅ |
| Sandcastle Siesta | light | 5.4 | 5.0 | 4.5 (comment) | 5.0 | 6.0 | 5.1 | ✅ |
| Grandma's Kitchen | light | 10.2 | 5.8 | 4.8 (function) | 3.4 | 4.9 | 5.6 | ✅ |
| Unicorn Nap | light | 9.8 | 6.3 | 4.7 (operator) | 3.1 | 5.4 | 5.1 | ✅ |
| Bubblegum Breeze | light | 11.1 | 5.4 | 4.6 (error) | 4.6 | 5.7 | 5.1 | ✅ |
| Parrot Party | light | 5.4 | 5.9 | 4.6 (function) | 5.0 | 6.1 | 5.4 | ✅ |
| Orange Panic | light | 16.0 | 5.6 | 2.1 (type) | 2.0 | 7.5 | 2.6 | ❌ (by design) |

**Reading the table:**

- If you need the most legible themes, pick Kraken's Nap, Octopus Ink,
  Dragon's Breath or Firefly Dusk on dark backgrounds, and Unicorn Nap or
  Grandma's Kitchen on light ones.
- Every theme except Orange Panic meets 4.5:1 for all syntax colours, on
  both the background and the current line.
- Orange Panic is deliberately decorative. If you want to keep its look but
  fix the readability, copy it into `%APPDATA%\Atramentum\themes\` under a
  new name and darken the type, number and accent colours.

---

## Appendix: palette summary

These are the main colours of each built-in theme, generated from the theme
files in `crates/nr-theme/assets/themes/`. Those files are the source of
truth and hold about 70 colours each. Colours are `#rrggbb` hex values. A
dash under "Selected text" means selected text keeps its syntax colours.

### Editor and interface

| Theme | Background | Text | Current line | Line numbers | Selection | Selected text | Cursor | Accent | Status bar | Status text |
|---|---|---|---|---|---|---|---|---|---|---|
| Kraken's Nap | `#0e1c26` | `#d9e9e6` | `#142836` | `#7aa8b4` | `#507685` | `#ffffff` | `#7fe0d0` | `#35c4a8` | `#155a6e` | `#eef8f6` |
| Midnight Oil | `#1e1e1e` | `#d4d4d4` | `#2d2d2d` | `#949494` | `#5a7998` | `#ffffff` | `#aeafad` | `#409bd9` | `#007acc` | `#ffffff` |
| Octopus Ink | `#0d1117` | `#e6edf3` | `#161b22` | `#8b949e` | `#47698c` | `#e6edf3` | `#58a6ff` | `#58a6ff` | `#161b22` | `#8b949e` |
| Shrinking Violet | `#1e1e2e` | `#cdd6f4` | `#2a2b3c` | `#9399b2` | `#74748b` | `#ffffff` | `#cba6f7` | `#cba6f7` | `#181825` | `#cdd6f4` |
| Moonlit Lagoon | `#002b36` | `#8c9b9d` | `#073642` | `#899ca2` | `#56808d` | `#000000` | `#93a1a1` | `#bc9417` | `#073642` | `#93a1a1` |
| Burnt Toast | `#282828` | `#ebdbb2` | `#32302f` | `#a89984` | `#7e7875` | `#000000` | `#ebdbb2` | `#fabd2f` | `#3c3836` | `#d5c4a1` |
| Fireside Slippers | `#1e1b18` | `#d8d0c8` | `#2e2823` | `#9d8e78` | `#7d7063` | `#ffffff` | `#c4a882` | `#c4885a` | `#2e2823` | `#c4b8ae` |
| Moss & Mischief | `#1b1d15` | `#e3dcc6` | `#25281c` | `#9a9d84` | `#6b7456` | `#ffffff` | `#d8cf9e` | `#c9a85c` | `#41562c` | `#f0f2de` |
| Ember Latte | `#1c0f0b` | `#f2e2d2` | `#271611` | `#b0856a` | `#855d4b` | `#ffffff` | `#ffb36b` | `#ff7a33` | `#a03c16` | `#fff0e2` |
| Dragon's Breath | `#240607` | `#ffe9e0` | `#33090b` | `#bb6a63` | `#9b4f4a` | `#ffe9e0` | `#ffd23f` | `#ff8c1a` | `#c8161d` | `#fff4d6` |
| Firefly Dusk | `#1e1824` | `#fff8ee` | `#271f2e` | `#b3a8bc` | `#586e82` | `#fff8ee` | `#ff8c61` | `#ff8c61` | `#282030` | `#fff8ee` |
| Clotted Cream | `#faf7f0` | `#4a4540` | `#ebe4d6` | `#6e6555` | `#88816c` | `#000000` | `#4a4540` | `#7f613d` | `#c4a882` | `#3a352f` |
| Grandpa's Spreadsheet | `#ffffff` | `#1e1e1e` | `#f0f0f0` | `#23758e` | `#add6ff` | — | `#1e1e1e` | `#0070bc` | `#007acc` | `#ffffff` |
| Sandcastle Siesta | `#fdf6e3` | `#546870` | `#f0ead6` | `#5c6d70` | `#366b73` | `#ffffff` | `#586e75` | `#826600` | `#eee8d5` | `#4f626b` |
| Grandma's Kitchen | `#fbf1c7` | `#3c3836` | `#f2e5bc` | `#6e6359` | `#887857` | `#000000` | `#3c3836` | `#84560f` | `#ebdbb2` | `#3c3836` |
| Unicorn Nap | `#e8f4fd` | `#2c3e50` | `#d0e8f5` | `#4b6983` | `#708490` | `#000000` | `#377c40` | `#33733c` | `#b8d4e8` | `#2c3e50` |
| Bubblegum Breeze | `#fdf0f4` | `#3d3238` | `#f7e1e9` | `#78616c` | `#3568a8` | `#ffffff` | `#3d3238` | `#406b92` | `#a8cbe8` | `#2e3a44` |
| Parrot Party | `#e8f7e6` | `#0057e6` | `#d9efd3` | `#57704a` | `#1d7044` | `#ffffff` | `#0057e6` | `#985100` | `#0066e0` | `#ffffff` |
| Orange Panic | `#fffdf7` | `#231f20` | `#fff6e9` | `#6e655f` | `#f59a5c` | `#231f20` | `#e36d2a` | `#ff7a2f` | `#fff4e6` | `#231f20` |

### Syntax

| Theme | Keyword | String | Function | Type | Number | Comment |
|---|---|---|---|---|---|---|
| Kraken's Nap | `#4fd1a5` | `#e6c07b` | `#c4b5f4` | `#56b6de` | `#ef8f72` | `#7fb0a5` |
| Midnight Oil | `#c586c0` | `#ce9178` | `#dcdcaa` | `#4ec9b0` | `#f2a33a` | `#6ba36f` |
| Octopus Ink | `#ff7b72` | `#a5d6ff` | `#d2a8ff` | `#ffa657` | `#56d4dd` | `#8b949e` |
| Shrinking Violet | `#cba6f7` | `#a6e3a1` | `#89b4fa` | `#f38ba8` | `#fab387` | `#8f94a8` |
| Moonlit Lagoon | `#95a621` | `#44aca4` | `#5da3d6` | `#bf9821` | `#e879b1` | `#a595d6` |
| Burnt Toast | `#fc7160` | `#b8bb26` | `#8ec07c` | `#fabd2f` | `#d3869b` | `#a89984` |
| Fireside Slippers | `#c4885a` | `#a8c686` | `#f0b0c0` | `#b8a6e0` | `#7ec4cf` | `#8a987c` |
| Moss & Mischief | `#93bd68` | `#e5c07b` | `#8ecdf0` | `#4f9f8a` | `#e07a5f` | `#98a67e` |
| Ember Latte | `#ff5a5a` | `#ffa94d` | `#f7e394` | `#ff7b8f` | `#ffd93d` | `#c09575` |
| Dragon's Breath | `#ff5c38` | `#ffd23f` | `#b8d98a` | `#ff8c1a` | `#ffd0a0` | `#c47a70` |
| Firefly Dusk | `#f078b8` | `#4ad9a5` | `#56b4e9` | `#ffc857` | `#ff8c61` | `#a99db3` |
| Clotted Cream | `#4a4a9e` | `#9a4a3a` | `#706227` | `#286b6b` | `#8a3f5f` | `#266896` |
| Grandpa's Spreadsheet | `#0000ff` | `#a31515` | `#7a3e9d` | `#227189` | `#8a4500` | `#008000` |
| Sandcastle Siesta | `#5e6b00` | `#0d756a` | `#1f6aa5` | `#8a5a00` | `#ba2872` | `#7a5f8f` |
| Grandma's Kitchen | `#9d0006` | `#6a650c` | `#3b6d4e` | `#1f6a85` | `#a03a5a` | `#6f4f8f` |
| Unicorn Nap | `#8548a1` | `#9c4b3a` | `#316e39` | `#2a6b68` | `#7a5f12` | `#8a3f6a` |
| Bubblegum Breeze | `#5a3f8f` | `#86546a` | `#8c5a14` | `#1f5f8f` | `#a13f3f` | `#3e6d4e` |
| Parrot Party | `#a14e00` | `#227348` | `#0066cc` | `#9c1f8a` | `#7a5a00` | `#6a5a50` |
| Orange Panic | `#d94e8f` | `#1e9e6a` | `#2589bd` | `#e69f00` | `#ff7a2f` | `#6e655f` |

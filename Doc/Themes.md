# Atramentum Themes

## File location

Custom themes are TOML files placed in the `themes/` subdirectory of the config folder:

```
%APPDATA%\Atramentum\themes\my-theme.toml
```

On a typical Windows install this expands to:

```
C:\Users\<you>\AppData\Roaming\Atramentum\themes\my-theme.toml
```

Custom themes are loaded automatically from `%APPDATA%\Atramentum\themes\` at startup.

## Switching themes

The active theme is read from `%APPDATA%\Atramentum\settings.toml`:

```toml
[theme]
name = "My Theme Name"
```

The value must match the `name` field inside the theme file exactly (case-sensitive).

---

## Built-in themes

Atramentum ships 19 built-in themes (switch via View → Theme, or
Settings → Preferences):

- **Kraken's Nap** *(default)* — deep ocean blues and sea greens
- **Ember Latte** — smouldering browns with ember-orange and flame-yellow accents
- **Dragon's Breath** — true crimson red with flame-orange and molten-yellow accents
- **Moss & Mischief** — earthy moss greens, bark browns, sand and stone grey
- **Midnight Oil** — Visual Studio Code inspired dark theme
- **Clotted Cream** — warm cream light theme
- **Bubblegum Breeze** — soft pastel light theme with a light pink background,
  dark text and light blue / pastel green accents
- **Moonlit Lagoon** / **Sandcastle Siesta** — based on Ethan Schoonover's
  Solarized dark and light palettes
- **Grandpa's Spreadsheet** — light grey classic Visual Studio palette
- **Octopus Ink** — near-black blue-tinted dark theme, inspired by GitHub Dark
- **Shrinking Violet** — soft pastels on violet, based on Catppuccin Mocha
- **Unicorn Nap** — gentle pastel light theme
- **Fireside Slippers** — warm, cozy dark theme
- **Parrot Party** — vivid light theme: light green editor background, bright
  blue text, and orange / yellow / green accents
- **Burnt Toast** / **Grandma's Kitchen** — based on Pavel Pertsev's Gruvbox
  dark and light palettes (accents lightly adjusted for contrast)
- **Orange Panic** — warm cream light theme with bright tangerine, berry,
  mint and sky accents
- **Firefly Dusk** — dark companion to Orange Panic: plum-charcoal
  surfaces with coral peach, orchid, mint and sky accents

Themes were renamed after v0.4.2. If your settings name a theme by its old name
(for example *Deep Sea* or *Solarized Light*), Atramentum switches to the
renamed theme automatically and saves the new name.

Interface text in every built-in theme meets WCAG contrast guidelines
(≥ 4.5:1), and buttons/input fields use shades that stay distinguishable from
dialog backgrounds. Every theme except **Orange Panic** also keeps all
syntax colours at 4.5:1 or more, on both the background and the current-line
highlight. Orange Panic keeps its palette exactly as designed, so some of
its colours are as low as 2.2:1. Most themes draw selected text in a single
colour on a strong selection fill. Grandpa's Spreadsheet instead keeps the
classic light-blue selection with syntax colours. See [Themes-Design.md](Themes-Design.md) for the colour choices,
per-theme contrast figures and the limits of the theme system.

---

## File format

All color values are CSS-style hex strings: `#rrggbb` or `#rrggbbaa`.

```toml
name    = "My Theme"          # must be unique; this is how it's selected
author  = "Your Name"
version = "1.0"
is_dark = true                # affects UI chrome; set false for light themes

[ui]
# Window / panel chrome
background        = "#1e1e1e"   # main window background
foreground        = "#d4d4d4"   # primary text
panel_background  = "#252526"   # sidebar / panel background
panel_border      = "#3c3c3c"
separator         = "#3c3c3c"   # divider lines
accent            = "#007acc"   # active borders and highlights

# Status bar
status_bar_bg     = "#007acc"
status_bar_fg     = "#ffffff"
status_bar_border = "#007acc"

# Tabs
tab_active_bg     = "#1e1e1e"
tab_inactive_bg   = "#3c3c3c"
tab_active_fg     = "#ffffff"
tab_inactive_fg   = "#969696"
tab_border        = "#3c3c3c"

# Toolbar
toolbar_border    = "#3c3c3c"

# Buttons
button_bg         = "#4a4a4a"
button_fg         = "#cccccc"
button_hover_bg   = "#5a5a5a"

# Input fields (find bar, etc.)
input_bg          = "#3c3c3c"
input_fg          = "#cccccc"
input_border      = "#555555"

# Editor chrome (also see [editor] below)
selection_bg      = "#264f78"   # selection in text fields and lists
cursor            = "#aeafad"   # editor caret
whitespace        = "#3e3e3e"
indent_guide      = "#404040"
indent_guide_active = "#707070"
# The following keys are accepted for compatibility but are not currently used:
bookmark_bg       = "#ffcc00"
fold_indicator    = "#c5c5c5"

# Diagnostic colors
error_fg   = "#f44336"
warning_fg = "#ff9800"
info_fg    = "#2196f3"
success_fg = "#4caf50"

[editor]
# The text editing surface
background       = "#1e1e1e"
foreground       = "#d4d4d4"   # default text color (unstyled tokens fall back here)
gutter_bg        = "#1e1e1e"
gutter_fg        = "#6e7681"   # line numbers
current_line_bg  = "#2d2d2d"
selection_bg     = "#264f78"
selection_fg     = "#ffffff"   # optional: selected text color; leave out to keep syntax colors
match_bracket_bg = "#51504f"  # currently unused
highlight_word_bg = "#575757"   # currently unused

[syntax]
# Comments
comment     = "#6a9955"
comment_doc = "#6a9955"

# Keywords
keyword          = "#c586c0"
keyword_control  = "#c586c0"   # if / else / return / match / …
keyword_operator = "#c586c0"   # as / in / …

# Strings
string          = "#ce9178"
string_regex    = "#d16969"
string_template = "#ce9178"

# Numbers
number       = "#b5cea8"
number_float = "#b5cea8"

# Types
type         = "#4ec9b0"
type_builtin = "#4ec9b0"

# Functions
function        = "#dcdcaa"
function_method = "#dcdcaa"
function_macro  = "#4ec9b0"

# Variables
variable           = "#9cdcfe"
variable_parameter = "#9cdcfe"
variable_builtin   = "#9cdcfe"

# Other tokens
constant    = "#4fc1ff"
operator    = "#d4d4d4"
punctuation = "#d4d4d4"
namespace   = "#4ec9b0"
attribute   = "#dcdcaa"
tag         = "#569cd6"        # HTML / XML tags
property    = "#9cdcfe"
escape      = "#d7ba7d"        # escape sequences inside strings
error       = "#f44747"
deprecated  = "#4d4d4d"
```

---

## Tips

- Copy an existing built-in theme from `crates/nr-theme/assets/themes/` as a starting
  point and adjust colors from there.
- If you set `selection_fg`, you can use a strong `selection_bg`, because all
  selected text is drawn in that one color. Without it, keep `selection_bg`
  pale enough that every syntax color stays readable on it.
- `is_dark = true` is used by the UI to decide things like scrollbar contrast; set it to match
  your background lightness.
- The `name` field in the TOML is the display name and the selection key — changing it creates
  a new theme rather than replacing an existing one.
- Invalid hex strings are silently ignored and fall back to a default color, so a typo will
  produce unexpected colors rather than a parse error.

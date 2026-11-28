# NotepadRust Themes

## File location

Custom themes are TOML files placed in the `themes/` subdirectory of the config folder:

```
%APPDATA%\NotepadRust\themes\my-theme.toml
```

On a typical Windows install this expands to:

```
C:\Users\<you>\AppData\Roaming\NotepadRust\themes\my-theme.toml
```

Custom themes are loaded automatically from `%APPDATA%\NotepadRust\themes\` at startup.

## Switching themes

The active theme is read from `%APPDATA%\NotepadRust\settings.toml`:

```toml
[theme]
name = "My Theme Name"
```

The value must match the `name` field inside the theme file exactly (case-sensitive).

---

## Built-in themes

NotepadRust ships 18 built-in themes (switch via View → Theme, or
Settings → Preferences):

- **Deep Sea** *(default)* — deep ocean blues and sea greens
- **Inferno** — hot reds, ember oranges and flame yellows
- **Forest** — earthy moss greens, bark browns, sand and stone grey
- **Dark+** — Visual Studio Code inspired dark theme
- **Light+** — warm cream light theme
- **Pastel** — soft pastel light theme with a light pink background,
  dark text and light blue / pastel green accents
- **Solarized Dark** / **Solarized Light** — Ethan Schoonover's precision palettes
- **Light Classic** — light grey classic Visual Studio palette
- **GitHub Dark** — GitHub's near-black blue-tinted dark theme
- **Catppuccin Mocha** — soft pastel-on-mocha dark theme
- **Pastel Dreams** — gentle pastel light theme
- **Warm Modern** — warm, cozy dark theme
- **Colorful** — vivid light theme: light green editor background, bright
  blue text, and orange / yellow / green accents
- **Gruvbox Dark** / **Gruvbox Light** — Pavel Pertsev's warm retro palette
  (accents lightly adjusted for contrast)
- **Tangerine Cream 1** — warm cream light theme with tangerine, berry, mint
  and sky accents; text colors darkened for readability
- **Tangerine Cream 2** — the same palette with the original bright accent
  colors, unmodified

All built-in themes except **Tangerine Cream 2** meet WCAG contrast guidelines
(≥ 4.5:1 for text, ≥ 3:1 for decorative colors), and buttons/input fields use
shades that stay clearly distinguishable from dialog backgrounds. Tangerine
Cream 2 keeps its palette exactly as designed, so some accent colors fall
below 4.5:1 on its cream background (as low as 2.2:1).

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
selection_bg      = "#264f78"
cursor            = "#aeafad"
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

- Copy an existing built-in theme from `crates/nr-theme/src/builtin_themes.rs` as a starting
  point and adjust colors from there.
- `is_dark = true` is used by the UI to decide things like scrollbar contrast; set it to match
  your background lightness.
- The `name` field in the TOML is the display name and the selection key — changing it creates
  a new theme rather than replacing an existing one.
- Invalid hex strings are silently ignored and fall back to a default color, so a typo will
  produce unexpected colors rather than a parse error.

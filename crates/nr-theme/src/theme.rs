//! Theme data structures - defines the color scheme for editor and UI

use serde::{Deserialize, Serialize};

/// Complete theme definition including metadata, UI colors, and syntax colors
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Theme {
    /// Theme name (e.g., "Midnight Oil", "Bubblegum Breeze")
    pub name: String,
    /// Theme author
    pub author: String,
    /// Theme version
    pub version: String,
    /// Whether this is a dark theme (affects UI chrome)
    pub is_dark: bool,
    /// UI element colors
    #[serde(rename = "ui")]
    pub ui_colors: UIColors,
    /// Editor surface colors
    #[serde(rename = "editor")]
    pub editor_colors: EditorColors,
    /// Syntax highlighting token colors
    #[serde(rename = "syntax")]
    pub syntax_colors: SyntaxColors,
}

/// Colors for UI chrome (panels, tabs, buttons, etc.)
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UIColors {
    /// Main window background
    pub background: String,
    /// Primary text color
    pub foreground: String,
    /// Panel/sidebar background
    pub panel_background: String,
    /// Panel border color
    pub panel_border: String,
    /// Status bar background
    pub status_bar_bg: String,
    /// Status bar text
    pub status_bar_fg: String,
    /// Active tab background
    pub tab_active_bg: String,
    /// Inactive tab background
    pub tab_inactive_bg: String,
    /// Active tab text
    pub tab_active_fg: String,
    /// Inactive tab text
    pub tab_inactive_fg: String,
    /// Button background
    pub button_bg: String,
    /// Button text
    pub button_fg: String,
    /// Button hover background
    pub button_hover_bg: String,
    /// Input field background
    pub input_bg: String,
    /// Input field text
    pub input_fg: String,
    /// Input field border
    pub input_border: String,
    /// Selection background (UI elements)
    pub selection_bg: String,
    /// Cursor color
    pub cursor: String,
    /// Whitespace indicator color
    pub whitespace: String,
    /// Indent guide line color
    pub indent_guide: String,
    /// Active indent guide color
    pub indent_guide_active: String,
    /// Bookmark indicator color
    pub bookmark_bg: String,
    /// Fold indicator color
    pub fold_indicator: String,
    /// Error color
    pub error_fg: String,
    /// Warning color
    pub warning_fg: String,
    /// Info color
    pub info_fg: String,
    /// Success color
    pub success_fg: String,
    /// Separator / divider line color
    pub separator: String,
    /// Warm accent color for active borders and highlights
    pub accent: String,
    /// Tab bar bottom border
    pub tab_border: String,
    /// Toolbar bottom border
    pub toolbar_border: String,
    /// Status bar top border
    pub status_bar_border: String,
}

/// Colors for the editor text area
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EditorColors {
    /// Editor background
    pub background: String,
    /// Editor text color
    pub foreground: String,
    /// Gutter background
    pub gutter_bg: String,
    /// Gutter text (line numbers)
    pub gutter_fg: String,
    /// Current line highlight background
    pub current_line_bg: String,
    /// Text selection background
    pub selection_bg: String,
    /// Text color inside the selection. Empty keeps the syntax colors.
    pub selection_fg: String,
    /// Matched bracket highlight
    pub match_bracket_bg: String,
    /// Current word highlight (same word occurrences)
    pub highlight_word_bg: String,
}

/// Colors for syntax highlighting tokens
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SyntaxColors {
    pub comment: String,
    pub comment_doc: String,
    pub keyword: String,
    pub keyword_control: String,
    pub keyword_operator: String,
    pub string: String,
    pub string_regex: String,
    pub string_template: String,
    pub number: String,
    pub number_float: String,
    pub r#type: String,
    pub type_builtin: String,
    pub function: String,
    pub function_method: String,
    pub function_macro: String,
    pub variable: String,
    pub variable_parameter: String,
    pub variable_builtin: String,
    pub constant: String,
    pub operator: String,
    pub punctuation: String,
    pub namespace: String,
    pub attribute: String,
    pub tag: String,
    pub property: String,
    pub escape: String,
    pub error: String,
    pub deprecated: String,
}

impl Theme {
    /// Get the editor background color as egui would use it
    pub fn editor_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.editor_colors.background).unwrap_or(ecolor::Color32::from_gray(30))
    }

    /// Get the editor text color
    pub fn editor_fg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.editor_colors.foreground).unwrap_or(ecolor::Color32::from_gray(220))
    }

    /// Get a syntax color by token type
    pub fn syntax_color(&self, token_type: &str) -> ecolor::Color32 {
        let hex = match token_type {
            "comment" => &self.syntax_colors.comment,
            "comment.doc" => &self.syntax_colors.comment_doc,
            "keyword" => &self.syntax_colors.keyword,
            "keyword.control" => &self.syntax_colors.keyword_control,
            "keyword.operator" => &self.syntax_colors.keyword_operator,
            "string" => &self.syntax_colors.string,
            "string.regex" => &self.syntax_colors.string_regex,
            "string.template" => &self.syntax_colors.string_template,
            "number" => &self.syntax_colors.number,
            "number.float" => &self.syntax_colors.number_float,
            "type" => &self.syntax_colors.r#type,
            "type.builtin" => &self.syntax_colors.type_builtin,
            "function" => &self.syntax_colors.function,
            "function.method" => &self.syntax_colors.function_method,
            "function.macro" => &self.syntax_colors.function_macro,
            "variable" => &self.syntax_colors.variable,
            "variable.parameter" => &self.syntax_colors.variable_parameter,
            "variable.builtin" => &self.syntax_colors.variable_builtin,
            "constant" => &self.syntax_colors.constant,
            "operator" => &self.syntax_colors.operator,
            "punctuation" => &self.syntax_colors.punctuation,
            "namespace" => &self.syntax_colors.namespace,
            "attribute" => &self.syntax_colors.attribute,
            "tag" => &self.syntax_colors.tag,
            "property" => &self.syntax_colors.property,
            "escape" => &self.syntax_colors.escape,
            "error" => &self.syntax_colors.error,
            "deprecated" => &self.syntax_colors.deprecated,
            _ => &self.editor_colors.foreground,
        };
        hex_to_color32(hex).unwrap_or(self.editor_fg_color())
    }

    /// Get UI background color
    pub fn ui_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.background).unwrap_or(ecolor::Color32::from_gray(40))
    }

    /// Get the editor selection background color
    pub fn selection_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.editor_colors.selection_bg)
            .unwrap_or(ecolor::Color32::from_rgb(0x26, 0x4f, 0x78))
    }

    /// Get the color for selected editor text, if the theme sets one.
    /// `None` means selected text keeps its syntax colors.
    pub fn selection_fg_color(&self) -> Option<ecolor::Color32> {
        hex_to_color32(&self.editor_colors.selection_fg)
    }

    /// Get the selection background for UI widgets (text fields, lists).
    /// Falls back to the editor selection color.
    pub fn ui_selection_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.selection_bg).unwrap_or(self.selection_bg_color())
    }

    /// Get the editor caret color. Falls back to the editor text color.
    pub fn cursor_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.cursor).unwrap_or(self.editor_fg_color())
    }

    /// Get separator/divider line color
    pub fn separator_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.separator).unwrap_or(self.ui_bg_color())
    }

    /// Get accent color for borders and highlights
    pub fn accent_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.accent)
            .unwrap_or(ecolor::Color32::from_rgb(0xc4, 0xa8, 0x82))
    }

    /// Get tab border color
    pub fn tab_border_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.tab_border).unwrap_or(self.separator_color())
    }

    /// Get toolbar border color
    pub fn toolbar_border_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.toolbar_border).unwrap_or(self.separator_color())
    }

    /// Get status bar border color
    pub fn status_bar_border_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.status_bar_border).unwrap_or(self.separator_color())
    }

    /// Get status bar background color
    pub fn status_bar_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.status_bar_bg).unwrap_or(self.ui_bg_color())
    }

    /// Get status bar text color
    pub fn status_bar_fg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.status_bar_fg).unwrap_or(self.editor_fg_color())
    }

    /// Get panel/sidebar background color
    pub fn panel_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.panel_background).unwrap_or(self.ui_bg_color())
    }

    /// Get button hover background color
    pub fn button_hover_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.button_hover_bg).unwrap_or(self.ui_bg_color())
    }

    /// Get button background color
    pub fn button_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.button_bg).unwrap_or(self.ui_bg_color())
    }

    /// Get input field background color
    pub fn input_bg_color(&self) -> ecolor::Color32 {
        hex_to_color32(&self.ui_colors.input_bg).unwrap_or(self.editor_bg_color())
    }
}

/// Convert hex color string to Color32.
/// Supports `#RGB`, `#RRGGBB` and `#RRGGBBAA` (straight alpha).
/// Parse a hex color string into a `Color32`, memoized per thread so UI
/// panels calling the theme accessors every frame do not re-parse the same
/// strings. Invalid inputs are cached as `None` too.
pub(crate) fn hex_to_color32(hex: &str) -> Option<ecolor::Color32> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<String, Option<ecolor::Color32>>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    if let Some(cached) = CACHE.with(|c| c.borrow().get(hex).copied()) {
        return cached;
    }
    let parsed = parse_hex_color32(hex);
    CACHE.with(|c| c.borrow_mut().insert(hex.to_string(), parsed));
    parsed
}

fn parse_hex_color32(hex: &str) -> Option<ecolor::Color32> {
    let hex = hex.trim_start_matches('#');

    if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
        let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
        let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
        // Each nibble expands: 0xF -> 0xFF
        Some(ecolor::Color32::from_rgb(r * 17, g * 17, b * 17))
    } else if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(ecolor::Color32::from_rgb(r, g, b))
    } else if hex.len() == 8 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
        // Hex alpha is straight (unmultiplied) alpha
        Some(ecolor::Color32::from_rgba_unmultiplied(r, g, b, a))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_to_color32_parses_and_caches_consistently() {
        let expected = hex_to_color32("#1e1e1e");
        // Second call hits the thread-local cache and must agree.
        assert_eq!(hex_to_color32("#1e1e1e"), expected);
        assert_eq!(expected, Some(ecolor::Color32::from_rgb(0x1e, 0x1e, 0x1e)));
        // Distinct inputs do not collide; invalid input stays None.
        assert_ne!(hex_to_color32("#ffffff"), expected);
        assert_eq!(hex_to_color32("not-a-color"), None);
        assert_eq!(hex_to_color32("not-a-color"), None);
    }
}

//! CSS formatter (rule-based).
//!
//! CSS is simple enough to format without a parser: rules look like
//! `selector { name: value; }` and nest only through at-rules such as
//! `@media`. This formatter:
//!
//! * puts every declaration and every `{` / `}` on its own line,
//! * normalizes `: ` after property names and `, ` after commas,
//! * indents by brace depth using the document's indent settings,
//! * copies strings, `url(...)`-style parenthesized values and comments
//!   verbatim (semicolons inside them never split a line),
//! * collapses runs of blank lines to one.
//!
//! It never fails: unbalanced braces simply saturate the depth at zero.

use crate::{FormatError, FormatSettings, Formatter};

/// Formats CSS stylesheets.
pub struct CssFormatter;

impl Formatter for CssFormatter {
    fn name(&self) -> &'static str {
        "CSS"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["css"]
    }

    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError> {
        Ok(format_css(text, settings))
    }
}

/// At-rules whose blocks contain nested rules instead of declarations.
/// Inside them, `:` belongs to selectors (`a:hover`) and must not get a
/// trailing space.
const RULE_LIST_AT: &[&str] = &[
    "@media",
    "@supports",
    "@layer",
    "@keyframes",
    "@-moz-document",
    "@document",
    "@font-feature-values",
];

fn format_css(text: &str, settings: &FormatSettings) -> String {
    let unit = if settings.use_tabs {
        "\t".to_string()
    } else {
        " ".repeat(settings.indent_size.max(1).min(8))
    };
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();

    let mut out = String::with_capacity(text.len());
    let mut line = String::new();
    let mut depth: i32 = 0;
    // Stack of block contexts; `true` = declaration block, `false` = a block
    // containing nested rules (selector context).
    let mut contexts: Vec<bool> = Vec::new();
    let mut paren: i32 = 0;
    // Set right after a comment is copied: the next content needs a space,
    // and a following newline ends the line.
    let mut after_comment = false;
    let mut i = 0;

    macro_rules! flush {
        () => {
            if !line.trim().is_empty() {
                for _ in 0..depth.max(0) {
                    out.push_str(&unit);
                }
                out.push_str(line.trim_end());
                out.push('\n');
                line.clear();
            }
        };
    }
    macro_rules! trim_line_end {
        () => {
            while line.ends_with(' ') {
                line.pop();
            }
        };
    }

    while i < n {
        let c = chars[i];

        // Comments are copied verbatim.
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            while i < n && !(chars[i] == '*' && i + 1 < n && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(n);
            let comment: String = chars[start..i].iter().collect();
            if !line.is_empty() && !line.ends_with(' ') {
                line.push(' ');
            }
            line.push_str(&comment);
            after_comment = true;
            if comment.contains('\n') {
                flush!();
                after_comment = false;
            }
            continue;
        }

        // Strings are copied verbatim (so `;`/`:`/`{` inside them are inert).
        if c == '"' || c == '\'' {
            let start = i;
            i += 1;
            while i < n {
                match chars[i] {
                    '\\' => i += 2,
                    ch if ch == c => {
                        i += 1;
                        break;
                    }
                    '\n' => break, // unterminated literal
                    _ => i += 1,
                }
            }
            line.push_str(&chars[start..i.min(n)].iter().collect::<String>());
            continue;
        }

        let comment_ended = after_comment;
        if after_comment && !line.is_empty() && !line.ends_with(' ') {
            line.push(' ');
        }
        after_comment = false;

        match c {
            ' ' | '\t' | '\r' => {
                i += 1;
                if !line.is_empty() && !line.ends_with(' ') {
                    line.push(' '); // collapse whitespace runs to one space
                }
            }
            '\n' => {
                if comment_ended {
                    // A comment terminates the logical line.
                    flush!();
                }
                let mut j = i;
                while j < n && chars[j] == '\n' {
                    j += 1;
                }
                if j - i >= 2 {
                    // Blank line(s) in the source: keep exactly one.
                    flush!();
                    if !out.is_empty() && !out.ends_with("\n\n") {
                        out.push('\n');
                    }
                }
                i = j;
            }
            '(' => {
                paren += 1;
                // Function calls attach (`url(`); media-query operator
                // keywords keep the space (`and (`, `not (`).
                if line.ends_with(' ') {
                    let trimmed = line.trim_end();
                    let word_start = trimmed.rfind(' ').map(|p| p + 1).unwrap_or(0);
                    let last_word = &trimmed[word_start..];
                    if !matches!(last_word, "and" | "or" | "not" | "only") {
                        trim_line_end!();
                    }
                }
                line.push('(');
                i += 1;
            }
            ')' => {
                paren = (paren - 1).max(0);
                trim_line_end!();
                line.push(')');
                i += 1;
            }
            '{' if paren == 0 => {
                trim_line_end!();
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push('{');
                let selector = line.trim().to_lowercase();
                let is_rule_list = RULE_LIST_AT.iter().any(|at| selector.starts_with(at));
                contexts.push(!is_rule_list);
                flush!();
                depth += 1;
                i += 1;
            }
            '}' if paren == 0 => {
                flush!();
                depth = (depth - 1).max(0);
                contexts.pop();
                line.push('}');
                flush!();
                i += 1;
            }
            ';' if paren == 0 => {
                trim_line_end!();
                line.push(';');
                flush!();
                i += 1;
            }
            ':' if paren == 0 => {
                // Property colon inside a declaration block gets a space
                // after it; selector pseudo-classes (`a:hover`) stay tight.
                let in_declaration = contexts.last().copied().unwrap_or(false);
                trim_line_end!();
                line.push(':');
                if in_declaration && !line[..line.len() - 1].contains(':') {
                    line.push(' ');
                }
                i += 1;
            }
            ',' => {
                if paren == 0 {
                    trim_line_end!();
                    line.push(',');
                    line.push(' ');
                } else {
                    // Inside parens (e.g. data URIs) copy verbatim — adding a
                    // space could break an unquoted `url(...)` value.
                    line.push(',');
                }
                i += 1;
            }
            _ => {
                line.push(c);
                i += 1;
            }
        }
    }

    flush!();
    // `flush!` terminates every line; keep the file's original
    // trailing-newline state.
    if !text.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> FormatSettings {
        FormatSettings {
            indent_size: 4,
            use_tabs: false,
        }
    }

    #[test]
    fn expands_minified_rule() {
        let input = "a{color:red;margin:0}\n";
        // The formatter never invents a trailing `;` — content is verbatim.
        let expected = "a {\n    color: red;\n    margin: 0\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn normalizes_selector_and_value_spacing() {
        let input = "h1,h2 ,h3{font-family:Arial,sans-serif;}\n";
        let expected = "h1, h2, h3 {\n    font-family: Arial, sans-serif;\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn nests_media_queries() {
        let input = "@media screen and (min-width:600px){body{display:none;}}\n";
        // The colon inside `(min-width:600px)` is in parens: untouched.
        let expected =
            "@media screen and (min-width:600px) {\n    body {\n        display: none;\n    }\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn pseudo_class_colons_stay_tight() {
        let input = "a:hover{color:blue;}\n";
        let expected = "a:hover {\n    color: blue;\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn semicolons_in_strings_and_parens_do_not_split() {
        let input = "a{content:\";}\";background:url(data:image/png;base64,AA==);}\n";
        let expected =
            "a {\n    content: \";}\";\n    background: url(data:image/png;base64,AA==);\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn comments_preserved() {
        let input = "/* header */\na{/* inline */color:red;}\n";
        let expected = "/* header */\na {\n    /* inline */ color: red;\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn blank_lines_collapsed_to_one() {
        let input = "a{color:red;}\n\n\n\nb{color:blue;}\n";
        let expected = "a {\n    color: red;\n}\n\nb {\n    color: blue;\n}\n";
        assert_eq!(CssFormatter.format(input, &settings()).unwrap(), expected);
    }

    #[test]
    fn respects_tab_indentation() {
        let settings = FormatSettings {
            indent_size: 4,
            use_tabs: true,
        };
        let out = CssFormatter.format("a{color:red;}\n", &settings).unwrap();
        assert_eq!(out, "a {\n\tcolor: red;\n}\n");
    }

    #[test]
    fn idempotent() {
        let input =
            "@media print {\n    a {\n        color: black;\n    }\n}\n\nb {\n    margin: 0;\n}\n";
        let first = CssFormatter.format(input, &settings()).unwrap();
        let second = CssFormatter.format(&first, &settings()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first, input);
    }

    #[test]
    fn unbalanced_braces_do_not_fail() {
        assert!(CssFormatter.format("}a{color:red", &settings()).is_ok());
    }

    #[test]
    fn missing_trailing_newline_preserved() {
        assert_eq!(
            CssFormatter.format("a{color:red}", &settings()).unwrap(),
            "a {\n    color: red\n}"
        );
    }
}

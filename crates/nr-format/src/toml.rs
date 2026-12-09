//! TOML formatter backed by the `taplo` crate (a full TOML parser/formatter,
//! also used by the Taplo CLI and LSP server).

use crate::{FormatError, FormatSettings, Formatter};

/// Formats TOML documents: canonical spacing around `=`, indentation of
/// entries, blank-line collapsing, etc. Parse errors are reported instead of
/// producing a broken rewrite.
pub struct TomlFormatter;

impl Formatter for TomlFormatter {
    fn name(&self) -> &'static str {
        "TOML"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["toml"]
    }

    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError> {
        // taplo's formatter is lenient with invalid input; surface real parse
        // errors like the other formatters do.
        let parsed = taplo::parser::parse(text);
        if let Some(err) = parsed.errors.first() {
            return Err(FormatError::ParseError(err.message.clone()));
        }

        let options = taplo::formatter::Options {
            indent_string: if settings.use_tabs {
                "\t".to_string()
            } else {
                " ".repeat(settings.indent_size.max(1).min(8))
            },
            trailing_newline: text.ends_with('\n'),
            ..Default::default()
        };
        Ok(taplo::formatter::format(text, options))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> FormatSettings {
        FormatSettings {
            indent_size: 2,
            use_tabs: false,
        }
    }

    #[test]
    fn normalizes_spacing_around_equals() {
        let input = "[package]\nname=\"x\"\nversion  =  \"0.1.0\"\n";
        let out = TomlFormatter.format(input, &settings()).unwrap();
        assert_eq!(out, "[package]\nname = \"x\"\nversion = \"0.1.0\"\n");
    }

    #[test]
    fn collapses_blank_lines_and_keeps_comments() {
        let input = "# top\na=1\n\n\n\nb=2\n";
        let out = TomlFormatter.format(input, &settings()).unwrap();
        assert_eq!(out, "# top\na = 1\n\n\nb = 2\n"); // taplo allows 2 blank lines by default
    }

    #[test]
    fn invalid_toml_returns_error() {
        assert!(TomlFormatter
            .format("[unclosed\nkey = ", &settings())
            .is_err());
    }

    #[test]
    fn idempotent() {
        let input = "[package]\nname = \"x\"\n\n[dependencies]\nserde = \"1\"\n";
        let first = TomlFormatter.format(input, &settings()).unwrap();
        let second = TomlFormatter.format(&first, &settings()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first, input);
    }

    #[test]
    fn missing_trailing_newline_preserved() {
        let out = TomlFormatter.format("a=1", &settings()).unwrap();
        assert_eq!(out, "a = 1");
    }
}

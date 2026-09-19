//! JSON formatter using serde_json for parse-then-pretty-print.

use crate::{FormatError, FormatSettings, Formatter};
use serde::Serialize as _;

/// Formats JSON by parsing to a value and re-serializing with pretty-print.
///
/// Preserves numbers, strings, booleans, null, arrays and objects faithfully.
/// Returns [`FormatError::ParseError`] when the input is not valid JSON.
pub struct JsonFormatter;

impl Formatter for JsonFormatter {
    fn name(&self) -> &'static str {
        "JSON"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["json"]
    }

    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| FormatError::ParseError(e.to_string()))?;

        let indent_bytes: Vec<u8> = if settings.use_tabs {
            vec![b'\t']
        } else {
            vec![b' '; settings.indent_size.max(1).min(8)]
        };

        let mut out = Vec::new();
        {
            let fmt = serde_json::ser::PrettyFormatter::with_indent(&indent_bytes);
            let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
            value
                .serialize(&mut ser)
                .map_err(|e| FormatError::ParseError(e.to_string()))?;
        }

        String::from_utf8(out)
            .map_err(|_| FormatError::ParseError("formatter produced non-UTF-8 output".into()))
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
    fn formats_simple_object_preserving_key_order() {
        let input = r#"{"b":2,"a":1}"#;
        let out = JsonFormatter.format(input, &settings()).unwrap();
        assert!(out.contains("\"b\": 2"));
        assert!(out.contains("\"a\": 1"));
        // Order must be preserved; a sorted formatter would emit "a" first.
        let b_pos = out.find("\"b\"").unwrap();
        let a_pos = out.find("\"a\"").unwrap();
        assert!(b_pos < a_pos, "object keys must keep their original order");
    }

    #[test]
    fn roundtrip_array() {
        let input = "[1,2,3]";
        let out = JsonFormatter.format(input, &settings()).unwrap();
        // Re-parsing the formatted output must yield the same value.
        let v1: serde_json::Value = serde_json::from_str(input).unwrap();
        let v2: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn invalid_json_returns_error() {
        assert!(JsonFormatter.format("{bad}", &settings()).is_err());
    }
}

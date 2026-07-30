# Adding a Document Formatter

This guide explains how to add a built-in formatter for a new language so it
ships with the editor.  All formatter code lives in the `nr-format` crate
(`crates/nr-format/`).

---

## How it works

When the user presses **Alt+Shift+F** (or Edit → Format Document) the editor:

1. Reads the active document's `language_id` (a lower-case string derived from
   the file extension, e.g. `"json"`, `"rust"`, `"css"`).
2. Looks up a matching `Formatter` in the `FormatRegistry`.
3. Calls `Formatter::format()` with the document text and the document's indent
   settings.
4. Replaces the document content with the returned string as a single undoable
   transaction.

If no formatter is registered for that language the status bar shows
*No formatter for language "…"* and nothing is changed.

---

## The `Formatter` trait

```rust
pub trait Formatter: Send + Sync {
    /// Human-readable name shown in status messages, e.g. `"CSS"`.
    fn name(&self) -> &'static str;

    /// Language IDs this formatter handles, e.g. `&["css"]` or `&["xml", "html"]`.
    fn language_ids(&self) -> &'static [&'static str];

    /// Reformat `text` and return the result.
    ///
    /// Return `Err(FormatError::ParseError(_))` if the input cannot be parsed.
    /// The error message is shown in the status bar.
    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError>;
}
```

`FormatSettings` carries per-document indentation preferences:

| Field | Type | Meaning |
|---|---|---|
| `indent_size` | `usize` | Spaces per indent level (1–8). Ignored when `use_tabs` is `true`. |
| `use_tabs` | `bool` | Indent with `\t` instead of spaces. |

These values come from the document's own tab settings so the formatter
automatically respects whatever the user has configured for that file.

---

## Step-by-step: adding a CSS formatter

### 1. Create the module file

Add `crates/nr-format/src/css.rs`:

```rust
use crate::{FormatError, FormatSettings, Formatter};

pub struct CssFormatter;

impl Formatter for CssFormatter {
    fn name(&self) -> &'static str {
        "CSS"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["css"]
    }

    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError> {
        let indent = if settings.use_tabs {
            "\t".to_string()
        } else {
            " ".repeat(settings.indent_size)
        };

        // --- your formatting logic here ---
        let formatted = reformat_css(text, &indent)
            .map_err(|e| FormatError::ParseError(e.to_string()))?;

        Ok(formatted)
    }
}
```

### 2. Declare the module in `lib.rs`

```rust
// crates/nr-format/src/lib.rs
pub mod json;
pub mod xml;
pub mod css;   // ← add this line
```

### 3. Register it in `FormatRegistry::with_builtins`

```rust
pub fn with_builtins() -> Self {
    let mut reg = Self::new();
    reg.register(Box::new(json::JsonFormatter));
    reg.register(Box::new(xml::XmlFormatter));
    reg.register(Box::new(css::CssFormatter));   // ← add this line
    reg
}
```

That's all.  The registry is initialised once when the application starts.
No changes are needed in the main `notepad-rust` crate.

---

## Language IDs

A language ID is the lower-case file extension as mapped in
`nr-core/src/document.rs` (`Document::from_text`).  The most common ones:

| Extension(s) | Language ID |
|---|---|
| `.rs` | `rust` |
| `.py` | `python` |
| `.js` | `javascript` |
| `.ts` | `typescript` |
| `.css` | `css` |
| `.html` / `.htm` | `html` |
| `.xml` | `xml` |
| `.json` | `json` |
| `.toml` | `toml` |
| `.yaml` / `.yml` | `yaml` |
| `.md` | `markdown` |
| `.go` | `go` |
| `.java` | `java` |
| `.cs` | `c_sharp` |
| `.cpp` / `.cc` | `cpp` |
| `.c` | `c` |
| `.php` | `php` |

One formatter can claim multiple IDs:

```rust
fn language_ids(&self) -> &'static [&'static str] {
    &["yaml", "yml"]
}
```

---

## Adding a crate dependency

If your formatter needs an external parsing library, add it to
`crates/nr-format/Cargo.toml`:

```toml
[dependencies]
serde_json = "1"         # already present
my-css-parser = "0.5"   # new dependency
```

Keep dependencies minimal and `no_std`-compatible where possible so the
formatter crate stays lightweight.

---

## Error handling

Return `Err(FormatError::ParseError(message))` when the input cannot be parsed.
The message is shown verbatim in the editor status bar, so keep it short and
user-readable:

```rust
// good
Err(FormatError::ParseError("line 4: unclosed block".into()))

// avoid
Err(FormatError::ParseError(format!("{:?}", internal_error_with_backtrace)))
```

If the input is already correctly formatted, return the original text unchanged.
The editor detects this (`formatted == text`) and shows *Already formatted*
instead of pushing a needless undo entry.

---

## Precedence

`FormatRegistry::register()` inserts at the front of the list, so the last
formatter registered for a given language ID wins.  Built-ins are registered
first, which means any formatter added after `with_builtins()` automatically
overrides the built-in for the same language:

```rust
// Override the built-in JSON formatter with a custom one:
app.format_registry.register(Box::new(MyJsonFormatter));
```

---

## Tests

Add unit tests in the same module file.  At minimum cover:

| Test | What to check |
|---|---|
| **Valid input** | Formatted output is parseable / round-trips correctly. |
| **Indentation** | Output uses the correct indent unit from `FormatSettings`. |
| **Invalid input** | `format()` returns `Err`, not a panic. |
| **Idempotency** | Formatting already-formatted text returns the same string. |

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::FormatSettings;

    fn settings() -> FormatSettings {
        FormatSettings { indent_size: 2, use_tabs: false }
    }

    #[test]
    fn invalid_input_returns_error() {
        assert!(CssFormatter.format("{{bad", &settings()).is_err());
    }

    #[test]
    fn idempotent() {
        let input = "a {\n  color: red;\n}";
        let first  = CssFormatter.format(input, &settings()).unwrap();
        let second = CssFormatter.format(&first, &settings()).unwrap();
        assert_eq!(first, second);
    }
}
```

Run the tests with:

```sh
cargo test -p nr-format
```

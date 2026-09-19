//! Pluggable document formatting for NotepadRust.
//!
//! # Adding a new formatter
//!
//! 1. Create a struct that implements [`Formatter`].
//! 2. Declare which language IDs it handles in [`Formatter::language_ids`].
//! 3. Register it with [`FormatRegistry::register`].
//!
//! Built-in formatters are registered via [`FormatRegistry::with_builtins`].

pub mod css;
pub mod go;
pub mod json;
pub mod toml;
pub mod xml;

use thiserror::Error;

/// Settings passed to every formatter.
#[derive(Debug, Clone)]
pub struct FormatSettings {
    /// Number of spaces per indent level (ignored when `use_tabs` is true).
    pub indent_size: usize,
    /// Use a tab character instead of spaces for indentation.
    pub use_tabs: bool,
}

impl Default for FormatSettings {
    fn default() -> Self {
        Self {
            indent_size: 4,
            use_tabs: false,
        }
    }
}

/// Errors returned by formatters.
#[derive(Debug, Error)]
pub enum FormatError {
    #[error("parse error: {0}")]
    ParseError(String),
}

/// A document formatter.
///
/// Implement this trait to add support for a new language.  Implementations
/// must be `Send + Sync` so they can be stored in a shared registry.
pub trait Formatter: Send + Sync {
    /// Human-readable name shown in status messages (e.g. `"JSON"`).
    fn name(&self) -> &'static str;

    /// Language IDs this formatter handles (e.g. `&["xml", "html"]`).
    ///
    /// Language IDs are lower-case strings derived from file extensions, as set
    /// on `Document::language_id`.
    fn language_ids(&self) -> &'static [&'static str];

    /// Format `text` and return the reformatted string.
    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError>;
}

/// Registry of all available formatters.
///
/// Look up a formatter by language ID with [`FormatRegistry::get_for_language`].
/// Register additional formatters with [`FormatRegistry::register`].
pub struct FormatRegistry {
    formatters: Vec<Box<dyn Formatter>>,
}

impl FormatRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            formatters: Vec::new(),
        }
    }

    /// Create a registry pre-loaded with all built-in formatters.
    pub fn with_builtins() -> Self {
        let mut reg = Self::new();
        reg.register(Box::new(json::JsonFormatter));
        reg.register(Box::new(xml::XmlFormatter));
        reg.register(Box::new(toml::TomlFormatter));
        reg.register(Box::new(css::CssFormatter));
        reg.register(Box::new(go::GoFormatter));
        reg
    }

    /// Add a formatter to the registry.
    ///
    /// If a formatter for one of the same language IDs already exists the new
    /// one takes precedence (it is searched first).
    pub fn register(&mut self, formatter: Box<dyn Formatter>) {
        self.formatters.insert(0, formatter);
    }

    /// Return the first formatter that handles `language_id`, or `None`.
    pub fn get_for_language(&self, language_id: &str) -> Option<&dyn Formatter> {
        self.formatters
            .iter()
            .find(|f| f.language_ids().contains(&language_id))
            .map(|f| f.as_ref())
    }

    /// Iterator over all registered formatters.
    pub fn formatters(&self) -> impl Iterator<Item = &dyn Formatter> {
        self.formatters.iter().map(|f| f.as_ref())
    }
}

impl Default for FormatRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

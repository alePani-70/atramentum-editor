//! Syntax highlighter - provides coloring for code tokens
//!
//! This is a regex-based highlighter that provides immediate syntax coloring
//! without requiring Tree-sitter grammars to be compiled. It serves as the
//! initial highlighting system with Tree-sitter integration planned for
//! more accurate parsing.

use eframe::egui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Font family registered by `install_fonts` for comment text. It points at
/// Consolas Italic when Windows provides `consolai.ttf`, so comments are
/// truly italic instead of egui's synthetic shear (which aliases badly).
pub const COMMENT_FONT_FAMILY: &str = "comment";

/// Token types emitted by the tokenizer (used to precompute theme colors).
const TOKEN_TYPES: [&str; 9] = [
    "text",
    "keyword",
    "comment",
    "operator",
    "string",
    "number",
    "type",
    "function",
    "punctuation",
];

/// Maximum number of cached tokenized lines per language before that
/// language's cache is cleared.
const TOKEN_CACHE_LIMIT: usize = 20_000;

/// A syntax highlighter that colors text tokens based on language.
///
/// Theme colors are precomputed once at construction (instead of parsing hex
/// strings per token per frame), and tokenized lines are cached by content so
/// unchanged lines are not re-tokenized every frame.
pub struct SyntaxHighlighter {
    colors: HashMap<&'static str, egui::Color32>,
    default_color: egui::Color32,
    /// language -> (line text -> tokens). Nested so lookups borrow `&str`
    /// keys without allocating.
    cache: RefCell<HashMap<String, HashMap<String, Rc<Vec<Token>>>>>,
}

/// A colored token segment
#[derive(Debug)]
struct Token {
    text: String,
    token_type: &'static str,
}

impl SyntaxHighlighter {
    /// Create a new highlighter, precomputing the token colors from the theme.
    pub fn from_theme(theme: &nr_theme::Theme) -> Self {
        let mut colors = HashMap::with_capacity(TOKEN_TYPES.len());
        for tt in TOKEN_TYPES {
            colors.insert(tt, theme.syntax_color(tt));
        }
        Self {
            colors,
            default_color: theme.editor_fg_color(),
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn color_for(&self, token_type: &str) -> egui::Color32 {
        self.colors
            .get(token_type)
            .copied()
            .unwrap_or(self.default_color)
    }

    /// Tokenize (with caching) a line for the given language.
    fn tokens_for(&self, line: &str, language: Option<&str>) -> Rc<Vec<Token>> {
        let lang = language.unwrap_or("");
        // Allocation-free lookup: String keys are borrowed as &str.
        if let Some(tokens) = self.cache.borrow().get(lang).and_then(|m| m.get(line)) {
            return Rc::clone(tokens);
        }
        let tokens = Rc::new(self.tokenize_line(line, language));
        let mut cache = self.cache.borrow_mut();
        let entry = cache.entry(lang.to_string()).or_default();
        if entry.len() >= TOKEN_CACHE_LIMIT {
            entry.clear();
        }
        entry.insert(line.to_string(), Rc::clone(&tokens));
        tokens
    }

    /// Lay out a line of text with syntax coloring as a single galley.
    ///
    /// The whole row goes through one `LayoutJob` with a colored section per
    /// token. This matters for cursor accuracy: egui rounds the pen position
    /// to whole physical pixels after each glyph but reports a galley's width
    /// from the last glyph's *unrounded* advance, so painting one galley per
    /// token and summing their widths drifts right by a fraction of a pixel
    /// per token. On a long minified line with hundreds of tokens that drift
    /// reaches several characters. One galley has no per-token seams, and the
    /// editor derives caret, selection and click positions from its glyphs so
    /// all of them agree with what is drawn.
    pub fn layout_line(
        &self,
        ui: &egui::Ui,
        line: &str,
        language: Option<&str>,
        font_size: f32,
    ) -> std::sync::Arc<egui::Galley> {
        let job = self.layout_job(line, language, font_size);
        // egui memoizes galleys keyed by the job's hash, so repeated frames
        // (and the editor's repeated lookups within a frame) are cheap.
        ui.fonts(|f| f.layout_job(job))
    }

    /// Build the single-row `LayoutJob` behind [`layout_line`](Self::layout_line):
    /// one colored section per token, no wrapping.
    pub fn layout_job(
        &self,
        line: &str,
        language: Option<&str>,
        font_size: f32,
    ) -> egui::text::LayoutJob {
        let tokens = self.tokens_for(line, language);
        let font_id = egui::FontId::monospace(font_size);
        let comment_font = egui::FontId::new(
            font_size,
            egui::FontFamily::Name(COMMENT_FONT_FAMILY.into()),
        );

        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = f32::INFINITY;
        job.break_on_newline = false;
        for token in tokens.iter() {
            job.append(
                &token.text,
                0.0,
                egui::TextFormat {
                    // Comments use a real italic face (Consolas Italic on
                    // Windows). The 0.24 renderer's synthetic `italics` shear
                    // moves vertices off the glyph grid and looks aliased.
                    font_id: if token.token_type == "comment" {
                        comment_font.clone()
                    } else {
                        font_id.clone()
                    },
                    color: self.color_for(token.token_type),
                    ..Default::default()
                },
            );
        }
        job
    }

    /// Tokenize a line of text into colored segments
    fn tokenize_line(&self, line: &str, language: Option<&str>) -> Vec<Token> {
        let lang = language.unwrap_or("");

        // Simple tokenization based on language
        let mut tokens = Vec::new();
        let mut remaining = line;
        let mut at_line_start = true;

        while !remaining.is_empty() {
            // Try to match different token types in order of priority
            if let Some((token, rest)) = self.try_match_token(remaining, lang, at_line_start) {
                tokens.push(token);
                remaining = rest;
                at_line_start = false;
            } else {
                // No match found, take one character as default text
                let ch = remaining.chars().next().unwrap();
                let len = ch.len_utf8();
                tokens.push(Token {
                    text: remaining[..len].to_string(),
                    token_type: "text",
                });
                remaining = &remaining[len..];
                at_line_start = false;
            }
        }

        // Merge consecutive tokens of the same type for efficiency
        self.merge_tokens(tokens)
    }

    /// Try to match a token at the start of the remaining text
    fn try_match_token<'b>(
        &self,
        text: &'b str,
        lang: &str,
        at_line_start: bool,
    ) -> Option<(Token, &'b str)> {
        // Markdown line-start syntax
        if lang == "markdown" && at_line_start {
            // Headers: #, ##, ###, etc.
            if text.starts_with('#') {
                let hash_count = text.chars().take_while(|&c| c == '#').count();
                let hash_str = &text[..text
                    .char_indices()
                    .nth(hash_count)
                    .map(|(i, _)| i)
                    .unwrap_or(text.len())];
                let rest = &text[hash_str.len()..];
                return Some((
                    Token {
                        text: hash_str.to_string(),
                        token_type: "keyword",
                    },
                    rest,
                ));
            }

            // Blockquote: >
            if text.starts_with('>') {
                let ch_len = text.chars().next().unwrap().len_utf8();
                return Some((
                    Token {
                        text: text[..ch_len].to_string(),
                        token_type: "comment",
                    },
                    &text[ch_len..],
                ));
            }

            // List items: -, *, + followed by space
            if text.starts_with("- ") || text.starts_with("* ") || text.starts_with("+ ") {
                let marker = &text[..2];
                return Some((
                    Token {
                        text: marker.to_string(),
                        token_type: "operator",
                    },
                    &text[2..],
                ));
            }

            // Numbered list: digits followed by . or )
            if text.starts_with(|c: char| c.is_ascii_digit()) {
                let num_len = text.chars().take_while(|c| c.is_ascii_digit()).count();
                let after_num = &text[text
                    .char_indices()
                    .nth(num_len)
                    .map(|(i, _)| i)
                    .unwrap_or(text.len())..];
                if after_num.starts_with(". ") || after_num.starts_with(") ") {
                    let delim_len = 2;
                    let total_len = text
                        .char_indices()
                        .nth(num_len)
                        .map(|(i, _)| i)
                        .unwrap_or(text.len())
                        + delim_len;
                    return Some((
                        Token {
                            text: text[..total_len].to_string(),
                            token_type: "operator",
                        },
                        &text[total_len..],
                    ));
                }
            }
        }

        // Check for comments first (highest priority).
        // `//` is only a comment in languages that use it — in plain text it
        // must not swallow the rest of the line (e.g. URLs like http://x).
        let slash_slash_comment = matches!(
            lang,
            "rust"
                | "java"
                | "c_sharp"
                | "csharp"
                | "c#"
                | "cpp"
                | "c++"
                | "c"
                | "javascript"
                | "typescript"
                | "go"
                | "php"
        );
        if (text.starts_with("//") && slash_slash_comment)
            || text.starts_with("#") && matches!(lang, "python" | "yaml" | "ruby" | "toml" | "php")
            // StringTemplate group files and GeneXus property definitions
            // both use // line comments.
            || text.starts_with("//") && matches!(lang, "stg" | "stringtemplate" | "gxp" | "genexus")
        {
            return Some((
                Token {
                    text: text.to_string(),
                    token_type: "comment",
                },
                "",
            ));
        }

        // Prolog line comment (%)
        if text.starts_with("%") && lang == "prolog" {
            return Some((
                Token {
                    text: text.to_string(),
                    token_type: "comment",
                },
                "",
            ));
        }

        // Multi-line comment start. Note: this tokenizer is per-line with no
        // cross-line state, so a block comment only colours the line where it
        // starts; continuation lines render as normal text. This is a known,
        // documented limitation (review item #48) — adding multi-line state
        // would require revision-keyed per-line end states and is out of
        // scope for this simple highlighter.
        if text.starts_with("/*") || text.starts_with("<!--") {
            return Some((
                Token {
                    text: text.to_string(),
                    token_type: "comment",
                },
                "",
            ));
        }

        // StringTemplate $...$ template expressions. The whole span between
        // (and including) the delimiters is one keyword token, so the
        // template logic stands out from the generated target-language text
        // around it. `\$` does not close the expression.
        if matches!(lang, "stg" | "stringtemplate") && text.starts_with('$') {
            let mut chars = text[1..].char_indices().peekable();
            while let Some((i, ch)) = chars.next() {
                if ch == '\\' {
                    chars.next(); // Skip escaped character
                } else if ch == '$' {
                    let end = i + 2; // +1 for text[1..] offset, +1 for inclusive
                    let expr = &text[..end];
                    return Some((
                        Token {
                            text: expr.to_string(),
                            token_type: "keyword",
                        },
                        &text[end..],
                    ));
                }
            }
            // Unclosed expression – color the rest of the line
            return Some((
                Token {
                    text: text.to_string(),
                    token_type: "keyword",
                },
                "",
            ));
        }

        // GeneXus $IDENT macro references, e.g. CUSTOM($PROP_CT_Generator_All).
        // Unlike StringTemplate these are not paired delimiters: `$` followed
        // by an identifier, terminated by any non-identifier character.
        if matches!(lang, "gxp" | "genexus") && text.starts_with('$') {
            let ident_len = text[1..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .count();
            if ident_len > 0 {
                let end = text
                    .char_indices()
                    .nth(1 + ident_len)
                    .map(|(i, _)| i)
                    .unwrap_or(text.len());
                return Some((
                    Token {
                        text: text[..end].to_string(),
                        token_type: "type",
                    },
                    &text[end..],
                ));
            }
        }

        // Prolog $...$ strings
        if lang == "prolog" && text.starts_with('$') {
            let mut chars = text[1..].char_indices().peekable();
            while let Some((i, ch)) = chars.next() {
                if ch == '\\' {
                    chars.next(); // Skip escaped character
                } else if ch == '$' {
                    // Check for $$ escape sequence
                    if chars.peek().map(|(_, c)| *c) == Some('$') {
                        chars.next(); // Skip second $
                    } else {
                        let end = i + 2; // +1 for text[1..] offset, +1 for inclusive
                        let full_str = &text[..end];
                        let rest = &text[end..];
                        return Some((
                            Token {
                                text: full_str.to_string(),
                                token_type: "string",
                            },
                            rest,
                        ));
                    }
                }
            }
            // Unclosed string – color the rest of the line
            return Some((
                Token {
                    text: text.to_string(),
                    token_type: "string",
                },
                "",
            ));
        }

        // String literals
        if text.starts_with('"') || text.starts_with('\'') || text.starts_with("`") {
            // Find the end of the string
            let quote = &text[..text.chars().next().unwrap().len_utf8()];
            if let Some(end) = self.find_string_end(&text[quote.len()..], quote) {
                let full_str = &text[..quote.len() + end + quote.len()];
                let rest = &text[full_str.len()..];
                return Some((
                    Token {
                        text: full_str.to_string(),
                        token_type: "string",
                    },
                    rest,
                ));
            } else {
                // Unclosed string – color the rest of the line
                return Some((
                    Token {
                        text: text.to_string(),
                        token_type: "string",
                    },
                    "",
                ));
            }
        }

        // Numbers
        if text.starts_with(|c: char| c.is_ascii_digit()) {
            let num_len = match_number_len(text);
            let num_str = &text[..num_len];
            let rest = &text[num_len..];
            return Some((
                Token {
                    text: num_str.to_string(),
                    token_type: "number",
                },
                rest,
            ));
        }

        // Keywords (language-specific)
        if let Some((kw, rest)) = self.try_match_keyword(text, lang) {
            return Some((
                Token {
                    text: kw.to_string(),
                    token_type: "keyword",
                },
                rest,
            ));
        }

        // Types (language-specific)
        if let Some((typ, rest)) = self.try_match_type(text, lang) {
            return Some((
                Token {
                    text: typ.to_string(),
                    token_type: "type",
                },
                rest,
            ));
        }

        // Functions (identifier followed by opening paren)
        if let Some((func, rest)) = self.try_match_function(text) {
            return Some((
                Token {
                    text: func.to_string(),
                    token_type: "function",
                },
                rest,
            ));
        }

        // Identifiers
        if text.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            let ident_len = text
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .count();
            let ident = &text[..text
                .char_indices()
                .nth(ident_len)
                .map(|(i, _)| i)
                .unwrap_or(text.len())];
            let rest = &text[ident.len()..];

            let token_type = if lang == "prolog" {
                let first_char = ident.chars().next().unwrap();
                if first_char.is_ascii_uppercase() {
                    "variable"
                } else {
                    "constant"
                }
            } else if matches!(lang, "gxp" | "genexus") {
                // Defined constants: `_DISPLAY_NAME`, `PROP_CT_*`, `NOT_SHOW`,
                // `KMWEXPORT`, … i.e. anything underscore-led or ALL_CAPS,
                // as opposed to camelCase property ids like `idDependencyType`.
                let first_char = ident.chars().next().unwrap();
                if first_char == '_'
                    || ident
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                {
                    "type"
                } else {
                    "text"
                }
            } else {
                "text" // Default, could be variable
            };

            return Some((
                Token {
                    text: ident.to_string(),
                    token_type,
                },
                rest,
            ));
        }

        // Operators and punctuation
        let op_chars = if lang == "markdown" {
            "+-*/%=<>!&|^~?:.,;@_"
        } else {
            "+-*/%=<>!&|^~?:.,;@"
        };
        if text.starts_with(|c: char| op_chars.contains(c)) {
            let op_len = text
                .chars()
                .take_while(|c| op_chars.contains(*c))
                .count()
                .max(1);
            let op = &text[..text
                .char_indices()
                .nth(op_len)
                .map(|(i, _)| i)
                .unwrap_or(text.len())];
            let rest = &text[op.len()..];
            return Some((
                Token {
                    text: op.to_string(),
                    token_type: "operator",
                },
                rest,
            ));
        }

        // Brackets
        if text.starts_with(|c: char| "()[]{}".contains(c)) {
            let ch_len = text.chars().next().unwrap().len_utf8();
            return Some((
                Token {
                    text: text[..ch_len].to_string(),
                    token_type: "punctuation",
                },
                &text[ch_len..],
            ));
        }

        None
    }

    /// Find the end of a string literal.
    /// Returns `Some(index)` where `index` is the byte offset of the closing quote
    /// inside `text`, or `None` if the string is unclosed.
    fn find_string_end(&self, text: &str, quote: &str) -> Option<usize> {
        let quote_ch = quote.chars().next()?;
        let mut chars = text.char_indices().peekable();
        while let Some((i, ch)) = chars.next() {
            if ch == '\\' {
                chars.next(); // Skip escaped character
            } else if ch == quote_ch {
                return Some(i);
            }
        }
        None // Unclosed string
    }

    /// Try to match a keyword at the start of text
    fn try_match_keyword<'b>(&self, text: &'b str, lang: &str) -> Option<(&'b str, &'b str)> {
        let keywords: &[&str] = match lang {
            "rust" => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            "java" => &[
                "abstract",
                "assert",
                "boolean",
                "break",
                "byte",
                "case",
                "catch",
                "char",
                "class",
                "const",
                "continue",
                "default",
                "do",
                "double",
                "else",
                "enum",
                "extends",
                "final",
                "finally",
                "float",
                "for",
                "goto",
                "if",
                "implements",
                "import",
                "instanceof",
                "int",
                "interface",
                "long",
                "native",
                "new",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "short",
                "static",
                "strictfp",
                "super",
                "switch",
                "synchronized",
                "this",
                "throw",
                "throws",
                "transient",
                "try",
                "void",
                "volatile",
                "while",
            ],
            "c_sharp" | "csharp" | "c#" => &[
                "abstract",
                "as",
                "base",
                "bool",
                "break",
                "byte",
                "case",
                "catch",
                "char",
                "checked",
                "class",
                "const",
                "continue",
                "decimal",
                "default",
                "delegate",
                "do",
                "double",
                "else",
                "enum",
                "event",
                "explicit",
                "extern",
                "false",
                "finally",
                "fixed",
                "float",
                "for",
                "foreach",
                "goto",
                "if",
                "implicit",
                "in",
                "int",
                "interface",
                "internal",
                "is",
                "lock",
                "long",
                "namespace",
                "new",
                "null",
                "object",
                "operator",
                "out",
                "override",
                "params",
                "private",
                "protected",
                "public",
                "readonly",
                "ref",
                "return",
                "sbyte",
                "sealed",
                "short",
                "sizeof",
                "stackalloc",
                "static",
                "string",
                "struct",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "typeof",
                "uint",
                "ulong",
                "unchecked",
                "unsafe",
                "ushort",
                "using",
                "virtual",
                "void",
                "volatile",
                "while",
            ],
            "cpp" | "c++" | "c" => &[
                "alignas",
                "alignof",
                "and",
                "and_eq",
                "asm",
                "auto",
                "bitand",
                "bitor",
                "bool",
                "break",
                "case",
                "catch",
                "char",
                "char8_t",
                "char16_t",
                "char32_t",
                "class",
                "compl",
                "concept",
                "const",
                "consteval",
                "constexpr",
                "constinit",
                "const_cast",
                "continue",
                "co_await",
                "co_return",
                "co_yield",
                "decltype",
                "default",
                "delete",
                "do",
                "double",
                "dynamic_cast",
                "else",
                "enum",
                "explicit",
                "export",
                "extern",
                "false",
                "float",
                "for",
                "friend",
                "goto",
                "if",
                "inline",
                "int",
                "long",
                "mutable",
                "namespace",
                "new",
                "noexcept",
                "not",
                "not_eq",
                "nullptr",
                "operator",
                "or",
                "or_eq",
                "private",
                "protected",
                "public",
                "register",
                "reinterpret_cast",
                "requires",
                "return",
                "short",
                "signed",
                "sizeof",
                "static",
                "static_assert",
                "static_cast",
                "struct",
                "switch",
                "template",
                "this",
                "thread_local",
                "throw",
                "true",
                "try",
                "typedef",
                "typeid",
                "typename",
                "union",
                "unsigned",
                "using",
                "virtual",
                "void",
                "volatile",
                "wchar_t",
                "while",
                "xor",
                "xor_eq",
            ],
            "python" => &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def",
                "del", "elif", "else", "except", "False", "finally", "for", "from", "global", "if",
                "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise",
                "return", "True", "try", "while", "with", "yield",
            ],
            "javascript" | "typescript" => &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "function",
                "if",
                "implements",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "with",
                "yield",
            ],
            "go" => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "type",
                "var",
            ],
            "json" => &["true", "false", "null"],
            "yaml" | "yml" => &["true", "false", "yes", "no", "on", "off", "null", "~"],
            "xml" | "html" => &[],
            "sql" => &[
                "SELECT",
                "FROM",
                "WHERE",
                "INSERT",
                "UPDATE",
                "DELETE",
                "CREATE",
                "DROP",
                "TABLE",
                "INDEX",
                "VIEW",
                "JOIN",
                "LEFT",
                "RIGHT",
                "INNER",
                "OUTER",
                "ON",
                "AND",
                "OR",
                "NOT",
                "NULL",
                "AS",
                "ORDER",
                "BY",
                "GROUP",
                "HAVING",
                "LIMIT",
                "OFFSET",
                "VALUES",
                "SET",
                "ALTER",
                "ADD",
                "COLUMN",
                "PRIMARY",
                "KEY",
                "FOREIGN",
                "REFERENCES",
                "UNIQUE",
                "DEFAULT",
                "AUTO_INCREMENT",
                "INT",
                "VARCHAR",
                "TEXT",
                "BOOLEAN",
                "DATE",
                "TIME",
                "DATETIME",
                "TIMESTAMP",
            ],
            "prolog" => &[
                "public", "visible", "not", "on", ":-", "-->", "!", "[!", "!]",
            ],
            "php" => &[
                "abstract",
                "and",
                "array",
                "as",
                "break",
                "callable",
                "case",
                "catch",
                "class",
                "clone",
                "const",
                "continue",
                "declare",
                "default",
                "do",
                "echo",
                "else",
                "elseif",
                "empty",
                "enddeclare",
                "endfor",
                "endforeach",
                "endif",
                "endswitch",
                "endwhile",
                "enum",
                "extends",
                "final",
                "finally",
                "fn",
                "for",
                "foreach",
                "function",
                "global",
                "goto",
                "if",
                "implements",
                "include",
                "include_once",
                "instanceof",
                "insteadof",
                "interface",
                "isset",
                "list",
                "match",
                "namespace",
                "new",
                "or",
                "print",
                "private",
                "protected",
                "public",
                "readonly",
                "require",
                "require_once",
                "return",
                "static",
                "switch",
                "throw",
                "trait",
                "try",
                "unset",
                "use",
                "var",
                "while",
                "xor",
                "yield",
                "true",
                "false",
                "null",
            ],
            "toml" => &["true", "false"],
            // StringTemplate group-file directives that appear at line
            // start, outside any `$…$` expression span (the expression
            // keywords `$if/$endif$/…` are already one keyword token via
            // the span matcher, as is `separator=…` inside an expression).
            "stg" | "stringtemplate" => &["delimiters", "implements", "extends", "import", "group"],
            // GeneXus property-definition (.gxp) directives and condition
            // operators. Keywords are uppercase in these files.
            "gxp" | "genexus" => &[
                "DEFINES_FILE",
                "DEF_INCLUDE",
                "ONLY_DEFINITION",
                "DEPENDENCY",
                "INITIAL_VALUE",
                "DYN_COMBO",
                "METADATA",
                "OUTPUT",
                "DEFINES",
                "DEFAULT",
                "BOOLEAN",
                "INTEGER",
                "CUSTOM",
                "COMBO",
                "GROUP",
                "APPLY",
                "RULE",
                "NAME",
                "DESC",
                "DATA",
                "TEXT",
                "COLOR",
                "ALIAS",
                "OLDID",
                "MAIN",
                "OPTION",
                "REFID",
                "AND",
                "NOT",
                "OR",
                "TRUE",
                "FALSE",
            ],
            "css" => &[
                // At-rule names and value keywords. Hyphenated compounds come
                // before their prefixes: `-` is a word boundary in this
                // matcher, so "inline" would otherwise match inside
                // "inline-block".
                "inline-block",
                "space-between",
                "space-around",
                "space-evenly",
                "media",
                "supports",
                "keyframes",
                "import",
                "charset",
                "font-face",
                "important",
                "inherit",
                "initial",
                "unset",
                "auto",
                "none",
                "normal",
                "solid",
                "dashed",
                "dotted",
                "absolute",
                "relative",
                "fixed",
                "sticky",
                "static",
                "block",
                "inline",
                "flex",
                "grid",
                "hidden",
                "visible",
                "bold",
                "italic",
                "center",
                "wrap",
                "nowrap",
                "row",
                "column",
            ],
            _ => &[],
        };

        for kw in keywords {
            if text.starts_with(kw) {
                let after = &text[kw.len()..];
                // Make sure it's a whole word
                if after.is_empty() || !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                {
                    return Some((*kw, after));
                }
            }
        }

        None
    }

    /// Try to match a type name at the start of text
    fn try_match_type<'b>(&self, text: &'b str, lang: &str) -> Option<(&'b str, &'b str)> {
        let types: &[&str] = match lang {
            "rust" => &[
                "String",
                "str",
                "Vec",
                "Option",
                "Result",
                "Box",
                "Rc",
                "Arc",
                "RefCell",
                "Cell",
                "HashMap",
                "BTreeMap",
                "HashSet",
                "BTreeSet",
                "VecDeque",
                "LinkedList",
                "i8",
                "i16",
                "i32",
                "i64",
                "i128",
                "isize",
                "u8",
                "u16",
                "u32",
                "u64",
                "u128",
                "usize",
                "isize",
                "f32",
                "f64",
                "bool",
                "char",
            ],
            "java" => &[
                "String",
                "Object",
                "Integer",
                "Double",
                "Boolean",
                "Character",
                "Byte",
                "Short",
                "Long",
                "Float",
                "Void",
                "Class",
                "System",
                "Math",
                "Thread",
                "Runnable",
                "Exception",
                "RuntimeException",
                "Iterable",
                "Collection",
                "List",
                "ArrayList",
                "LinkedList",
                "Set",
                "HashSet",
                "Map",
                "HashMap",
                "Iterator",
                "Comparable",
                "Comparator",
            ],
            "c_sharp" | "csharp" | "c#" => &[
                "string",
                "object",
                "int",
                "double",
                "bool",
                "char",
                "byte",
                "short",
                "long",
                "float",
                "decimal",
                "DateTime",
                "TimeSpan",
                "Guid",
                "Uri",
                "Task",
                "Action",
                "Func",
                "IEnumerable",
                "List",
                "Dictionary",
                "HashSet",
                "Queue",
                "Stack",
                "Nullable",
                "ValueTuple",
            ],
            "cpp" | "c++" | "c" => &[
                "string",
                "vector",
                "map",
                "set",
                "unordered_map",
                "unordered_set",
                "queue",
                "stack",
                "deque",
                "list",
                "array",
                "tuple",
                "pair",
                "shared_ptr",
                "unique_ptr",
                "weak_ptr",
                "optional",
                "variant",
                "size_t",
                "ptrdiff_t",
                "nullptr_t",
            ],
            "python" => &[
                "str",
                "int",
                "float",
                "bool",
                "list",
                "dict",
                "set",
                "tuple",
                "object",
                "type",
                "bytes",
                "bytearray",
                "memoryview",
                "frozenset",
            ],
            "javascript" | "typescript" => &[
                "string", "number", "boolean", "object", "Array", "Map", "Set", "Date", "RegExp",
                "Error", "Promise", "Function", "Symbol", "bigint", "any", "unknown", "never",
                "void", "readonly",
            ],
            "go" => &[
                "string",
                "int",
                "int8",
                "int16",
                "int32",
                "int64",
                "uint",
                "uint8",
                "uint16",
                "uint32",
                "uint64",
                "uintptr",
                "float32",
                "float64",
                "complex64",
                "complex128",
                "bool",
                "byte",
                "rune",
            ],
            "sql" => &[
                "INTEGER",
                "VARCHAR",
                "TEXT",
                "BOOLEAN",
                "DATE",
                "TIME",
                "DATETIME",
                "TIMESTAMP",
                "FLOAT",
                "DOUBLE",
                "DECIMAL",
                "NUMERIC",
                "BLOB",
                "NULL",
            ],
            "php" => &[
                "int", "float", "string", "bool", "boolean", "integer", "double", "object",
                "iterable", "self", "parent", "mixed", "void",
            ],
            "css" => &[
                // Properties; hyphenated compounds before their prefixes (`-`
                // is a word boundary in this matcher).
                "grid-template-columns",
                "grid-template-rows",
                "background-color",
                "background-image",
                "background",
                "border-radius",
                "border-color",
                "border-width",
                "border-style",
                "border",
                "margin-top",
                "margin-right",
                "margin-bottom",
                "margin-left",
                "margin",
                "padding-top",
                "padding-right",
                "padding-bottom",
                "padding-left",
                "padding",
                "font-family",
                "font-size",
                "font-weight",
                "font-style",
                "line-height",
                "letter-spacing",
                "text-align",
                "text-decoration",
                "text-transform",
                "vertical-align",
                "justify-content",
                "align-items",
                "align-self",
                "align-content",
                "flex-direction",
                "flex-wrap",
                "flex-grow",
                "flex-shrink",
                "flex-basis",
                "grid-column",
                "grid-row",
                "grid-area",
                "z-index",
                "box-shadow",
                "box-sizing",
                "white-space",
                "word-wrap",
                "pointer-events",
                "user-select",
                "object-fit",
                "aspect-ratio",
                "max-width",
                "min-width",
                "max-height",
                "min-height",
                "display",
                "position",
                "overflow",
                "cursor",
                "transition",
                "transform",
                "opacity",
                "color",
                "width",
                "height",
                "top",
                "right",
                "bottom",
                "left",
                "gap",
                "inset",
                "order",
                "float",
                "clear",
                "visibility",
                "content",
            ],
            _ => &[],
        };

        for typ in types {
            if text.starts_with(typ) {
                let after = &text[typ.len()..];
                if after.is_empty() || !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                {
                    return Some((*typ, after));
                }
            }
        }

        None
    }

    /// Try to match a function call at the start of text
    fn try_match_function<'b>(&self, text: &'b str) -> Option<(&'b str, &'b str)> {
        // Match identifier followed by '(' - just color the identifier part
        let mut chars = text.char_indices();
        let first = chars.next()?;

        if !first.1.is_alphabetic() && first.1 != '_' {
            return None;
        }

        let mut ident_end = first.0 + first.1.len_utf8();
        for (i, ch) in chars {
            if ch.is_alphanumeric() || ch == '_' {
                ident_end = i + ch.len_utf8();
            } else {
                break;
            }
        }

        // Check if next non-whitespace char is '('
        let after_ident = &text[ident_end..];
        if after_ident.trim_start().starts_with('(') {
            Some((&text[..ident_end], after_ident))
        } else {
            None
        }
    }

    /// Merge consecutive tokens of the same type
    fn merge_tokens(&self, tokens: Vec<Token>) -> Vec<Token> {
        if tokens.is_empty() {
            return tokens;
        }

        let mut merged = Vec::new();
        let mut current = Token {
            text: tokens[0].text.clone(),
            token_type: tokens[0].token_type,
        };

        for token in tokens.into_iter().skip(1) {
            if token.token_type == current.token_type {
                current.text.push_str(&token.text);
            } else {
                merged.push(current);
                current = Token {
                    text: token.text,
                    token_type: token.token_type,
                };
            }
        }
        merged.push(current);
        merged
    }
}

/// Byte length of the numeric literal at the start of `text` (which begins
/// with an ASCII digit). Handles 0x/0b/0o radices, `_` separators, and one
/// fractional part; letters that are not part of the literal end the token
/// (so `123abc` tokenizes as `123` + `abc`).
fn match_number_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    if bytes.starts_with(b"0x") || bytes.starts_with(b"0X") {
        i = 2;
        while i < bytes.len() && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
            i += 1;
        }
    } else if bytes.starts_with(b"0b") || bytes.starts_with(b"0B") {
        i = 2;
        while i < bytes.len() && matches!(bytes[i], b'0' | b'1' | b'_') {
            i += 1;
        }
    } else if bytes.starts_with(b"0o") || bytes.starts_with(b"0O") {
        i = 2;
        while i < bytes.len() && matches!(bytes[i], b'0'..=b'7' | b'_') {
            i += 1;
        }
    } else {
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
            i += 1;
        }
        // Fractional part: '.' only when followed by a digit, so the dot in
        // `1.foo` is not consumed into the number.
        if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighter() -> SyntaxHighlighter {
        let manager = nr_theme::ThemeManager::new();
        SyntaxHighlighter::from_theme(manager.active_theme())
    }

    #[test]
    fn cpp_language_id_matches_cpp_keywords_and_types() {
        let h = highlighter();
        // The Language menu stores "C++" lowercased as "c++"; it must match
        // the C++ keyword/type lists like "cpp" does (review item #37).
        for lang in ["cpp", "c++"] {
            assert!(
                h.try_match_keyword("int", lang).is_some(),
                "keyword `int` should match for {lang}"
            );
            assert!(
                h.try_match_type("size_t", lang).is_some(),
                "type `size_t` should match for {lang}"
            );
        }
        // C# continues to work via its own id.
        assert!(h.try_match_keyword("namespace", "c#").is_some());
    }

    #[test]
    fn comments_use_the_italic_font_family_and_others_stay_monospace() {
        let h = highlighter();
        let job = h.layout_job("let x = 1; // note", Some("rust"), 15.0);
        let section_for = |needle: &str| {
            let byte = job.text.find(needle).expect("token in layout job");
            job.sections
                .iter()
                .find(|s| s.byte_range.contains(&byte))
                .expect("section for token")
        };
        let comment = section_for("// note");
        assert_eq!(
            comment.format.font_id.family,
            egui::FontFamily::Name(COMMENT_FONT_FAMILY.into()),
            "comments must use the comment family (true italic on Windows)"
        );
        assert!(
            !comment.format.italics,
            "no synthetic shear: the italic face is already slanted"
        );
        assert_eq!(
            section_for("let").format.font_id.family,
            egui::FontFamily::Monospace
        );
        assert_eq!(
            section_for("x").format.font_id.family,
            egui::FontFamily::Monospace
        );
    }

    #[test]
    fn tokens_for_returns_cached_rc_per_language() {
        let h = highlighter();
        let a = h.tokens_for("let x = 1;", Some("rust"));
        let b = h.tokens_for("let x = 1;", Some("rust"));
        // Second lookup hits the cache: same allocation, no re-tokenize.
        assert!(Rc::ptr_eq(&a, &b));
        // A different language is a separate cache entry.
        let c = h.tokens_for("let x = 1;", Some("python"));
        assert!(!Rc::ptr_eq(&a, &c));
        // No language (plain text) is cached under the empty key.
        let d = h.tokens_for("plain", None);
        let e = h.tokens_for("plain", None);
        assert!(Rc::ptr_eq(&d, &e));
    }

    #[test]
    fn slash_slash_comment_only_in_supported_languages() {
        let h = highlighter();
        // Plain text: URLs must not be swallowed as comments (review item #47).
        let plain = h.tokens_for("visit http://example.com now", None);
        assert!(
            plain.iter().all(|t| t.token_type != "comment"),
            "plain text must not treat // as a comment: {plain:?}"
        );
        // Rust: // is a line comment.
        let rust = h.tokens_for("let x = 1; // note", Some("rust"));
        assert!(
            rust.iter().any(|t| t.token_type == "comment"),
            "rust // should be a comment: {rust:?}"
        );
        // Python keeps its # comment.
        let py = h.tokens_for("x = 1 # note", Some("python"));
        assert!(py.iter().any(|t| t.token_type == "comment"));
    }

    #[test]
    fn number_lexer_stops_at_non_numeric_letters() {
        assert_eq!(match_number_len("123abc"), 3);
        assert_eq!(match_number_len("0xFF"), 4);
        assert_eq!(match_number_len("0xFFz"), 4);
        assert_eq!(match_number_len("0b101"), 5);
        assert_eq!(match_number_len("0o777"), 5);
        assert_eq!(match_number_len("3.14"), 4);
        assert_eq!(match_number_len("1_000"), 5);
        // Dot not followed by a digit stays outside the number.
        assert_eq!(match_number_len("1.foo"), 1);

        let h = highlighter();
        let tokens = h.tokens_for("123abc", None);
        assert_eq!(tokens[0].text, "123");
        assert_eq!(tokens[0].token_type, "number");
        assert_eq!(tokens[1].text, "abc");
        assert_eq!(tokens[1].token_type, "text");
    }

    #[test]
    fn markdown_hash_mid_line_is_not_a_comment() {
        let h = highlighter();
        // Mid-line #: plain text, not a comment (review item #50).
        let mid = h.tokens_for("see issue #42 please", Some("markdown"));
        assert!(
            mid.iter().all(|t| t.token_type != "comment"),
            "mid-line # in markdown must not start a comment: {mid:?}"
        );
        // Line-start # is still an ATX header marker (keyword).
        let header = h.tokens_for("# Title", Some("markdown"));
        assert_eq!(header[0].text, "#");
        assert_eq!(header[0].token_type, "keyword");
    }

    #[test]
    fn php_toml_css_tables() {
        let h = highlighter();

        // PHP keywords and types (the Language menu stores "php").
        assert!(h.try_match_keyword("function", "php").is_some());
        // "for" is a prefix of "foreach": the boundary rule must skip "for".
        assert!(h.try_match_keyword("foreach", "php").is_some());
        assert!(h.try_match_type("string", "php").is_some());
        // PHP supports both // and # comments.
        let php = h.tokens_for("$x = 1; # note", Some("php"));
        assert!(php.iter().any(|t| t.token_type == "comment"));

        // TOML booleans and # comments.
        assert!(h.try_match_keyword("true", "toml").is_some());
        let toml = h.tokens_for("# a comment", Some("toml"));
        assert!(toml.iter().any(|t| t.token_type == "comment"));

        // CSS: hyphenated property is one "type" token.
        let css = h.tokens_for("font-size: 12px", Some("css"));
        assert!(
            css.iter()
                .any(|t| t.text == "font-size" && t.token_type == "type"),
            "font-size should be one type token: {css:?}"
        );
        // Prefix trap: inline-block is one keyword token, not inline + -block.
        let css2 = h.tokens_for("display: inline-block", Some("css"));
        assert!(
            css2.iter()
                .any(|t| t.text == "inline-block" && t.token_type == "keyword"),
            "inline-block should be one keyword token: {css2:?}"
        );
    }

    #[test]
    fn stringtemplate_and_genexus_tables() {
        let h = highlighter();

        // StringTemplate: a `$…$` expression is one keyword token.
        for lang in ["stg", "stringtemplate"] {
            let expr = h.tokens_for("$if(api.HasGAM)$x$endif$", Some(lang));
            assert!(
                expr.iter()
                    .any(|t| t.text == "$if(api.HasGAM)$" && t.token_type == "keyword"),
                "$if(…)$ should be one keyword token: {expr:?}"
            );
            // `\$` does not close the expression.
            let esc = h.tokens_for("$a.\\$b$", Some(lang));
            assert!(
                esc.iter()
                    .any(|t| t.text == "$a.\\$b$" && t.token_type == "keyword"),
                "escaped $ stays inside the expression: {esc:?}"
            );
            // // line comments.
            let comment = h.tokens_for("// template note", Some(lang));
            assert!(
                comment.iter().any(|t| t.token_type == "comment"),
                "// should be a comment in {lang}: {comment:?}"
            );
            // Group-file directive.
            assert!(h.try_match_keyword("group", lang).is_some());
        }

        // GeneXus: directives, macro references, and constants.
        for lang in ["gxp", "genexus"] {
            assert!(h.try_match_keyword("CUSTOM", lang).is_some());
            assert!(h.try_match_keyword("DEFAULT", lang).is_some());
            // $PROP_CT_* macro reference is one type token.
            let mac = h.tokens_for("CUSTOM($PROP_CT_Generator_All)", Some(lang));
            assert!(
                mac.iter()
                    .any(|t| t.text == "$PROP_CT_Generator_All" && t.token_type == "type"),
                "$PROP_CT_* should be one type token: {mac:?}"
            );
            // Underscore-led / ALL_CAPS defined constants are type tokens;
            // camelCase property ids stay plain text.
            let ids = h.tokens_for("_DISPLAY_NAME NAME=idGen", Some(lang));
            assert!(
                ids.iter()
                    .any(|t| t.text == "_DISPLAY_NAME" && t.token_type == "type"),
                "_DISPLAY_NAME should be a type token: {ids:?}"
            );
            assert!(
                ids.iter()
                    .any(|t| t.text == "idGen" && t.token_type == "text"),
                "idGen should stay plain text: {ids:?}"
            );
            // // line comments.
            let comment = h.tokens_for("// definicion de propiedades", Some(lang));
            assert!(comment.iter().any(|t| t.token_type == "comment"));
        }
    }
}

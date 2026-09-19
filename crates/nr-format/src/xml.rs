//! XML/HTML formatter — streaming tokeniser that re-indents the document.
//!
//! The formatter works in two passes:
//!   1. Tokenise the source into a flat list of [`Token`]s.
//!   2. Walk the token list, tracking nesting depth and emitting lines.
//!
//! Text-only elements (`<tag>text</tag>`) are detected during the second pass
//! and kept on a single line.  Elements that contain child tags are always
//! expanded with each child on its own indented line.
//!
//! HTML void elements (`<br>`, `<img>`, etc.) never increase the depth even
//! when they lack an explicit `/>` closing slash.
//!
//! HTML `<script>`/`<style>` contents are treated as opaque raw text, and
//! mixed-content elements (text interleaved with inline elements) are kept on
//! a single line instead of being reflowed.

use crate::{FormatError, FormatSettings, Formatter};

// HTML elements that must not have children and therefore must not increase depth.
const HTML_VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

// HTML inline (phrasing) elements. Mixed content made only of text and these
// elements is kept on one line instead of being split apart.
const HTML_INLINE: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "cite", "code", "data", "dfn", "em", "i", "kbd", "mark", "q",
    "rp", "rt", "ruby", "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var",
];

/// Maximum rendered length for a mixed-content element to stay on one line.
const MIXED_INLINE_MAX_LEN: usize = 120;

fn is_void(name: &str) -> bool {
    HTML_VOID.iter().any(|v| v.eq_ignore_ascii_case(name))
}

fn is_inline(name: &str) -> bool {
    is_void(name) || HTML_INLINE.iter().any(|v| v.eq_ignore_ascii_case(name))
}

fn is_raw_text_element(name: &str) -> bool {
    name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style")
}

/// Formats XML and HTML documents by re-indenting the element tree.
pub struct XmlFormatter;

impl Formatter for XmlFormatter {
    fn name(&self) -> &'static str {
        "XML/HTML"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["xml", "html"]
    }

    fn format(&self, text: &str, settings: &FormatSettings) -> Result<String, FormatError> {
        let tokens = tokenise(text)?;
        render(&tokens, settings)
    }
}

// ── Tokeniser ─────────────────────────────────────────────────────────────────

#[derive(Debug)]
enum Token<'a> {
    /// `<?...?>` — XML / HTML prolog or processing instruction.
    ProcInstr(&'a str),
    /// `<!--...-->` comment.
    Comment(&'a str),
    /// `<![CDATA[...]]>` section.
    Cdata(&'a str),
    /// `<!...>` declaration (DOCTYPE etc.).
    Decl(&'a str),
    /// `</tag>`
    Close(&'a str),
    /// `<tag attrs/>` — explicitly self-closing (raw `<.../>` text).
    SelfClose(&'a str),
    /// `<tag attrs>` — opening tag (name, full raw text including `<...>`).
    Open(&'a str, &'a str),
    /// Text between tags (raw, untrimmed).
    Text(&'a str),
    /// Opaque raw content of `<script>`/`<style>` (emitted verbatim).
    RawText(&'a str),
}

/// Tokenise `src` into a list of [`Token`]s.  Byte-level scanning is safe for
/// UTF-8 because all sentinel characters (`<`, `>`, `"`, `'`) are ASCII and
/// therefore never appear as continuation bytes.
fn tokenise(src: &str) -> Result<Vec<Token<'_>>, FormatError> {
    let b = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    // Return the first position of `needle` starting from `start`.
    let find = |start: usize, needle: &[u8]| -> Option<usize> {
        b[start..]
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| p + start)
    };

    // ASCII-case-insensitive variant of `find` (for `</script` style lookups).
    let find_ci = |start: usize, needle: &[u8]| -> Option<usize> {
        if needle.is_empty() || start > b.len() || needle.len() > b.len() - start {
            return None;
        }
        (start..=b.len() - needle.len())
            .find(|&p| b[p..p + needle.len()].eq_ignore_ascii_case(needle))
    };

    while i < b.len() {
        if b[i] != b'<' {
            // Text segment
            let start = i;
            while i < b.len() && b[i] != b'<' {
                i += 1;
            }
            let raw = &src[start..i];
            if !raw.trim().is_empty() {
                tokens.push(Token::Text(raw));
            }
            continue;
        }

        // We're at a `<`
        let tag_start = i;
        i += 1;
        if i >= b.len() {
            // Trailing bare '<' — keep it as text instead of dropping it.
            tokens.push(Token::Text(&src[tag_start..]));
            break;
        }

        match b[i] {
            b'!' => {
                i += 1;
                if i + 1 < b.len() && b[i] == b'-' && b[i + 1] == b'-' {
                    // Comment <!-- ... -->
                    i += 2;
                    let end = find(i, b"-->")
                        .ok_or_else(|| FormatError::ParseError("unclosed comment".into()))?;
                    i = end + 3;
                    tokens.push(Token::Comment(&src[tag_start..i]));
                } else if i + 6 < b.len() && &b[i..i + 7] == b"[CDATA[" {
                    // CDATA <![CDATA[...]]>
                    i += 7;
                    let end = find(i, b"]]>")
                        .ok_or_else(|| FormatError::ParseError("unclosed CDATA".into()))?;
                    i = end + 3;
                    tokens.push(Token::Cdata(&src[tag_start..i]));
                } else {
                    // DOCTYPE or other declaration. Track `[ ... ]` so an
                    // internal subset (`<!DOCTYPE x [ <!ENTITY e "..."> ]>`)
                    // is consumed as a single declaration.
                    let mut bracket = 0i32;
                    let mut closed = false;
                    while i < b.len() {
                        match b[i] {
                            b'[' => bracket += 1,
                            b']' => bracket -= 1,
                            b'>' if bracket <= 0 => {
                                closed = true;
                                break;
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                    if !closed {
                        return Err(FormatError::ParseError("unclosed declaration".into()));
                    }
                    i += 1; // consume '>'
                    tokens.push(Token::Decl(&src[tag_start..i]));
                }
            }
            b'?' => {
                // Processing instruction <?...?>
                i += 1;
                let end = find(i, b"?>").ok_or_else(|| {
                    FormatError::ParseError("unclosed processing instruction".into())
                })?;
                i = end + 2;
                tokens.push(Token::ProcInstr(&src[tag_start..i]));
            }
            b'/' => {
                // Closing tag </name>
                i += 1;
                while i < b.len() && b[i] != b'>' {
                    i += 1;
                }
                if i >= b.len() {
                    return Err(FormatError::ParseError("unclosed tag".into()));
                }
                i += 1; // consume '>'
                        // Extract just the tag name (between </ and >)
                let inner = src[tag_start + 2..i - 1].trim();
                tokens.push(Token::Close(inner));
            }
            _ => {
                // Opening or self-closing tag.  Scan past attribute values so we
                // don't mistake a `>` inside a quoted string for the tag end.
                let mut in_str = false;
                let mut str_ch = b'"';
                let mut closed = false;
                while i < b.len() {
                    if in_str {
                        if b[i] == str_ch {
                            in_str = false;
                        }
                    } else {
                        match b[i] {
                            b'"' | b'\'' => {
                                in_str = true;
                                str_ch = b[i];
                            }
                            b'>' => {
                                closed = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    i += 1;
                }
                if !closed {
                    return Err(FormatError::ParseError("unclosed tag".into()));
                }
                let self_closing = i > tag_start + 1 && b[i - 1] == b'/';
                i += 1; // consume '>'

                let raw = &src[tag_start..i]; // full `<...>` text
                                              // Tag name: first word after `<`
                let name_src = &src[tag_start + 1..i - 1];
                let name = name_src
                    .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
                    .next()
                    .unwrap_or("")
                    .trim();

                if self_closing {
                    tokens.push(Token::SelfClose(raw));
                } else {
                    tokens.push(Token::Open(name, raw));

                    // HTML raw-text elements: everything up to the matching
                    // `</script>` / `</style>` is opaque content.
                    if is_raw_text_element(name) {
                        let needle = format!("</{}", name.to_lowercase());
                        match find_ci(i, needle.as_bytes()) {
                            Some(close_start) => {
                                let inner = &src[i..close_start];
                                if !inner.trim().is_empty() {
                                    tokens.push(Token::RawText(inner));
                                }
                                // Consume the closing tag itself.
                                let mut j = close_start + 2;
                                while j < b.len() && b[j] != b'>' {
                                    j += 1;
                                }
                                if j >= b.len() {
                                    return Err(FormatError::ParseError("unclosed tag".into()));
                                }
                                let close_name = src[close_start + 2..j].trim();
                                tokens.push(Token::Close(close_name));
                                i = j + 1;
                            }
                            None => {
                                // No closing tag: the rest of the input is raw content.
                                let inner = &src[i..];
                                if !inner.trim().is_empty() {
                                    tokens.push(Token::RawText(inner));
                                }
                                i = b.len();
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(tokens)
}

// ── Renderer ──────────────────────────────────────────────────────────────────

/// Collapse whitespace runs that contain a newline into a single space, so
/// mixed content split across source lines can be rejoined on one line.
/// Ordinary spaces are preserved.
fn flatten_text(t: &str) -> String {
    if !t.contains('\n') && !t.contains('\r') {
        return t.to_string();
    }
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' || c == '\r' {
            // Swallow the surrounding whitespace run and join with one space.
            while matches!(chars.peek(), Some(w) if w.is_whitespace()) {
                chars.next();
            }
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn render(tokens: &[Token<'_>], settings: &FormatSettings) -> Result<String, FormatError> {
    let indent_unit: String = if settings.use_tabs {
        "\t".to_string()
    } else {
        " ".repeat(settings.indent_size.max(1).min(8))
    };

    let mut out = String::new();
    let mut depth: usize = 0;
    let mut idx = 0;
    // Tracks open tag names so mismatched/unclosed elements are rejected
    // instead of being silently reindented.
    let mut open_stack: Vec<&str> = Vec::new();

    macro_rules! push_indent {
        ($d:expr) => {
            for _ in 0..$d {
                out.push_str(&indent_unit);
            }
        };
    }

    while idx < tokens.len() {
        match &tokens[idx] {
            Token::ProcInstr(raw) | Token::Decl(raw) => {
                // Prologs and DOCTYPE go at depth 0
                out.push_str(raw);
                out.push('\n');
            }
            Token::Comment(raw) | Token::Cdata(raw) => {
                push_indent!(depth);
                out.push_str(raw);
                out.push('\n');
            }
            Token::Close(name) => {
                match open_stack.pop() {
                    Some(open) if open.eq_ignore_ascii_case(name) => {}
                    Some(open) => {
                        return Err(FormatError::ParseError(format!(
                            "mismatched closing tag: expected </{}>, found </{}>",
                            open, name
                        )));
                    }
                    None => {
                        return Err(FormatError::ParseError(format!(
                            "unexpected closing tag </{}> with no open element",
                            name
                        )));
                    }
                }
                depth = depth.saturating_sub(1);
                push_indent!(depth);
                out.push_str("</");
                out.push_str(name);
                out.push_str(">\n");
            }
            Token::SelfClose(raw) => {
                push_indent!(depth);
                out.push_str(raw);
                out.push('\n');
            }
            Token::Open(name, raw) => {
                let void = is_void(name);

                // Peek ahead: if the VERY next token is Text followed by
                // Close(same name), emit as a single inline line, preserving
                // the original inner whitespace.
                let inline = !void
                    && idx + 2 < tokens.len()
                    && matches!(&tokens[idx + 1], Token::Text(_))
                    && matches!(&tokens[idx + 2], Token::Close(cn) if cn.eq_ignore_ascii_case(name));

                push_indent!(depth);

                if inline {
                    let text = tokens[idx + 1].text_content();
                    let close_name = tokens[idx + 2].close_name();
                    out.push_str(raw);
                    // Preserve the original text; only flatten if it spans lines.
                    if text.contains('\n') || text.contains('\r') {
                        out.push_str(flatten_text(text).trim());
                    } else {
                        out.push_str(text);
                    }
                    out.push_str("</");
                    out.push_str(close_name);
                    out.push_str(">\n");
                    idx += 3; // consumed Open + Text + Close
                    continue;
                }

                // Mixed content: text interleaved with inline elements.
                // Keep the whole element on one line when it is small enough.
                if !void {
                    if let Some(end) = mixed_content_end(tokens, idx) {
                        out.push_str(raw);
                        let mut len = raw.len();
                        let mut j = idx + 1;
                        while j < end {
                            match &tokens[j] {
                                Token::Text(t) => {
                                    let flat = flatten_text(t);
                                    out.push_str(&flat);
                                    len += flat.len();
                                }
                                Token::Open(_, r) | Token::SelfClose(r) => {
                                    out.push_str(r);
                                    len += r.len();
                                }
                                Token::Close(n) => {
                                    out.push_str("</");
                                    out.push_str(n);
                                    out.push('>');
                                    len += n.len() + 3;
                                }
                                _ => unreachable!("mixed_content_end rejects other tokens"),
                            }
                            j += 1;
                        }
                        if let Token::Close(n) = &tokens[end] {
                            out.push_str("</");
                            out.push_str(n);
                            out.push('>');
                        }
                        let _ = len;
                        out.push('\n');
                        idx = end + 1;
                        continue;
                    }
                }

                out.push_str(raw);
                out.push('\n');
                if !void {
                    depth += 1;
                    open_stack.push(name);
                }
            }
            Token::Text(t) => {
                let trimmed = flatten_text(t);
                let trimmed = trimmed.trim();
                if !trimmed.is_empty() {
                    push_indent!(depth);
                    out.push_str(trimmed);
                    out.push('\n');
                }
            }
            Token::RawText(raw) => {
                // Verbatim script/style content — no re-indentation.
                push_indent!(depth);
                out.push_str(raw.trim_matches('\n').trim_end());
                out.push('\n');
            }
        }
        idx += 1;
    }

    Ok(out.trim_end().to_string())
}

/// If the element opened at `open_idx` contains only text and inline elements
/// (mixed content) and is small enough, return the index of its matching
/// Close token. Otherwise return None.
fn mixed_content_end(tokens: &[Token<'_>], open_idx: usize) -> Option<usize> {
    if !matches!(&tokens[open_idx], Token::Open(_, _)) {
        return None;
    }
    let mut depth = 1usize;
    let mut has_text = false;
    let mut has_inline = false;
    let mut len = 0usize;
    let mut j = open_idx + 1;

    while j < tokens.len() {
        match &tokens[j] {
            Token::Open(n, r) => {
                if is_void(n) {
                    has_inline = true;
                } else {
                    if !is_inline(n) {
                        return None; // block-level child → expand normally
                    }
                    has_inline = true;
                    depth += 1;
                }
                len += r.len();
            }
            Token::SelfClose(r) => {
                len += r.len();
            }
            Token::Close(n) => {
                depth = depth.saturating_sub(1);
                len += n.len() + 3;
                if depth == 0 {
                    return if has_text && has_inline && len <= MIXED_INLINE_MAX_LEN {
                        Some(j)
                    } else {
                        None
                    };
                }
                if !is_inline(n) {
                    return None;
                }
            }
            Token::Text(t) => {
                has_text = true;
                len += t.len();
            }
            // Comments, CDATA, declarations, raw text: too complex — bail out.
            _ => return None,
        }
        if len > MIXED_INLINE_MAX_LEN {
            return None;
        }
        j += 1;
    }
    None
}

// Helper accessors on Token (avoids destructuring at call sites)
impl<'a> Token<'a> {
    fn close_name(&self) -> &'a str {
        match self {
            Token::Close(n) => n,
            _ => "",
        }
    }
    fn text_content(&self) -> &'a str {
        match self {
            Token::Text(t) => t,
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s4() -> FormatSettings {
        FormatSettings {
            indent_size: 4,
            use_tabs: false,
        }
    }

    #[test]
    fn simple_element() {
        let src = "<root><child>hello</child></root>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        let lines: Vec<_> = out.lines().collect();
        assert_eq!(lines[0], "<root>");
        assert!(lines[1].contains("<child>hello</child>"));
        assert_eq!(lines[2], "</root>");
    }

    #[test]
    fn self_closing() {
        let src = "<root><br/><hr/></root>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(out.contains("<br/>"));
        assert!(out.contains("<hr/>"));
    }

    #[test]
    fn mismatched_closing_tag_errors() {
        assert!(XmlFormatter.format("<a></b>", &s4()).is_err());
        assert!(XmlFormatter.format("<a><b></a></b>", &s4()).is_err());
        assert!(XmlFormatter.format("</a>", &s4()).is_err());
        // Balanced input still formats.
        assert!(XmlFormatter.format("<a><b></b></a>", &s4()).is_ok());
        assert!(XmlFormatter.format("<a><b>text</b></a>", &s4()).is_ok());
    }

    #[test]
    fn flatten_text_newline_whitespace_rules() {
        // Pin the verified behavior (review item #25): a newline swallows the
        // whitespace run AFTER it and joins with a single space; whitespace
        // before the newline is preserved (callers trim the result).
        assert_eq!(flatten_text("  \n  "), "  "); // callers trim() -> ""
        assert_eq!(flatten_text("a\n  b"), "a b");
        assert_eq!(flatten_text("a  \n\n  b"), "a  b");
        assert_eq!(flatten_text("plain text"), "plain text");
    }

    #[test]
    fn html_void_no_extra_indent() {
        let src = "<html><body><br><p>text</p></body></html>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        // <br> should NOT add an indent level — <p> must appear at the same depth as <br>
        let br_indent = out
            .lines()
            .find(|l| l.contains("<br>"))
            .map(|l| l.len() - l.trim_start().len())
            .unwrap_or(0);
        let p_indent = out
            .lines()
            .find(|l| l.contains("<p>"))
            .map(|l| l.len() - l.trim_start().len())
            .unwrap_or(0);
        assert_eq!(
            br_indent, p_indent,
            "<br> must not shift the indent of following siblings"
        );
    }

    #[test]
    fn comment_preserved() {
        let src = "<root><!-- hello --><child/></root>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(out.contains("<!-- hello -->"));
    }

    #[test]
    fn xml_decl_at_top() {
        let src = r#"<?xml version="1.0"?><root/>"#;
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(out.starts_with("<?xml"));
    }

    // ── Regression tests for fixed bugs ──────────────────────────────────────

    #[test]
    fn unclosed_declaration_returns_error_not_panic() {
        assert!(XmlFormatter.format("<!x", &s4()).is_err());
        assert!(XmlFormatter.format("<!DOCTYPE html", &s4()).is_err());
    }

    #[test]
    fn unclosed_tag_returns_error_not_panic() {
        assert!(XmlFormatter.format("<foo", &s4()).is_err());
        assert!(XmlFormatter.format("<a><b", &s4()).is_err());
        assert!(XmlFormatter.format("</foo", &s4()).is_err());
    }

    #[test]
    fn trailing_bare_lt_preserved() {
        let out = XmlFormatter.format("<a/> <", &s4()).unwrap();
        assert!(
            out.contains('<'),
            "trailing '<' must not be dropped: {out:?}"
        );
    }

    #[test]
    fn doctype_with_internal_subset() {
        let src = r#"<!DOCTYPE x [ <!ENTITY e "val"> ]><root/>"#;
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(
            out.contains(r#"<!ENTITY e "val">"#),
            "internal subset must stay in the declaration: {out:?}"
        );
    }

    #[test]
    fn script_content_is_opaque() {
        let src = "<html><body><script>if (a<b) { f = x => y }</script></body></html>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(
            out.contains("if (a<b) { f = x => y }"),
            "script content must pass through verbatim: {out:?}"
        );
        assert!(out.contains("</script>"));
    }

    #[test]
    fn style_content_is_opaque() {
        let src = "<style>a > b { color: red }</style>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(out.contains("a > b { color: red }"));
    }

    #[test]
    fn inline_text_whitespace_preserved() {
        let src = "<a>  padded  </a>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(
            out.contains("<a>  padded  </a>"),
            "significant inner whitespace must be preserved: {out:?}"
        );
    }

    #[test]
    fn mixed_content_stays_on_one_line() {
        let src = "<p>Hello <b>world</b>!</p>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert_eq!(out, "<p>Hello <b>world</b>!</p>");
    }

    #[test]
    fn mixed_content_multiline_source_joined() {
        let src = "<p>Hello\n   <b>world</b>\n   !</p>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert_eq!(out, "<p>Hello <b>world</b> !</p>");
    }

    #[test]
    fn block_children_still_expand() {
        let src = "<div>text <p>para</p></div>";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(
            out.lines().count() > 1,
            "block-level children must expand: {out:?}"
        );
    }

    #[test]
    fn unclosed_script_treats_rest_as_raw() {
        let src = "<script>var a = 1;";
        let out = XmlFormatter.format(src, &s4()).unwrap();
        assert!(out.contains("var a = 1;"));
    }
}

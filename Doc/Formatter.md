# Document Formatting

NotepadRust can automatically re-indent and pretty-print documents for supported languages.

## How to format

| Method | Action |
|---|---|
| Menu | Edit → Format Document |
| Keyboard | Alt+Shift+F |

The operation is **fully undoable** — press **Ctrl+Z** to revert to the original text.

If the document is already correctly formatted the status bar shows *Already formatted* and
the document is not modified.

If the document contains a syntax error the status bar shows a parse error message and the
document is left unchanged.

---

## Supported languages

### JSON

Handles files with the `.json` extension (or any document with the language set to JSON via
the Language menu).

**What it does:** parses the JSON then re-serialises it with consistent indentation.  All
value types — objects, arrays, strings, numbers, booleans, and null — are preserved exactly.
Key order inside objects is preserved.

**Error handling:** if the document is not valid JSON, a parse error is shown in the status
bar and nothing is changed.

### XML and HTML

Handles files with the `.xml`, `.html`, or `.htm` extension.

**What it does:** tokenises the markup and re-emits it with each element on its own indented
line.  Two special cases keep the output readable:

- **Inline text elements** — `<tag>text content</tag>` where the content is plain text (no
  child elements) is kept on a single line rather than split across three.
- **HTML void elements** — `<br>`, `<img>`, `<input>`, `<hr>`, `<link>`, `<meta>`, and the
  other standard void elements do not increase the indent depth for following siblings, even
  when written without an explicit `/>` closing slash.

XML prologues (`<?xml version="1.0"?>`) and DOCTYPE declarations are always emitted at column
zero.  Comments (`<!-- … -->`) and CDATA sections (`<![CDATA[ … ]]>`) are preserved verbatim
at their current nesting depth.

**Error handling:** unclosed tags or malformed constructs (e.g. an unterminated comment or
CDATA block) produce a parse error in the status bar and leave the document unchanged.

---

## Indent settings

Formatting respects the document's indent settings, which are configured in
**Settings → Preferences**:

| Setting | Effect on formatting |
|---|---|
| Tab size | Number of spaces per indent level (default: 4) |
| Use spaces | When off, a single tab character is used per level instead |

---

## Setting the language manually

If the editor does not detect the correct language from the file extension, use the
**Language** menu to set it.  This also controls which formatter is used.

> Languages without a built-in formatter (Rust, Python, JavaScript, etc.) show no effect when
> Format Document is invoked — the command is a no-op for unsupported languages.

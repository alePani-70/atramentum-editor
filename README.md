# Atramentum

A fast, native Notepad++-style text editor for Windows, built in Rust with
[egui](https://github.com/emilk/egui). Fully self-contained — no installer,
no runtime dependencies beyond the VC++ Redistributable, settings stored
under `%APPDATA%`.

## Features

- **Multi-document tabs** with unsaved-change indicators, full-path tooltips,
  and a context menu (Close / Close Others / Close All / Copy Path /
  Explore Folder / Open Terminal Here)
- **Syntax highlighting** for Rust, Python, JavaScript/TypeScript, Go, Java,
  C/C++, C#, PHP, CSS, JSON, YAML, TOML, XML, HTML, SQL, Prolog, Markdown,
  StringTemplate group files, and GeneXus property definitions
- **Find and replace** with optional regex support
- **Format document** — pretty-print JSON (key order preserved), XML, and
  HTML (`Alt+Shift+F`)
- **Multiple colour themes** — built-in themes plus support for custom
  user-defined themes
- **File explorer sidebar** and cross-file search
- **Multiple encoding support** — UTF-8, UTF-16, Windows-1252, and more
- **Session restore** — reopens the files you had open last time, including
  window size, position, and maximized state
- **Command line** — `atramentum [FILE]...` opens files; `--help` /
  `--version` supported; `--` forces remaining args to be treated as paths

## Building from source

Requires the [Rust toolchain](https://rustup.rs/) (stable) on Windows.

```cmd
git clone https://github.com/alePani-70/atramentum-editor.git
cd atramentum-editor

cargo check                  # fast error check
cargo build --release        # optimized build
cargo run --release          # launch the editor
cargo test --workspace       # run all tests
```

Package a distributable zip (`atramentum-windows.zip`) from a release build:

```cmd
cargo build --release
package.bat
```

## Workspace layout

This is a Cargo workspace. Editor logic is split across crates so the
document engine, theming, config, and search can be tested independently of
the UI:

| Crate | Role |
|---|---|
| `atramentum` | Main binary — egui app shell, toolbars, menus, editor view |
| `nr-core` | Document engine: rope buffer, cursor/multi-selection, undo/redo, encoding, line endings |
| `nr-theme` | Theme manager: built-in TOML themes, runtime switching |
| `nr-config` | Settings, keybindings, session persistence (`%APPDATA%\Atramentum\`) |
| `nr-search` | Find/replace with regex support |
| `nr-format` | Document formatters (JSON, XML, HTML pretty-printing) |

Toolbar icons (`icons/`) are embedded into the binary at compile time via
`include_bytes!`, so the built executable needs no external assets folder.

## Documentation

| File | Contents |
|---|---|
| [`SPEC.md`](SPEC.md) | Architecture and API spec (design, crate APIs, data flow, conventions) |
| [`Doc/Manual.md`](Doc/Manual.md) | Full feature guide and keyboard shortcut reference |
| [`Doc/Formatter.md`](Doc/Formatter.md) | How document formatting works and which languages are supported |
| [`Doc/Themes.md`](Doc/Themes.md) | How to create and install custom colour themes |
| [`crates/nr-format/FORMATTERS.md`](crates/nr-format/FORMATTERS.md) | Developer guide for adding a new formatter |

### Custom themes

Drop a `.toml` file into `%APPDATA%\Atramentum\themes\`, following the same
structure as the built-in themes in `crates/nr-theme/assets/themes/`.
The theme manager picks it up at startup.

## System requirements

- Windows 10 or later (64-bit)
- [Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe)
  (the app warns on startup if it's missing)

## License

MIT — see [LICENSE](LICENSE).

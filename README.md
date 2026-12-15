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
- **Multiple colour themes** — 19 built-in themes plus support for custom
  user-defined themes
- **File explorer sidebar** and cross-file search
- **Multiple encoding support** — UTF-8, UTF-16, Windows-1252, and more
- **Session restore** — reopens the files you had open last time, including
  window size, position, and maximized state
- **Command line** — `atramentum [FILE]...` opens files; `--help` /
  `--version` supported; `--` forces remaining args to be treated as paths
- **Single window** — files opened from Explorer or the command line join
  the running window as tabs (can be turned off in Preferences)
- **In-app updates** — checks GitHub for new releases and installs them in
  place (see below)

*Atramentum* is Latin for ink. Until v0.4.0 the editor was called
**NotepadRust**. On first run, settings are migrated automatically from
`%APPDATA%\NotepadRust\` to `%APPDATA%\Atramentum\`.

## Download

Get `atramentum-windows.zip` from the
[latest release](https://github.com/alePani-70/atramentum-editor/releases/latest),
unzip it anywhere, and run `atramentum.exe`. There's no installer.

## In-app updates

Atramentum keeps itself up to date from this repository's
[GitHub Releases](https://github.com/alePani-70/atramentum-editor/releases):

- **Automatic:** about 5 seconds after start-up, and at most once a day, it
  checks for a new version, then downloads and installs it in the background.
  When that's done, **Restart to update** appears at the right of the menu bar.
  Click it, or keep working: the new version is used at the next start.
- **On demand:** **Help → Check for Updates…** shows the release notes and
  offers **Update now**, **Later** or **Skip this version**.
- **Program Files:** if the program folder needs administrator rights, the
  download is still automatic, and Windows asks for permission once when you
  click **Restart to update**. Keep Atramentum in a folder you can write to
  (e.g. `%LOCALAPPDATA%\Programs\Atramentum`) to avoid the prompt.
- **Safe:** the zip is verified against the release's SHA-256 checksum, and
  the previous version is restored if the swap fails. Restarting goes through
  the normal close flow (save prompts, session save).
- **Opting out:** **Settings → Preferences → Updates** turns off background
  installs (you're asked first) or automatic checks altogether.
- **Privacy:** a check is one anonymous request to the GitHub API. No
  personal data is sent.

Versions before 0.4.0 (NotepadRust) have no updater, so download the latest
release manually once. See [`Doc/Manual.md` → Updates](Doc/Manual.md#12-updates)
for the full user guide.

### Publishing a release

The updater reads `releases/latest` anonymously and only offers stable
releases whose tag (`vX.Y.Z`) is newer than the running version. So the repo
must stay public, and every release needs **both** assets produced by
`package.bat`:

```cmd
REM bump [workspace.package] version in Cargo.toml first
cargo test --workspace
cargo build --release
package.bat                  REM -> atramentum-windows.zip + .zip.sha256
git tag -a vX.Y.Z -m "Atramentum X.Y.Z" && git push origin master vX.Y.Z
gh release create vX.Y.Z atramentum-windows.zip atramentum-windows.zip.sha256 --latest
```

A release without the `.sha256` file is still announced, but users are sent
to the download page instead of getting an in-app install. Design details
are in [`UPDATE_SPEC.md`](UPDATE_SPEC.md).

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

Package a distributable zip (`atramentum-windows.zip`, plus its
`.sha256` checksum for the updater) from a release build. From PowerShell,
run it as `cmd /c "$PWD\package.bat"`:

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
| `atramentum` | Main binary — egui app shell, toolbars, menus, editor view, single-instance mode, in-app updater (`updater.rs`, `update_dialog.rs`) |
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
| [`UPDATE_SPEC.md`](UPDATE_SPEC.md) | Design of the in-app updater and the release contract it relies on |
| [`Doc/Manual.md`](Doc/Manual.md) | Full feature guide and keyboard shortcut reference |
| [`Doc/Formatter.md`](Doc/Formatter.md) | How document formatting works and which languages are supported |
| [`Doc/Themes.md`](Doc/Themes.md) | How to create and install custom colour themes |
| [`crates/nr-format/FORMATTERS.md`](crates/nr-format/FORMATTERS.md) | Developer guide for adding a new formatter |

### Custom themes

Drop a `.toml` file into `%APPDATA%\Atramentum\themes\`, following the same
structure as the built-in themes in `crates/nr-theme/assets/themes/`.
The theme manager picks it up at startup.


## Building on macOS

macOS is supported on Apple Silicon (see [`Doc/MacOS-Port-Study.md`](Doc/MacOS-Port-Study.md)).

```bash
cargo run                        # dev build
./package-macos.sh               # release .app in atramentum-dist-macos/ + zip + sha256
```

The bundle is ad-hoc signed, which is enough for local use. Files opened from
Finder arrive as Apple Events; `crates/atramentum/src/mac_open.rs` attaches
`application:openFiles:` to winit's delegate to receive them.

## System requirements

- Windows 10 or later (64-bit)
- [Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe)
  (the app warns on startup if it's missing)

## License

MIT — see [LICENSE](LICENSE).

# Porting Atramentum to macOS: Viability Study

> Status: study only, no code changed. Based on the source tree at v0.5.0
> (`655878e`), egui/eframe 0.24.1, winit 0.28.7.

## 1. Summary

**A macOS port is technically very feasible, and most of the code carries over.**
All the editor logic is plain Rust with no Windows dependencies: document
engine, undo, encodings, search, themes, config and formatters. The GUI is
egui, which already runs on macOS. The Windows-specific code is small and
mostly sits behind `#[cfg(windows)]` already.

The real work is not in the Rust code but in **how macOS works**:

1. **Opening files from Finder.** macOS hands files to an app through an
   Apple Event, not the command line, and egui's windowing layer (winit) does
   not forward that event. This needs a small Objective-C bridge.
2. **Keyboard conventions.** Cmd, Option and Ctrl mean different things on
   macOS than Ctrl and Alt on Windows. Today Cmd is treated as Ctrl
   everywhere, which is right for shortcuts but wrong for text navigation.
3. **Distribution.** The app must ship as an `.app` bundle. To be opened
   without warnings it must be code-signed and notarized, which requires a
   paid Apple Developer account ($99/year).
4. **The updater** is built around swapping a single `.exe`. On macOS it has to
   replace a whole signed `.app` bundle.

**Reuse:** about **95–97 % of the current Rust lines** run unchanged on macOS.
About 3–5 % need edits, and roughly **800–1,500 new lines** are needed, mostly
macOS glue and build scripts.

**Verdict:** worth doing **in two phases**. Phase 1 is a personal-use build on
your own Apple Silicon Mac, a few days of work. Decide on Phase 2 (signed,
notarized public release with auto-update) only if there is demand beyond your
own use. See [§10](#10-is-it-worth-it).

---

## 2. Current architecture and portability by crate

Line counts include tests (about 2,800 of the 17,209 lines are tests).

| Crate | Lines | Depends on | macOS status |
|---|---:|---|---|
| `nr-core` | 2,902 | ropey, serde | **100 % portable.** Pure Rust. The default line ending for new files is already LF. |
| `nr-search` | 748 | regex | **100 % portable.** |
| `nr-theme` | 705 | ecolor, toml | **100 % portable.** |
| `nr-config` | 1,111 | dirs, toml | **100 % portable.** `dirs::config_dir()` already resolves to `~/Library/Application Support/Atramentum`. Only comments and docs mention `%APPDATA%`. The legacy `NotepadRust` migration is harmless (the folder never exists on a Mac). |
| `nr-format` | 1,547 | serde_json, taplo | **Library: 100 % portable.** The Go formatter calls `gofmt`, which works if Go is installed. Two tests in `go.rs` spawn `cmd /C …` and fail on macOS; they need `sh -c` or a `#[cfg]`. |
| `atramentum` (GUI) | 10,196 | eframe/egui, rfd, arboard, ureq, winapi, winres | **Mostly portable.** See §2.1. |

All third-party GUI dependencies support macOS:
- `eframe`/`egui`: OpenGL through glow today. wgpu/Metal is available.
- `rfd`: native NSOpenPanel and NSSavePanel dialogs.
- `arboard`: NSPasteboard.
- `ureq`, `zip`, `sha2`, `walkdir`, `egui_commonmark` and `syntect`: platform-neutral.

### 2.1 Windows-specific code in the GUI crate

| Location | What it does | macOS action |
|---|---|---|
| `main.rs:6` | `windows_subsystem = "windows"` | Already ignored on macOS. Nothing to do. |
| `main.rs:27` `check_vc_runtime` | Shows an error box if the VC++ runtime DLL is missing | Already `#[cfg(windows)]`. Nothing to do. |
| `build.rs` | Embeds `app_icon.ico` with winres | Already `#[cfg(windows)]`. macOS needs an `.icns` file in the bundle instead (§3.2). |
| `Cargo.toml` | `winapi` and `winres` listed as unconditional dependencies | Move them to `[target.'cfg(windows)'.dependencies]` and `[target.'cfg(windows)'.build-dependencies]`. They compile to almost nothing elsewhere, but gating them is cleaner. |
| `single_instance.rs` | Loopback TCP hand-off plus a named Win32 mutex. The non-Windows `StartupLock::acquire()` is a no-op stub. | On macOS, LaunchServices already keeps a bundled app to one instance and sends new files to it as Apple Events. Keep the TCP server for command-line launches (`atramentum file.txt` from Terminal), and replace the stub with a file lock (`flock`) if needed. |
| `updater.rs` (662 lines) | Release check, download, sha256 check, unzip, then renames the running `.exe` to `.old` and relaunches | About 60 % is reusable (GitHub API, semver, sha256, download, zip). Asset names, the install step and the relaunch must be redone for `.app` bundles (§4.2). |
| `menu_bar.rs:419` | "Open Settings Folder" runs `explorer` directly | Reuse `open_in_explorer` (`editor_view.rs:50`), which already has a macOS `open` branch. |
| `editor_view.rs:50`, `:90` | Explore Folder and Open Terminal Here | **Already have macOS branches** (`open`, `open -a Terminal`). Nothing to do. |
| `editor_view.rs:26` `display_path` | Strips the `\\?\` prefix | Has no effect on macOS paths. Harmless. |
| Hardcoded `"Ctrl+…"` labels | About 20 strings in `menu_bar.rs` and `app_toolbars.rs` | Must show ⌘ ⌥ ⇧ ⌃ glyphs on macOS (§4.1). |

---

## 3. Blocking obstacles

These must be solved before a Mac user would accept the app as a real editor.

### 3.1 Opening files from Finder (Apple Events): the main technical hurdle

On Windows, double-clicking a file starts `atramentum.exe <path>`, and
`main.rs` reads the path from `argv`. **macOS does not do this.** It starts the
app (or reuses the running one) and sends an `application:openURLs:` Apple
Event to the app delegate. This covers:
- double-click in Finder
- "Open With"
- dropping a file on the Dock icon
- `open -a Atramentum file.txt`

winit, the windowing library under eframe, does not expose this event in the
version used here (0.28), and as far as known not in later versions either.
Without a fix:
- double-clicking a file opens Atramentum with an **empty window**
- file associations are useless

**Solution:** a small macOS-only module (about 100–200 lines) that uses
`objc2`/`objc2-app-kit` to add an `application:openURLs:` method to winit's
application delegate at startup. The method forwards the paths through a
channel and calls `ctx.request_repaint()`. The app already has exactly this
pattern for the single-instance server (`InstanceServer`, which feeds paths
into `AtramentumApp`), so the receiving side is reusable.

Risk: the hook depends on winit's internal delegate class name, so every
egui/winit upgrade must re-check it. Other egui and winit apps use the same
technique.

### 3.2 The app bundle

A Mac GUI app is a folder, `Atramentum.app/Contents/{MacOS,Resources,Info.plist}`.
You need:
- **`Info.plist`** with `CFBundleIdentifier` (for example
  `io.github.alepani70.atramentum`), the version, `CFBundleDocumentTypes` and
  `UTImportedTypeDeclarations` for the file types to associate (txt, md, rs,
  json, xml, toml, stg, gxp, …), `NSHighResolutionCapable`, and
  `LSMinimumSystemVersion`.
- **`AppIcon.icns`**, built from the existing `app_icon.png` with `iconutil`.
  A 1024 px source is better than 256 px for Retina.
- A build script, or `cargo-bundle`, to assemble it. On Windows, `package.bat`
  does this job. The Mac equivalent would be a `package-macos.sh`.

### 3.3 Gatekeeper, code signing and notarization

- Apple Silicon requires every native binary to be at least **ad-hoc signed**.
  The Rust toolchain does this automatically, so local builds run.
- A file **downloaded from the internet** gets the quarantine flag. An
  unsigned or ad-hoc-signed app is then blocked. Since **macOS 15 (Sequoia)**
  the old Control-click → Open bypass is gone: the user must go to System
  Settings → Privacy & Security → "Open Anyway", or run
  `xattr -dr com.apple.quarantine Atramentum.app`. That is acceptable for you
  and for technical users, but a poor first impression for anyone else.
- For a smooth public release you need:
  1. an **Apple Developer Program** membership ($99/year)
  2. a **Developer ID Application** certificate
  3. a signature with the hardened runtime: `codesign --options runtime`
  4. notarization with `xcrun notarytool submit`
  5. stapling with `xcrun stapler staple`

  All of this can run in CI with secrets stored in GitHub Actions.
- **App Translocation:** a quarantined app run straight from `~/Downloads` is
  run from a random read-only path, so the in-app updater cannot replace it.
  Users must move the app to `/Applications` first, which is the normal
  instruction anyway.

The App Store is **not** recommended. It requires sandboxing, which conflicts
with:
- open-folder browsing and Find in Files across arbitrary directories
- the terminal launcher and `gofmt`
- the self-updater

---

## 4. Required changes

### 4.1 Keyboard model

The current design treats Cmd as Ctrl (`app_actions.rs:22`,
`editor_view.rs:1079`, `editor_view.rs:1094`, and the Find/Replace bar in
`app_toolbars.rs:224`). This gives correct results for shortcuts but wrong
results for navigation.

| Action | Mac convention | Current behavior on a Mac |
|---|---|---|
| Save, Open, Copy, Find… | ⌘S, ⌘O, ⌘C, ⌘F | ✅ Works (Cmd is mapped to Ctrl) |
| Line start / end | ⌘← / ⌘→ | ❌ Jumps by word |
| Word left / right | ⌥← / ⌥→ | ❌ Not handled as word jump (Alt branch at `editor_view.rs:1148`) |
| Document start / end | ⌘↑ / ⌘↓ | ❌ Not handled |
| Delete word / to line start | ⌥⌫ / ⌘⌫ | ❌ Mapped to Ctrl semantics |
| Redo | ⇧⌘Z | ✅ Already bound. ⌘Y also works, which is harmless. |
| Move line up/down | ⌥↑ / ⌥↓ | ✅ Same as Windows (Alt) |
| Emacs keys in text | ⌃A, ⌃E, ⌃K… | ❌ Ctrl is folded into "Ctrl", so ⌃A selects all |
| Find/Replace "Replace All" | ⌘↩ | ✅ Works |

**Change:** add a platform layer in one place. A `fn nav_modifiers(&Modifiers)`
returns `word` and `line` flags per OS: on macOS, `word` is Option and `line`
is Cmd; elsewhere, `word` is Ctrl. In `action_for_key_event`, map only
`modifiers.command` to "Ctrl" on macOS, not the physical Ctrl key. The stored
keybinding format (`"Ctrl+S"`) can stay as is, with "Ctrl" read as "the
primary modifier". That keeps `keybindings.toml` files portable between
machines.

**Labels:** replace the hardcoded `"Ctrl+N"`-style strings with labels
generated from `Keybindings::chord_for_action`, which already exists and is
used by the Markdown preview. Format them per platform (`⌘N`, `⇧⌘S`, `⌥↑`).
This also fixes a small existing problem on Windows: menu labels do not
follow custom keybindings.

### 4.2 Updater

Reusable as is: version check, `evaluate_release`, `parse_sha256_file`,
download with size limits, zip extraction, the toast after update, and the
skipped-version logic.

To be redone for macOS:
- **Asset names per platform.** Today they are `atramentum-windows.zip`. Add
  `atramentum-macos.zip` (with the `.app` inside) and its `.sha256`, chosen
  with `cfg!(target_os)`. `UPDATE_SPEC.md` and the release checklist in
  `CLAUDE.md` must list both. A Windows client must keep working against
  releases that also contain Mac assets, which it does, because it looks up
  assets by name.
- **Install step.** Find the bundle root from `current_exe()`
  (`…/Atramentum.app/Contents/MacOS/atramentum`, three levels up). Extract the
  new bundle next to it. Unlike Windows, the running binary can be replaced
  directly, but replacing the *whole bundle* while running is safest done as:
  rename the old `.app` to a backup, rename the new one into place, relaunch
  with `open -n`, and delete the backup on the next start. The existing
  `.old` pattern carries over with a directory instead of a file.
- **Signature.** The downloaded bundle must be the signed and notarized one.
  Files fetched with `ureq` get no quarantine flag, so Gatekeeper does not
  re-prompt. Never modify files inside the bundle, or the signature breaks.
- **Write permission.** `can_write_install_dir` already exists. In
  `/Applications`, admin users can write and standard users cannot. Keep the
  existing "cannot update, download manually" fallback.
- **Alternative:** Sparkle 2, the standard Mac updater framework. It is more
  polished but needs Objective-C/Swift integration and an appcast feed. Not
  worth it for this app; extending the current updater keeps one design for
  both platforms.

### 4.3 Smaller changes

- `Cargo.toml`: gate `winapi` and `winres` to Windows targets.
- `menu_bar.rs:419`: call `open_in_explorer` instead of `explorer` directly.
- `nr-format/src/go.rs` tests: use `sh -c 'sleep 30'` and `echo` on Unix.
- **Close handling:** check that ⌘Q, the red close button and "Quit" in the
  app menu all go through the existing unsaved-changes prompt. winit installs
  a default app menu with Quit, which must not skip the prompt.
- **Docs and UI text:** replace `%APPDATA%\Atramentum\` with a per-platform
  path, `Explorer` with `Finder` where relevant, and the Settings note in
  `app_toolbars.rs:694` ("opened from Explorer…").
- **Single-instance:** test that `open file.txt` (Apple Event) and
  `atramentum file.txt` from Terminal (TCP hand-off) both reach the running
  window. Bringing the window to the front works differently on macOS: use
  `NSApp.activate`, through the viewport `Focus` command or objc2.
- **Release CI:** add a `macos-14` job next to the Windows build (§7).

---

## 5. macOS limitations (what will not feel native)

| Limitation | Impact | Mitigation |
|---|---|---|
| egui draws its **menu bar inside the window**; macOS apps use the global menu bar at the top of the screen. | Most visible "not a Mac app" sign. | Optional: build the global menu with the `muda` crate, which is used by Tauri, and route it to the existing `dispatch_action`. Hide the in-window menu on macOS. About 300–500 lines. |
| **No native text system.** egui draws its own text. | No system spell check, no Services menu, no ⌃⌘D dictionary lookup, no system text replacements. VoiceOver support is limited (AccessKit is partial in 0.24). | Accept. It is the same situation as on Windows. |
| **IME** (Japanese, Chinese, Korean input) | egui 0.24 IME support on macOS is basic. | Upgrade egui (0.28+ improved it). Matters only for CJK users. |
| **OpenGL is deprecated** on macOS. | Works today. Apple has not removed it but could. | Switch eframe to the `wgpu` renderer (Metal). One feature flag, but test the rendering. |
| **No AppKit look.** | Buttons, dialogs and scrollbars are egui-styled. File dialogs are native through rfd. | Accept. It is part of the app's identity and the same on Windows. |
| **Building for Mac requires a Mac.** | Cross-compiling from Windows needs the Apple SDK and is impractical. Signing needs Apple tools. | Use your Mac or GitHub's macOS runners. |
| **Testing burden.** | Every release needs a Mac smoke test: file associations, updater, keyboard. | A short manual checklist plus CI build and tests. |
| **Universal binary.** | Intel Macs need an x86_64 build. | `cargo build --target x86_64-apple-darwin` and `aarch64-apple-darwin`, then `lipo -create`. Doubles CI build time; trivial otherwise. |

## 6. macOS improvements and opportunities

- **Retina text.** egui scales by `pixels_per_point`, so text and icons are
  sharp on Retina screens without changes. Embedded icons should get
  higher-resolution versions.
- **Trackpad:** smooth scrolling works out of the box. Pinch-to-zoom can drive
  the existing `ZoomIn`/`ZoomOut` actions (egui reports `zoom_delta`).
- **Native full screen** and Split View work through the green button at no
  cost.
- **Dock and recent documents:** register opened files with
  `NSDocumentController` so they appear in the Dock menu and in "Open Recent".
- **Global menu bar** (see §5). Native-feeling once done.
- **Quick wins:** the "Open Terminal Here" feature already exists. An "Open in
  Finder" label matches Mac wording.
- **Market niche:** **Notepad++ has no macOS version**, and "Notepad++ for
  Mac" is a common search. A light, fast, Notepad++-style editor with GeneXus
  and StringTemplate highlighting is a distinct offering.
- **Apple Silicon performance:** Rust plus egui starts fast and stays small,
  a real advantage over Electron editors on battery.

---

## 6a. Native look and feel: how far can it go?

There are two routes to a more native Mac app. They trade native feel against
code reuse.

### Route A: keep egui and add native pieces (recommended first)

| Element | How | Effort |
|---|---|---|
| **Global menu bar** at the top of the screen | `muda` crate, wired to the existing `dispatch_action`; hide the in-window menu on macOS | 2–4 days |
| **Native title bar** (transparent, tabs drawn in the title area like Safari) | eframe viewport options for a transparent title bar and full-size content | 1 day |
| **File dialogs** | Already native through `rfd` | none |
| **Alerts** ("Save changes?") | `rfd::MessageDialog`, which uses the native macOS alert | ½ day |
| **Mac-like styling** | A theme preset with the system font (SF Pro), Mac spacing, rounded corners, the system accent color | 2–3 days |
| **Dock menu, recent documents, file associations** | Small Objective-C bridge using the `objc2` crates (see §3.1) | 2–3 days |
| **Native preferences window, toolbar, context menus** | Possible from Rust through `objc2-app-kit`, but tedious; mostly not worth it | 1–2 weeks |

The result looks roughly 70–80 % native, keeps about 96 % code reuse and a
single codebase, and costs 1–2 extra weeks. The in-window menu is the biggest
"not a Mac app" sign, so the global menu bar comes first.

What Route A **cannot** give: system spell check, the Services menu,
dictionary lookup (⌃⌘D), full VoiceOver support, and native text selection
and scrolling physics. Mac users notice these most in the text area.

### Route B: native Swift/AppKit interface over the Rust core

The Rust code becomes a library called from Swift, through **UniFFI**
(Mozilla) or **swift-bridge**. 1Password and Mozilla ship apps built this way.

| Code | Lines | Fate |
|---|---:|---|
| `nr-core`, `nr-search`, `nr-format`, `nr-theme`, `nr-config` | ~7,000 | Reused as is |
| `syntax_highlighter.rs` | ~1,700 | Reused after extraction. The tokenizer is plain Rust; egui appears only in 12 places, for colors and for building the laid-out text at the end. Move it into its own crate (say `nr-syntax`); this helps the Windows build too. |
| `updater.rs`, logic part | ~400 | Reused (release check, sha256, download) |
| Rest of the GUI crate (tabs, sidebar, toolbars, dialogs, menus, preferences, Markdown preview, editor view) | ~10,000 | Rewritten in Swift |

That keeps about **45–50 %** of the Rust code.

**The deciding choice is the text view:**

| Text view | Native feel | Reuse of `nr-core` |
|---|---|---|
| **NSTextView** (TextKit 2), as CotEditor does | Full: spell check, dictionary lookup, Services, Asian-language input, VoiceOver, native selection and scrolling | Partial. NSTextView keeps its own copy of the text, so either the two are kept in sync or NSTextView owns the text and Rust handles only search, formatting and encodings. Multi-cursor isn't built in. |
| **Custom view** drawn with Core Text, backed by the Rust buffer | Looks native, but input handling, Asian-language input and accessibility must be rebuilt | Full: the Rust buffer, multi-cursor and undo stay |

For a Notepad++-style editor (multi-cursor, column editing, large files) the
custom view fits better.

**Effort:** roughly **2–4 months part-time**. Afterwards there are two
interfaces to maintain (egui on Windows, AppKit on macOS), and every UI
feature gets built twice.

### Recommendation

1. **Start with Route A.** It gives most of the native feel for 1–2 extra
   weeks.
2. **Prepare for Route B cheaply:** extract the syntax highlighter into its
   own crate. The door to a Swift interface stays open without committing to
   it.
3. **Go fully native only if the Mac version gets real users** and they ask
   for spell check, Services or VoiceOver. At that point, a Swift interface
   over the Rust core with a custom text view is the right design.

---

## 7. Build, release and CI

| Step | Tool | Notes |
|---|---|---|
| Build | `cargo build --release --target aarch64-apple-darwin` (+ `x86_64-apple-darwin`) | Universal binary with `lipo`. |
| Bundle | `cargo-bundle` or a `package-macos.sh` that writes `Info.plist` | The script is easier to control for document types. |
| Icon | `iconutil -c icns AppIcon.iconset` | Generated from the PNG. |
| Sign | `codesign --deep --force --options runtime --sign "Developer ID Application: …"` | Needs the paid account. Ad-hoc (`--sign -`) for personal builds. |
| Notarize | `xcrun notarytool submit … --wait`, then `xcrun stapler staple` | About 1–10 minutes per release. |
| Package | `ditto -c -k --keepParent Atramentum.app atramentum-macos.zip` (plus an optional DMG through `create-dmg`) | Use `ditto`, not `zip`, to keep the extended attributes the signature needs. |
| Checksum | `shasum -a 256` → `atramentum-macos.zip.sha256` | Same format the updater already parses. |
| CI | GitHub Actions `macos-14` (Apple Silicon) | **Free for public repositories**, which this one is. Store the signing certificate and notary credentials as encrypted secrets. |

The release flow in `CLAUDE.md` would become: tag → CI builds both platforms →
`gh release create` with four assets (two zips, two `.sha256`). Doing the
macOS build in CI keeps your Windows release routine unchanged.

---

## 8. How much code is reused

**Method:** line counts per crate and file (`wc -l`), then each
platform-dependent site found with searches for `cfg(`, `winapi`,
`Command::new`, `explorer`, modifier handling and `"Ctrl+"` literals, and
judged by hand.

| Category | Lines (approx.) | Share of 17,209 |
|---|---:|---:|
| Library crates, unchanged (`nr-*`, except two Go tests) | 6,970 | 40.5 % |
| GUI crate, unchanged | ~9,600 | ~56 % |
| **Unchanged total** | **~16,570** | **~96 %** |
| Needs edits: updater install/relaunch (~250), keyboard and navigation handling (~120), labels (~40), menu/explorer and docs strings (~20), Go tests (~40), single-instance lock (~30) | ~500 | ~3 % |
| Already has macOS code paths (Explore Folder, Terminal) | ~60 | <1 % |

**New code to write:**

| Item | Approx. lines |
|---|---:|
| Apple Event `openURLs` bridge (objc2) | 100–200 |
| Platform modifier layer and ⌘ label formatter | 100–150 |
| macOS updater install path and asset selection | 150–250 |
| `package-macos.sh`, `Info.plist`, CI workflow | 150–250 |
| *Optional:* global menu bar with `muda` | 300–500 |
| *Optional:* recent documents / Dock integration | 50–100 |
| **Total** | **~550–950 required, up to ~1,450 with options** |

**Bottom line: about 96 % of the existing Rust code is reused unchanged.** The
port adds roughly 5–8 % new code, almost all of it thin platform glue. None of
the editor's core logic needs rewriting.

---

## 9. Effort and cost

Assumes your Apple Silicon Mac and part-time work.

| Phase | Scope | Effort |
|---|---|---:|
| **0. Smoke test** | `git clone`, `cargo run` on the Mac, check what breaks | ½ day |
| **1. Personal MVP** | Gate dependencies, keyboard layer and ⌘ labels, Settings Folder fix, Go tests, ad-hoc-signed `.app` with icon and `Info.plist`, Apple Event bridge for file associations | 3–5 days |
| **2. Public release** | Developer ID signing and notarization, universal binary, macOS CI job, updater for `.app`, docs and manual, release checklist | 1–2 weeks |
| **3. Polish (optional)** | Global menu bar (`muda`), recent documents, pinch zoom, wgpu renderer | 1 week |
| **Optional: egui upgrade** (0.24 → current) | Better IME and macOS fixes. Touches `app.rs`, the preview (the `egui_commonmark` pin) and styling. It also benefits Windows. | 1 week |

**Money:** $0 for phases 0–1. **$99/year** for the Apple Developer Program,
needed for phase 2. CI is free for a public repo.

**Ongoing cost:** every release needs a Mac smoke test of about 15 minutes, and
an eye on egui/winit upgrades because of the Apple Event hook.

---

## 10. Is it worth it?

**For you, Phase 1: yes, clearly.** You already own an Apple Silicon Mac, the
core reuse is about 96 %, and a usable personal build is a few days of work.
It also improves the Windows code: shortcut labels that follow custom
keybindings, and a cleaner platform layer.

**Public release (Phase 2): worth it if you want users beyond yourself.**

For:
- A real niche: Notepad++ users who move to a Mac have no direct equivalent.
- A small, fast native binary.
- Free CI and a modest yearly fee.
- Cross-platform makes the GitHub project more credible.

Against:
- The Mac editor market is crowded with good free or cheap options: CotEditor
  (free, native), BBEdit (free mode), Sublime Text, VS Code and Zed.
- An egui app will never feel fully native (in-window menu, no system text
  services).
- $99/year and a second platform to test before every release.

**Recommendation:**
1. Do Phase 0 and Phase 1 now, on your Mac, without paying anything.
2. Use it yourself for a few weeks. If it holds up, and especially once the
   Apple Event bridge and keyboard layer feel right, publish **unsigned**
   builds as "experimental macOS" assets, with the `xattr` instruction.
3. Pay for the Developer account and do the signed, auto-updating release only
   when people ask for it, for example GitHub issues or downloads of the
   experimental build.

---

## 11. Checklist

**Phase 0–1**
- [ ] Build and run on the Mac with `cargo run`. Note any compile errors.
- [ ] Gate `winapi`/`winres` in `crates/atramentum/Cargo.toml`.
- [ ] Fix the Go formatter tests to be platform-neutral. `cargo test --workspace` green on macOS.
- [ ] Platform modifier layer (`app_actions.rs`, `editor_view.rs`, `app_toolbars.rs`).
- [ ] Generated shortcut labels from `chord_for_action`, with ⌘ formatting on macOS.
- [ ] `menu_bar.rs`: Open Settings Folder through `open_in_explorer`.
- [ ] Check that ⌘Q and the close button go through the unsaved-changes prompt.
- [ ] `package-macos.sh`: `.app` bundle, `Info.plist` with document types, `.icns`.
- [ ] Apple Event `openURLs` bridge, feeding the existing open-files path.
- [ ] Manual test: double-click a file, "Open With", drop on the Dock icon, `open -a`, Terminal launch with a running instance.

**Phase 2**
- [ ] Apple Developer account, Developer ID certificate, notary credentials in CI secrets.
- [ ] GitHub Actions `macos-14` job: universal build, sign, notarize, staple, zip with `ditto`, sha256.
- [ ] Updater: per-platform asset names, bundle swap, relaunch with `open -n`, backup cleanup.
- [ ] Update `UPDATE_SPEC.md`, `README.md`, `Doc/Manual.md`, and the release section of `CLAUDE.md`.

**Phase 3 (optional; Route A in §6a)**
- [ ] Global menu bar through `muda`; hide the egui menu on macOS.
- [ ] Transparent title bar, native alerts through `rfd::MessageDialog`, a Mac-style theme preset.
- [ ] Extract the syntax highlighter into its own `nr-syntax` crate (keeps Route B open).
- [ ] Recent documents and Dock menu.
- [ ] Pinch-to-zoom.
- [ ] wgpu renderer; egui upgrade.

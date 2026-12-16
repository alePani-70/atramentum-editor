# In-App Update — Spec

**Status:** Implemented (`updater.rs`, `update_dialog.rs`) · **Target:** v0.4.0 · **Crate:** `atramentum` (new module `updater.rs`)

## Goal

The editor keeps itself up to date: it finds, downloads and installs newer GitHub
releases in the background, and only needs a restart to switch to them. The user can
opt out of background installs (then it asks first) or of automatic checks.

> Up to v0.6.1 every update needed a confirmation, the swap happened on exit, and an
> exe in a protected folder (`Program Files`) could only be updated by hand.

## 1. Source of truth

- Endpoint: `GET https://api.github.com/repos/alePani-70/atramentum-editor/releases/latest`
  (this endpoint already excludes drafts and pre-releases).
- Headers: `Accept: application/vnd.github+json`, `User-Agent: atramentum-updater`
  (GitHub rejects requests without a UA). Unauthenticated limit is 60 req/h per IP —
  plenty for the cadence below.
- Fields used: `tag_name`, `body` (release notes), `html_url`, and `assets[]`
  (`name`, `browser_download_url`, `size`).
- Release contract (enforced by the release checklist, §7):
  - tag = `v` + workspace `version` in `Cargo.toml` (e.g. `v0.4.0`);
  - asset `atramentum-windows.zip` (exe + `Doc/`, as produced by `package.bat`);
  - asset `atramentum-windows.zip.sha256` (hex digest, one line);
  - macOS: `atramentum-macos.zip` (the `Atramentum.app` bundle, as produced by
    `package-macos.sh`) and `atramentum-macos.zip.sha256`. The updater picks the
    pair for the running platform.

## 2. Version comparison

- Current: `env!("CARGO_PKG_VERSION")`.
- Remote: `tag_name` with a leading `v` stripped, parsed with the `semver` crate.
- An update is offered only if `remote > current` **and** `remote != settings.update.skipped_version`.
  A manual check ignores the skipped version (the user explicitly asked).
- Unparseable tags → treat as "no update" and log it; never prompt.

## 3. When it checks

| Trigger | Behaviour |
|---|---|
| Automatic | If `settings.update.auto_check` (default **true**) and the last check was more than 24 h ago, or `pending_version` is newer than the running version. First 5 s after launch, then re-evaluated hourly. Silent when there is nothing new or on error. With `auto_install` (default **true**) the update is downloaded and installed without asking (§5); otherwise the dialog (§4) opens. |
| **Help → Check for Updates…** | Always runs. Reports the result even when there is nothing new ("You're on the latest version 0.4.0") or on error. |

New settings in `nr-config::settings` (`UpdateSettings`, `#[serde(default)]` so old
`settings.toml` files still load):

```rust
pub struct UpdateSettings {
    pub auto_check: bool,                // default true
    pub auto_install: bool,              // default true
    pub last_check_unix: u64,            // default 0
    pub skipped_version: Option<String>, // default None
    pub pending_version: Option<String>, // default None; downloaded, needs elevation
}
```

## 4. Prompt (UI)

An egui modal window, "Update available":

- "Atramentum **0.4.0** is available — you have 0.3.0."
- Release notes (`body`) in a scrollable area of at most 300 px, rendered with the existing
  `markdown_preview` renderer.
- Buttons: **Update now** · **Later** · **Skip this version** · link "View on GitHub" (`html_url`).
- During the download, show a progress bar (bytes / `size`) and a **Cancel** button.
  The editor stays usable; the modal is non-blocking.

## 5. Update procedure

1. **Download** the zip to `%TEMP%\atramentum-update\<version>\` on a worker thread. A zip
   already there with the right hash (from an earlier session) is reused. A `lock` file
   opened without sharing keeps two windows from updating at the same time.
2. **Verify:** size == `size`, and SHA-256 matches the `.sha256` asset. Without a checksum
   asset nothing is installed; the dialog offers "Open download page".
3. **Install** (`install_package`), while the editor keeps running:
   - read the zip into memory, verify its SHA-256 again, and extract from that same buffer
     into `.atramentum-update\` in the install folder (rejecting `..` and absolute paths);
   - rename the running exe to `atramentum.exe.old` (Windows allows renaming, but not
     overwriting, a running exe) and move the new one into place; roll back on failure;
   - replace `Doc/` (best effort).
4. **Restart to update** appears in the menu bar. It sends a normal window close, so the
   save prompts and session save run; cancelling a prompt cancels the restart. `on_exit`
   shuts down the single-instance server **before** spawning the new exe with
   `--post-update=<old-version>`, or the new process would forward to the exiting one.
   Without a restart, the next normal launch simply runs the new version.
5. **Next launch:** delete `atramentum.exe.old`. With `--post-update`, show the toast
   "Updated to X" and delete the staging folder.

### macOS differences

- Step 3 replaces the whole bundle, not a single file: extract to
  `<bundle folder>/.atramentum-update/`, drop the `._*` AppleDouble files `ditto`
  stores extended attributes in, re-sign ad-hoc (`codesign --force --deep --sign -`,
  the release bundle is ad-hoc signed too), then rename `Atramentum.app` to
  `Atramentum.app.old` and move the new one into place (rollback on failure). A
  running bundle can be renamed and deleted freely.
- Step 4 restarts with `open -n <bundle> --args --post-update=<old version>`, so the
  new app starts through LaunchServices with the usual argv.
- Step 5 removes `Atramentum.app.old` instead of a file.
- No elevation path: `/Applications` is writable for admin users; anywhere else the
  folder must be writable or the install fails with a clear message.

**No write access** (probed by creating a file in the exe's folder): step 3 waits until the
user clicks **Restart to update**, so that the UAC prompt never appears unasked. The version
is stored in `pending_version`, so it's offered again at every start. The editor then runs
`atramentum.exe --apply-update <sha256> <zip>` with the `runas` verb and waits for its exit
code. That helper does only step 3, always on its own exe, and exits before loading any
settings. The zip is in a user-writable folder, which is why step 3 verifies and extracts
the same in-memory copy. The new version is started by the original, unelevated process.
Declining the prompt leaves everything as it was.

## 6. Implementation notes

- New dependencies: `ureq` (blocking, rustls, no async runtime), `semver`, `zip`, `sha2`;
  `serde_json` is probably already in the tree. Keep `default-features = false` where
  possible to keep the binary small.
- Threading: `std::thread::spawn` + `mpsc` channel to the app, like `single_instance.rs`.
  Call `ctx.request_repaint()` on every message. State enum in `update_dialog.rs`:
  `Idle | Checking | Available(Release) | Downloading | Ready | Installing | Installed | Failed`.
- Timeouts: 10 s connect / 30 s read for the API, no total timeout for the download
  (it has progress and Cancel).
- Privacy: the request carries no user data — only the generic UA and the public repo path.
- All failures are non-fatal: log them, and only surface them in the manual-check path or
  after the user clicked Update.

## 7. Release process changes

- `package.bat`: after zipping, write the hash:
  `certutil -hashfile atramentum-windows.zip SHA256` (lowercase hex, no newline) → `atramentum-windows.zip.sha256`
- Publish: `gh release create vX.Y.Z atramentum-windows.zip atramentum-windows.zip.sha256 --notes-file ...`
- macOS: `./package-macos.sh` writes `atramentum-macos.zip` + `.sha256` in the repo
  root. Attach both to the same release.
- Checklist: bump `Cargo.toml` version → build → package → tag must equal version.

## 8. Testing

- **Unit** (no network): version comparison (`0.3.0` vs `v0.4.0`, `v0.10.0`, garbage tags,
  skipped version), asset selection from a fixture `releases/latest` JSON,
  checksum parsing, and the zip path-traversal guard.
- **macOS:** unit tests cover the bundle swap, the execute bits and the rollback;
  `install_from_a_real_ditto_package` (ignored) swaps a real `package-macos.sh` zip
  and runs `codesign --verify` on the result.
- **Manual:** build locally with `version = "0.0.1"`, run from a scratch folder, and confirm
  you get prompt → download → swap → restart → toast, and that `.old` gets cleaned up.
  Repeat from `C:\Program Files` (UAC prompt: accept and decline) and with a corrupted `.sha256`
  (aborts cleanly).

## Out of scope

Code signing / Authenticode verification, delta updates,
pre-release channel, rollback UI.

# In-App Update — Spec

**Status:** Implemented (`updater.rs`, `update_dialog.rs`) · **Target:** v0.4.0 · **Crate:** `notepad-rust` (new module `updater.rs`)

## Goal

The editor checks GitHub for a newer release, tells the user, and — only if they
confirm — downloads it, swaps the executable and restarts with the session intact.

## 1. Source of truth

- Endpoint: `GET https://api.github.com/repos/alePani-70/notepad-rust/releases/latest`
  (this endpoint already excludes drafts and pre-releases).
- Headers: `Accept: application/vnd.github+json`, `User-Agent: notepad-rust-updater`
  (GitHub rejects requests without a UA). Unauthenticated limit is 60 req/h per IP —
  plenty for the cadence below.
- Fields used: `tag_name`, `body` (release notes), `html_url`, and `assets[]`
  (`name`, `browser_download_url`, `size`).
- Release contract (enforced by the release checklist, §7):
  - tag = `v` + workspace `version` in `Cargo.toml` (e.g. `v0.4.0`);
  - asset `notepad-rust-windows.zip` (exe + `Doc/`, as produced by `package.bat`);
  - asset `notepad-rust-windows.zip.sha256` (hex digest, one line).

## 2. Version comparison

- Current: `env!("CARGO_PKG_VERSION")`.
- Remote: `tag_name` with a leading `v` stripped, parsed with the `semver` crate.
- An update is offered only if `remote > current` **and** `remote != settings.update.skipped_version`.
  A manual check ignores the skipped version (the user explicitly asked).
- Unparseable tags → treat as "no update" and log it; never prompt.

## 3. When it checks

| Trigger | Behaviour |
|---|---|
| Startup | If `settings.update.auto_check` (default **true**) and the last check was more than 24 h ago. Runs 5 s after launch on a background thread. Silent when there is nothing new or on error. |
| **Help → Check for Updates…** | Always runs. Reports the result even when there is nothing new ("You're on the latest version 0.4.0") or on error. |

New settings in `nr-config::settings` (`UpdateSettings`, `#[serde(default)]` so old
`settings.toml` files still load):

```rust
pub struct UpdateSettings {
    pub auto_check: bool,                // default true
    pub last_check_unix: u64,            // default 0
    pub skipped_version: Option<String>, // default None
}
```

## 4. Prompt (UI)

An egui modal window, "Update available":

- "NotepadRust **0.4.0** is available — you have 0.3.0."
- Release notes (`body`) in a scrollable area of at most 300 px, rendered with the existing
  `markdown_preview` renderer.
- Buttons: **Update now** · **Later** · **Skip this version** · link "View on GitHub" (`html_url`).
- During the download, show a progress bar (bytes / `size`) and a **Cancel** button.
  The editor stays usable; the modal is non-blocking.

## 5. Update procedure (after "Update now")

1. **Download** `browser_download_url` to `%TEMP%\notepad-rust-update\<version>\`
   on the worker thread, streaming and reporting progress.
2. **Verify:** downloaded size == `size`, and SHA-256 matches the `.sha256` asset.
   On any mismatch, abort and show the error. If the checksum asset is missing,
   don't install; offer "Open download page" instead.
3. **Extract** `notepad-rust.exe` (and `Doc/`) from the zip with the `zip` crate. Reject
   entries containing `..` or absolute paths.
4. **Unsaved work:** run the same dirty-tab check as on window close. If the user cancels
   at this point, keep the downloaded files and stop. Then save the session so tabs reopen.
5. **Swap.** Windows won't let you overwrite a running exe, but it does let you rename one:
   - `current_exe()` → rename to `notepad-rust.exe.old`
   - move the new exe to the original path (same folder, so it's an atomic rename);
     if that fails, rename `.old` back (rollback)
   - replace `Doc/` next to the exe (best effort).
   - The `self_replace` crate does the same thing and can be used instead of hand-rolled code.
   *Implementation:* "Restart now" sends a normal window close, so the existing
   save prompts and session save run; `on_exit` then does steps 5–6. Cancelling a save
   prompt cancels the restart.
6. **Restart:** shut down the single-instance server and remove `instance.lock`
   **before** spawning, then spawn the new exe with `--post-update <old-version>` and exit.
   Otherwise the new process would forward its files to the old, exiting process.
7. **Next launch:** if `notepad-rust.exe.old` exists, delete it (retry silently on
   the next launch if it's still locked). With `--post-update`, show a toast:
   "Updated to 0.4.0".

**No write access** (e.g. the exe is in `Program Files`): detect it before step 1 by trying
to create a temp file in the exe's folder, and offer "Open download page" instead.

## 6. Implementation notes

- New dependencies: `ureq` (blocking, rustls, no async runtime), `semver`, `zip`, `sha2`;
  `serde_json` is probably already in the tree. Keep `default-features = false` where
  possible to keep the binary small.
- Threading: `std::thread::spawn` + `mpsc` channel to the app, like `single_instance.rs`.
  Call `ctx.request_repaint()` on every message. State enum in `app.rs`:
  `Idle | Checking | Available(Release) | Downloading{done,total} | Ready | Failed(String)`.
- Timeouts: 10 s connect / 30 s read for the API, no total timeout for the download
  (it has progress and Cancel).
- Privacy: the request carries no user data — only the generic UA and the public repo path.
- All failures are non-fatal: log them, and only surface them in the manual-check path or
  after the user clicked Update.

## 7. Release process changes

- `package.bat`: after zipping, write the hash:
  `powershell "(Get-FileHash notepad-rust-windows.zip -Algorithm SHA256).Hash.ToLower() | Set-Content -NoNewline notepad-rust-windows.zip.sha256"`
- Publish: `gh release create vX.Y.Z notepad-rust-windows.zip notepad-rust-windows.zip.sha256 --notes-file ...`
- Checklist: bump `Cargo.toml` version → build → package → tag must equal version.

## 8. Testing

- **Unit** (no network): version comparison (`0.3.0` vs `v0.4.0`, `v0.10.0`, garbage tags,
  skipped version), asset selection from a fixture `releases/latest` JSON,
  checksum parsing, and the zip path-traversal guard.
- **Manual:** build locally with `version = "0.0.1"`, run from a scratch folder, and confirm
  you get prompt → download → swap → restart → toast, and that `.old` gets cleaned up.
  Repeat with a read-only folder (fallback path) and with a corrupted `.sha256`
  (aborts cleanly).

## Out of scope

Code signing / Authenticode verification, delta updates, silent background installs,
pre-release channel, rollback UI.

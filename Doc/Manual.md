# Atramentum — User Manual

Atramentum is a fast, native text editor built with Rust.  This manual covers
every feature available in the current release.

*Atramentum* is Latin for **ink**.  Until version 0.4.0 the editor was called
**NotepadRust**; see [Renamed from NotepadRust](#renamed-from-notepadrust) if
you are upgrading.

---

## Table of Contents

1. [Getting started](#1-getting-started)
2. [Tabs and documents](#2-tabs-and-documents)
3. [Editing text](#3-editing-text)
4. [Selection](#4-selection)
5. [Find and replace](#5-find-and-replace)
6. [Navigation](#6-navigation)
7. [View options](#7-view-options)
8. [Formatting documents](#8-formatting-documents)
9. [Language and encoding](#9-language-and-encoding)
10. [Sidebar and file explorer](#10-sidebar-and-file-explorer)
11. [Settings and themes](#11-settings-and-themes)
12. [Updates](#12-updates)
13. [Complete keyboard shortcut reference](#13-complete-keyboard-shortcut-reference)

---

## 1. Getting started

### Opening files

| Method | How |
|---|---|
| From the menu | File → Open… |
| From the command line | `atramentum.exe path/to/file.txt` |
| Windows Explorer | Right-click a file → Open with → Atramentum |
| Drag and drop | Drag one or more files onto the editor window |

Multiple file paths can be passed on the command line; each opens in its own tab.
Use `--` before a path that starts with a dash, `--help` for usage, and
`--version` to print the version.

### Single window

When Atramentum is already running, opening a file from Windows Explorer or the
command line adds it as a tab to the existing window and brings that window to
the front, instead of starting a second copy.  Selecting several files in
Explorer and opening them together also ends up in one window.

To get a separate window per launch instead, turn off **Open files in the
existing window** in **Settings → Preferences**.

### Saving files

| Action | Shortcut |
|---|---|
| Save | Ctrl+S |
| Save As | Ctrl+Shift+S |

A dot indicator on the tab title shows unsaved changes.  Closing a modified tab
shows a confirmation dialog offering to Save, Don't Save, or Cancel.

### External changes (file monitoring)

Atramentum watches every open file for changes made by other programs —
like Notepad++'s "File Status Auto-Detection" and Visual Studio's "Detect when
file is changed outside the environment".  Files are polled once per second
and re-checked immediately when the window regains focus.

- **No unsaved changes:** the file is reloaded silently and a status message
  confirms the reload (like Visual Studio's "Auto-load changes, if saved").
- **Unsaved changes:** a dialog asks whether to **Reload** (discarding your
  edits) or **Ignore** (keep editing; you won't be asked again until the file
  changes once more).
- **File deleted on disk:** a dialog offers **Keep in Editor** (the buffer
  stays open) or **Close Tab**.

A reload preserves the cursor position and can be undone with Ctrl+Z.

---

## 2. Tabs and documents

### Opening and closing

| Action | Shortcut / location |
|---|---|
| New document | Ctrl+N |
| Open file | Ctrl+O |
| Open folder | Ctrl+Shift+O |
| Close active tab | Ctrl+W |
| Close all tabs | File → Close All |
| Open recent file | File → Open Recent |

Close All checks every tab for unsaved changes and stops at the first modified
file to ask what to do.  Respond to the dialog, then choose Close All again to
continue with the remaining tabs.

### Switching tabs

Click any tab in the tab bar to make it active.  The active tab's title is
highlighted.  Middle-click a tab to close it, and hover over a tab to see the
file's full path as a tooltip.

### Tab context menu

Right-click a tab for more actions:

| Action | Effect |
|---|---|
| Close | Close this tab (asks if unsaved) |
| Close Others | Close every other tab |
| Close All | Close all tabs (asks for each unsaved one) |
| Copy Path | Copy the file's full path to the clipboard |
| Explore Folder | Open File Explorer at the file's folder |
| Open Terminal Here | Open a PowerShell window at the file's folder |

Copy Path, Explore Folder, and Open Terminal Here are greyed out for documents
that have never been saved (there is no path on disk yet).

### Recent files

The last files you opened appear in File → Open Recent.  Choose Clear Recent at
the bottom of that submenu to remove the history.

---

## 3. Editing text

### Basic editing

| Action | Shortcut |
|---|---|
| Type text | Just type |
| New line | Enter |
| Indent | Tab |
| Undo | Ctrl+Z |
| Redo | Ctrl+Y  or  Ctrl+Shift+Z |
| Cut | Ctrl+X |
| Copy | Ctrl+C |
| Paste | Ctrl+V |
| Delete character forward | Delete |
| Delete character backward | Backspace |

### Line operations

| Action | Shortcut |
|---|---|
| Duplicate line | Ctrl+D |
| Delete line | Ctrl+Shift+K |
| Move line up | Alt+↑ |
| Move line down | Alt+↓ |

### Word operations

| Action | Shortcut |
|---|---|
| Delete word to the left | Ctrl+Backspace |
| Delete word to the right | Ctrl+Delete |
| Delete to line start | Ctrl+Shift+Backspace |
| Delete to line end | Ctrl+Shift+Delete |

### Auto-indent

When you press **Enter** the new line is automatically indented to match the
depth of the line above.

### Tab behaviour

By default the **Tab** key inserts spaces.  Whether it inserts a tab character
or spaces, and how many spaces per level, is controlled per document in
Settings → Preferences.

---

## 4. Selection

Hold **Shift** with any cursor movement key to extend the selection.

| Action | Shortcut |
|---|---|
| Select all | Ctrl+A |
| Select to line start | Shift+Home |
| Select to line end | Shift+End |
| Select word left | Ctrl+Shift+← |
| Select word right | Ctrl+Shift+→ |
| Select to document start | Ctrl+Shift+Home |
| Select to document end | Ctrl+Shift+End |
| Select page up | Shift+Page Up |
| Select page down | Shift+Page Down |
| Click and drag | Mouse |

The selection is highlighted with a coloured background.  Cut, Copy, and Delete
all operate on the current selection.

---

## 5. Find and replace

Open the find/replace bar with **Ctrl+F** or **Ctrl+H** (both open the same bar).

| Action | Shortcut |
|---|---|
| Open find bar | Ctrl+F |
| Open replace bar | Ctrl+H |
| Find next match | F3 |
| Find previous match | Shift+F3 |
| Replace all | Button in the bar |
| Close find bar | Escape |

Type in the **Find** field and press Enter or F3 to jump to the next occurrence.
The match is highlighted and the editor scrolls to keep it visible.

Replace All substitutes every occurrence in the document in a single undoable
step — pressing Ctrl+Z restores the original text.

---

## 6. Navigation

### Cursor movement

| Action | Shortcut |
|---|---|
| Move left / right | ← / → |
| Move up / down | ↑ / ↓ |
| Jump word left | Ctrl+← |
| Jump word right | Ctrl+→ |
| Jump to line start | Home |
| Jump to line end | End |
| Jump to document start | Ctrl+Home |
| Jump to document end | Ctrl+End |
| Page up / down | Page Up / Page Down |

### Go to line

Open the Go To dialog with **Ctrl+G**, type a line number, and press Enter.

---

## 7. View options

### Zoom

| Action | Shortcut |
|---|---|
| Zoom in | Ctrl++ |
| Zoom out | Ctrl+- |
| Reset zoom | Ctrl+0 |

### Toggles (View menu)

| Toggle | Notes |
|---|---|
| Sidebar | Ctrl+Shift+L |
| Toolbar | — |
| Status Bar | — |
| Word Wrap | Wraps long lines within the viewport |
| Line Numbers | Gutter on the left of the editor |

Word Wrap and Line Numbers do not have default keyboard shortcuts; toggle them
from the View menu or from **Settings → Preferences**.

All toggles are checkboxes — click once to enable, again to disable.

### Themes

View → Theme lists all available colour themes.  The active theme is shown with
a bullet.  Themes affect the editor background, text colours, selection, and
syntax highlighting.

---

## 8. Formatting documents

**Format Document** re-indents and prettifies the active document for supported
languages.

| Method | Shortcut |
|---|---|
| Menu | Edit → Format Document |
| Keyboard | Alt+Shift+F |

### Supported languages

| Language | File extensions |
|---|---|
| JSON | `.json` |
| XML | `.xml` |
| HTML | `.html`, `.htm` |

Formatting is fully undoable — press **Ctrl+Z** to revert to the original text.

If the document is already correctly formatted the status bar shows
*Already formatted* and nothing is changed.

If the document contains a syntax error the status bar shows a parse error
message and the document is left unchanged.

### Setting the language manually

If the editor does not detect the right language from the file extension you can
set it by opening the **Language** menu and choosing from Programming, Data, or
Markup submenus.  This also affects syntax highlighting and which formatter is
used.

---

## 9. Language and encoding

### Language detection

The language is detected automatically from the file extension when a file is
opened.  Use the **Language** menu to override it for the active document.

### Encoding

Atramentum auto-detects the file encoding when opening:

| Encoding | Detection method |
|---|---|
| UTF-8 | Valid UTF-8 byte sequence |
| UTF-8 with BOM | `EF BB BF` byte-order mark |
| UTF-16 LE | `FF FE` BOM |
| UTF-16 BE | `FE FF` BOM |
| UTF-32 LE / BE | 4-byte BOM |
| Windows-1252 (ANSI) | Fallback for non-UTF-8 files |

The detected encoding is shown in the status bar.  The **Encoding** menu lets
you convert the document: choosing a different encoding marks the document as
modified, and the next save writes the file in the newly selected encoding.

---

## 10. Sidebar and file explorer

The sidebar is hidden by default. It appears automatically as soon as a folder
is opened, and it is hidden again when the folder is closed.

Toggle the sidebar at any time with **Ctrl+Shift+L** or View → Sidebar, or click
the **✕** button at the right end of the sidebar's tab row. This lets you force
the sidebar on or off regardless of whether a folder is open.

### Explorer panel

Open a folder with **Ctrl+Shift+O** or File → Open Folder.  The folder tree
appears in the Explorer panel.  Close the workspace with File → Close Folder;
this also hides the sidebar.  Click a directory to expand it; click a file to
open it in a new tab.

### Search panel and Find in Files

Open the Find in Files dialog with **Ctrl+Shift+F**.  Type a query and press
Enter.  The dialog lets you:

- **Folder** — choose the directory to search (defaults to the open folder);
  use the **...** button to browse for a different directory.
- **Match case** — only find text with the same upper/lower case (shared
  with the Find bar's case toggle).
- **Whole word** — only find matches that are not preceded or followed by a
  letter, digit or underscore (so `id` does not match inside `idx` or
  `my_id`).  Works the same way in regular-expression mode.
- **Regular expression** — treat the query as a regular expression (Rust
  regex syntax, e.g. `fn \w+\(`, `TODO|FIXME`).  `^` and `$` match at the
  start and end of every line, in LF and CRLF files alike.  An invalid
  expression is reported in the dialog, which stays open so you can fix it.
  Matches of empty text (e.g. from `a*`) are not listed.
- **Search subfolders** — also search child directories (on by default).
- **Skip hidden files and files excluded by .gitignore** — on by default.
  Skips hidden files and folders and anything a `.gitignore` or `.ignore`
  file excludes (for example build output such as `target/`), which makes
  searches in code projects much faster.  Turn it off to search everything.
  Version-control folders (`.git`, `.svn`, `.hg`) are never searched.
- **File types** — by default all supported source and text files are
  searched.  Add extra types as a comma-separated list (e.g. `ini,gxp`),
  or enter `*` to search every file.

Results are shown in the **Results** tab of the sidebar as they are found
(the search runs in the background): the file name, line number, and a
preview of the matching line.  Click a result to jump to that position.
When the search ends the list is sorted by file and line, and the status bar
shows how many matches and files were found and how many files were
searched.

Files are read with the same encoding detection the editor uses when it
opens a file, so UTF-8, UTF-8 with BOM, UTF-16 and Windows-1252 (ANSI) files
are all searched, and the line and column of each result match what the
editor shows.  Files the search cannot read are counted in the status bar,
never dropped silently: binary files (a NUL byte in the first 8,000 bytes),
files over 64 MB, and unreadable files.  At most 10,000 matches are listed;
the status bar says so when the limit is reached.

---

## 11. Settings and themes

Open the preferences dialog with **Settings → Preferences**.

| Setting | Description |
|---|---|
| Font size | Editor text size in points |
| Tab size | Number of spaces per indent level |
| Use spaces | Insert spaces instead of a tab character |
| Word wrap | Wrap long lines (also in View menu) |
| Line numbers | Show / hide the line number gutter |
| Highlight current line | Tint the line the cursor is on |
| Theme | Active colour theme |
| Open files in the existing window | Files opened from Explorer or the command line join the running window (see [Single window](#single-window)) |

Settings are saved automatically and restored the next time the editor launches.

### Opening the settings folder

Settings → Open Settings Folder opens the directory where configuration files
are stored.  You can edit theme files and configuration TOML files directly.

---

## 12. Updates

Atramentum can update itself from its GitHub releases page
(<https://github.com/alePani-70/atramentum-editor/releases>).

### Checking for updates

- **Automatically:** about 5 seconds after start-up, at most once every 24
  hours (also while the editor stays open).  A new version is downloaded and
  installed in the background, see below.  If nothing new is available, or
  something fails (for example, you're offline), nothing is shown.
- **Manually:** **Help → Check for Updates…** checks immediately.  A
  notification tells you either that you're on the latest version or that the
  check failed (the status bar shows the reason).

Only stable releases newer than the version you're running are offered.  The
running version is shown in **Help → About Atramentum**, and by
`atramentum.exe --version`.

### Background updates

1. The release package is downloaded while you work and verified against the
   SHA-256 checksum published with the release.
2. The new version replaces `atramentum.exe` (and the `Doc` folder) in place.
   The running editor isn't affected.
3. **Restart to update** appears at the right end of the menu bar.  Click it to
   switch now, or ignore it: the new version is used the next time you start
   Atramentum.

Restarting closes the editor the usual way: you are asked to save any unsaved
changes (choosing **Cancel** there cancels the restart too), your session is
saved, and your files are reopened in the new version, with a notification such
as *Updated to 0.7.0 (from 0.6.1)*.

### Program Files and other protected folders

If Atramentum is in a folder that needs administrator rights, such as
`C:\Program Files`, updates are still downloaded in the background, but Windows
must ask for your permission to install them.  That happens only when you click
**Restart to update**.  If you decline, nothing changes and you can click it
again later, also after restarting the editor.

To update without any prompt, keep Atramentum in a folder you can write to, for
example `%LOCALAPPDATA%\Programs\Atramentum`.

### The update dialog

**Help → Check for Updates…** opens the **Software Update** dialog when a newer
version is available.  Automatic checks open it too if background installation
is turned off.  It shows the new version number and its release notes, with
these choices:

| Button | What it does |
|---|---|
| **Update now** | Downloads and installs the update, then offers **Restart now** |
| **Later** | Closes the dialog. **Help → Check for Updates…** reopens it |
| **Skip this version** | Automatic checks won't offer this version again; a newer one will still be offered. A manual check always shows the latest version, even a skipped one |
| **View on GitHub** | Opens the release page in your browser |

During the download, a progress bar is shown; **Cancel** stops it and **Hide**
closes the dialog without stopping it.  If the download is damaged or can't be
installed, nothing is changed and the dialog shows the error, with **Retry** and
**Open download page**.

The previous executable is kept as `atramentum.exe.old` and removed at the next
start (in a protected folder, it stays until the next update replaces it).  If
replacing the executable fails, the old version is restored, so you're never
left without a working editor.

If a release has no checksum file, it can't be installed automatically, and the
dialog offers **Open download page** instead.

### Update settings

**Settings → Preferences… → Updates** has two options:

- **Check for updates automatically**
- **Download and install updates in the background** – turn this off to be asked
  first.

They are stored in the `[update]` section of `settings.toml` (**Settings → Open
Settings Folder**).  Close Atramentum before editing the file:

```toml
[update]
auto_check = false        # don't check automatically (Help menu still works)
auto_install = false      # ask before downloading and installing
skipped_version = "0.5.0" # set by "Skip this version"; delete the line to undo
last_check_unix = 0       # time of the last successful check, managed by the app
pending_version = "0.7.0" # downloaded, waiting for permission, managed by the app
```

### Privacy

An update check is a single anonymous request to the GitHub API for the
latest release.  No personal data, file names or usage information is sent.

### Renamed from NotepadRust

Version 0.4.0 renamed the editor from NotepadRust to Atramentum:

| | Before | Now |
|---|---|---|
| Executable | `notepad-rust.exe` | `atramentum.exe` |
| Settings folder | `%APPDATA%\NotepadRust\` | `%APPDATA%\Atramentum\` |
| Release package | `notepad-rust-windows.zip` | `atramentum-windows.zip` |

On its first start, Atramentum copies your settings, session, keybindings and
custom themes from the old folder.  The old folder isn't changed or deleted, so
you can remove it yourself once you're happy.  Versions before 0.4.0 have no
updater: download the latest release manually once.

---

## 13. Complete keyboard shortcut reference

### File

| Action | Shortcut |
|---|---|
| New | Ctrl+N |
| Open | Ctrl+O |
| Open Folder | Ctrl+Shift+O |
| Save | Ctrl+S |
| Save As | Ctrl+Shift+S |
| Close tab | Ctrl+W |
| Close Folder | — |
| Exit | Alt+F4 |

### Edit

| Action | Shortcut |
|---|---|
| Undo | Ctrl+Z |
| Redo | Ctrl+Y  or  Ctrl+Shift+Z |
| Cut | Ctrl+X |
| Copy | Ctrl+C |
| Paste | Ctrl+V |
| Select All | Ctrl+A |
| Duplicate line | Ctrl+D |
| Delete line | Ctrl+Shift+K |
| Delete word left | Ctrl+Backspace |
| Delete word right | Ctrl+Delete |
| Delete to line start | Ctrl+Shift+Backspace |
| Delete to line end | Ctrl+Shift+Delete |
| Format Document | Alt+Shift+F |

### Search

| Action | Shortcut |
|---|---|
| Find | Ctrl+F |
| Replace | Ctrl+H |
| Find Next | F3 |
| Find Previous | Shift+F3 |
| Find in Files | Ctrl+Shift+F |
| Go To Line | Ctrl+G |

### View

| Action | Shortcut |
|---|---|
| Toggle Sidebar | Ctrl+Shift+L |
| Zoom In | Ctrl++ |
| Zoom Out | Ctrl+- |
| Reset Zoom | Ctrl+0 |

### Cursor movement

| Action | Shortcut |
|---|---|
| Left / Right | ← / → |
| Up / Down | ↑ / ↓ |
| Word left / right | Ctrl+← / Ctrl+→ |
| Line start / end | Home / End |
| Document start / end | Ctrl+Home / Ctrl+End |
| Page up / down | Page Up / Page Down |
| Move line up / down | Alt+↑ / Alt+↓ |

Add **Shift** to any movement shortcut to extend the selection.

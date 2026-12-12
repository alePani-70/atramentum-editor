# Atramentum

A fast, native text editor for Windows, built with Rust. There's nothing to install: just run
the executable. The only runtime dependency is the Visual C++ Redistributable.

*Atramentum* is Latin for **ink**: the black writing ink of Roman scribes, later made from
iron salts as iron-gall ink. The icon's motto, *scripta manent* ("written words remain"),
comes from the same tradition.

> **Formerly NotepadRust.** Version 0.4.0 renamed the editor. The executable is now
> `atramentum.exe` and settings live in `%APPDATA%\Atramentum\`. On its first launch,
> Atramentum copies your old settings, session, keybindings and custom themes over from
> `%APPDATA%\NotepadRust\` automatically. The old folder is left untouched.

## Running

Double-click `atramentum.exe`, or launch it from the command line:

```
atramentum.exe [file ...]
```

Multiple files can be passed; each opens in its own tab. You can also drag files onto the
editor window, or right-click any file in Windows Explorer and choose **Open with →
Atramentum**.

When Atramentum is already running, files opened from Explorer or the command line are
added as tabs to that window rather than opening a new one (configurable; see the Manual).

## Updates

Atramentum keeps itself up to date. At most once a day, a few seconds after it starts, it
checks GitHub for a new release, then downloads, verifies and installs it in the background.
When **Restart to update** appears at the right of the menu bar, click it to switch to the new
version right away, or keep working and get it the next time you start the editor. If
Atramentum is in a protected folder such as `Program Files`, Windows asks for permission when
you click the button. You can also check at any time with **Help → Check for Updates…**.

See **Manual.md → Updates** for details, including how to turn off automatic checks.

> Updating from 0.3.0 or earlier (NotepadRust)? Those versions have no updater. Download the
> latest release once from
> <https://github.com/alePani-70/atramentum-editor/releases/latest>. From then on, updates
> install from inside the editor.

## System requirements

- Windows 10 or later (64-bit)
- The Visual C++ Redistributable (the app warns on startup if it's missing)
- An internet connection only for checking and downloading updates

## Feature highlights

- **Multi-document tabs** with unsaved-change indicators
- **Syntax highlighting** for Rust, Python, JavaScript/TypeScript, Go, Java, C/C++, C#, PHP,
  CSS, TOML, JSON, YAML, XML, HTML, SQL, Markdown, StringTemplate and GeneXus
- **Find and replace** with optional regex support, plus background **Find in Files**
- **Format document**: pretty-print JSON, XML, HTML and more with one keystroke (`Alt+Shift+F`)
- **Markdown preview**
- **19 built-in colour themes**, or add your own
- **File explorer sidebar**
- **Multiple encoding support**: UTF-8, UTF-16, Windows-1252 and more
- **Session restore**: reopens the files you had open last time
- **Single window**: files opened from Explorer join the running window
- **In-app updates** from GitHub, verified with a SHA-256 checksum

## Settings location

All configuration is stored in:

```
%APPDATA%\Atramentum\
```

You can open this folder directly from **Settings → Open Settings Folder** inside the editor.

## Documentation

| File | Contents |
|---|---|
| `Manual.md` | Full feature guide (including updates) and keyboard shortcut reference |
| `Formatter.md` | How document formatting works and which languages are supported |
| `Themes.md` | How to create and install custom colour themes |

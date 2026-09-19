# NotepadRust

A fast, native text editor for Windows built with Rust.  No installation required — just run
the executable.  The only runtime dependency is the Visual C++ Redistributable.

## Running

Double-click `notepad-rust.exe`, or launch it from the command line:

```
notepad-rust.exe [file ...]
```

Multiple files can be passed; each opens in its own tab.  You can also drag files onto the
editor window, or right-click any file in Windows Explorer and choose **Open with →
NotepadRust**.

## System requirements

- Windows 10 or later (64-bit)
- The Visual C++ Redistributable is required (the app warns on startup if it's missing)

## Feature highlights

- **Multi-document tabs** with unsaved-change indicators
- **Syntax highlighting** for Rust, Python, JavaScript/TypeScript, Go, Java, C/C++, C#, PHP,
  CSS, TOML, JSON, YAML, XML, HTML, SQL, and Markdown
- **Find and replace** with optional regex support
- **Format document** — pretty-print JSON, XML, and HTML with one keystroke (`Alt+Shift+F`)
- **Multiple colour themes** — choose from 13 built-in themes or add your own
- **File explorer sidebar** and cross-file search
- **Multiple encoding support** — UTF-8, UTF-16, Windows-1252, and more
- **Session restore** — reopens the files you had open last time

## Settings location

All configuration is stored in:

```
%APPDATA%\NotepadRust\
```

You can open this folder directly from **Settings → Open Settings Folder** inside the editor.

## Documentation

| File | Contents |
|---|---|
| `Manual.md` | Full feature guide and keyboard shortcut reference |
| `Formatter.md` | How document formatting works and which languages are supported |
| `Themes.md` | How to create and install custom colour themes |

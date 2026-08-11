//! NotepadRust - A fast, native text editor with syntax highlighting
//!
//! This is the main entry point for the NotepadRust application.
//! It initializes the egui framework and launches the editor.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_actions;
mod app_toolbars;
mod editor_view;
mod icons;
mod menu_bar;
mod sidebar;
mod status_bar;
mod syntax_highlighter;

use eframe::NativeOptions;
use std::path::PathBuf;

/// Check whether the Visual C++ runtime is available on Windows.
/// If it is missing, show a message and exit gracefully.
#[cfg(windows)]
fn check_vc_runtime() {
    use std::ffi::CString;
    use winapi::um::libloaderapi::LoadLibraryA;
    use winapi::um::winuser::{MessageBoxA, MB_ICONERROR, MB_OK};

    let dll = CString::new("vcruntime140.dll").unwrap();
    let handle = unsafe { LoadLibraryA(dll.as_ptr()) };
    if handle.is_null() {
        let title = CString::new("NotepadRust").unwrap();
        let msg = CString::new(
            "Microsoft Visual C++ Redistributable is required to run NotepadRust.\r\n\r\n\
             Please download and install it from:\r\n\
             https://aka.ms/vs/17/release/vc_redist.x64.exe",
        )
        .unwrap();
        unsafe {
            MessageBoxA(
                std::ptr::null_mut(),
                msg.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    check_vc_runtime();

    // Initialize logging
    tracing_subscriber::fmt::init();

    // Load session to restore window geometry
    let config = nr_config::ConfigManager::new();
    let window = &config.session.window;

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([window.width, window.height])
        .with_min_inner_size([400.0, 300.0])
        .with_drag_and_drop(true);
    if window.maximized {
        viewport = viewport.with_maximized(true);
    } else {
        viewport = viewport.with_position([window.pos_x, window.pos_y]);
    }

    let options = NativeOptions {
        viewport,
        ..Default::default()
    };

    // Collect any file paths passed on the command line (e.g. from Windows
    // Explorer "Open With").
    let initial_files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    // Launch the application
    eframe::run_native(
        "NotepadRust",
        options,
        Box::new(move |cc| Box::new(app::NotepadRustApp::new(cc, initial_files))),
    )
}

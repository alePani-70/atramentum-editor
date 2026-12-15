//! Atramentum - A fast, native text editor with syntax highlighting
//!
//! This is the main entry point for the Atramentum application.
//! It initializes the egui framework and launches the editor.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_actions;
mod app_toolbars;
mod editor_view;
mod folder_search;
mod icons;
#[cfg(target_os = "macos")]
mod mac_open;
mod markdown_preview;
mod menu_bar;
#[cfg(target_os = "macos")]
mod native_menu;
mod platform;
mod sidebar;
mod single_instance;
mod status_bar;
mod syntax_highlighter;
mod update_dialog;
mod updater;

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
        let title = CString::new("Atramentum").unwrap();
        let msg = CString::new(
            "Microsoft Visual C++ Redistributable is required to run Atramentum.\r\n\r\n\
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

/// Parsed command-line arguments.
enum CliArgs {
    /// Run the app, opening these files.
    Open(Vec<PathBuf>),
    /// Print help text and exit.
    Help,
    /// Print the version and exit.
    Version,
}

/// Parse command-line arguments. Everything after `--` is treated as a file
/// path; unknown options are ignored rather than opened as documents.
fn parse_cli_args(args: &[std::ffi::OsString]) -> CliArgs {
    let mut files = Vec::new();
    let mut only_files = false;
    for arg in args {
        if only_files {
            files.push(PathBuf::from(arg));
            continue;
        }
        match arg.to_str() {
            Some("--") => only_files = true,
            Some("-h") | Some("--help") => return CliArgs::Help,
            Some("-V") | Some("--version") => return CliArgs::Version,
            // Unknown option: skip it instead of opening it as a file.
            Some(s) if s.starts_with('-') => {}
            _ => files.push(PathBuf::from(arg)),
        }
    }
    CliArgs::Open(files)
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    check_vc_runtime();

    // Initialize logging
    tracing_subscriber::fmt::init();

    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();

    // Started elevated by the updater, only to replace the exe? This may run
    // as another (administrator) user, so do it before touching any settings.
    if let Some(code) = updater::run_apply_update(&argv) {
        std::process::exit(code);
    }

    // Load session to restore window geometry
    let config = nr_config::ConfigManager::new();
    let window = &config.session.window;

    // Load the application icon for the window title bar and taskbar.
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app_icon.png"))
        .expect("embedded app icon should be a valid PNG");

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([window.width, window.height])
        .with_min_inner_size([400.0, 300.0])
        .with_drag_and_drop(true)
        .with_icon(icon);
    if window.maximized {
        viewport = viewport.with_maximized(true);
    } else {
        viewport = viewport.with_position([window.pos_x, window.pos_y]);
    }

    let options = NativeOptions {
        viewport,
        // The app theme decides light vs dark (see apply_theme_style); don't
        // let a Windows light/dark switch replace the visuals mid-session.
        follow_system_theme: false,
        ..Default::default()
    };

    // Collect any file paths passed on the command line (e.g. from Windows
    // Explorer "Open With"), handling --help/--version and ignoring unknown
    // options instead of opening them as documents.
    let initial_files = match parse_cli_args(&argv) {
        CliArgs::Open(files) => files,
        CliArgs::Help => {
            println!(
                "Atramentum {}\n\
                 A fast, native text editor with syntax highlighting.\n\
                 \n\
                 Usage: atramentum [OPTIONS] [FILE]...\n\
                 \n\
                 Options:\n\
                 \x20 -h, --help       Print this help\n\
                 \x20 -V, --version    Print the version\n\
                 \x20     --           Treat remaining arguments as file paths",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        }
        CliArgs::Version => {
            println!("Atramentum {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
    };

    // Started by the updater after replacing the exe?
    let post_update = updater::post_update_arg(&argv);
    updater::cleanup_old_exe(post_update.is_some());

    // Hand the files to an already-running window if the user wants that.
    let instance_server = match single_instance::startup(
        config.config_dir(),
        config.settings.ui.single_instance,
        &initial_files,
    ) {
        single_instance::Startup::Forwarded => return Ok(()),
        single_instance::Startup::Run(server) => server,
    };

    // Finder hands files over as Apple Events; register the receiver before
    // the event loop starts (macOS only).
    // Launch the application
    eframe::run_native(
        "Atramentum",
        options,
        Box::new(move |cc| {
            if let Some(server) = &instance_server {
                server.set_context(cc.egui_ctx.clone());
            }
            #[cfg(target_os = "macos")]
            {
                // Register from inside the running app: NSApplication resets
                // the Apple-event handlers while it finishes launching, so an
                // early registration never fires.
                mac_open::install();
                mac_open::set_context(cc.egui_ctx.clone());
            }
            let mut app = app::AtramentumApp::new(cc, initial_files, instance_server);
            if let Some(previous) = post_update {
                app.show_toast(
                    format!(
                        "Updated to {} (from {})",
                        env!("CARGO_PKG_VERSION"),
                        previous
                    ),
                    app::ToastKind::Success,
                );
            }
            Box::new(app)
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn cli_plain_paths_are_opened() {
        match parse_cli_args(&args(&["a.txt", "b.rs"])) {
            CliArgs::Open(files) => {
                assert_eq!(files, vec![PathBuf::from("a.txt"), PathBuf::from("b.rs")])
            }
            _ => panic!("expected Open"),
        }
    }

    #[test]
    fn cli_flags_are_not_opened_as_files() {
        // Unknown options are ignored, not opened as documents (item #54).
        match parse_cli_args(&args(&["--future-flag", "real.txt"])) {
            CliArgs::Open(files) => assert_eq!(files, vec![PathBuf::from("real.txt")]),
            _ => panic!("expected Open"),
        }
        assert!(matches!(parse_cli_args(&args(&["--help"])), CliArgs::Help));
        assert!(matches!(parse_cli_args(&args(&["-h"])), CliArgs::Help));
        assert!(matches!(
            parse_cli_args(&args(&["--version"])),
            CliArgs::Version
        ));
        assert!(matches!(parse_cli_args(&args(&["-V"])), CliArgs::Version));
    }

    #[test]
    fn cli_double_dash_forces_file_paths() {
        match parse_cli_args(&args(&["--", "--help"])) {
            CliArgs::Open(files) => assert_eq!(files, vec![PathBuf::from("--help")]),
            _ => panic!("expected Open"),
        }
    }
}

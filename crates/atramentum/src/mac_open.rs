//! macOS: files opened from Finder.
//!
//! Finder does not pass a path on the command line. It sends an `odoc` Apple
//! Event; `NSApplication` forwards it to the app delegate's
//! `application:openFiles:`, and winit 0.28's delegate (`WinitApplicationDelegate`)
//! does not implement that method — so the event is dropped. We attach the
//! method to that class at runtime and queue the paths, which `app.rs` drains
//! on its next frame (the same hand-off the single-instance TCP server uses).
//!
//! Only compiled on macOS.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::Mutex;

use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2_foundation::{NSArray, NSString};

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static CONTEXT: Mutex<Option<eframe::egui::Context>> = Mutex::new(None);

/// `- (void)application:(NSApplication *)sender openFiles:(NSArray<NSString *> *)filenames`
extern "C" fn application_open_files(
    _this: &AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
    files: *mut AnyObject,
) {
    if files.is_null() {
        return;
    }
    unsafe {
        let files = &*(files as *const NSArray<NSString>);
        let mut paths = Vec::new();
        for i in 0..files.count() {
            paths.push(PathBuf::from(files.objectAtIndex(i).to_string()));
        }
        if paths.is_empty() {
            return;
        }
        if let Ok(mut pending) = PENDING.lock() {
            pending.extend(paths);
        }
        // egui sleeps when idle; wake it so the next frame drains the queue.
        if let Ok(ctx) = CONTEXT.lock() {
            if let Some(ctx) = ctx.as_ref() {
                ctx.request_repaint();
            }
        }
    }
}

/// Attach the open-files method to winit's application delegate.
///
/// Must be called from inside the running app (winit creates the delegate in
/// `EventLoop::new`), before the user can double-click a file.
pub fn install() {
    let Some(cls) = AnyClass::get(c"WinitApplicationDelegate") else {
        return;
    };
    let sel = Sel::register(c"application:openFiles:");
    // `v@:@@` = void, self, _cmd, NSApplication *, NSArray *
    let imp: objc2::runtime::Imp = unsafe {
        std::mem::transmute::<
            extern "C" fn(&AnyObject, Sel, *mut AnyObject, *mut AnyObject),
            unsafe extern "C-unwind" fn(),
        >(application_open_files)
    };
    unsafe {
        objc2::ffi::class_addMethod(
            cls as *const AnyClass as *mut AnyClass,
            sel,
            imp,
            c"v@:@@".as_ptr(),
        );
    }
}

/// Give the callback a context to wake the UI with.
pub fn set_context(ctx: eframe::egui::Context) {
    if let Ok(mut slot) = CONTEXT.lock() {
        *slot = Some(ctx);
    }
}

/// Files Finder asked us to open since the last call.
pub fn take_pending() -> Vec<PathBuf> {
    match PENDING.lock() {
        Ok(mut pending) => std::mem::take(&mut *pending),
        Err(_) => Vec::new(),
    }
}

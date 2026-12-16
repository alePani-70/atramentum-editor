fn main() {
    // VCRuntime is dynamically linked.
    // On machines without the Visual C++ Redistributable, the app will fail to start.
    // A runtime check in main.rs displays a helpful message when the DLL is missing.

    // Re-embed the icon whenever it is replaced (app_icon.png is picked up
    // automatically through include_bytes! in main.rs).
    println!("cargo:rerun-if-changed=assets/app_icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // Ask about the TARGET, not the host: `#[cfg(windows)]` in a build script
    // is true only when the script itself runs on Windows. Cross-compiling the
    // Windows exe from macOS/Linux (x86_64-pc-windows-gnu) skipped this block
    // and shipped an exe with no icon resource at all.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winres::WindowsResource::new();
    // Cross-compiling the -gnu target from macOS/Linux: mingw installs its
    // tools with the triplet prefix, while winres only looks for plain
    // `windres` / `ar`.
    let target = std::env::var("TARGET").unwrap_or_default();
    if let Some(arch) = target.strip_suffix("-pc-windows-gnu") {
        let prefix = format!("{arch}-w64-mingw32");
        if let Some(path) = find_in_path(&format!("{prefix}-windres")) {
            res.set_windres_path(&path);
        }
        if let Some(path) = find_in_path(&format!("{prefix}-ar")) {
            res.set_ar_path(&path);
        }
    }
    res.set_icon("assets/app_icon.ico");
    res.compile()
        .expect("failed to compile Windows icon resource");

    // winres hands GNU targets an archive (`-l static=resource`), and the
    // mingw linker drops its only member because nothing references it: the
    // exe ends up with no icon again. Pass the object straight to the linker.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let obj = std::path::PathBuf::from(out_dir).join("resource.o");
            if obj.exists() {
                println!("cargo:rustc-link-arg={}", obj.display());
            }
        }
    }
}

/// First `name` found in $PATH, for the cross-compile case above.
fn find_in_path(name: &str) -> Option<String> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().into_owned())
}

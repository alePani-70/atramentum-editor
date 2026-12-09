fn main() {
    // VCRuntime is dynamically linked.
    // On machines without the Visual C++ Redistributable, the app will fail to start.
    // A runtime check in main.rs displays a helpful message when the DLL is missing.

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app_icon.ico");
        res.compile()
            .expect("failed to compile Windows icon resource");
    }
}

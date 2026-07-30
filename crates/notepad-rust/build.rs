fn main() {
    // VCRuntime is dynamically linked.
    // On machines without the Visual C++ Redistributable, the app will fail to start.
    // A runtime check in main.rs displays a helpful message when the DLL is missing.
}

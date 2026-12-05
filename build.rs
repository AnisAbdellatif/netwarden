fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=CI"); // src/ui/update.rs: only CI builds check for updates
    // The exe's icon in Explorer and the taskbar (the window icon is set in `run`).
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile_for("netwarden")
        .expect("compile the Windows resource");
}

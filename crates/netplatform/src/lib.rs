//! OS-specific backends. Everything that touches the operating system lives here, behind
//! [`netcore::NetBackend`]. Add a module per OS and pick it in [`create_backend`].

#[cfg(windows)]
mod windows;

use netcore::NetBackend;

/// The backend for the running operating system.
pub fn create_backend(options: BackendOptions) -> Box<dyn NetBackend> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsBackend::new(options))
    }
    #[cfg(not(windows))]
    {
        let _ = options;
        Box::new(netcore::NullBackend { reason: format!("{} isn't supported yet", std::env::consts::OS) })
    }
}

/// The system's interface font file, so the window looks native (Segoe UI on Windows).
pub fn system_ui_font() -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        std::fs::read(dir.join("Fonts").join("segoeui.ttf")).ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct BackendOptions {
    /// Watch only: don't install firewall filters or start the limiter (used for screenshots).
    pub passive: bool,
}

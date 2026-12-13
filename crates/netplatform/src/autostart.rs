//! Start at login: a LaunchAgent (macOS), the HKCU Run key (Windows) or an XDG autostart entry
//! (Linux). The entry passes [`LOGIN_ARG`] so the app skips its elevation prompt at login.
//! The state is read from the OS each time, never stored.

/// Passed by the autostart entry; the app then doesn't ask for administrator rights at startup.
pub const LOGIN_ARG: &str = "--login";
#[cfg(any(target_os = "macos", test))]
const LABEL: &str = "me.anisabdellatif.netwarden";

/// Whether NetWarden starts at login.
pub fn is_enabled() -> bool {
    imp::is_enabled()
}

/// Turns start at login on (pointing at this executable) or off.
pub fn set_enabled(on: bool) -> Result<(), String> {
    imp::set_enabled(on)
}

#[cfg(any(target_os = "macos", test))]
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The LaunchAgent: `open -a <bundle>` from an app bundle (so it launches like a double-click),
/// else the executable itself.
#[cfg(any(target_os = "macos", test))]
fn plist(exe: &str) -> String {
    let args: Vec<&str> = match exe.find(".app/Contents/MacOS/") {
        Some(i) => vec!["/usr/bin/open", "-a", &exe[..i + 4], "--args", LOGIN_ARG],
        None => vec![exe, LOGIN_ARG],
    };
    let args: String = args.iter().map(|a| format!("\t\t<string>{}</string>\n", xml(a))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>Label</key>\n\t<string>{LABEL}</string>\n\t<key>ProgramArguments</key>\n\t<array>\n{args}\t</array>\n\t<key>RunAtLoad</key>\n\t<true/>\n</dict>\n</plist>\n"
    )
}

/// The .desktop entry; `Exec` quotes the path per the XDG spec.
#[cfg(any(target_os = "linux", test))]
fn desktop_entry(exe: &str) -> String {
    let mut quoted = String::from("\"");
    for c in exe.chars() {
        if "\"`$\\".contains(c) {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    format!("[Desktop Entry]\nType=Application\nName=NetWarden\nExec={quoted}\" {LOGIN_ARG}\nX-GNOME-Autostart-enabled=true\n")
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    fn file(home: &std::path::Path) -> PathBuf {
        home.join("Library/LaunchAgents").join(format!("{}.plist", super::LABEL))
    }
    fn path() -> Result<PathBuf, String> {
        Ok(file(&PathBuf::from(std::env::var_os("HOME").ok_or("no HOME")?)))
    }
    pub fn is_enabled() -> bool {
        path().is_ok_and(|p| p.exists())
    }
    pub fn set_enabled(on: bool) -> Result<(), String> {
        set_at(&path()?, on)
    }
    pub(super) fn set_at(p: &std::path::Path, on: bool) -> Result<(), String> {
        let e = |e: std::io::Error| format!("{}: {e}", p.display());
        if !on {
            return std::fs::remove_file(p).or_else(|x| if x.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(x) }).map_err(e);
        }
        let exe = std::env::current_exe().map_err(|x| x.to_string())?;
        std::fs::create_dir_all(p.parent().unwrap_or(p)).map_err(e)?;
        std::fs::write(p, super::plist(&exe.to_string_lossy())).map_err(e)
    }
    #[cfg(test)]
    pub(super) fn file_in(home: &std::path::Path) -> PathBuf {
        file(home)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    /// Autostart dir of the person (root's, if NetWarden was started through pkexec, is not theirs).
    fn dir() -> Result<PathBuf, String> {
        let base = netcore::fsuser::invoking_user()
            .map(|u| u.2.join(".config"))
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("no HOME")?;
        Ok(base.join("autostart"))
    }
    pub fn is_enabled() -> bool {
        dir().is_ok_and(|d| d.join("netwarden.desktop").exists())
    }
    pub fn set_enabled(on: bool) -> Result<(), String> {
        let dir = dir()?;
        let p = dir.join("netwarden.desktop");
        let exe = std::env::current_exe().map_err(|x| x.to_string())?;
        netcore::fsuser::as_user(&dir, || {
            if !on {
                return std::fs::remove_file(&p).or_else(|x| if x.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(x) });
            }
            std::fs::create_dir_all(&dir)?;
            std::fs::write(&p, super::desktop_entry(&exe.to_string_lossy()))
        })
        .map_err(|e| format!("{}: {e}", p.display()))
    }
}

#[cfg(windows)]
mod imp {
    use std::process::Command;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    fn reg(args: &[&str]) -> Result<bool, String> {
        use std::os::windows::process::CommandExt;
        let o = Command::new("reg").args(args).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
        Ok(o.status.success())
    }
    pub fn is_enabled() -> bool {
        reg(&["query", KEY, "/v", "NetWarden"]).unwrap_or(false)
    }
    pub fn set_enabled(on: bool) -> Result<(), String> {
        let ok = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\" {}", exe.display(), super::LOGIN_ARG);
            reg(&["add", KEY, "/v", "NetWarden", "/t", "REG_SZ", "/d", &cmd, "/f"])?
        } else {
            // Deleting a value that isn't there is fine.
            !is_enabled() || reg(&["delete", KEY, "/v", "NetWarden", "/f"])?
        };
        if ok { Ok(()) } else { Err("the registry refused the change".into()) }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_: bool) -> Result<(), String> {
        Err("not supported on this platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_runs_bundle_through_open_and_plain_exe_directly() {
        let p = plist("/Applications/NetWarden.app/Contents/MacOS/NetWarden");
        assert!(p.contains("<string>/usr/bin/open</string>") && p.contains("<string>/Applications/NetWarden.app</string>") && p.contains("--login"));
        let p = plist("/tmp/a&b/netwarden");
        assert!(p.contains("<string>/tmp/a&amp;b/netwarden</string>") && !p.contains("open"));
    }

    #[test]
    fn desktop_entry_quotes_exec() {
        assert!(desktop_entry("/opt/my \"app\"/nw").contains("Exec=\"/opt/my \\\"app\\\"/nw\" --login"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn launch_agent_is_written_and_removed_under_a_fake_home() {
        let home = std::env::temp_dir().join(format!("nw-autostart-{}", std::process::id()));
        let p = imp::file_in(&home);
        imp::set_at(&p, true).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains(LABEL));
        imp::set_at(&p, false).unwrap();
        imp::set_at(&p, false).unwrap();
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(&home);
    }
}

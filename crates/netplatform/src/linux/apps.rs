//! App icons and display names from the desktop's menu entries (freedesktop `.desktop` files):
//! the entry whose `Exec` program is the executable gives `Name` and `Icon`, the icon found in
//! the hicolor theme or `pixmaps`.
//! shortcut: PNG icons only (SVG-only apps get none), unlocalized names, entries read once per
//! run; add an SVG renderer (resvg) or a rescan if that matters.

use netcore::AppIcon;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const ICON_SIZE: u32 = 32;
/// Icon sizes to look for, best first: the smallest at least ICON_SIZE scales down cleanly.
const SIZES: [&str; 7] = ["32x32", "48x48", "64x64", "128x128", "256x256", "512x512", "24x24"];
/// Where many unrelated programs live: sharing one of these folders says nothing.
const BIN_DIRS: [&str; 6] = ["/usr/bin", "/bin", "/usr/local/bin", "/usr/sbin", "/sbin", "/usr/games"];

#[derive(Debug, Default, PartialEq)]
struct Entry {
    /// File name without `.desktop` (often the program's name).
    stem: String,
    name: String,
    icon: Option<String>,
    /// `Exec`'s program as written, and resolved to a real file.
    program: String,
    resolved: Option<PathBuf>,
    wm_class: Option<String>,
}

#[derive(Default)]
pub struct Apps {
    entries: Option<Vec<Entry>>,
    found: HashMap<String, Option<usize>>,
}

impl Apps {
    pub fn display_name(&mut self, path: &str) -> Option<String> {
        Some(self.find(path)?.name.clone())
    }

    pub fn icon(&mut self, path: &str) -> Option<AppIcon> {
        let file = icon_file(self.find(path)?.icon.as_deref()?, &data_dirs())?;
        let img = image::open(file).ok()?.resize(ICON_SIZE, ICON_SIZE, image::imageops::FilterType::Triangle).to_rgba8();
        Some(AppIcon { width: img.width(), height: img.height(), rgba: img.into_raw() })
    }

    fn find(&mut self, path: &str) -> Option<&Entry> {
        let entries = self.entries.get_or_insert_with(|| load(&data_dirs()));
        let i = *self.found.entry(path.to_string()).or_insert_with(|| best(entries, Path::new(path)));
        entries.get(i?)
    }
}

/// `XDG_DATA_HOME` and `XDG_DATA_DIRS` (with defaults), plus Flatpak's and Snap's exports. As
/// root after the polkit or sudo relaunch, the user's own folder instead of root's.
fn data_dirs() -> Vec<PathBuf> {
    let user_home = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|v| home_of(std::env::var(v).ok()?.parse().ok()?));
    let home = match user_home {
        Some(h) => Some(h.join(".local/share")),
        None => std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share"))),
    };
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs: Vec<PathBuf> = home.into_iter().chain(system.split(':').map(PathBuf::from)).collect();
    for d in ["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"] {
        if !dirs.iter().any(|x| x == Path::new(d)) {
            dirs.push(d.into());
        }
    }
    dirs
}

fn home_of(uid: u32) -> Option<PathBuf> {
    let pw = unsafe { libc::getpwuid(uid) };
    if pw.is_null() {
        return None;
    }
    let dir = unsafe { std::ffi::CStr::from_ptr((*pw).pw_dir) };
    Some(PathBuf::from(dir.to_str().ok()?))
}

/// All application entries; earlier folders win for the same file name (as in menus).
fn load(dirs: &[PathBuf]) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(files) = std::fs::read_dir(dir.join("applications")) else { continue };
        for f in files.flatten() {
            let file = f.file_name().to_string_lossy().into_owned();
            let Some(stem) = file.strip_suffix(".desktop") else { continue };
            if !seen.insert(file.clone()) {
                continue;
            }
            if let Some(e) = std::fs::read_to_string(f.path()).ok().and_then(|t| parse(&t, stem)) {
                out.push(e);
            }
        }
    }
    out
}

fn parse(text: &str, stem: &str) -> Option<Entry> {
    let mut section = false;
    let mut kv = HashMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line == "[Desktop Entry]";
        } else if let (true, Some((k, v))) = (section, line.split_once('=')) {
            kv.insert(k.trim(), v.trim());
        }
    }
    if kv.get("Type") != Some(&"Application") || kv.get("Hidden") == Some(&"true") {
        return None;
    }
    let program = kv.get("TryExec").copied().or_else(|| exec_program(kv.get("Exec")?))?.trim_matches('"').to_string();
    Some(Entry {
        stem: stem.to_string(),
        name: kv.get("Name")?.to_string(),
        icon: kv.get("Icon").filter(|i| !i.is_empty()).map(|i| i.to_string()),
        resolved: resolve(&program),
        program,
        wm_class: kv.get("StartupWMClass").map(|s| s.to_string()),
    })
}

/// The program `Exec` runs, past `env` and its `VAR=value` settings.
fn exec_program(exec: &str) -> Option<&str> {
    exec.split_whitespace().find(|w| *w != "env" && !(w.contains('=') && !w.starts_with('/')))
}

fn resolve(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return std::fs::canonicalize(program).ok();
    }
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".into());
    path.split(':').find_map(|d| std::fs::canonicalize(Path::new(d).join(program)).ok())
}

/// The entry for this executable, best match first: the very file; the same program name
/// (wrapper scripts, symlinks to versioned names); the entry or window class named after it;
/// a program in the same app folder (`/opt/google/chrome`).
fn best(entries: &[Entry], exe: &Path) -> Option<usize> {
    let base = exe.file_name()?.to_str()?.to_lowercase();
    let dir = exe.parent();
    let rank = |e: &Entry| -> Option<u8> {
        let name_of = |p: &Path| p.file_name().and_then(|n| n.to_str()).map(str::to_lowercase);
        if e.resolved.as_deref() == Some(exe) {
            Some(0)
        } else if name_of(Path::new(&e.program)).as_ref() == Some(&base) || e.resolved.as_deref().and_then(name_of).as_ref() == Some(&base) {
            Some(1)
        } else if e.stem.to_lowercase() == base || e.stem.to_lowercase().rsplit('.').next() == Some(&base) || e.wm_class.as_ref().is_some_and(|w| w.to_lowercase() == base) {
            Some(2)
        } else if dir.is_some_and(|d| !BIN_DIRS.iter().any(|b| d == Path::new(b)) && e.resolved.as_deref().and_then(Path::parent) == Some(d)) {
            Some(3)
        } else {
            None
        }
    };
    entries.iter().enumerate().filter_map(|(i, e)| Some((rank(e)?, i))).min().map(|(_, i)| i)
}

/// A PNG for the icon name (or the path itself), from the hicolor theme or `pixmaps`.
fn icon_file(icon: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if icon.starts_with('/') {
        return icon.ends_with(".png").then(|| PathBuf::from(icon)).filter(|p| p.is_file());
    }
    let themed = SIZES.iter().flat_map(|s| dirs.iter().map(move |d| d.join(format!("icons/hicolor/{s}/apps/{icon}.png"))));
    let pixmaps = dirs.iter().map(|d| d.join(format!("pixmaps/{icon}.png")));
    themed.chain(pixmaps).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, stem: &str) -> Entry {
        parse(text, stem).unwrap()
    }

    #[test]
    fn parses_and_matches_entries() {
        let e = entry("[Desktop Entry]\nType=Application\nName=Firefox ESR\nExec=env MOZ_X=1 firefox-esr %u\nIcon=firefox-esr\n[Desktop Action new]\nName=New window\n", "firefox-esr");
        assert_eq!((e.name.as_str(), e.program.as_str(), e.icon.as_deref()), ("Firefox ESR", "firefox-esr", Some("firefox-esr")));
        assert_eq!(parse("[Desktop Entry]\nType=Link\nName=x\nExec=x\n", "x"), None);
        let chrome = Entry { stem: "google-chrome".into(), name: "Google Chrome".into(), program: "/usr/bin/google-chrome-stable".into(), resolved: Some("/opt/google/chrome/google-chrome".into()), ..Default::default() };
        let code = Entry { stem: "code".into(), name: "Visual Studio Code".into(), program: "/usr/share/code/code".into(), ..Default::default() };
        let other = Entry { stem: "htop".into(), name: "Htop".into(), program: "htop".into(), resolved: Some("/usr/bin/htop".into()), ..Default::default() };
        let all = [other, chrome, code];
        assert_eq!(best(&all, Path::new("/opt/google/chrome/chrome")), Some(1)); // same app folder
        assert_eq!(best(&all, Path::new("/usr/share/code/code")), Some(2)); // same program name
        assert_eq!(best(&all, Path::new("/usr/bin/htop")), Some(0));
        assert_eq!(best(&all, Path::new("/usr/bin/top")), None); // /usr/bin says nothing
    }

    #[test]
    fn btop_if_installed() {
        if !Path::new("/usr/bin/btop").exists() {
            return;
        }
        let mut a = Apps::default();
        assert_eq!(a.display_name("/usr/bin/btop").as_deref(), Some("btop++"));
        let ic = a.icon("/usr/bin/btop").expect("48x48 png in hicolor");
        assert_eq!((ic.width, ic.height, ic.rgba.len()), (32, 32, 32 * 32 * 4));
    }

    #[test]
    fn finds_installed_entries() {
        // Whatever this machine has: each entry with a resolvable program finds itself.
        let entries = load(&data_dirs());
        for e in &entries {
            if let Some(r) = &e.resolved {
                let j = best(&entries, r).unwrap();
                assert_eq!(entries[j].resolved.as_ref(), Some(r), "{} vs {}", e.stem, entries[j].stem);
            }
        }
    }
}

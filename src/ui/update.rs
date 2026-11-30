//! Update check against GitHub Releases, and the install.
//! - macOS: `brew upgrade --cask` when Homebrew manages the app, otherwise the release page opens.
//! - Windows, Linux: the new binaries are downloaded in the background, checked against the
//!   ed25519 signature published with the release, and swapped in on "Restart to update". The app
//!   is already elevated (UAC / pkexec), so the swap and the relaunch need no second prompt.
//! Uses the system `curl` (macOS, Linux and Windows 10+ ship it) instead of an HTTP dependency.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const REPO: &str = "AnisAbdellatif/netwarden";
const EVERY: Duration = Duration::from_secs(24 * 3600);
/// Public half of the release signing key (the private half is the `UPDATE_SIGN_KEY` CI secret).
const PUBKEY: [u8; 32] = [
    0xea, 0xed, 0xfa, 0x21, 0xee, 0xdc, 0x23, 0x23, 0xf5, 0xb2, 0xc3, 0x16, 0x04, 0xb0, 0x73, 0x9b,
    0x3d, 0xe8, 0x15, 0x31, 0xea, 0xb5, 0x9a, 0x5e, 0x90, 0x29, 0x35, 0x80, 0x99, 0x0c, 0x18, 0xf9,
];

pub enum State {
    Idle,
    /// A newer version exists; "Update" installs it (brew) or opens the release page.
    Available(String),
    Downloading(String),
    Installing,
    /// Downloaded and verified; "Restart to update" swaps it in.
    Ready(String),
    Failed(String),
}

enum Msg {
    Latest(Option<String>),
    Staged(String, Result<Vec<(PathBuf, PathBuf)>, String>),
    Installed(Result<(), String>),
}

pub struct Updater {
    pub state: State,
    /// Set once the new version is running: the window should close.
    pub restart: bool,
    /// (new file, file it replaces), the CLI before the app.
    staged: Vec<(PathBuf, PathBuf)>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    next_check: Instant,
    checking: bool,
    /// Update channel: also offer pre-releases.
    beta: bool,
}

fn cmd(prog: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(prog);
    c.stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c
}

/// "v1.2.3" -> (1, 2, 3, MAX); "1.2.3-beta.4" -> (1, 2, 3, 4): a stable release outranks its betas.
/// None if it doesn't start with three numbers.
fn parse(v: &str) -> Option<(u64, u64, u64, u64)> {
    let v = v.trim_start_matches('v');
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let mut it = core.split(['.', '+']).map(|p| p.parse().ok());
    let pre = pre.map_or(u64::MAX, |p| {
        p.rsplit('.').next().and_then(|n| n.parse().ok()).unwrap_or(0)
    });
    Some((it.next()??, it.next()??, it.next()??, pre))
}

fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let out = cmd("curl")
        .args(["-fsSL", "-m", "300", "-H", "User-Agent: netwarden", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("couldn't download {url}"))
    }
}

/// Newest release tag: the latest stable one, or with `beta` the newest of all (pre-releases too).
fn latest_tag(beta: bool) -> Option<String> {
    let url = if beta {
        format!("https://api.github.com/repos/{REPO}/releases?per_page=20")
    } else {
        format!("https://api.github.com/repos/{REPO}/releases/latest")
    };
    let json: serde_json::Value = serde_json::from_slice(&fetch(&url).ok()?).ok()?;
    let tags = match json.as_array() {
        Some(list) => list.iter().filter_map(|r| r["tag_name"].as_str()).collect(),
        None => vec![json["tag_name"].as_str()?],
    };
    tags.into_iter()
        .map(|t| t.trim_start_matches('v'))
        .filter(|t| parse(t).is_some())
        .max_by_key(|t| parse(t))
        .map(String::from)
}

/// Release asset name of a binary, e.g. `netwarden-cli-windows-x86_64.exe`.
fn asset(name: &str) -> String {
    let os = if cfg!(windows) { "windows" } else { "linux" };
    format!(
        "{name}-{os}-{}{}",
        std::env::consts::ARCH,
        std::env::consts::EXE_SUFFIX
    )
}

/// What the release signs: the asset name and version ahead of the bytes, so a signed binary can't
/// be served under another version (rollback), as the other binary, or for another platform.
/// Must match the signing step in .github/workflows/build.yml.
fn signed_message(asset: &str, version: &str, bytes: &[u8]) -> Vec<u8> {
    let mut m = format!("netwarden-update\n{asset}\n{version}\n").into_bytes();
    m.extend_from_slice(bytes);
    m
}

fn verified(msg: &[u8], sig: &[u8], key: &[u8]) -> Result<(), String> {
    let key = ed25519_compact::PublicKey::from_slice(key).map_err(|_| "bad update key")?;
    let sig = ed25519_compact::Signature::from_slice(sig).map_err(|_| "bad update signature")?;
    key.verify(msg, &sig)
        .map_err(|_| "the update's signature doesn't match".to_string())
}

fn with_suffix(p: &Path, s: &str) -> PathBuf {
    let mut o = p.as_os_str().to_owned();
    o.push(s);
    o.into()
}

/// Downloads the app and CLI binaries of `version` next to the running ones as `<name>.new`, after
/// checking every signature; nothing is written unless all of them are good.
fn stage(version: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no install directory")?;
    let cli = dir.join(format!("netwarden-cli{}", std::env::consts::EXE_SUFFIX));
    let mut files = vec![];
    if cli.exists() {
        files.push(("netwarden-cli", cli));
    }
    files.push(("netwarden", exe));
    let mut downloaded = vec![];
    for (name, target) in files {
        let asset = asset(name);
        let url = format!("https://github.com/{REPO}/releases/download/v{version}/{asset}");
        let (bytes, sig) = (fetch(&url)?, fetch(&format!("{url}.sig"))?);
        verified(&signed_message(&asset, version, &bytes), &sig, &PUBKEY)?;
        downloaded.push((bytes, target));
    }
    let mut staged = vec![];
    for (bytes, target) in downloaded {
        let new = with_suffix(&target, ".new");
        std::fs::write(&new, bytes).map_err(|e| format!("can't write {}: {e}", new.display()))?;
        #[cfg(unix)]
        std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        staged.push((new, target));
    }
    Ok(staged)
}

/// Puts `new` in place of `target`. A running exe can't be overwritten on Windows but can be
/// renamed; on Unix the rename is atomic and the running process keeps its old inode.
fn swap(new: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let old = with_suffix(target, ".old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old)?;
        if let Err(e) = std::fs::rename(new, target) {
            let _ = std::fs::rename(&old, target);
            return Err(e);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    std::fs::rename(new, target)
}

/// Swaps the staged files in and starts the new app; it waits for this process to let go of the
/// enforcer lock (see `NETWARDEN_RELAUNCHED` in lib.rs).
fn apply(staged: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    for (new, target) in staged {
        swap(new, target).map_err(|e| format!("can't replace {}: {e}", target.display()))?;
    }
    cmd(&exe)
        .args(std::env::args_os().skip(1))
        .env("NETWARDEN_RELAUNCHED", "1")
        .spawn()
        .map_err(|e| format!("updated, but couldn't restart: {e}"))?;
    Ok(())
}

/// Removes what the last update left behind (Windows can't delete a running exe).
fn clean() {
    if let Ok(exe) = std::env::current_exe() {
        let cli = exe.with_file_name(format!("netwarden-cli{}", std::env::consts::EXE_SUFFIX));
        for p in [exe, cli] {
            let _ = std::fs::remove_file(with_suffix(&p, ".old"));
            let _ = std::fs::remove_file(with_suffix(&p, ".new"));
        }
    }
}

/// Cask of an update channel: the beta channel has its own (see the release job in build.yml).
#[cfg(target_os = "macos")]
fn cask(beta: bool) -> &'static str {
    if beta {
        "netwarden@beta"
    } else {
        "netwarden"
    }
}

/// The Homebrew binary, when `cask` is installed through it.
#[cfg(target_os = "macos")]
fn brew(cask: &str) -> Option<&'static str> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .find(|b| {
            Path::new(b).exists()
                && cmd(b)
                    .args(["list", "--cask", cask])
                    .output()
                    .is_ok_and(|o| o.status.success())
        })
}

#[cfg(target_os = "macos")]
fn upgrade(beta: bool) -> Result<(), String> {
    let cask = cask(beta);
    let brew = brew(cask).ok_or_else(|| format!("{cask} isn't installed with Homebrew"))?;
    let out = cmd(brew)
        .args(["upgrade", "--cask", cask])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .last()
            .unwrap_or("brew failed")
            .to_string());
    }
    // The new bundle is in place: start it (it re-submits the extension request, which replaces
    // the old extension without a prompt) and quit this one.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("no app bundle")?;
    cmd("sh")
        .args(["-c", "sleep 1; exec open -n \"$0\""])
        .arg(app)
        .spawn()
        .map_err(|e| e.to_string())?;
    std::process::exit(0)
}

#[cfg(not(target_os = "macos"))]
fn upgrade(_beta: bool) -> Result<(), String> {
    Err("no automatic install here".into())
}

/// Opens the page in the user's browser, never in an elevated one: Windows through Explorer (the
/// unelevated shell), Linux as the user who started NetWarden through pkexec/sudo.
fn open_release_page(beta: bool) {
    let url = format!("https://github.com/{REPO}/releases{}", if beta { "" } else { "/latest" });
    #[cfg(target_os = "macos")]
    let _ = cmd("open").arg(url).spawn();
    #[cfg(windows)]
    let _ = cmd("explorer").arg(url).spawn();
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let mut c = cmd("xdg-open");
        c.arg(url);
        if let Some((uid, gid, home)) = netcore::fsuser::invoking_user() {
            c.uid(uid).gid(gid).env("HOME", home);
        } else if netcore::fsuser::is_root() {
            return; // root of its own: no browser as root
        }
        let _ = c.spawn();
    }
}

impl Updater {
    pub fn new(beta: bool) -> Self {
        clean();
        let (tx, rx) = channel();
        Updater {
            state: State::Idle,
            restart: false,
            staged: vec![],
            tx,
            rx,
            next_check: Instant::now(),
            checking: false,
            beta,
        }
    }

    pub fn beta(&self) -> bool {
        self.beta
    }

    /// Switches the channel and checks again right away.
    pub fn set_beta(&mut self, beta: bool) {
        if self.beta != beta {
            self.beta = beta;
            self.next_check = Instant::now();
            if matches!(self.state, State::Available(_)) {
                self.state = State::Idle;
            }
        }
    }

    /// Call every frame: collects results, starts the daily check.
    pub fn tick(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Latest(v) => {
                    self.checking = false;
                    let Some(v) = v.filter(|v| newer(v, env!("CARGO_PKG_VERSION"))) else {
                        continue;
                    };
                    if !matches!(self.state, State::Idle) {
                        continue;
                    }
                    // Not for dev builds: the swap would overwrite target/.
                    if cfg!(target_os = "macos") || cfg!(debug_assertions) {
                        self.state = State::Available(v);
                    } else {
                        self.state = State::Downloading(v.clone());
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let r = stage(&v);
                            let _ = tx.send(Msg::Staged(v, r));
                        });
                    }
                }
                Msg::Staged(v, Ok(files)) => {
                    self.staged = files;
                    self.state = State::Ready(v);
                }
                // Couldn't stage (read-only install, no release asset, bad signature): by hand.
                Msg::Staged(v, Err(_)) => self.state = State::Available(v),
                Msg::Installed(Ok(())) => self.state = State::Idle,
                Msg::Installed(Err(e)) => self.state = State::Failed(e),
            }
        }
        if !self.checking && matches!(self.state, State::Idle) && Instant::now() >= self.next_check
        {
            self.checking = true;
            self.next_check = Instant::now() + EVERY;
            let tx = self.tx.clone();
            let beta = self.beta;
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Latest(latest_tag(beta)));
            });
        }
    }

    pub fn install(&mut self) {
        match self.state {
            State::Ready(_) => match apply(&self.staged) {
                Ok(()) => self.restart = true,
                Err(e) => self.state = State::Failed(e),
            },
            State::Available(_) if cfg!(target_os = "macos") => {
                self.state = State::Installing;
                let tx = self.tx.clone();
                let beta = self.beta;
                std::thread::spawn(move || {
                    let r = upgrade(beta);
                    if r.is_err() {
                        open_release_page(beta); // not Homebrew-managed (or brew failed): by hand
                    }
                    let _ = tx.send(Msg::Installed(
                        r.map_err(|e| format!("{e}; opened the release page")),
                    ));
                });
            }
            State::Available(_) => {
                open_release_page(self.beta);
                self.state = State::Idle;
            }
            _ => {}
        }
    }

    pub fn dismiss(&mut self) {
        self.state = State::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.1.1"));
        assert!(!newer("garbage", "0.1.0"));
        assert!(newer("0.2.0-beta.2", "0.2.0-beta.1"));
        assert!(newer("0.2.0", "0.2.0-beta.9"));
        assert!(!newer("0.2.0-beta.1", "0.2.0"));
        assert!(newer("0.2.0-beta.1", "0.1.9"));
    }

    #[test]
    fn signature() {
        let kp = ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new([7; 32]));
        let sig = kp.sk.sign(b"binary", None);
        assert!(verified(b"binary", &*sig, &*kp.pk).is_ok());
        assert!(verified(b"tampered", &*sig, &*kp.pk).is_err());
        assert!(verified(b"binary", &[0; 64], &*kp.pk).is_err());
        assert!(verified(b"binary", &*sig, &PUBKEY).is_err());
        // Bound to asset and version: the same bytes under another name or version fail.
        let m = signed_message("netwarden-linux-x86_64", "1.2.0", b"binary");
        let sig = kp.sk.sign(&m, None);
        assert!(verified(&m, &*sig, &*kp.pk).is_ok());
        for other in [
            signed_message("netwarden-linux-x86_64", "1.3.0", b"binary"),
            signed_message("netwarden-cli-linux-x86_64", "1.2.0", b"binary"),
            signed_message("netwarden-windows-x86_64.exe", "1.2.0", b"binary"),
        ] {
            assert!(verified(&other, &*sig, &*kp.pk).is_err());
        }
    }

    #[test]
    fn swaps_in_place() {
        let d = std::env::temp_dir().join(format!("nw-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (target, new) = (d.join("app"), d.join("app.new"));
        std::fs::write(&target, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        swap(&new, &target).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        assert!(!new.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}

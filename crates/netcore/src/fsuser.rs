//! Config-folder writes as the invoking user. Run as root through pkexec or sudo on Linux, NetWarden
//! still keeps its files in the user's folder; doing that I/O with root's rights would follow any
//! symlink or hard link planted there into files only root may write. [`as_user`] switches the
//! calling thread's filesystem identity (`setfsuid`, per thread, file access only) to that user,
//! so the kernel applies the user's permissions. Elsewhere it just runs the closure.

use std::io;
use std::path::Path;

/// Runs `f` with the filesystem rights of the user who started NetWarden as root, when `dir` is
/// that user's (not root's own, e.g. `sudo` with root's config).
pub fn as_user<T>(dir: &Path, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    #[cfg(target_os = "linux")]
    if let Some((uid, gid, _)) = imp::invoking_user().filter(|_| !imp::is_roots(dir)) {
        let _guard = imp::Fs::switch(uid, gid)?;
        return f();
    }
    let _ = dir;
    f()
}

/// Writes `bytes` to a uniquely named temp file beside `path`, then renames it over `path`, so
/// readers never see half a file and concurrent writers (GUI, CLI) never share a temp file.
/// Call inside [`as_user`].
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.{n}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The (uid, gid, home) of the user who ran NetWarden through pkexec or sudo, while running as root.
#[cfg(target_os = "linux")]
pub fn invoking_user() -> Option<(u32, u32, std::path::PathBuf)> {
    imp::invoking_user()
}

/// Effective uid 0.
#[cfg(target_os = "linux")]
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::CStr;
    use std::io;
    use std::path::{Path, PathBuf};

    /// Primary gid and home of `uid`.
    fn passwd(uid: u32) -> Option<(u32, PathBuf)> {
        let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
        let mut buf = vec![0 as libc::c_char; 4096];
        let mut out = std::ptr::null_mut();
        let r = unsafe { libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr(), buf.len(), &mut out) };
        if r != 0 || out.is_null() || pw.pw_dir.is_null() {
            return None;
        }
        let home = unsafe { CStr::from_ptr(pw.pw_dir) }
            .to_string_lossy()
            .into_owned();
        Some((pw.pw_gid, home.into()))
    }

    pub fn invoking_user() -> Option<(u32, u32, PathBuf)> {
        if unsafe { libc::geteuid() } != 0 {
            return None;
        }
        // Set by pkexec and sudo themselves, not by the user.
        let uid: u32 = ["PKEXEC_UID", "SUDO_UID"]
            .iter()
            .find_map(|v| std::env::var(v).ok()?.parse().ok())
            .filter(|&u| u != 0)?;
        let (gid, home) = passwd(uid)?;
        Some((uid, gid, home))
    }

    /// Root's own config (`sudo` without `--config-dir` uses root's home).
    pub fn is_roots(dir: &Path) -> bool {
        passwd(0).is_some_and(|(_, home)| home != Path::new("/") && dir.starts_with(home))
    }

    /// The thread's filesystem identity until dropped.
    pub struct Fs(u32, u32);

    impl Fs {
        pub fn switch(uid: u32, gid: u32) -> io::Result<Fs> {
            // setfsuid/setfsgid return the previous id; a second call reports whether it took.
            let old_gid = unsafe { libc::setfsgid(gid) } as u32;
            let old_uid = unsafe { libc::setfsuid(uid) } as u32;
            let back = Fs(old_uid, old_gid);
            if unsafe { libc::setfsuid(uid) } as u32 != uid
                || unsafe { libc::setfsgid(gid) } as u32 != gid
            {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "couldn't switch to the user's file rights",
                ));
            }
            Ok(back)
        }
    }

    impl Drop for Fs {
        fn drop(&mut self) {
            unsafe {
                libc::setfsuid(self.0);
                libc::setfsgid(self.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn runs_the_closure_unprivileged() {
        // Not root in tests: no switch, the closure's result comes back as is.
        let d = std::env::temp_dir();
        assert_eq!(super::as_user(&d, || Ok(7)).unwrap(), 7);
        assert!(super::as_user(&d, || Err::<(), _>(std::io::Error::other("x"))).is_err());
    }
}

//! Conservative allowlist for elevated binary replacement; unfamiliar ACLs require manual updates.
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
use std::path::Path;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Security::*;

unsafe fn trusted(sid: PSID) -> bool {
    if sid.0.is_null() || !IsValidSid(sid).as_bool() {
        return false;
    }
    if [WinBuiltinAdministratorsSid, WinLocalSystemSid]
        .iter()
        .any(|&s| IsWellKnownSid(sid, s).as_bool())
    {
        return true;
    }
    // NT SERVICE\TrustedInstaller (owner of Program Files).
    (*GetSidIdentifierAuthority(sid)).Value == [0, 0, 0, 0, 0, 5]
        && *GetSidSubAuthorityCount(sid) == 6
        && [
            80, 956008885, 3418522649, 1831038044, 1853292631, 2271478464,
        ]
        .into_iter()
        .enumerate()
        .all(|(i, n)| *GetSidSubAuthority(sid, i as u32) == n)
}

/// Check the actual owner and DACL, not a path prefix or the caller's elevated access.
pub fn protected(path: &Path, ancestor: bool) -> bool {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & 0x400 == 0) {
        return false;
    } // reparse point
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let info = OWNER_SECURITY_INFORMATION.0 | DACL_SECURITY_INFORMATION.0;
    unsafe {
        let mut size = 0;
        let _ = GetFileSecurityW(PCWSTR(path.as_ptr()), info, None, 0, &mut size);
        if size == 0 {
            return false;
        }
        let mut buf = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let sd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        if !GetFileSecurityW(PCWSTR(path.as_ptr()), info, Some(sd), size, &mut size).as_bool() {
            return false;
        }
        let (mut owner, mut defaulted) = (PSID::default(), BOOL::default());
        if GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted).is_err() || !trusted(owner) {
            return false;
        }
        let (mut present, mut acl) = (BOOL::default(), std::ptr::null_mut());
        if GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted).is_err()
            || !present.as_bool()
            || acl.is_null()
        {
            return false;
        }
        for i in 0..(*acl).AceCount {
            let mut raw = std::ptr::null_mut();
            if GetAce(acl, i.into(), &mut raw).is_err() {
                return false;
            }
            let hdr = &*raw.cast::<ACE_HEADER>();
            if hdr.AceFlags & INHERIT_ONLY_ACE.0 as u8 != 0 || hdr.AceType == 1 {
                continue;
            } // deny ACE
            if hdr.AceType != 0 {
                return false;
            }
            let ace = &*raw.cast::<ACCESS_ALLOWED_ACE>();
            // Only read, execute, synchronize and READ_CONTROL for untrusted principals.
            let safe = 0xa01200a9 | if ancestor { 0x6 } else { 0 }; // adding unrelated children cannot replace an existing directory
            if ace.Mask & !safe != 0
                && !trusted(PSID(std::ptr::addr_of!(ace.SidStart).cast_mut().cast()))
            {
                return false;
            }
        }
        true
    }
}

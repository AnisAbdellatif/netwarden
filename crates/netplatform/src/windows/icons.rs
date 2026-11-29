//! An executable's own icon as RGBA pixels (shell icon, 32×32).

use netcore::AppIcon;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// A process can report an image path on a share it controls (`\\host\...`) or a device path
/// (`\\?\`, `\\.\`). Opening one as the elevated user would force SMB/NTLM auth to an attacker host
/// and parse its file; only read icons/version info from a local fixed path (`C:\...`).
fn is_remote(path: &str) -> bool {
    path.starts_with(r"\\")
}

pub fn app_icon(path: &str) -> Option<AppIcon> {
    if is_remote(path) {
        return None;
    }
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let hicon = info.hIcon;
        let mut ii = ICONINFO::default();
        let out = (|| {
            GetIconInfo(hicon, &mut ii).ok()?;
            let mut bm = BITMAP::default();
            if GetObjectW(
                HGDIOBJ(ii.hbmColor.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut _),
            ) == 0
            {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            if w <= 0 || h <= 0 || w > 256 || h > 256 {
                return None;
            }
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let lines = GetDIBits(
                dc,
                ii.hbmColor,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            if lines == 0 {
                return None;
            }
            let has_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
            for p in buf.chunks_exact_mut(4) {
                p.swap(0, 2); // BGRA -> RGBA
                if !has_alpha {
                    p[3] = if p[0] | p[1] | p[2] != 0 { 255 } else { 0 };
                }
            }
            Some(AppIcon {
                width: w as u32,
                height: h as u32,
                rgba: buf,
            })
        })();
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
        }
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        }
        let _ = DestroyIcon(hicon);
        out
    }
}

/// The program's "File description" from its version information ("Brave Browser").
pub fn file_description(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    if is_remote(path) {
        return None;
    }
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(wide.as_ptr()),
            None,
            size,
            data.as_mut_ptr() as *mut _,
        )
        .ok()?;
        let query = |sub: &str| -> Option<(*mut core::ffi::c_void, u32)> {
            let w: Vec<u16> = sub.encode_utf16().chain([0]).collect();
            let mut p = std::ptr::null_mut();
            let mut len = 0u32;
            VerQueryValueW(
                data.as_ptr() as *const _,
                PCWSTR(w.as_ptr()),
                &mut p,
                &mut len,
            )
            .as_bool()
            .then_some((p, len))
            .filter(|(p, l)| !p.is_null() && *l > 0)
        };
        let mut langs: Vec<(u16, u16)> = Vec::new();
        if let Some((p, len)) = query("\\VarFileInfo\\Translation") {
            let pairs = std::slice::from_raw_parts(p as *const u16, (len / 2) as usize);
            for c in pairs.chunks_exact(2) {
                langs.push((c[0], c[1]));
            }
        }
        langs.extend([(0x0409, 0x04b0), (0x0409, 0x04e4), (0x0000, 0x04b0)]);
        for (lang, cp) in langs {
            if let Some((p, len)) = query(&format!(
                "\\StringFileInfo\\{lang:04x}{cp:04x}\\FileDescription"
            )) {
                let s = std::slice::from_raw_parts(p as *const u16, len as usize);
                let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                let text = String::from_utf16_lossy(&s[..end]).trim().to_string();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_remote_paths() {
        assert!(super::is_remote(r"\\127.0.0.1\share\curl.exe"));
        assert!(super::is_remote(r"\\?\C:\x.exe"));
        assert!(!super::is_remote(r"C:\Windows\explorer.exe"));
    }
}

//! Process names and paths.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// pid -> exe file name for every running process.
pub fn snapshot_names() -> HashMap<u32, String> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.insert(e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len]));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

pub fn process_path(pid: u32) -> Option<String> {
    if pid == 0 || pid == 4 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Caches paths; an entry is re-read when the process name for the pid changes or it's old.
#[derive(Default)]
pub struct PathCache {
    entries: HashMap<u32, (String, Option<String>, Instant)>,
}

const PATH_TTL: Duration = Duration::from_secs(60);

impl PathCache {
    pub fn path(&mut self, pid: u32, name: &str) -> Option<String> {
        if let Some((n, p, t)) = self.entries.get(&pid) {
            if n == name && t.elapsed() < PATH_TTL {
                return p.clone();
            }
        }
        let p = process_path(pid);
        self.entries.insert(pid, (name.to_string(), p.clone(), Instant::now()));
        p
    }

    pub fn retain(&mut self, alive: &HashMap<u32, String>) {
        self.entries.retain(|pid, _| alive.contains_key(pid));
    }
}

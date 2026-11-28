//! Blocking apps with Windows Filtering Platform filters on the application id.
//! "Out" blocks connections the app opens; "In" blocks connections other computers open to
//! it. Filters live in a dynamic session: they disappear when this program exits.

use std::collections::HashMap;
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WindowsFilteringPlatform::*;

const RPC_C_AUTHN_WINNT: u32 = 10;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct WfpBlocker {
    engine: HANDLE,
    /// (app key, outbound) -> filter ids
    filters: HashMap<(String, bool), Vec<u64>>,
    pub error: Option<String>,
}

// The engine handle is only used from the thread that owns the backend.
unsafe impl Send for WfpBlocker {}

impl WfpBlocker {
    pub fn open() -> Self {
        let mut engine = HANDLE::default();
        let mut name = wide("NetWarden");
        let session = FWPM_SESSION0 {
            displayData: FWPM_DISPLAY_DATA0 { name: PWSTR(name.as_mut_ptr()), description: PWSTR::null() },
            flags: FWPM_SESSION_FLAG_DYNAMIC,
            ..Default::default()
        };
        let r = unsafe { FwpmEngineOpen0(PCWSTR::null(), RPC_C_AUTHN_WINNT, None, Some(&session), &mut engine) };
        if r != 0 {
            return WfpBlocker { engine: HANDLE::default(), filters: HashMap::new(), error: Some(win_err(r)) };
        }
        WfpBlocker { engine, filters: HashMap::new(), error: None }
    }

    pub fn is_open(&self) -> bool {
        !self.engine.is_invalid() && self.error.is_none()
    }

    pub fn blocked_count(&self) -> usize {
        self.filters.len()
    }

    /// Makes the set of blocked (app, direction) pairs equal `wanted` ((key, path, outbound)).
    pub fn sync(&mut self, wanted: &[(String, String, bool)]) -> Vec<String> {
        let mut errors = Vec::new();
        if !self.is_open() {
            return errors;
        }
        let stale: Vec<(String, bool)> = self
            .filters
            .keys()
            .filter(|k| !wanted.iter().any(|(key, _, out)| key == &k.0 && *out == k.1))
            .cloned()
            .collect();
        for k in stale {
            if let Some(ids) = self.filters.remove(&k) {
                for id in ids {
                    unsafe {
                        FwpmFilterDeleteById0(self.engine, id);
                    }
                }
            }
        }
        for (key, path, out) in wanted {
            if self.filters.contains_key(&(key.clone(), *out)) {
                continue;
            }
            match self.block(path, *out) {
                Ok(ids) => {
                    self.filters.insert((key.clone(), *out), ids);
                }
                Err(e) => errors.push(format!("{path}: {e}")),
            }
        }
        errors
    }

    fn block(&mut self, path: &str, outbound: bool) -> Result<Vec<u64>, String> {
        // A rule must bind to a specific executable, not just its display name.
        if !std::path::Path::new(path).is_absolute() {
            return Err("Windows didn't provide the executable's full path; this rule can't be applied".into());
        }
        let wpath = wide(path);
        let mut blob: *mut FWP_BYTE_BLOB = std::ptr::null_mut();
        let r = unsafe { FwpmGetAppIdFromFileName0(PCWSTR(wpath.as_ptr()), &mut blob) };
        if r != 0 || blob.is_null() {
            return Err(win_err(r));
        }
        let layers: [GUID; 2] = if outbound {
            [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6]
        } else {
            [FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6]
        };
        let mut name = wide(&format!("NetWarden: deny {} for {}", if outbound { "out" } else { "in" }, path));
        let mut ids = Vec::new();
        let mut result = Ok(());
        for layer in layers {
            let mut cond = FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_ALE_APP_ID,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_BYTE_BLOB_TYPE,
                    Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: blob },
                },
            };
            let filter = FWPM_FILTER0 {
                displayData: FWPM_DISPLAY_DATA0 { name: PWSTR(name.as_mut_ptr()), description: PWSTR::null() },
                layerKey: layer,
                numFilterConditions: 1,
                filterCondition: &mut cond,
                action: FWPM_ACTION0 { r#type: FWP_ACTION_BLOCK, ..Default::default() },
                ..Default::default()
            };
            let mut id = 0u64;
            let r = unsafe { FwpmFilterAdd0(self.engine, &filter, None, Some(&mut id)) };
            if r != 0 {
                result = Err(win_err(r));
                break;
            }
            ids.push(id);
        }
        unsafe {
            let mut p = blob as *mut core::ffi::c_void;
            FwpmFreeMemory0(&mut p);
        }
        match result {
            Ok(()) => Ok(ids),
            Err(e) => {
                for id in ids {
                    unsafe {
                        FwpmFilterDeleteById0(self.engine, id);
                    }
                }
                Err(e)
            }
        }
    }
}

impl Drop for WfpBlocker {
    fn drop(&mut self) {
        if !self.engine.is_invalid() {
            unsafe {
                FwpmEngineClose0(self.engine);
            }
        }
    }
}

fn win_err(code: u32) -> String {
    match code {
        5 => "access denied (run as administrator)".into(),
        2 | 3 => "file not found".into(),
        _ => format!("error 0x{code:08X}"),
    }
}

//! Per-process byte counting from the Microsoft-Windows-Kernel-Network ETW provider.
//! Needs administrator rights (starting a trace session).

use ferrisetw::parser::Parser;
use ferrisetw::provider::Provider;
use ferrisetw::trace::{stop_trace_by_name, UserTrace};
use ferrisetw::{EventRecord, SchemaLocator};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SESSION_NAME: &str = "NetWarden-KernelNetwork";
const KERNEL_NETWORK: &str = "7DD42A49-5329-4832-8DFD-43D979153A88";
/// KERNEL_NETWORK_KEYWORD_IPV4 | KERNEL_NETWORK_KEYWORD_IPV6
const KEYWORDS: u64 = 0x10 | 0x20;

/// Event ids: TCP send v4/v6, UDP send v4/v6.
const OUT_EVENTS: [u16; 4] = [10, 26, 42, 58];
/// Event ids: TCP receive v4/v6, UDP receive v4/v6.
const IN_EVENTS: [u16; 4] = [11, 27, 43, 59];

type Counters = Arc<Mutex<HashMap<u32, (u64, u64)>>>;

/// Key under which local-network bytes are summed (no real process has this id).
pub const LOCAL_PSEUDO_PID: u32 = u32::MAX;

pub struct EtwMonitor {
    counters: Counters,
    trace: Option<UserTrace>,
    pub error: Option<String>,
}

impl EtwMonitor {
    /// `enforcer`: this process holds the enforcer lock, so a session under the shared name can
    /// only be a crashed run's leftover (which would block ours) and is stopped. Every other
    /// process (watch-only, the CLI's monitor) uses its own name and never stops anyone's.
    pub fn start(enforcer: bool) -> Self {
        let counters: Counters = Arc::default();
        let c2 = counters.clone();
        let session = if enforcer {
            let _ = stop_trace_by_name(SESSION_NAME);
            SESSION_NAME.to_string()
        } else {
            // shortcut: a crashed watcher's session lingers until reboot; enumerate sessions
            // (QueryAllTracesW) to clean those if it shows up in practice.
            format!("{SESSION_NAME}-{}", std::process::id())
        };
        let provider = Provider::by_guid(KERNEL_NETWORK)
            .any(KEYWORDS)
            .add_callback(move |record: &EventRecord, locator: &SchemaLocator| {
                let id = record.event_id();
                let outbound = if OUT_EVENTS.contains(&id) {
                    true
                } else if IN_EVENTS.contains(&id) {
                    false
                } else {
                    return;
                };
                let Ok(schema) = locator.event_schema(record) else { return };
                let parser = Parser::create(record, &schema);
                let Ok(pid) = parser.try_parse::<u32>("PID") else { return };
                let Ok(size) = parser.try_parse::<u32>("size") else { return };
                // The remote end; loopback traffic is skipped, local-network traffic is
                // counted apart for the LocalNetwork row.
                let remote = parser.try_parse::<std::net::IpAddr>("daddr").ok();
                if remote.is_some_and(|ip| ip.is_loopback()) {
                    return;
                }
                let local = remote.is_some_and(netcore::zones::is_local);
                if let Ok(mut m) = c2.lock() {
                    let mut add = |pid: u32| {
                        let e = m.entry(pid).or_default();
                        if outbound {
                            e.1 += size as u64;
                        } else {
                            e.0 += size as u64;
                        }
                    };
                    add(pid);
                    if local {
                        add(LOCAL_PSEUDO_PID);
                    }
                }
            })
            .build();
        match UserTrace::new().named(session).enable(provider).start_and_process() {
            Ok(trace) => EtwMonitor { counters, trace: Some(trace), error: None },
            Err(e) => EtwMonitor { counters, trace: None, error: Some(format!("{e:?}")) },
        }
    }

    pub fn running(&self) -> bool {
        self.trace.is_some()
    }

    /// pid -> (bytes in, bytes out) since the previous call.
    pub fn take(&self) -> HashMap<u32, (u64, u64)> {
        self.counters.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default()
    }

    pub fn stop(&mut self) {
        if let Some(t) = self.trace.take() {
            let _ = t.stop();
        }
    }
}

impl Drop for EtwMonitor {
    fn drop(&mut self) {
        self.stop();
    }
}

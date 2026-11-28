//! Whole-computer byte counters from the network adapters. Needs no administrator rights,
//! so the computer row has real speeds even when per-app tracking can't run.

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

/// List the actual adapters, including inactive and virtual ones.
pub fn interfaces() -> Vec<netcore::backend::NetworkInterface> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() {
            return Vec::new();
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let text = |s: &[u16]| String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap_or_default());
        let mut result: Vec<_> = rows.iter().filter(|r| r.Type != IF_TYPE_SOFTWARE_LOOPBACK).map(|r| netcore::backend::NetworkInterface {
            index: r.InterfaceIndex,
            name: text(&r.Alias),
            description: text(&r.Description),
            active: r.OperStatus == IfOperStatusUp,
        }).collect();
        FreeMibTable(table as *const _);
        result.sort_by_key(|r| r.index);
        result
    }
}

/// (bytes received, bytes sent) since boot, summed over physical adapters that are up.
pub fn totals() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() {
            return None;
        }
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), n);
        let (mut rx, mut tx) = (0u64, 0u64);
        for r in rows {
            let hardware = r.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if hardware && r.OperStatus == IfOperStatusUp && r.Type != IF_TYPE_SOFTWARE_LOOPBACK {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
        Some((rx, tx))
    }
}

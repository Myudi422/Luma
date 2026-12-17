use serde::Serialize;
use std::{collections::HashSet, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, Storage::FileSystem::*, System::Diagnostics::ToolHelp::*,
};

pub fn work_area(x: i32, y: i32) -> Option<(i32, i32, u32, u32)> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut info) == 0 {
            return None;
        }
        let r = info.rcWork;
        let w = (r.right - r.left).max(1) as u32;
        let h = (r.bottom - r.top).max(1) as u32;
        Some((r.left, r.top, w, h))
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[derive(Serialize)]
pub struct Disk {
    pub id: String,
    pub free: u64,
    pub total: u64,
}
pub fn disks() -> Vec<Disk> {
    let mut list = vec![];
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let id = format!("{}:", (b'A' + i) as char);
            let path = wide(&format!("{id}\\"));
            if !matches!(GetDriveTypeW(path.as_ptr()), 2 | 3) {
                continue;
            }
            let (mut free, mut total) = (0, 0);
            if GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, null_mut()) != 0
                && total > 0
            {
                list.push(Disk { id, free, total })
            }
        }
    }
    list
}

pub fn processes() -> Option<HashSet<String>> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = std::mem::size_of_val(&p) as _;
        let mut set = HashSet::new();
        let mut ok = Process32FirstW(snapshot, &mut p);
        while ok != 0 {
            let end = p
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(p.szExeFile.len());
            set.insert(String::from_utf16_lossy(&p.szExeFile[..end]).to_ascii_lowercase());
            ok = Process32NextW(snapshot, &mut p);
        }
        let complete = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(snapshot);
        (complete && !set.is_empty()).then_some(set)
    }
}

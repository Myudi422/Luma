use super::*;
use std::{
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{RemoteDesktop::ProcessIdToSessionId, RestartManager::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

pub(super) fn supported(exe: &str) -> bool {
    matches!(
        exe,
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "firefox.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "chromium.exe"
            | "thorium.exe"
            | "browser.exe"
            | "arc.exe"
            | "zen.exe"
            | "floorp.exe"
            | "librewolf.exe"
            | "waterfox.exe"
            | "discord.exe"
            | "spotify.exe"
            | "slack.exe"
            | "ms-teams.exe"
            | "telegram.exe"
            | "whatsapp.exe"
            | "steam.exe"
            | "epicgameslauncher.exe"
            | "capcut.exe"
            | "chatgpt.exe"
            | "codex.exe"
            | "claude.exe"
            | "antigravity.exe"
            | "code.exe"
            | "code - insiders.exe"
            | "vscodium.exe"
            | "cursor.exe"
            | "windsurf.exe"
            | "trae.exe"
            | "kiro.exe"
            | "void.exe"
            | "zed.exe"
            | "figma.exe"
            | "notion.exe"
            | "postman.exe"
            | "insomnia.exe"
            | "bruno.exe"
            | "obsidian.exe"
            | "lm studio.exe"
            | "cherry studio.exe"
            | "perplexity.exe"
    )
}
unsafe extern "system" fn close_window(hwnd: HWND, pid: LPARAM) -> i32 {
    let mut owner = 0;
    GetWindowThreadProcessId(hwnd, &mut owner);
    if owner == pid as u32 && IsWindowVisible(hwnd) != 0 {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    1
}
// Only act on a matching Restart Manager lock in this desktop session.
// Keep the process handle open through shutdown to avoid PID reuse.
pub(super) fn release(batch: &Batch) -> usize {
    let exe = &batch.rule.process;
    if !supported(exe) {
        return 0;
    }
    let locked: Vec<Vec<u16>> = batch
        .files
        .iter()
        .filter_map(|c| {
            let path = batch.rule.root.join(&c.path);
            if inspect(&path, false)?.1 != c.stamp || inspect(&path, true).is_some() {
                return None;
            }
            Some(path.as_os_str().encode_wide().chain([0]).collect())
        })
        .take(128)
        .collect();
    if locked.is_empty() {
        return 0;
    }
    let names: Vec<_> = locked.iter().map(|v| v.as_ptr()).collect();
    unsafe {
        let mut session = 0;
        let mut key = [0; 33];
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return 0;
        }
        let mut rows = vec![RM_PROCESS_INFO::default(); 64];
        let (mut needed, mut count, mut reasons) = (0, rows.len() as u32, 0);
        let ok = RmRegisterResources(
            session,
            names.len() as u32,
            names.as_ptr(),
            0,
            null(),
            0,
            null(),
        ) == 0
            && RmGetList(
                session,
                &mut needed,
                &mut count,
                rows.as_mut_ptr(),
                &mut reasons,
            ) == 0;

        let mut current = 0;
        if !ok || ProcessIdToSessionId(GetCurrentProcessId(), &mut current) == 0 {
            RmEndSession(session);
            return 0;
        }
        let mut handles = vec![];
        for row in rows.iter().take(count as usize) {
            if row.TSSessionId != current
                || ![RmMainWindow, RmOtherWindow, RmUnknownApp].contains(&row.ApplicationType)
            {
                continue;
            }
            let pid = row.Process.dwProcessId;
            let h = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | 0x100000,
                0,
                pid,
            );
            if h == null_mut() {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut n = 1024;
            let (mut start, mut end, mut kernel, mut user) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            let expected = row.Process.ProcessStartTime;
            let mut critical = 1;
            if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0
                && String::from_utf16_lossy(&buf[..n as usize])
                    .rsplit('\\')
                    .next()
                    .is_some_and(|f| f.eq_ignore_ascii_case(exe))
                && GetProcessTimes(h, &mut start, &mut end, &mut kernel, &mut user) != 0
                && start.dwLowDateTime == expected.dwLowDateTime
                && start.dwHighDateTime == expected.dwHighDateTime
                && IsProcessCritical(h, &mut critical) != 0
                && critical == 0
            {
                EnumWindows(Some(close_window), pid as isize);
                handles.push((h, pid));
            } else {
                CloseHandle(h);
            }
        }
        let mut forced = 0;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        for (h, pid) in handles {
            let ms = deadline
                .saturating_duration_since(std::time::Instant::now())
                .as_millis() as u32;
            count = rows.len() as u32;
            if WaitForSingleObject(h, ms) == WAIT_TIMEOUT
                && RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    rows.as_mut_ptr(),
                    &mut reasons,
                ) == 0
                && rows
                    .iter()
                    .take(count as usize)
                    .any(|r| r.Process.dwProcessId == pid)
                && TerminateProcess(h, 1) != 0
            {
                WaitForSingleObject(h, 1500);
                forced += 1
            }
            CloseHandle(h);
        }
        RmEndSession(session);
        forced
    }
}

/// Deteksi & tutup proses non-kritis di session pengguna saat ini yang mengunci file/folder tertentu.
/// Tidak pernah menutup proses sistem kritis, explorer.exe, atau proses Luma sendiri.
pub fn release_paths(targets: &[PathBuf]) -> usize {
    let mut locked: Vec<Vec<u16>> = vec![];
    for t in targets {
        if locked.len() >= 64 {
            break;
        }
        if t.is_file() {
            locked.push(t.as_os_str().encode_wide().chain([0]).collect());
        } else if t.is_dir() {
            let mut stack = vec![t.clone()];
            while let Some(dir) = stack.pop() {
                if locked.len() >= 64 {
                    break;
                }
                let Ok(entries) = fs::read_dir(&dir) else {
                    continue;
                };
                for e in entries.flatten() {
                    if locked.len() >= 64 {
                        break;
                    }
                    let p = e.path();
                    if let Ok(ft) = e.file_type() {
                        if ft.is_symlink() {
                            continue;
                        }
                        if ft.is_dir() {
                            stack.push(p);
                        } else if ft.is_file() {
                            locked.push(p.as_os_str().encode_wide().chain([0]).collect());
                        }
                    }
                }
            }
        }
    }
    if locked.is_empty() {
        return 0;
    }
    let names: Vec<_> = locked.iter().map(|v| v.as_ptr()).collect();
    let self_pid = std::process::id();
    unsafe {
        let mut session = 0;
        let mut key = [0; 33];
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return 0;
        }
        let mut rows = vec![RM_PROCESS_INFO::default(); 64];
        let (mut needed, mut count, mut reasons) = (0, rows.len() as u32, 0);
        let ok = RmRegisterResources(
            session,
            names.len() as u32,
            names.as_ptr(),
            0,
            null(),
            0,
            null(),
        ) == 0
            && RmGetList(
                session,
                &mut needed,
                &mut count,
                rows.as_mut_ptr(),
                &mut reasons,
            ) == 0;

        let mut current = 0;
        if !ok || ProcessIdToSessionId(GetCurrentProcessId(), &mut current) == 0 {
            RmEndSession(session);
            return 0;
        }
        let mut handles = vec![];
        for row in rows.iter().take(count as usize) {
            let pid = row.Process.dwProcessId;
            if pid == self_pid
                || row.TSSessionId != current
                || ![RmMainWindow, RmOtherWindow, RmUnknownApp].contains(&row.ApplicationType)
            {
                continue;
            }
            let h = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | 0x100000,
                0,
                pid,
            );
            if h == null_mut() {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut n = 1024;
            let (mut start, mut end, mut kernel, mut user) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            let expected = row.Process.ProcessStartTime;
            let mut critical = 1;
            let safe_image = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0 && {
                let img = String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
                let fname = img.rsplit('\\').next().unwrap_or("");
                !matches!(
                    fname,
                    "explorer.exe"
                        | "svchost.exe"
                        | "csrss.exe"
                        | "winlogon.exe"
                        | "lsass.exe"
                        | "services.exe"
                        | "dwm.exe"
                        | "luma.exe"
                )
            };
            if safe_image
                && GetProcessTimes(h, &mut start, &mut end, &mut kernel, &mut user) != 0
                && start.dwLowDateTime == expected.dwLowDateTime
                && start.dwHighDateTime == expected.dwHighDateTime
                && IsProcessCritical(h, &mut critical) != 0
                && critical == 0
            {
                EnumWindows(Some(close_window), pid as isize);
                handles.push((h, pid));
            } else {
                CloseHandle(h);
            }
        }
        let mut closed = 0;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        for (h, pid) in handles {
            let ms = deadline
                .saturating_duration_since(std::time::Instant::now())
                .as_millis() as u32;
            count = rows.len() as u32;
            if WaitForSingleObject(h, ms) == WAIT_TIMEOUT
                && RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    rows.as_mut_ptr(),
                    &mut reasons,
                ) == 0
                && rows
                    .iter()
                    .take(count as usize)
                    .any(|r| r.Process.dwProcessId == pid)
                && TerminateProcess(h, 1) != 0
            {
                WaitForSingleObject(h, 1500);
                closed += 1;
            } else {
                closed += 1;
            }
            CloseHandle(h);
        }
        RmEndSession(session);
        closed
    }
}

use crate::{catalog::App, windows::wide};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Component, Path, PathBuf},
    process::Command,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::*,
    UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
};
use winreg::{enums::*, RegKey, HKCU, HKLM};

const UNINSTALL_KEYS: [&str; 2] = [
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
    r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];

const BLOCKED_NAMES: &[&str] = &[
    "windows",
    "microsoft",
    "microsoft corporation",
    "system",
    "system32",
    "syswow64",
    "program files",
    "program files (x86)",
    "programdata",
    "users",
    "appdata",
    "local",
    "roaming",
    "locallow",
    "temp",
    "tmp",
    "common files",
    "packages",
    "programs",
    "desktop",
    "documents",
    "downloads",
    "start menu",
    "startup",
    "drivers",
    "fonts",
    "logs",
    "cache",
    "data",
    "bin",
    "lib",
    "app",
    "apps",
    "default",
    "public",
    "all users",
    "intel",
    "amd",
    "nvidia",
    "realtek",
    "unknown",
    "policies",
    "classes",
    "clients",
    "registeredapplications",
];

const BLOCKED_EXES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "reg.exe",
    "regedit.exe",
    "format.com",
    "diskpart.exe",
    "bcdedit.exe",
];

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum LeftoverKind {
    Folder,
    File,
    RegistryKey,
    RegistryValue,
    ScheduledTask,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Leftover {
    pub kind: LeftoverKind,
    pub machine: bool,
    pub path: String,
    pub value_name: String,
    pub bytes: u64,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub enum UninstallTarget {
    Desktop(PathBuf, String),
    Appx(String),
}

#[derive(Default, Debug)]
pub struct CleanReport {
    pub removed_files: usize,
    pub removed_registry: usize,
    pub removed_tasks: usize,
    pub closed_locks: usize,
    pub bytes_freed: u64,
    pub failed: usize,
}

fn open_app_key(app: &App) -> Option<RegKey> {
    if !app.reg_root.is_empty() && !app.reg_key.is_empty() {
        let root = if app.reg_root == "HKLM" { &HKLM } else { &HKCU };
        if let Ok(k) = root.open_subkey(&app.reg_key) {
            return Some(k);
        }
    }
    for root in [&HKCU, &HKLM] {
        for base in UNINSTALL_KEYS {
            let Ok(parent) = root.open_subkey(base) else {
                continue;
            };
            for child in parent.enum_keys().flatten() {
                let Ok(k) = parent.open_subkey(&child) else {
                    continue;
                };
                if k.get_value::<String, _>("DisplayName")
                    .is_ok_and(|n| n.trim() == app.name)
                {
                    return Some(k);
                }
            }
        }
    }
    None
}

fn lookup_uninstall_string(app: &App) -> Option<String> {
    let k = open_app_key(app)?;
    if ["SystemComponent", "NoRemove"]
        .iter()
        .any(|f| k.get_value::<u32, _>(*f).unwrap_or_default() != 0)
    {
        return None;
    }
    let raw = k
        .get_value::<String, _>("UninstallString")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            k.get_value::<String, _>("QuietUninstallString")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })?;
    Some(raw)
}

fn expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let var = &after[..end];
            if !var.is_empty() {
                if let Ok(val) = std::env::var(var) {
                    out.push_str(&val);
                    rest = &after[end + 1..];
                    continue;
                }
            }
            out.push('%');
            out.push_str(var);
            out.push('%');
            rest = &after[end + 1..];
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn parse(raw: &str) -> Option<(PathBuf, String)> {
    let expanded = expand_env(raw.trim());
    let raw = expanded.trim();
    let (exe, args) = if let Some(q) = raw.strip_prefix('"') {
        q.split_once('"')?
    } else if let Some(n) = raw.to_ascii_lowercase().find(".exe") {
        raw.split_at(n + 4)
    } else {
        return None;
    };
    let path = PathBuf::from(exe.trim());
    let file = path.file_name()?.to_str()?.to_ascii_lowercase();
    if file == "msiexec.exe" {
        let start = args.find('{')?;
        let id = args.get(start..start + 38)?;
        if !id.ends_with('}')
            || !id[1..37].bytes().enumerate().all(|(i, c)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    c == b'-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
        {
            return None;
        }
        return Some((
            PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\msiexec.exe"),
            format!("/x {id}"),
        ));
    }
    if BLOCKED_EXES.contains(&file.as_str()) {
        return None;
    }
    if !path.is_absolute() || exe.starts_with(r"\") || !file.ends_with(".exe") || !path.is_file() {
        return None;
    }
    Some((path, args.trim().to_owned()))
}

fn valid_package_full(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() < 260
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b'~'))
}

pub fn target(app: &App) -> Option<UninstallTarget> {
    if !app.package_full.is_empty() && valid_package_full(&app.package_full) && app.removable {
        return Some(UninstallTarget::Appx(app.package_full.clone()));
    }
    let raw = lookup_uninstall_string(app)?;
    let (exe, args) = parse(&raw)?;
    Some(UninstallTarget::Desktop(exe, args))
}

fn run_elevated_exe(exe: &Path, args: &str) -> Result<(), String> {
    let exe_w = wide(exe.to_str().ok_or("Path uninstaller tidak valid.")?);
    let args_w = wide(args);
    let verb = wide("runas");
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of_val(&info) as _;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = exe_w.as_ptr();
        if !args.is_empty() {
            info.lpParameters = args_w.as_ptr();
        }
        info.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return Err("Permintaan administrator dibatalkan atau uninstaller gagal dijalankan.".into());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        // 0 = success, 3010 = success (reboot required)
        if code != 0 && code != 3010 {
            return Err(format!("Uninstaller selesai dengan kode {code} (mungkin dibatalkan)."));
        }
        Ok(())
    }
}

pub fn uninstall(app: &App, expected: UninstallTarget) -> Result<(), String> {
    match expected {
        UninstallTarget::Appx(pkg) => {
            if !valid_package_full(&pkg) {
                return Err("Nama paket Windows tidak valid.".into());
            }
            let ps = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let out = Command::new(ps)
                .creation_flags(0x08000000)
                .env("LUMA_PKG", &pkg)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Remove-AppxPackage -Package $env:LUMA_PKG -ErrorAction Stop",
                ])
                .output()
                .map_err(|e| format!("Gagal menjalankan Remove-AppxPackage: {e}"))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(if err.is_empty() {
                    "Paket Windows tidak dapat dihapus atau dilindungi sistem.".into()
                } else {
                    format!("Gagal uninstall paket: {err}")
                });
            }
            Ok(())
        }
        UninstallTarget::Desktop(expected_exe, expected_args) => {
            let raw = lookup_uninstall_string(app).ok_or("Aplikasi tidak lagi terdaftar.")?;
            let (exe, args) =
                parse(&raw).ok_or("Uninstaller ini tidak dapat dijalankan otomatis.")?;
            if (&exe, &args) != (&expected_exe, &expected_args) {
                return Err("Perintah uninstall berubah. Muat ulang daftar aplikasi.".into());
            }
            let mut cmd = Command::new(&exe);
            if !args.is_empty() {
                cmd.raw_arg(&args);
            }
            match cmd.status() {
                Ok(status) => {
                    let code = status.code().unwrap_or(1);
                    if status.success() || code == 3010 {
                        Ok(())
                    } else {
                        Err("Uninstall dibatalkan atau belum selesai.".into())
                    }
                }
                Err(e) if e.raw_os_error() == Some(740) => {
                    // ERROR_ELEVATION_REQUIRED -> luncurkan dengan UAC (runas)
                    run_elevated_exe(&exe, &args)
                }
                Err(e) => Err(format!("Gagal menjalankan uninstaller: {e}")),
            }
        }
    }
}

fn is_blocked_token(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    if low.len() < 3
        || low.contains([':', '/', '\\', '*', '?', '"', '<', '>', '|'])
        || low.ends_with(['.', ' '])
    {
        return true;
    }
    BLOCKED_NAMES.contains(&low.as_str())
}

pub fn clean_app_name(name: &str) -> String {
    let mut s = name.trim().to_string();
    // Hapus tanda kurung di akhir seperti "(x64)", "(64-bit)", "(x64 en-US)"
    while let Some(idx) = s.rfind('(') {
        if s.ends_with(')') && idx > 2 {
            s = s[..idx].trim_end().to_string();
        } else {
            break;
        }
    }
    // Hapus nomor versi di akhir seperti " 24.08", " v1.2.3", " 1.0"
    loop {
        let Some((head, tail)) = s.rsplit_once(' ') else {
            break;
        };
        let t = tail.trim_start_matches(['v', 'V']);
        if !t.is_empty()
            && t.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b'-')
            && t.bytes().any(|b| b.is_ascii_digit())
            && head.trim().len() >= 3
        {
            s = head.trim_end().to_string();
        } else {
            break;
        }
    }
    s.trim().to_string()
}

fn candidate_names(app: &App) -> Vec<String> {
    let mut out = vec![];
    let mut push_unique = |s: String| {
        let trimmed = s.trim().to_string();
        if !is_blocked_token(&trimmed)
            && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&trimmed))
        {
            out.push(trimmed);
        }
    };
    push_unique(app.name.clone());
    let cleaned = clean_app_name(&app.name);
    push_unique(cleaned);
    out
}

fn clean_publisher(pub_name: &str) -> Option<String> {
    let p = pub_name.trim();
    if is_blocked_token(p) {
        return None;
    }
    Some(p.to_string())
}

const ROOT_BLOCKED_FOLDERS: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "users",
    "perflogs",
    "recovery",
    "$recycle.bin",
    "system volume information",
    "boot",
    "documents and settings",
    "msocache",
    "config.msi",
    "intel",
    "amd",
    "nvidia",
    "onedrivetemp",
];

pub fn is_safe_delete_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let s = path.to_string_lossy();
    if s.starts_with(r"\\") || s.contains("..") {
        return false;
    }
    // Minimal 3 komponen: Prefix("C:") + RootDir("\") + Normal("NamaFolder")
    // Root drive (C:\) hanya 2 komponen -> selalu diblokir.
    let comps: Vec<_> = path.components().collect();
    if comps.len() < 3 {
        return false;
    }
    // Jika folder tingkat 1 langsung di root drive (misal C:\Windows vs D:\GameLama),
    // blokir folder sistem kritis tetapi izinkan folder biasa milik user!
    if comps.len() == 3 {
        if let Some(Component::Normal(first)) = comps.get(2) {
            let low_first = first.to_string_lossy().to_ascii_lowercase();
            if low_first.starts_with('$') || ROOT_BLOCKED_FOLDERS.contains(&low_first.as_str()) {
                return false;
            }
        }
    }
    let low = s.to_ascii_lowercase();
    for env_key in [
        "SystemRoot",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
    ] {
        if let Some(base) = std::env::var_os(env_key) {
            let b = base.to_string_lossy().to_ascii_lowercase();
            let b_trimmed = b.trim_end_matches('\\');
            let p_trimmed = low.trim_end_matches('\\');
            if p_trimmed == b_trimmed {
                return false;
            }
            if env_key == "SystemRoot" && p_trimmed.starts_with(&format!("{b_trimmed}\\")) {
                return false;
            }
        }
    }
    if comps.len() >= 4 {
        if let Some(Component::Normal(last)) = comps.last() {
            if is_blocked_token(&last.to_string_lossy()) {
                return false;
            }
        }
    }
    crate::cleaner::plain(path)
}

/// Deteksi apakah sebuah folder mengandung executable uninstaller atau cocok dengan aplikasi terinstal.
pub fn inspect_folder_for_app(
    folder: &Path,
    installed: &[App],
) -> (Option<App>, bool) {
    let low = folder
        .to_string_lossy()
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    let folder_name = folder
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    // 1. Cek kecocokan langsung lewat install_location di katalog aplikasi
    if let Some(app) = installed.iter().find(|a| {
        !a.install_location.is_empty()
            && a.install_location
                .trim_end_matches('\\')
                .eq_ignore_ascii_case(&low)
    }) {
        return (Some(app.clone()), app.removable);
    }

    // 2. Cek apakah di dalam folder (tingkat 1) ada file uninstaller (unins*.exe / uninstall*.exe)
    let mut has_uninstaller = false;
    if let Ok(entries) = fs::read_dir(folder) {
        for e in entries.flatten().take(80) {
            let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
            if fname.ends_with(".exe") && (fname.contains("unins") || fname.contains("uninstall")) {
                has_uninstaller = true;
                break;
            }
        }
    }

    // 3. Cek kecocokan nama folder dengan aplikasi terinstal
    if !folder_name.is_empty() && folder_name.len() >= 3 {
        if let Some(app) = installed.iter().find(|a| {
            a.name.eq_ignore_ascii_case(&folder_name)
                || clean_app_name(&a.name).eq_ignore_ascii_case(&folder_name)
        }) {
            return (Some(app.clone()), app.removable || has_uninstaller);
        }
    }

    (None, has_uninstaller)
}

fn find_matching_dir(base: &Path, name: &str) -> Option<PathBuf> {
    let exact = base.join(name);
    if exact.is_dir() && is_safe_delete_path(&exact) {
        return Some(exact);
    }
    None
}

fn scan_shortcuts(names: &[String], seen: &mut HashSet<String>, found: &mut Vec<Leftover>) {
    let mut dirs = vec![];
    if let Some(u) = std::env::var_os("USERPROFILE") {
        dirs.push((PathBuf::from(&u).join("Desktop"), false, "Shortcut Desktop"));
    }
    if let Some(p) = std::env::var_os("PUBLIC") {
        dirs.push((PathBuf::from(&p).join("Desktop"), true, "Shortcut Desktop (Publik)"));
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        dirs.push((
            PathBuf::from(&a).join(r"Microsoft\Windows\Start Menu\Programs"),
            false,
            "Shortcut Menu Start",
        ));
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push((
            PathBuf::from(&pd).join(r"Microsoft\Windows\Start Menu\Programs"),
            true,
            "Shortcut Menu Start (Komputer)",
        ));
    }
    for (root_dir, machine, label) in dirs {
        let mut stack = vec![(root_dir, 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > 4 {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                let fname = entry.file_name().to_string_lossy().to_string();
                let stem = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let matched = names.iter().any(|n| {
                    fname.eq_ignore_ascii_case(n)
                        || stem.eq_ignore_ascii_case(n)
                        || (n.len() >= 5 && stem.to_ascii_lowercase().contains(&n.to_ascii_lowercase()))
                });
                if p.is_dir() {
                    if matched && is_safe_delete_path(&p) {
                        let key = p.to_string_lossy().to_ascii_lowercase();
                        if seen.insert(key) {
                            found.push(Leftover {
                                kind: LeftoverKind::Folder,
                                machine,
                                path: p.display().to_string(),
                                value_name: String::new(),
                                bytes: crate::storage::measure(p),
                                detail: format!("Folder {label}"),
                            });
                        }
                    } else if crate::cleaner::plain(&p) {
                        stack.push((p, depth + 1));
                    }
                } else if matched
                    && p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                    && is_safe_delete_path(&p)
                {
                    let key = p.to_string_lossy().to_ascii_lowercase();
                    if seen.insert(key) {
                        let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        found.push(Leftover {
                            kind: LeftoverKind::File,
                            machine,
                            path: p.display().to_string(),
                            value_name: String::new(),
                            bytes,
                            detail: label.into(),
                        });
                    }
                }
            }
        }
    }
}

fn scan_registry_leftovers(
    app: &App,
    names: &[String],
    publisher: Option<&str>,
    seen: &mut HashSet<String>,
    found: &mut Vec<Leftover>,
) {
    // 1. Cek key Uninstall asli jika masih ada
    if !app.reg_root.is_empty() && !app.reg_key.is_empty() {
        let machine = app.reg_root == "HKLM";
        let root = if machine { &HKLM } else { &HKCU };
        if root.open_subkey(&app.reg_key).is_ok() {
            let full = format!("{}\\{}", app.reg_root, app.reg_key);
            if seen.insert(full.to_ascii_lowercase()) {
                found.push(Leftover {
                    kind: LeftoverKind::RegistryKey,
                    machine,
                    path: full,
                    value_name: String::new(),
                    bytes: 0,
                    detail: if machine {
                        "Entri Uninstall tersisa (HKLM / UAC)".into()
                    } else {
                        "Entri Uninstall tersisa (HKCU)".into()
                    },
                });
            }
        }
    }

    // 2. Cek entri Uninstall lain dengan DisplayName sama
    for (machine, root_name, root) in [(false, "HKCU", &HKCU), (true, "HKLM", &HKLM)] {
        for base in UNINSTALL_KEYS {
            let Ok(parent) = root.open_subkey(base) else {
                continue;
            };
            for child in parent.enum_keys().flatten() {
                let Ok(k) = parent.open_subkey(&child) else {
                    continue;
                };
                if k.get_value::<u32, _>("SystemComponent").unwrap_or_default() != 0 {
                    continue;
                }
                if let Ok(dn) = k.get_value::<String, _>("DisplayName") {
                    if dn.trim().eq_ignore_ascii_case(&app.name) {
                        let full = format!(r"{root_name}\{base}\{child}");
                        if seen.insert(full.to_ascii_lowercase()) {
                            found.push(Leftover {
                                kind: LeftoverKind::RegistryKey,
                                machine,
                                path: full,
                                value_name: String::new(),
                                bytes: 0,
                                detail: if machine {
                                    "Entri Uninstall tersisa (HKLM / UAC)".into()
                                } else {
                                    "Entri Uninstall tersisa (HKCU)".into()
                                },
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Cek kunci Software\<App> dan Software\<Publisher>\<App>
    let sw_bases: &[(bool, &str, &RegKey, &str)] = &[
        (false, "HKCU", &HKCU, "Software"),
        (true, "HKLM", &HKLM, "Software"),
        (true, "HKLM", &HKLM, r"Software\WOW6432Node"),
    ];
    for &(machine, root_name, root, base) in sw_bases {
        for n in names {
            let sub = format!(r"{base}\{n}");
            if root.open_subkey(&sub).is_ok() {
                let full = format!(r"{root_name}\{sub}");
                if seen.insert(full.to_ascii_lowercase()) {
                    found.push(Leftover {
                        kind: LeftoverKind::RegistryKey,
                        machine,
                        path: full,
                        value_name: String::new(),
                        bytes: 0,
                        detail: if machine {
                            "Kunci Registry Software (HKLM / UAC)".into()
                        } else {
                            "Kunci Registry Software (HKCU)".into()
                        },
                    });
                }
            }
            if let Some(pub_name) = publisher {
                if !pub_name.eq_ignore_ascii_case(n) {
                    let sub_pub = format!(r"{base}\{pub_name}\{n}");
                    if root.open_subkey(&sub_pub).is_ok() {
                        let full = format!(r"{root_name}\{sub_pub}");
                        if seen.insert(full.to_ascii_lowercase()) {
                            found.push(Leftover {
                                kind: LeftoverKind::RegistryKey,
                                machine,
                                path: full,
                                value_name: String::new(),
                                bytes: 0,
                                detail: if machine {
                                    "Kunci Registry Penerbit (HKLM / UAC)".into()
                                } else {
                                    "Kunci Registry Penerbit (HKCU)".into()
                                },
                            });
                        }
                    }
                }
            }
        }
    }

    // 4. Cek entri Startup Run yg merujuk ke install_location atau nama app
    let install_low = app.install_location.trim().to_ascii_lowercase();
    for (machine, root_name, root) in [(false, "HKCU", &HKCU), (true, "HKLM", &HKLM)] {
        let run_path = r"Software\Microsoft\Windows\CurrentVersion\Run";
        let Ok(run) = root.open_subkey(run_path) else {
            continue;
        };
        for (val_name, val) in run.enum_values().flatten() {
            if !matches!(val.vtype, REG_SZ | REG_EXPAND_SZ) {
                continue;
            }
            let Ok(cmd) = run.get_value::<String, _>(&val_name) else {
                continue;
            };
            let cmd_low = cmd.to_ascii_lowercase();
            let by_name = names.iter().any(|n| val_name.eq_ignore_ascii_case(n));
            let by_loc = install_low.len() >= 8 && cmd_low.contains(&install_low);
            if by_name || by_loc {
                let id = format!(r"{root_name}\{run_path}::{val_name}").to_ascii_lowercase();
                if seen.insert(id) {
                    found.push(Leftover {
                        kind: LeftoverKind::RegistryValue,
                        machine,
                        path: format!(r"{root_name}\{run_path}"),
                        value_name: val_name,
                        bytes: 0,
                        detail: if machine {
                            "Entri Startup tersisa (HKLM / UAC)".into()
                        } else {
                            "Entri Startup tersisa (HKCU)".into()
                        },
                    });
                }
            }
        }
    }
}

/// Pindai folder data & cache milik aplikasi (aman digunakan bahkan saat aplikasi masih terinstal)
pub fn scan_app_data(app: &App) -> Vec<Leftover> {
    let names = candidate_names(app);
    let publisher = clean_publisher(&app.publisher);
    let mut found = vec![];
    let mut seen = HashSet::new();

    // Khusus Paket Windows (Appx): cek LocalCache / TempState di Packages
    if !app.package_full.is_empty() {
        if let (Some(local), Some(family)) = (
            std::env::var_os("LOCALAPPDATA"),
            app.package_full.split('_').next().and_then(|name_part| {
                app.package_full
                    .rsplit('_')
                    .next()
                    .map(|pub_id| format!("{name_part}_{pub_id}"))
            }),
        ) {
            let pkg_root = PathBuf::from(local).join("Packages").join(family);
            for sub in ["LocalCache", "TempState", r"AC\INetCache"] {
                let p = pkg_root.join(sub);
                if p.is_dir() && is_safe_delete_path(&p) {
                    let bytes = crate::storage::measure(p.clone());
                    if bytes > 0 && seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                        found.push(Leftover {
                            kind: LeftoverKind::Folder,
                            machine: false,
                            path: p.display().to_string(),
                            value_name: String::new(),
                            bytes,
                            detail: format!("Cache Paket Windows ({sub})"),
                        });
                    }
                }
            }
        }
    }

    let mut data_bases: Vec<(PathBuf, bool, &str)> = vec![];
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        data_bases.push((PathBuf::from(p), false, "Data AppData (Local)"));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        data_bases.push((PathBuf::from(p), false, "Data AppData (Roaming)"));
    }
    if let Some(p) = std::env::var_os("USERPROFILE") {
        data_bases.push((
            PathBuf::from(p).join(r"AppData\LocalLow"),
            false,
            "Data AppData (LocalLow)",
        ));
    }
    if let Some(p) = std::env::var_os("ProgramData") {
        data_bases.push((PathBuf::from(p), true, "Data ProgramData"));
    }

    for (base, machine, label) in data_bases {
        for n in &names {
            if let Some(p) = find_matching_dir(&base, n) {
                if seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                    found.push(Leftover {
                        kind: LeftoverKind::Folder,
                        machine,
                        path: p.display().to_string(),
                        value_name: String::new(),
                        bytes: crate::storage::measure(p),
                        detail: label.into(),
                    });
                }
            }
            if let Some(pub_name) = publisher.as_deref() {
                if !pub_name.eq_ignore_ascii_case(n) {
                    let pub_base = base.join(pub_name);
                    if let Some(p) = find_matching_dir(&pub_base, n) {
                        if seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                            found.push(Leftover {
                                kind: LeftoverKind::Folder,
                                machine,
                                path: p.display().to_string(),
                                value_name: String::new(),
                                bytes: crate::storage::measure(p),
                                detail: format!("{label} ({pub_name})"),
                            });
                        }
                    }
                }
            }
        }
    }

    found.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    found
}

/// Pindai mendalam ala Revo Uninstaller: folder instalasi, AppData, ProgramData, shortcut, dan seluruh sisa Registry
pub fn scan_leftovers(app: &App) -> Vec<Leftover> {
    let names = candidate_names(app);
    let publisher = clean_publisher(&app.publisher);
    let mut found = scan_app_data(app);
    let mut seen: HashSet<String> = found
        .iter()
        .map(|l| l.path.to_ascii_lowercase())
        .collect();

    // 1. InstallLocation asli jika masih ada
    if !app.install_location.is_empty() {
        let p = PathBuf::from(app.install_location.trim().trim_matches('"'));
        if p.is_dir() && is_safe_delete_path(&p) && seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
            let machine = p
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("program files");
            found.push(Leftover {
                kind: LeftoverKind::Folder,
                machine,
                path: p.display().to_string(),
                value_name: String::new(),
                bytes: crate::storage::measure(p),
                detail: "Folder instalasi tersisa".into(),
            });
        }
    }

    // 2. Program Files & LocalAppData\Programs
    let mut prog_bases: Vec<(PathBuf, bool, &str)> = vec![];
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        prog_bases.push((PathBuf::from(p).join("Programs"), false, "Folder Programs (Pengguna)"));
    }
    if let Some(p) = std::env::var_os("ProgramFiles") {
        prog_bases.push((PathBuf::from(p), true, "Folder Program Files"));
    }
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        prog_bases.push((PathBuf::from(p), true, "Folder Program Files (x86)"));
    }
    for (base, machine, label) in prog_bases {
        for n in &names {
            if let Some(p) = find_matching_dir(&base, n) {
                if seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                    found.push(Leftover {
                        kind: LeftoverKind::Folder,
                        machine,
                        path: p.display().to_string(),
                        value_name: String::new(),
                        bytes: crate::storage::measure(p),
                        detail: label.into(),
                    });
                }
            }
            if let Some(pub_name) = publisher.as_deref() {
                if !pub_name.eq_ignore_ascii_case(n) {
                    let pub_base = base.join(pub_name);
                    if let Some(p) = find_matching_dir(&pub_base, n) {
                        if seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                            found.push(Leftover {
                                kind: LeftoverKind::Folder,
                                machine,
                                path: p.display().to_string(),
                                value_name: String::new(),
                                bytes: crate::storage::measure(p),
                                detail: format!("{label} ({pub_name})"),
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Shortcut .lnk asli & tersisa (rekursif)
    if !app.shortcut_path.is_empty() {
        let p = PathBuf::from(app.shortcut_path.trim());
        if p.is_file() && is_safe_delete_path(&p) && seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
            let machine = p
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("programdata");
            let bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            found.push(Leftover {
                kind: LeftoverKind::File,
                machine,
                path: p.display().to_string(),
                value_name: String::new(),
                bytes,
                detail: "Shortcut Menu Start aplikasi".into(),
            });
        }
    }
    scan_shortcuts(&names, &mut seen, &mut found);

    // 4. Sisa Registry (Uninstall, Software, Startup Run)
    scan_registry_leftovers(app, &names, publisher.as_deref(), &mut seen, &mut found);

    // 5. Sisa Scheduled Tasks (di luar \Microsoft\Windows)
    scan_scheduled_tasks(&names, &mut seen, &mut found);

    found
}

fn scan_scheduled_tasks(names: &[String], seen: &mut HashSet<String>, found: &mut Vec<Leftover>) {
    let Some(sys) = std::env::var_os("SystemRoot") else {
        return;
    };
    let tasks_root = PathBuf::from(sys).join(r"System32\Tasks");
    if !tasks_root.is_dir() {
        return;
    }
    let mut stack = vec![(tasks_root, String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            let full_tn = if prefix.is_empty() {
                format!(r"\{fname}")
            } else {
                format!(r"{prefix}\{fname}")
            };
            let low_tn = full_tn.to_ascii_lowercase();
            // Jangan pernah sentuh task bawaan Microsoft / Windows
            if low_tn == r"\microsoft" || low_tn.starts_with(r"\microsoft\") {
                continue;
            }
            if p.is_dir() {
                stack.push((p, full_tn));
            } else if p.is_file() {
                let matched = names.iter().any(|n| {
                    let nl = n.to_ascii_lowercase();
                    nl.len() >= 4 && (fname.to_ascii_lowercase().contains(&nl) || low_tn.contains(&nl))
                });
                if matched && seen.insert(format!("task::{low_tn}")) {
                    found.push(Leftover {
                        kind: LeftoverKind::ScheduledTask,
                        machine: true,
                        path: full_tn,
                        value_name: String::new(),
                        bytes: 0,
                        detail: "Scheduled Task tersisa (UAC)".into(),
                    });
                }
            }
        }
    }
}

/// Pindai folder lama di AppData / ProgramData yang tidak cocok dengan aplikasi mana pun yang sedang terinstal.
pub fn scan_orphan_folders(installed: &[App]) -> Vec<Leftover> {
    let mut known: Vec<String> = vec![
        "luma".into(),
        "lumanative".into(),
        "google".into(),
        "mozilla".into(),
        "adobe".into(),
        "apple".into(),
        "apple computer".into(),
        "jetbrains".into(),
        "python".into(),
        "npm".into(),
        "npm-cache".into(),
        "pip".into(),
        "cargo".into(),
        "rustup".into(),
        "nuget".into(),
        "yarn".into(),
        "pnpm".into(),
        "uv".into(),
        "git".into(),
        "github".into(),
        "ssh".into(),
        "vulkan".into(),
        "directx".into(),
        "d3dscache".into(),
        "crashdumps".into(),
        "squirreltemp".into(),
        "elevateddiagnostics".into(),
        "connecteddevicesplatform".into(),
        "comms".into(),
        "publishers".into(),
        "package cache".into(),
        "virtualstore".into(),
        "iconcache".into(),
        "webcache".into(),
        "wmp".into(),
        "onenote".into(),
        "office".into(),
        "edge".into(),
        "defender".into(),
        "security".into(),
    ];
    for app in installed {
        for tok in candidate_names(app) {
            known.push(tok.to_ascii_lowercase());
            // Tambahkan kata pertama bila >= 4 huruf agar tidak false-positive (misal "Visual Studio Code" -> "visual")
            if let Some(first) = tok.split_whitespace().next() {
                if first.len() >= 4 {
                    known.push(first.to_ascii_lowercase());
                }
            }
        }
        if let Some(p) = clean_publisher(&app.publisher) {
            known.push(p.to_ascii_lowercase());
            if let Some(first) = p.split_whitespace().next() {
                if first.len() >= 4 {
                    known.push(first.to_ascii_lowercase());
                }
            }
        }
        if !app.install_location.is_empty() {
            if let Some(folder) = Path::new(&app.install_location).file_name() {
                let fl = folder.to_string_lossy().to_ascii_lowercase();
                if fl.len() >= 3 {
                    known.push(fl);
                }
            }
        }
    }

    let mut bases: Vec<(PathBuf, bool, &str)> = vec![];
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        bases.push((PathBuf::from(p), false, "Sisa Lama · AppData Local"));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        bases.push((PathBuf::from(p), false, "Sisa Lama · AppData Roaming"));
    }
    if let Some(p) = std::env::var_os("USERPROFILE") {
        bases.push((
            PathBuf::from(p).join(r"AppData\LocalLow"),
            false,
            "Sisa Lama · AppData LocalLow",
        ));
    }
    if let Some(p) = std::env::var_os("ProgramData") {
        bases.push((PathBuf::from(p), true, "Sisa Lama · ProgramData"));
    }

    let mut found = vec![];
    let mut seen = HashSet::new();
    for (base, machine, label) in bases {
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() || !is_safe_delete_path(&p) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let low = name.to_ascii_lowercase();
            if low.starts_with('.') || low.starts_with('{') || is_blocked_token(&low) {
                continue;
            }
            let is_known = known.iter().any(|k| {
                low == *k
                    || (k.len() >= 4 && low.contains(k.as_str()))
                    || (low.len() >= 4 && k.contains(low.as_str()))
            });
            if is_known {
                continue;
            }
            let bytes = crate::storage::measure(p.clone());
            // Hanya tampilkan folder sisa lama >= 1 MB agar daftar fokus dan tidak berisik
            if bytes < 1_048_576 {
                continue;
            }
            if seen.insert(p.to_string_lossy().to_ascii_lowercase()) {
                found.push(Leftover {
                    kind: LeftoverKind::Folder,
                    machine,
                    path: p.display().to_string(),
                    value_name: String::new(),
                    bytes,
                    detail: format!("{label} ({name})"),
                });
            }
        }
    }
    found.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    found.truncate(120);
    found
}

fn split_reg_path(full: &str) -> Option<(&'static RegKey, &str)> {
    if let Some(rest) = full.strip_prefix(r"HKCU\") {
        Some((&HKCU, rest))
    } else if let Some(rest) = full.strip_prefix(r"HKLM\") {
        Some((&HKLM, rest))
    } else {
        None
    }
}

fn backup_reg_key(root: &RegKey, subkey: &str) {
    let Ok(source) = root.open_subkey(subkey) else {
        return;
    };
    let tag = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    if let Ok((backup, _)) = root.create_subkey(format!(r"Software\Luma\ArchivedLeftovers\{tag}")) {
        let _ = backup.set_value("OriginalKey", &subkey);
        if let Ok((vals, _)) = backup.create_subkey("Values") {
            for (n, v) in source.enum_values().flatten() {
                let _ = vals.set_raw_value(&n, &v);
            }
        }
    }
}

fn delete_single(item: &Leftover) -> Result<bool, ErrorKind> {
    match item.kind {
        LeftoverKind::Folder => {
            let p = PathBuf::from(&item.path);
            if !p.exists() {
                return Ok(false);
            }
            if !is_safe_delete_path(&p) {
                return Err(ErrorKind::InvalidInput);
            }
            fs::remove_dir_all(&p).map(|_| true).map_err(|e| e.kind())
        }
        LeftoverKind::File => {
            let p = PathBuf::from(&item.path);
            if !p.exists() {
                return Ok(false);
            }
            if !is_safe_delete_path(&p) {
                return Err(ErrorKind::InvalidInput);
            }
            fs::remove_file(&p).map(|_| true).map_err(|e| e.kind())
        }
        LeftoverKind::RegistryKey => {
            let Some((root, sub)) = split_reg_path(&item.path) else {
                return Err(ErrorKind::InvalidInput);
            };
            // Guardrail: hanya izinkan hapus di bawah Software\
            if !sub.to_ascii_lowercase().starts_with(r"software\")
                || sub.eq_ignore_ascii_case(r"software\microsoft")
                || sub.eq_ignore_ascii_case(r"software\wow6432node")
            {
                return Err(ErrorKind::InvalidInput);
            }
            backup_reg_key(root, sub);
            root.delete_subkey_all(sub)
                .map(|_| true)
                .map_err(|e| e.kind())
        }
        LeftoverKind::RegistryValue => {
            let Some((root, sub)) = split_reg_path(&item.path) else {
                return Err(ErrorKind::InvalidInput);
            };
            if !sub.to_ascii_lowercase().starts_with(r"software\") {
                return Err(ErrorKind::InvalidInput);
            }
            let key = root
                .open_subkey_with_flags(sub, KEY_SET_VALUE)
                .map_err(|e| e.kind())?;
            key.delete_value(&item.value_name)
                .map(|_| true)
                .map_err(|e| e.kind())
        }
        LeftoverKind::ScheduledTask => {
            if !item.path.starts_with('\\')
                || item.path.to_ascii_lowercase().starts_with(r"\microsoft\")
            {
                return Err(ErrorKind::InvalidInput);
            }
            let schtasks = PathBuf::from(
                std::env::var_os("SystemRoot").ok_or(ErrorKind::NotFound)?,
            )
            .join(r"System32\schtasks.exe");
            let out = Command::new(schtasks)
                .creation_flags(0x08000000)
                .args(["/Delete", "/TN", &item.path, "/F"])
                .output()
                .map_err(|e| e.kind())?;
            if out.status.success() {
                Ok(true)
            } else {
                Err(ErrorKind::PermissionDenied)
            }
        }
    }
}

/// Dipanggil dari proses elevated (--luma-task DeepClean)
pub fn clean_elevated(items: &[Leftover]) -> Result<CleanReport, String> {
    let mut report = CleanReport::default();
    for item in items {
        match delete_single(item) {
            Ok(true) => match item.kind {
                LeftoverKind::Folder | LeftoverKind::File => {
                    report.removed_files += 1;
                    report.bytes_freed += item.bytes;
                }
                LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                    report.removed_registry += 1;
                }
                LeftoverKind::ScheduledTask => {
                    report.removed_tasks += 1;
                }
            },
            Ok(false) => {}
            Err(_) => report.failed += 1,
        }
    }
    Ok(report)
}

/// Menghapus sisa file/folder, scheduled task & registry terpilih;
/// otomatis menutup proses pengunci (Restart Manager) bila file terkunci dan eskalasi UAC satu kali bila ada item HKLM / Program Files.
pub fn clean_leftovers(items: &[Leftover]) -> Result<CleanReport, String> {
    let mut report = CleanReport::default();
    let mut needs_admin = vec![];
    let mut locked_retry = vec![];
    for item in items {
        if item.machine
            && matches!(
                item.kind,
                LeftoverKind::RegistryKey
                    | LeftoverKind::RegistryValue
                    | LeftoverKind::ScheduledTask
            )
        {
            needs_admin.push(item.clone());
            continue;
        }
        match delete_single(item) {
            Ok(true) => match item.kind {
                LeftoverKind::Folder | LeftoverKind::File => {
                    report.removed_files += 1;
                    report.bytes_freed += item.bytes;
                }
                LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                    report.removed_registry += 1;
                }
                LeftoverKind::ScheduledTask => {
                    report.removed_tasks += 1;
                }
            },
            Ok(false) => {}
            Err(ErrorKind::PermissionDenied) => {
                if matches!(item.kind, LeftoverKind::Folder | LeftoverKind::File) {
                    locked_retry.push(item.clone());
                } else {
                    needs_admin.push(item.clone());
                }
            }
            Err(_) => {
                if matches!(item.kind, LeftoverKind::Folder | LeftoverKind::File) {
                    locked_retry.push(item.clone());
                } else {
                    report.failed += 1;
                }
            }
        }
    }

    // Jika ada folder/file yang terkunci, coba lepas kunci proses via Restart Manager lalu hapus ulang
    if !locked_retry.is_empty() {
        let paths: Vec<PathBuf> = locked_retry.iter().map(|i| PathBuf::from(&i.path)).collect();
        report.closed_locks += crate::cleaner::locks::release_paths(&paths);
        for item in locked_retry {
            match delete_single(&item) {
                Ok(true) => {
                    report.removed_files += 1;
                    report.bytes_freed += item.bytes;
                }
                Ok(false) => {}
                Err(ErrorKind::PermissionDenied) => needs_admin.push(item),
                Err(_) => report.failed += 1,
            }
        }
    }

    if !needs_admin.is_empty() {
        crate::admin::request(crate::admin::Action::DeepClean(needs_admin.clone()))?;
        for item in &needs_admin {
            let still_exists = match item.kind {
                LeftoverKind::Folder | LeftoverKind::File => Path::new(&item.path).exists(),
                LeftoverKind::RegistryKey => split_reg_path(&item.path)
                    .is_some_and(|(r, s)| r.open_subkey(s).is_ok()),
                LeftoverKind::RegistryValue => split_reg_path(&item.path)
                    .and_then(|(r, s)| r.open_subkey(s).ok())
                    .is_some_and(|k| k.get_raw_value(&item.value_name).is_ok()),
                LeftoverKind::ScheduledTask => std::env::var_os("SystemRoot").is_some_and(|s| {
                    PathBuf::from(s)
                        .join(r"System32\Tasks")
                        .join(item.path.trim_start_matches('\\'))
                        .exists()
                }),
            };
            if !still_exists {
                match item.kind {
                    LeftoverKind::Folder | LeftoverKind::File => {
                        report.removed_files += 1;
                        report.bytes_freed += item.bytes;
                    }
                    LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                        report.removed_registry += 1;
                    }
                    LeftoverKind::ScheduledTask => {
                        report.removed_tasks += 1;
                    }
                }
            } else {
                report.failed += 1;
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_commands() {
        assert!(parse("cmd.exe /c test").is_none());
        assert!(parse("powershell.exe -c test").is_none());
        assert!(parse("msiexec.exe /x {------------------------------------}").is_none());
        assert!(parse("msiexec.exe /x {bad}").is_none());
        assert_eq!(
            parse("MsiExec.exe /I{12345678-1234-1234-1234-123456789012}")
                .unwrap()
                .1,
            "/x {12345678-1234-1234-1234-123456789012}"
        );
    }

    #[test]
    fn clean_names_strip_version_and_arch() {
        assert_eq!(clean_app_name("7-Zip 24.08 (x64)"), "7-Zip");
        assert_eq!(clean_app_name("Mozilla Firefox (x64 en-US)"), "Mozilla Firefox");
        assert_eq!(clean_app_name("Discord"), "Discord");
        assert!(is_blocked_token("Windows"));
        assert!(is_blocked_token("Microsoft"));
        assert!(is_blocked_token("ab"));
        assert!(!is_blocked_token("Discord"));
    }

    #[test]
    fn safe_path_blocks_system_roots() {
        assert!(!is_safe_delete_path(Path::new(r"C:\")));
        assert!(!is_safe_delete_path(Path::new(r"C:\Windows")));
        assert!(!is_safe_delete_path(Path::new(r"C:\Windows\System32")));
        assert!(!is_safe_delete_path(Path::new(r"C:\Program Files")));
    }
}

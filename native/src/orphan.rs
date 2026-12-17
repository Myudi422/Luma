use serde::Serialize;
use std::{io::ErrorKind, path::PathBuf};
use winreg::{enums::*, RegKey, HKCU, HKLM};
#[derive(Clone, Serialize)]
pub struct Entry {
    pub name: String,
    pub machine: bool,
    pub path: String,
}
#[derive(Clone, Serialize)]
pub struct BackupEntry {
    pub tag: String,
    pub machine: bool,
    pub bucket: String,
    pub original_key: String,
    pub display_name: String,
}
const KEYS: [&str; 2] = [
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
    r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];
fn missing(s: &str) -> bool {
    let path = PathBuf::from(s);
    let Some(drive) = s.get(..2) else {
        return false;
    };
    if !path.is_absolute()
        || s.starts_with('\\')
        || !drive.eq_ignore_ascii_case(&std::env::var("SystemDrive").unwrap_or_default())
        || s.contains(['%', '*', '?'])
    {
        return false;
    }
    matches!(std::fs::symlink_metadata(path),Err(e) if e.kind()==ErrorKind::NotFound)
}
fn orphan(k: &RegKey) -> Option<String> {
    if k.query_info().ok()?.sub_keys != 0 {
        return None;
    }
    for flag in ["WindowsInstaller", "SystemComponent", "NoRemove"] {
        if k.get_value::<u32, _>(flag).unwrap_or_default() != 0 {
            return None;
        }
    }
    let raw = k.get_value::<String, _>("UninstallString").ok()?;
    let exe = if let Some(q) = raw.trim().strip_prefix('"') {
        q.split_once('"')?.0
    } else {
        raw.split_whitespace().next()?
    };
    if !exe.to_lowercase().ends_with(".exe") || !missing(exe) {
        return None;
    }
    let location = k
        .get_value::<String, _>("InstallLocation")
        .unwrap_or_default();
    if !location.is_empty() && !missing(location.trim_matches('"')) {
        return None;
    }
    if k.get_value::<String, _>("QuietUninstallString")
        .is_ok_and(|s| !s.is_empty() && s != raw)
    {
        return None;
    }
    Some(exe.to_string())
}
fn candidates(machine: bool) -> Vec<(Entry, String, String)> {
    let root = if machine { &HKLM } else { &HKCU };
    let mut out = vec![];
    for base in KEYS {
        let Ok(parent) = root.open_subkey(base) else {
            continue;
        };
        for key in parent.enum_keys().flatten() {
            let Ok(k) = parent.open_subkey(&key) else {
                continue;
            };
            let Ok(name) = k.get_value::<String, _>("DisplayName") else {
                continue;
            };
            if let Some(path) = orphan(&k) {
                out.push((
                    Entry {
                        name: name.trim().into(),
                        machine,
                        path,
                    },
                    base.to_owned(),
                    key,
                ))
            }
        }
    }
    out
}
pub fn stale_entries() -> Vec<Entry> {
    [false, true]
        .into_iter()
        .flat_map(candidates)
        .map(|t| t.0)
        .collect()
}

fn missing_local_exe(raw: &str) -> bool {
    let s = raw.trim().trim_matches('"');
    let path = PathBuf::from(s);
    if !path.is_absolute()
        || s.starts_with('\\')
        || s.contains(['%', '*', '?', '<', '>', '|'])
        || !s.to_ascii_lowercase().ends_with(".exe")
    {
        return false;
    }
    let low = s.to_ascii_lowercase();
    if let Some(sys) = std::env::var_os("SystemRoot") {
        if low.starts_with(&sys.to_string_lossy().to_ascii_lowercase()) {
            return false;
        }
    }
    // Pastikan drive-nya memang terpasang (ada root dir) supaya drive eksternal/USB yang dicabut tidak dianggap error!
    let Some(drive) = s.get(..2) else {
        return false;
    };
    if !PathBuf::from(format!("{drive}\\")).exists() {
        return false;
    }
    matches!(std::fs::symlink_metadata(&path), Err(e) if e.kind() == ErrorKind::NotFound)
}

fn extract_exe_from_cmd(raw: &str) -> Option<&str> {
    let t = raw.trim();
    if let Some(q) = t.strip_prefix('"') {
        q.split_once('"').map(|(exe, _)| exe)
    } else if let Some(idx) = t.to_ascii_lowercase().find(".exe") {
        t.get(..idx + 4)
    } else {
        None
    }
}

/// Pindai berbagai jenis error Registry Windows secara aman (Uninstaller Usang, Startup Rusak, App Paths Rusak, MUI Cache, AppCompat Store).
pub fn scan_registry_errors() -> Vec<crate::remove::Leftover> {
    use crate::remove::{Leftover, LeftoverKind};
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();

    // 1. Uninstaller Usang (HKCU & HKLM)
    for machine in [false, true] {
        let root_name = if machine { "HKLM" } else { "HKCU" };
        for (entry, base, key) in candidates(machine) {
            let full = format!(r"{root_name}\{base}\{key}");
            if seen.insert(full.to_ascii_lowercase()) {
                out.push(Leftover {
                    kind: LeftoverKind::RegistryKey,
                    machine,
                    path: full,
                    value_name: String::new(),
                    bytes: 0,
                    detail: format!("Uninstaller Usang · {}", entry.name),
                });
            }
        }
    }

    // 2. Startup Rusak (Run & Run32 dengan file .exe yang hilang)
    let run_paths: &[(bool, &str, &RegKey, &str)] = &[
        (false, "HKCU", &HKCU, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (true, "HKLM", &HKLM, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (true, "HKLM", &HKLM, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
    ];
    for &(machine, root_name, root, sub) in run_paths {
        let Ok(k) = root.open_subkey(sub) else { continue };
        for (val_name, val) in k.enum_values().flatten() {
            if val_name.is_empty() || !matches!(val.vtype, REG_SZ | REG_EXPAND_SZ) {
                continue;
            }
            let Ok(cmd) = k.get_value::<String, _>(&val_name) else { continue };
            if let Some(exe) = extract_exe_from_cmd(&cmd) {
                if missing_local_exe(exe) {
                    let full = format!(r"{root_name}\{sub}");
                    let id = format!("{full}::{val_name}").to_ascii_lowercase();
                    if seen.insert(id) {
                        out.push(Leftover {
                            kind: LeftoverKind::RegistryValue,
                            machine,
                            path: full,
                            value_name: val_name.clone(),
                            bytes: 0,
                            detail: format!("Startup Rusak · {val_name}"),
                        });
                    }
                }
            }
        }
    }

    // 3. App Paths Rusak (HKCU & HKLM)
    for (machine, root_name, root) in [(false, "HKCU", &HKCU), (true, "HKLM", &HKLM)] {
        let base = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
        let Ok(parent) = root.open_subkey(base) else { continue };
        for subkey in parent.enum_keys().flatten() {
            let Ok(k) = parent.open_subkey(&subkey) else { continue };
            let Ok(exe) = k.get_value::<String, _>("") else { continue };
            if missing_local_exe(&exe) {
                let full = format!(r"{root_name}\{base}\{subkey}");
                if seen.insert(full.to_ascii_lowercase()) {
                    out.push(Leftover {
                        kind: LeftoverKind::RegistryKey,
                        machine,
                        path: full,
                        value_name: String::new(),
                        bytes: 0,
                        detail: format!("App Paths Rusak · {subkey}"),
                    });
                }
            }
        }
    }

    // 4. MUI Cache Usang (HKCU)
    let mui_sub = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
    if let Ok(k) = HKCU.open_subkey(mui_sub) {
        for (val_name, _) in k.enum_values().flatten() {
            if let Some(idx) = val_name.to_ascii_lowercase().find(".exe") {
                let exe = &val_name[..idx + 4];
                if missing_local_exe(exe) {
                    let full = format!(r"HKCU\{mui_sub}");
                    let id = format!("{full}::{val_name}").to_ascii_lowercase();
                    if seen.insert(id) {
                        let detail = format!(
                            "MUI Cache Usang · {}",
                            exe.rsplit('\\').next().unwrap_or(exe)
                        );
                        out.push(Leftover {
                            kind: LeftoverKind::RegistryValue,
                            machine: false,
                            path: full,
                            value_name: val_name,
                            bytes: 0,
                            detail,
                        });
                    }
                }
            }
        }
    }

    // 5. Riwayat EXE Usang (AppCompat Compatibility Assistant Store, HKCU)
    let compat_sub = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store";
    if let Ok(k) = HKCU.open_subkey(compat_sub) {
        for (val_name, _) in k.enum_values().flatten() {
            if missing_local_exe(&val_name) {
                let full = format!(r"HKCU\{compat_sub}");
                let id = format!("{full}::{val_name}").to_ascii_lowercase();
                if seen.insert(id) {
                    let detail = format!(
                        "Riwayat EXE Usang · {}",
                        val_name.rsplit('\\').next().unwrap_or(&val_name)
                    );
                    out.push(Leftover {
                        kind: LeftoverKind::RegistryValue,
                        machine: false,
                        path: full,
                        value_name: val_name,
                        bytes: 0,
                        detail,
                    });
                }
            }
        }
    }

    out.truncate(300);
    out
}
fn err(e: std::io::Error) -> String {
    e.to_string()
}
pub fn archive(name: &str, machine: bool, expected: &str) -> Result<(), String> {
    let root = if machine { &HKLM } else { &HKCU };
    let mut matches = candidates(machine).into_iter().filter(|t| t.0.name == name);
    let (record, base, key) = matches.next().ok_or("Entri tidak lagi memenuhi syarat")?;
    if record.path != expected {
        return Err("Lokasi entri berubah. Muat ulang.".into());
    }
    if matches.next().is_some() {
        return Err("Ada beberapa entri dengan nama sama".into());
    }
    archive_under(root, record, base, key)
}
fn archive_under(root: &RegKey, record: Entry, base: String, key: String) -> Result<(), String> {
    let parent = root
        .open_subkey_with_flags(&base, KEY_READ | KEY_WRITE)
        .map_err(err)?;
    let source = parent.open_subkey(&key).map_err(err)?;
    let tag = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let backup = root
        .create_subkey(format!(r"Software\Luma\ArchivedUninstall\{tag}"))
        .map_err(err)?
        .0;
    backup
        .set_value("OriginalKey", &format!(r"{base}\{key}"))
        .map_err(err)?;
    let data = backup.create_subkey("Values").map_err(err)?.0;
    for pair in source.enum_values() {
        let (n, v) = pair.map_err(err)?;
        data.set_raw_value(&n, &v).map_err(err)?
    }
    if source
        .get_value::<String, _>("DisplayName")
        .map_err(err)?
        .trim()
        != record.name
        || orphan(&source) != Some(record.path)
        || source.query_info().map_err(err)?.values != data.query_info().map_err(err)?.values
    {
        return Err("Entri berubah".into());
    }
    for pair in source.enum_values() {
        let (n, v) = pair.map_err(err)?;
        if data.get_raw_value(&n).map_err(err)? != v {
            return Err("Cadangan tidak lengkap".into());
        }
    }
    parent.delete_subkey(key).map_err(err)
}

pub fn list_backups() -> Vec<BackupEntry> {
    let mut out = vec![];
    for (machine, root) in [(false, &HKCU), (true, &HKLM)] {
        for bucket in ["ArchivedUninstall", "ArchivedLeftovers"] {
            let base = format!(r"Software\Luma\{bucket}");
            let Ok(parent) = root.open_subkey(&base) else {
                continue;
            };
            for tag in parent.enum_keys().flatten() {
                let Ok(item) = parent.open_subkey(&tag) else {
                    continue;
                };
                let Ok(original_key) = item.get_value::<String, _>("OriginalKey") else {
                    continue;
                };
                let display_name = item
                    .open_subkey("Values")
                    .ok()
                    .and_then(|v| v.get_value::<String, _>("DisplayName").ok())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| {
                        original_key
                            .rsplit('\\')
                            .next()
                            .unwrap_or(&original_key)
                            .to_string()
                    });
                out.push(BackupEntry {
                    tag,
                    machine,
                    bucket: bucket.into(),
                    original_key,
                    display_name,
                });
            }
        }
    }
    out.sort_by(|a, b| b.tag.cmp(&a.tag));
    out
}

pub fn restore_backup(tag: &str, machine: bool, bucket: &str) -> Result<(), String> {
    if !matches!(bucket, "ArchivedUninstall" | "ArchivedLeftovers")
        || tag.is_empty()
        || !tag.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("Identitas cadangan registry tidak valid.".into());
    }
    let root = if machine { &HKLM } else { &HKCU };
    restore_under(root, tag, bucket)
}

fn restore_under(root: &RegKey, tag: &str, bucket: &str) -> Result<(), String> {
    let base = format!(r"Software\Luma\{bucket}");
    let parent = root
        .open_subkey_with_flags(&base, KEY_READ | KEY_WRITE)
        .map_err(err)?;
    let saved = parent.open_subkey(tag).map_err(err)?;
    let original_key: String = saved.get_value("OriginalKey").map_err(err)?;
    if !original_key.to_ascii_lowercase().starts_with(r"software\") {
        return Err("Lokasi pemulihan registry tidak valid.".into());
    }
    let (target, _) = root.create_subkey(&original_key).map_err(err)?;
    if let Ok(vals) = saved.open_subkey("Values") {
        for pair in vals.enum_values() {
            let (n, v) = pair.map_err(err)?;
            target.set_raw_value(&n, &v).map_err(err)?;
        }
    }
    drop(saved);
    parent.delete_subkey_all(tag).map_err(err)
}
#[test]
fn stale_registration_detection() {
    let path = format!(r"Software\LumaTestOrphan-{}", std::process::id());
    let (key, _) = HKCU.create_subkey(&path).unwrap();
    key.set_value(
        "UninstallString",
        &format!(
            r#""{}\LumaFixtureMissing-{}\unins.exe" /test"#,
            std::env::var("SystemDrive").unwrap(),
            std::process::id()
        ),
    )
    .unwrap();
    assert!(orphan(&key).is_some());
    key.set_value(
        "InstallLocation",
        &std::env::current_dir().unwrap().to_string_lossy().as_ref(),
    )
    .unwrap();
    assert!(orphan(&key).is_none());
    key.delete_value("InstallLocation").unwrap();
    key.set_value("WindowsInstaller", &1u32).unwrap();
    assert!(orphan(&key).is_none());
    drop(key);
    HKCU.delete_subkey(path).unwrap();
}
#[test]
fn verified_backup_before_removal() {
    let tmp = format!(
        r"Software\LumaArchiveTest-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let (root, _) = HKCU.create_subkey(&tmp).unwrap();
    let (entry, _) = root.create_subkey(r"Apps\Example").unwrap();
    let path = format!(
        r"{}\LumaMissing-{}\uninstall.exe",
        std::env::var("SystemDrive").unwrap(),
        std::process::id()
    );
    entry.set_value("UninstallString", &path).unwrap();
    entry.set_value("DisplayName", &"Example").unwrap();
    entry.set_value("EstimatedSize", &1234u32).unwrap();
    drop(entry);
    let rec = Entry {
        name: "Example".into(),
        machine: false,
        path,
    };
    archive_under(&root, rec, "Apps".into(), "Example".into()).unwrap();
    assert!(root.open_subkey(r"Apps\Example").is_err());
    let archives = root
        .open_subkey(r"Software\Luma\ArchivedUninstall")
        .unwrap();
    let tag = archives.enum_keys().next().unwrap().unwrap();
    let saved = archives.open_subkey(tag).unwrap();
    assert_eq!(
        saved.get_value::<String, _>("OriginalKey").unwrap(),
        r"Apps\Example"
    );
    assert_eq!(
        saved
            .open_subkey("Values")
            .unwrap()
            .get_value::<u32, _>("EstimatedSize")
            .unwrap(),
        1234
    );
    drop(saved);
    drop(archives);
    drop(root);
    HKCU.delete_subkey_all(tmp).unwrap();
}

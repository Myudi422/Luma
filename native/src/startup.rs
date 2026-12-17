use serde::Serialize;
use std::{
    io::ErrorKind,
    time::{SystemTime, UNIX_EPOCH},
};
use winreg::{enums::*, RegKey, RegValue, HKCU, HKLM};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const OWN: &str = "Luma";
#[derive(Serialize)]
pub struct Startup {
    pub name: String,
    pub scope: String,
    pub source: String,
    pub enabled: Option<bool>,
    pub editable: bool,
    pub own: bool,
}
fn status(root: &RegKey, path: &str, name: &str) -> Option<bool> {
    match root.open_subkey(path).and_then(|k| k.get_raw_value(name)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Some(true),
        Ok(v) if v.vtype == REG_BINARY && v.bytes.len() == 12 => {
            match u32::from_le_bytes(v.bytes[..4].try_into().ok()?) {
                2 | 6 => Some(true),
                3 | 7 => Some(false),
                _ => None,
            }
        }
        _ => None,
    }
}
fn approve(root: &RegKey, path: &str, name: &str, on: bool) -> Result<(), String> {
    let key = root
        .create_subkey_with_flags(path, KEY_SET_VALUE)
        .map_err(|e| e.to_string())?
        .0;
    let mut bytes = vec![0; 12];
    bytes[0] = if on { 2 } else { 3 };
    if !on {
        let ticks = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            / 100) as u64
            + 116444736000000000;
        bytes[4..].copy_from_slice(&ticks.to_le_bytes());
    }
    key.set_raw_value(
        name,
        &RegValue {
            bytes: bytes.into(),
            vtype: REG_BINARY,
        },
    )
    .map_err(|e| e.to_string())?;
    if status(root, path, name) != Some(on) {
        return Err("Windows tidak menyimpan perubahan.".into());
    }
    Ok(())
}
fn own_command() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!(
        "\"{}\"",
        path.to_str().ok_or("Lokasi Luma tidak valid")?
    ))
}
fn path(source: &str) -> String {
    format!(r"{APPROVED}\{source}")
}
pub fn list() -> Vec<Startup> {
    let mut items = vec![];
    for (root, scope, base) in [
        (&HKCU, "Pengguna", "APPDATA"),
        (&HKLM, "Komputer", "ProgramData"),
    ] {
        for source in ["Run", "Run32", "StartupFolder"] {
            if source == "Run32" && scope == "Pengguna" {
                continue;
            }
            let approval = path(source);
            let writable = root
                .open_subkey_with_flags(&approval, KEY_SET_VALUE)
                .map(|_| true)
                .unwrap_or_else(|e| {
                    e.kind() == ErrorKind::NotFound
                        && root
                            .open_subkey_with_flags(APPROVED, KEY_CREATE_SUB_KEY)
                            .is_ok()
                })
                || scope == "Pengguna";
            let mut add = |name: String, own: bool| {
                let enabled = status(root, &approval, &name);
                items.push(Startup {
                    name,
                    scope: scope.into(),
                    source: source.into(),
                    enabled,
                    editable: writable && enabled.is_some(),
                    own,
                });
            };
            if source == "StartupFolder" {
                if let Some(dir) = std::env::var_os(base) {
                    if let Ok(entries) = std::fs::read_dir(
                        std::path::PathBuf::from(dir)
                            .join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
                    ) {
                        for entry in entries.flatten() {
                            let name = entry.file_name().to_string_lossy().into_owned();
                            if entry.file_type().is_ok_and(|f| f.is_file())
                                && !name.eq_ignore_ascii_case("desktop.ini")
                            {
                                add(name, false)
                            }
                        }
                    }
                }
            } else {
                let flags = KEY_READ
                    | if source == "Run32" {
                        KEY_WOW64_32KEY
                    } else {
                        KEY_WOW64_64KEY
                    };
                if let Ok(run) = root.open_subkey_with_flags(RUN, flags) {
                    for (name, v) in run.enum_values().flatten() {
                        if name.is_empty() || !matches!(v.vtype, REG_SZ | REG_EXPAND_SZ) {
                            continue;
                        }
                        let own = scope == "Pengguna"
                            && name.eq_ignore_ascii_case(OWN)
                            && own_command().is_ok_and(|c| {
                                run.get_value::<String, _>(&name)
                                    .is_ok_and(|value| value.eq_ignore_ascii_case(&c))
                            });
                        add(name, own)
                    }
                }
            }
        }
    }
    if !items.iter().any(|i| i.own) {
        let editable = HKCU
            .open_subkey(RUN)
            .and_then(|k| k.get_raw_value(OWN))
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
            && status(&HKCU, &path("Run"), OWN).is_some();
        items.push(Startup {
            name: OWN.into(),
            scope: "Pengguna".into(),
            source: "Run".into(),
            enabled: Some(false),
            editable,
            own: true,
        });
    }
    items.sort_by_key(|i| (!i.own, i.name.to_lowercase()));
    items
}

pub fn set_startup(
    name: String,
    scope: String,
    source: String,
    own: bool,
    on: bool,
) -> Result<Vec<Startup>, String> {
    let item = list()
        .into_iter()
        .find(|i| {
            i.name == name && i.scope == scope && i.source == source && i.own == own && i.editable
        })
        .ok_or("Entri berubah atau dilindungi Windows. Perbarui daftar.")?;
    if item.enabled == Some(on) {
        return Ok(list());
    }
    let root = if scope == "Pengguna" { &HKCU } else { &HKLM };
    if own {
        let command = own_command()?;
        let run = root
            .create_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)
            .map_err(|e| e.to_string())?
            .0;
        let existing = run.get_value::<String, _>(OWN);
        match existing {
            Ok(v) if v.eq_ignore_ascii_case(&command) => {
                if !on {
                    run.delete_value(OWN).map_err(|e| e.to_string())?
                } else {
                    approve(root, &path("Run"), OWN, true)?
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound && on => {
                if status(root, &path("Run"), OWN) == Some(false) {
                    approve(root, &path("Run"), OWN, true)?
                }
                run.set_value(OWN, &command).map_err(|e| e.to_string())?;
            }
            _ => return Err("Nama startup Luma sudah digunakan.".into()),
        }
    } else {
        approve(root, &path(&source), &name, on)?
    }
    Ok(list())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_switch() {
        let temp = format!(r"Software\LumaTest-{}", std::process::id());
        let (key, _) = HKCU.create_subkey(&temp).unwrap();
        assert_eq!(status(&key, "state", "sample"), Some(true));
        approve(&key, "state", "sample", false).unwrap();
        assert_eq!(status(&key, "state", "sample"), Some(false));
        approve(&key, "state", "sample", true).unwrap();
        key.open_subkey_with_flags("state", KEY_SET_VALUE)
            .unwrap()
            .delete_value("sample")
            .unwrap();
        key.delete_subkey("state").unwrap();
        drop(key);
        HKCU.delete_subkey(temp).unwrap();
    }
}

use base64::prelude::*;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct App {
    pub name: String,
    pub source: String,
    pub publisher: String,
    pub version: String,
    pub bytes: i64,
    pub removable: bool,
    pub icon: Option<String>,
    pub install_location: String,
    pub reg_root: String,
    pub reg_key: String,
    pub package_full: String,
    pub shortcut_path: String,
}
pub fn load() -> Result<Vec<App>, String> {
    let path = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(path)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("catalog.ps1"),
        ])
        .output()
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&out.stdout)
        .map_err(|_| "Inventaris aplikasi tidak dapat dibaca.".into())
}
pub fn icon(raw: &str) -> Option<Image> {
    if raw.is_empty() || raw.len() > 100000 {
        return None;
    }
    let bytes = BASE64_STANDARD.decode(raw).ok()?;
    let mut r =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    r.limits(limits);
    let i = r.decode().ok()?.thumbnail(36, 36).into_rgba8();
    Some(Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(i.as_raw(), i.width(), i.height()),
    ))
}
pub fn settings(startup: bool) -> Result<(), String> {
    Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
            .join("explorer.exe"),
    )
    .arg(if startup {
        "ms-settings:startupapps"
    } else {
        "ms-settings:appsfeatures"
    })
    .spawn()
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn open_location(raw_path: &str) -> Result<(), String> {
    let p = PathBuf::from(raw_path.trim());
    if !p.exists() {
        return Err("Lokasi tidak lagi ditemukan di disk.".into());
    }
    let explorer = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join("explorer.exe");
    let mut cmd = Command::new(explorer);
    if p.is_file() {
        cmd.arg(format!("/select,{}", p.display()));
    } else {
        cmd.arg(&p);
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

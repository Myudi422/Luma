use std::{fs, os::windows::process::CommandExt, path::PathBuf, process::Command, sync::Mutex};

pub enum UpdateEvent {
    Silent(ReleaseInfo),
    Checked(Result<ReleaseInfo, String>),
    Applied(Result<String, String>),
}

static UPDATE_EVENT: Mutex<Option<UpdateEvent>> = Mutex::new(None);

pub fn store_event(ev: UpdateEvent) {
    if let Ok(mut g) = UPDATE_EVENT.lock() {
        *g = Some(ev);
    }
}

pub fn take_event() -> Option<UpdateEvent> {
    UPDATE_EVENT.lock().ok().and_then(|mut g| g.take())
}

pub const REPO: &str = "Myudi422/Luma";
pub const REPO_URL: &str = "https://github.com/Myudi422/Luma";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub url: String,
    pub download: String,
    pub notes: String,
    pub has_update: bool,
}

fn parse_semver(raw: &str) -> (u32, u32, u32) {
    let clean = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn check_latest() -> Result<ReleaseInfo, String> {
    let ps = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = format!(
        r#"$ErrorActionPreference='Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
try {{
    $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/{REPO}/releases/latest' -Headers @{{'User-Agent'='Luma-Updater'}} -TimeoutSec 10
    $exe = ($r.assets | Where-Object {{ $_.name -like '*.exe' }} | Select-Object -First 1)
    $body = ([string]$r.body).Trim()
    if ($body.Length -gt 520) {{ $body = $body.Substring(0, 520) + '...' }}
    @{{
        tag=[string]$r.tag_name
        url=[string]$r.html_url
        download=if ($exe) {{ [string]$exe.browser_download_url }} else {{ '' }}
        notes=$body
    }} | ConvertTo-Json -Compress
}} catch {{
    $code = 0
    if ($_.Exception.Response) {{ $code = [int]$_.Exception.Response.StatusCode }}
    if ($code -eq 404) {{
        @{{ tag=''; url='https://github.com/{REPO}/releases'; download=''; notes='' }} | ConvertTo-Json -Compress
    }} else {{
        Write-Error $_.Exception.Message
        exit 1
    }}
}}"#
    );
    let out = Command::new(ps)
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("Gagal memeriksa pembaruan: {e}"))?;
    if !out.status.success() {
        return Err("Tidak dapat terhubung ke GitHub. Periksa koneksi internet.".into());
    }
    let mut info: ReleaseInfo = serde_json::from_slice(&out.stdout)
        .map_err(|_| "Respons pembaruan GitHub tidak valid.".to_string())?;
    info.version = info.tag.trim_start_matches(['v', 'V']).to_string();
    info.has_update = !info.version.is_empty() && is_newer(&info.version, CURRENT_VERSION);
    if info.url.is_empty() {
        info.url = format!("{REPO_URL}/releases");
    }
    Ok(info)
}

pub fn valid_download_url(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
        || url.starts_with("https://objects.githubusercontent.com/")
}

pub fn download_and_apply(download_url: &str) -> Result<(), String> {
    if !valid_download_url(download_url) {
        return Err(
            "URL unduhan pembaruan tidak valid atau tidak berasal dari GitHub resmi.".into(),
        );
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let staged = exe.with_extension("exe.new");
    let ps = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .creation_flags(0x08000000)
        .env("LUMA_DL_URL", download_url)
        .env("LUMA_DL_OUT", &staged)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri $env:LUMA_DL_URL -OutFile $env:LUMA_DL_OUT -Headers @{'User-Agent'='Luma-Updater'} -TimeoutSec 120",
        ])
        .output()
        .map_err(|e| format!("Gagal mengunduh pembaruan: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&staged);
        return Err(
            "Unduhan pembaruan gagal. Coba unduh manual dari halaman GitHub Release.".into(),
        );
    }
    let meta = fs::metadata(&staged).map_err(|_| "File unduhan tidak ditemukan.")?;
    let head = fs::read(&staged)
        .ok()
        .and_then(|b| b.get(..2).map(|h| h == b"MZ"))
        .unwrap_or(false);
    if meta.len() < 1_000_000 || !head {
        let _ = fs::remove_file(&staged);
        return Err("File pembaruan tidak valid (bukan executable Windows yang utuh).".into());
    }

    let bat = std::env::temp_dir().join(format!("luma-update-{}.cmd", std::process::id()));
    let exe_str = exe.display().to_string();
    let staged_str = staged.display().to_string();
    let script = format!(
        "@echo off\r\nfor /L %%i in (1,1,15) do (\r\n  timeout /t 1 /nobreak >nul\r\n  move /Y \"{staged_str}\" \"{exe_str}\" >nul 2>&1\r\n  if not exist \"{staged_str}\" goto launch\r\n)\r\n:launch\r\nstart \"\" \"{exe_str}\"\r\ndel \"%~f0\" >nul 2>&1\r\n"
    );
    fs::write(&bat, script).map_err(|e| format!("Gagal menyiapkan pemasang pembaruan: {e}"))?;

    let cmd = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join(r"System32\cmd.exe");
    Command::new(cmd)
        .creation_flags(0x08000000)
        .args(["/C", &bat.display().to_string()])
        .spawn()
        .map_err(|e| format!("Gagal menjalankan pemasang pembaruan: {e}"))?;
    Ok(())
}

pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Tautan tidak valid.".into());
    }
    let explorer = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows tidak ditemukan")?)
        .join("explorer.exe");
    Command::new(explorer)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer("v1.4.0", "1.3.0"));
        assert!(!is_newer("v1.4.0", "1.4.0"));
        assert!(is_newer("1.3.0", "1.2.0"));
        assert!(is_newer("v1.2.1", "1.2.0"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(!is_newer("1.1.9", "1.2.0"));
    }

    #[test]
    fn download_url_restricted_to_repo() {
        assert!(valid_download_url(
            "https://github.com/Myudi422/Luma/releases/download/v1.4.0/Luma.exe"
        ));
        assert!(!valid_download_url("https://evil.example/Luma.exe"));
    }
}

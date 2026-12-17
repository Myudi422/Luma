use crate::windows::wide;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

#[derive(Serialize, Deserialize)]
pub enum Action {
    Startup(String, String, bool),
    Orphan(String, String),
    DeepClean(Vec<crate::remove::Leftover>),
    RestoreRegistry(String, String),
}
impl Action {
    pub fn run(self) -> Result<(), String> {
        match self {
            Self::Startup(name, source, on) => {
                crate::startup::set_startup(name, "Komputer".into(), source, false, on).map(|_| ())
            }
            Self::Orphan(name, path) => crate::orphan::archive(&name, true, &path),
            Self::DeepClean(items) => crate::remove::clean_elevated(&items).map(|_| ()),
            Self::RestoreRegistry(tag, bucket) => crate::orphan::restore_backup(&tag, true, &bucket),
        }
    }
}
pub fn dispatch() {
    let mut args = std::env::args();
    if args.nth(1).as_deref() != Some("--luma-task") {
        return;
    }
    let result = args
        .next()
        .filter(|s| s.is_ascii() && s.len() % 2 == 0 && s.len() < 24000)
        .and_then(|s| {
            let bytes = (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            serde_json::from_slice::<Action>(&bytes).ok()
        });
    std::process::exit(if result.is_some_and(|a| a.run().is_ok()) {
        0
    } else {
        1
    })
}
pub fn request(task: Action) -> Result<(), String> {
    let encoded = serde_json::to_vec(&task)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let args = wide(&format!("--luma-task {encoded}"));
    let exe = wide(
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .to_str()
            .ok_or("Path tidak valid")?,
    );
    let verb = wide("runas");
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of_val(&info) as _;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = exe.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return Err("Permintaan administrator dibatalkan atau ditolak.".into());
        }
        WaitForSingleObject(info.hProcess, 60000);
        let mut code = 1;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if code != 0 {
            return Err(
                "Windows menolak perubahan atau entri sudah berubah. Perbarui daftar.".into(),
            );
        }
        Ok(())
    }
}

use crate::windows::wide;
use std::{
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_EXISTING: u32 = WM_APP + 2;
const ID_SHOW: usize = 1001;
const ID_SCAN: usize = 1002;
const ID_QUIT: usize = 1003;

#[derive(Clone, Copy, Debug)]
pub enum TrayEvent {
    Show,
    Scan,
    Quit,
}

pub static ENGLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HANDLER: OnceLock<Box<dyn Fn(TrayEvent) + Send + Sync>> = OnceLock::new();

fn emit(ev: TrayEvent) {
    if let Some(cb) = HANDLER.get() {
        cb(ev);
    }
}

unsafe fn remove_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let en = ENGLISH.load(std::sync::atomic::Ordering::Relaxed);
    let show_txt = wide(if en { "Open Luma" } else { "Buka Luma" });
    let scan_txt = wide(if en { "Scan cache" } else { "Pindai Cache" });
    let quit_txt = wide(if en {
        "Quit Luma"
    } else {
        "Keluar (Force Close)"
    });
    AppendMenuW(menu, MF_STRING, ID_SHOW, show_txt.as_ptr());
    AppendMenuW(menu, MF_STRING, ID_SCAN, scan_txt.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, ID_QUIT, quit_txt.as_ptr());
    SetMenuDefaultItem(menu, ID_SHOW as u32, 0);

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_LEFTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);

    match cmd {
        ID_SHOW => emit(TrayEvent::Show),
        ID_SCAN => emit(TrayEvent::Scan),
        ID_QUIT => {
            remove_icon(hwnd);
            emit(TrayEvent::Quit);
            PostQuitMessage(0);
        }
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY {
        let ev = (lparam & 0xFFFF) as u32;
        match ev {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => emit(TrayEvent::Show),
            WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
            _ => {}
        }
        return 0;
    }
    if msg == WM_SHOW_EXISTING {
        emit(TrayEvent::Show);
        return 0;
    }
    if msg == WM_DESTROY {
        remove_icon(hwnd);
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn spawn(on_event: impl Fn(TrayEvent) + Send + Sync + 'static) {
    let _ = HANDLER.set(Box::new(on_event));
    std::thread::spawn(|| unsafe {
        let hinst = GetModuleHandleW(null());
        let cls_name = wide("LumaTrayWindowClass");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = cls_name.as_ptr();
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            wide("LumaTray").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let mut icon = LoadIconW(hinst, 1 as *const u16);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        let tip = wide("Luma");
        let n = tip.len().min(nid.szTip.len());
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        remove_icon(hwnd);
    });
}

/// Cek apakah Luma sudah berjalan. Jika ya, bangunkan jendela yang sudah aktif lalu kembalikan `false`.
/// Jika belum, tahan handle mutex selama proses hidup dan kembalikan `true`.
pub fn ensure_single_instance() -> bool {
    unsafe {
        let name = wide("Local\\LumaSingleInstanceMutex");
        let mutex = windows_sys::Win32::System::Threading::CreateMutexW(null(), 0, name.as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            let cls = wide("LumaTrayWindowClass");
            let title = wide("LumaTray");
            let existing = FindWindowW(cls.as_ptr(), title.as_ptr());
            if !existing.is_null() {
                PostMessageW(existing, WM_SHOW_EXISTING, 0, 0);
            }
            return false;
        }
        // Sengaja tidak di-CloseHandle agar mutex tetap hidup sampai proses selesai
        true
    }
}

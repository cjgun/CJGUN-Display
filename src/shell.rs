use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::CreateMutexW},
    UI::{Shell::*, WindowsAndMessaging::*},
};
const TITLE: &str = "CJGUN Display   /   ";
const NAME: &str = "CJGUN Display";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
static RESUMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn take_resume() -> bool {
    RESUMED.swap(false, std::sync::atomic::Ordering::AcqRel)
}
const TRAY: u32 = WM_APP + 911;
fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn title() -> String {
    format!("{TITLE}{}", env!("CARGO_PKG_VERSION"))
}
unsafe extern "system" fn find(hwnd: HWND, ptr: LPARAM) -> i32 {
    let mut buf = [0; 96];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if String::from_utf16_lossy(&buf[..len as usize]).starts_with(TITLE) {
        *(ptr as *mut HWND) = hwnd;
        return 0;
    }
    1
}
pub fn first_instance() -> bool {
    unsafe {
        // Keep this handle until process exit, including while Explorer restarts.
        let guard = CreateMutexW(null(), 0, wide(r"Local\CJGUN.Display.UI").as_ptr());
        let duplicate = GetLastError() == ERROR_ALREADY_EXISTS;
        if guard.is_null() {
            MessageBoxW(
                null_mut(),
                wide("Не удалось проверить запуск другой копии.").as_ptr(),
                wide(NAME).as_ptr(),
                MB_ICONERROR,
            );
            return false;
        }
        let mut hwnd: HWND = null_mut();
        EnumWindows(Some(find), (&mut hwnd as *mut HWND) as isize);
        if !hwnd.is_null() {
            ShowWindowAsync(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
            return false;
        }
        !duplicate
    }
}
fn command() -> Option<Vec<u16>> {
    let path = std::env::current_exe().ok()?;
    let mut cmd = std::ffi::OsString::from("\"");
    cmd.push(path);
    cmd.push("\" --tray");
    let line = wide(cmd);
    (line.len() <= 260).then_some(line)
}
pub fn startup() -> bool {
    let mut data = [0u16; 260];
    let mut len = std::mem::size_of_val(&data) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    };
    status == ERROR_SUCCESS
        && command().is_some_and(|c| c.len() * 2 == len as usize && data.starts_with(&c))
}
pub fn set_startup(on: bool) -> bool {
    let key = wide(RUN);
    let name = wide(NAME);
    let status = unsafe {
        if on {
            let Some(cmd) = command() else { return false };
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        } else {
            if !startup() {
                return false;
            }
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    status == ERROR_SUCCESS && startup() == on
}
unsafe fn icon(hwnd: HWND, action: u32) -> bool {
    let mut info = NOTIFYICONDATAW::default();
    info.cbSize = std::mem::size_of_val(&info) as u32;
    info.hWnd = hwnd;
    info.uID = 1;
    info.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    info.uCallbackMessage = TRAY;
    info.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as *const u16);
    if info.hIcon.is_null() {
        info.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let tip = wide(NAME);
    info.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(action, &info) != 0
}
unsafe fn restore(hwnd: HWND) {
    ShowWindow(hwnd, SW_RESTORE);
    SetForegroundWindow(hwnd);
}
unsafe extern "system" fn handler(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    created: usize,
) -> LRESULT {
    if msg == WM_POWERBROADCAST && w == PBT_APMRESUMEAUTOMATIC as usize {
        RESUMED.store(true, std::sync::atomic::Ordering::Release);
    }
    if msg == TRAY {
        match l as u32 {
            WM_LBUTTONUP => restore(hwnd),
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return 0;
                }
                AppendMenuW(menu, MF_STRING, 1, wide("Открыть CJGUN Display").as_ptr());
                AppendMenuW(
                    menu,
                    MF_STRING,
                    2,
                    wide("Остановить вывод и выйти").as_ptr(),
                );
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                SetForegroundWindow(hwnd);
                let choice = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                PostMessageW(hwnd, WM_NULL, 0, 0);
                match choice {
                    1 => restore(hwnd),
                    2 => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        return 0;
    }
    if created != 0 && msg as usize == created && !icon(hwnd, NIM_ADD) {
        restore(hwnd);
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(handler), id);
    }
    DefSubclassProc(hwnd, msg, w, l)
}
pub fn attach(hwnd: HWND) -> bool {
    unsafe {
        let created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        if SetWindowSubclass(hwnd, Some(handler), 1, created as usize) == 0 {
            return false;
        }
        if icon(hwnd, NIM_ADD) {
            return true;
        }
        RemoveWindowSubclass(hwnd, Some(handler), 1);
        false
    }
}
pub fn detach(hwnd: HWND) {
    unsafe {
        icon(hwnd, NIM_DELETE);
        RemoveWindowSubclass(hwnd, Some(handler), 1);
    }
}
#[test]
fn startup_uses_quoted_executable() {
    let cmd = String::from_utf16(&command().unwrap()).unwrap();
    assert!(cmd.starts_with('"') && cmd.ends_with("\" --tray\0"));
}

// Some hybrid drivers bind an MFT to the process default rather than the
// enumerated adapter. Only supply a missing per-executable hint for a retry.
// Never replace a user's preference or delete a value modified by another app.
pub struct GpuHint {
    key: Vec<u16>,
    name: Vec<u16>,
    value: Vec<u16>,
    active: bool,
}
impl GpuHint {
    pub fn integrated(file: &std::path::Path) -> Option<Self> {
        if !file.is_absolute() || !file.is_file() {
            return None;
        }
        let mut hint = Self {
            active: false,
            key: wide(r"Software\Microsoft\DirectX\UserGpuPreferences"),
            name: wide(file),
            value: wide("GpuPreference=1;"),
        };
        unsafe {
            let mut size = 0;
            if RegGetValueW(
                HKEY_CURRENT_USER,
                hint.key.as_ptr(),
                hint.name.as_ptr(),
                RRF_RT_ANY,
                null_mut(),
                null_mut(),
                &mut size,
            ) != ERROR_FILE_NOT_FOUND
            {
                return None;
            }
            if RegSetKeyValueW(
                HKEY_CURRENT_USER,
                hint.key.as_ptr(),
                hint.name.as_ptr(),
                REG_SZ,
                hint.value.as_ptr().cast(),
                (hint.value.len() * 2) as u32,
            ) != ERROR_SUCCESS
            {
                return None;
            }
        }
        hint.active = true;
        Some(hint)
    }
}
impl Drop for GpuHint {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        let expected = &self.value;
        let mut current = [0u16; 64];
        let mut len = std::mem::size_of_val(&current) as u32;
        unsafe {
            if RegGetValueW(
                HKEY_CURRENT_USER,
                self.key.as_ptr(),
                self.name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                current.as_mut_ptr().cast(),
                &mut len,
            ) == ERROR_SUCCESS
                && len as usize == expected.len() * 2
                && current.starts_with(expected)
            {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, self.key.as_ptr(), self.name.as_ptr());
            }
        }
    }
}

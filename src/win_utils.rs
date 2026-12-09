use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct WindowEntry {
    pub hwnd: isize,
    pub title: String,
}

#[cfg(windows)]
pub fn set_taskbar_visible(visible: bool) {
    use std::ffi::OsStr;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, ShowWindow, SW_HIDE, SW_SHOW};

    let class: Vec<u16> = OsStr::new("Shell_TrayWnd")
        .encode_wide()
        .chain(once(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
        if !hwnd.is_null() {
            ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

#[cfg(not(windows))]
pub fn set_taskbar_visible(_visible: bool) {}

#[cfg(windows)]
pub fn screen_size() -> (f32, f32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN) as f32,
            GetSystemMetrics(SM_CYSCREEN) as f32,
        )
    }
}

#[cfg(not(windows))]
pub fn screen_size() -> (f32, f32) {
    (1920.0, 1080.0)
}

#[cfg(windows)]
pub fn list_open_windows() -> Vec<WindowEntry> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if read > 0 {
            let title = String::from_utf16_lossy(&buf[..read as usize]);
            if !title.trim().is_empty()
                && title != "Program Manager"
                && title != "iRustDock"
                && title != "Windows Input Experience"
            {
                let list = &mut *(lparam as *mut Vec<WindowEntry>);
                list.push(WindowEntry {
                    hwnd: hwnd as isize,
                    title,
                });
            }
        }
        1
    }

    let mut list = Vec::new();
    unsafe {
        EnumWindows(Some(enum_cb), &mut list as *mut Vec<WindowEntry> as LPARAM);
    }
    list
}

#[cfg(not(windows))]
pub fn list_open_windows() -> Vec<WindowEntry> {
    Vec::new()
}

#[cfg(windows)]
pub fn focus_window(hwnd_raw: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    unsafe {
        let hwnd = hwnd_raw as HWND;
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

#[cfg(not(windows))]
pub fn focus_window(_hwnd_raw: isize) {}

pub fn open_with_default(path: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", path])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

pub fn launch_sibling_exe(name: &str) {
    let mut path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(windows)]
    path.push(format!("{}.exe", name));
    #[cfg(not(windows))]
    path.push(name);

    let _ = std::process::Command::new(path).spawn();
}

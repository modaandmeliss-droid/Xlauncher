use std::{os::windows::ffi::OsStrExt, path::Path, ptr, thread, time::Duration};

use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::{
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

struct Search {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
    let search = &mut *(data as *mut Search);
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let mut class = [0u16; 16];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) as usize;
    if pid == search.pid && IsWindowVisible(hwnd) != 0 && String::from_utf16_lossy(&class[..len]).contains("GL") {
        search.found = hwnd;
        return 0;
    }
    1
}

fn game_window(pid: u32) -> Option<HWND> {
    let mut search = Search { pid, found: ptr::null_mut() };
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

unsafe fn cover_screen(hwnd: HWND, size: (u32, u32)) {
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
        return;
    }
    let area = info.rcMonitor;
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if (width as u32, height as u32) != size {
        return;
    }
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    let style = (style & !(WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE)) | WS_POPUP;
    SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
    SetWindowPos(hwnd, HWND_TOP, area.left, area.top, width, height + 1, SWP_FRAMECHANGED);
}

pub fn watch(pid: u32, size: Option<(u32, u32)>, ready: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        for _ in 0..1200 {
            thread::sleep(Duration::from_millis(250));
            if let Some(hwnd) = game_window(pid) {
                thread::sleep(Duration::from_millis(500));
                if let Some(size) = size {
                    unsafe { cover_screen(hwnd, size) };
                }
                break;
            }
        }
        ready();
    });
}

pub fn open(path: &Path) -> bool {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(ptr::null_mut(), verb.as_ptr(), wide.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL)
    };
    result as usize > 32
}

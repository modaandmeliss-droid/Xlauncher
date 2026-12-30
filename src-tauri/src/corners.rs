use tauri::WebviewWindow;

#[tauri::command]
pub fn set_corners(window: WebviewWindow, radius: u32, system: bool) -> Result<(), String> {
    #[cfg(windows)]
    frame::apply(window.hwnd().map_err(|e| e.to_string())?.0 as _, radius, system);
    #[cfg(not(windows))]
    let _ = (window, radius, system);
    Ok(())
}

#[cfg(windows)]
mod frame {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Dwm::*,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    };

    const ID: usize = 1;
    const CAPTION: u32 = WS_CAPTION | WS_SYSMENU;
    const UAH_DRAW_CAPTION: u32 = 0x00AE;
    const UAH_DRAW_FRAME: u32 = 0x00AF;

    unsafe extern "system" fn guard(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        match message {
            WM_STYLECHANGING if wparam as i32 == GWL_STYLE => {
                (*(lparam as *mut STYLESTRUCT)).styleNew &= !CAPTION;
            }
            WM_NCACTIVATE => return DefSubclassProc(hwnd, message, wparam, -1),
            UAH_DRAW_CAPTION | UAH_DRAW_FRAME => return 0,
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(guard), ID);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }

    unsafe fn set<T>(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: T) {
        DwmSetWindowAttribute(hwnd, attribute as u32, (&value as *const T).cast(), size_of::<T>() as u32);
    }

    pub fn apply(hwnd: HWND, radius: u32, system: bool) {
        let corner = match radius {
            _ if !system => DWMWCP_DONOTROUND,
            0 => DWMWCP_DONOTROUND,
            1..=4 => DWMWCP_ROUNDSMALL,
            _ => DWMWCP_ROUND,
        };

        unsafe {
            SetWindowSubclass(hwnd, Some(guard), ID, 0);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            if style as u32 & CAPTION != 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(CAPTION as isize));
                let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, keep | SWP_FRAMECHANGED);
            }
            set(hwnd, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
            set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, corner);
        }
    }
}

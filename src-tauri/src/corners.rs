use tauri::WebviewWindow;

#[tauri::command]
pub fn set_corners(window: WebviewWindow, radius: u32) -> Result<(), String> {
    #[cfg(windows)]
    clip(&window, radius).map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    let _ = (window, radius);
    Ok(())
}

#[cfg(windows)]
fn clip(window: &WebviewWindow, radius: u32) -> tauri::Result<()> {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{ClientToScreen, CreateRoundRectRgn, DeleteObject, SetWindowRgn},
        UI::WindowsAndMessaging::*,
    };

    let hwnd = window.hwnd()?.0 as _;
    let diameter = (f64::from(radius.min(40)) * window.scale_factor()? * 2.0).round() as i32;
    let maximized = window.is_maximized()?;

    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let plain = style & !((WS_CAPTION | WS_SYSMENU) as isize);
        if style != plain {
            SetWindowLongPtrW(hwnd, GWL_STYLE, plain);
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, keep | SWP_FRAMECHANGED);
        }

        let region = if maximized {
            std::ptr::null_mut()
        } else {
            let mut outer: RECT = std::mem::zeroed();
            let mut inner: RECT = std::mem::zeroed();
            let mut origin: POINT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut outer);
            GetClientRect(hwnd, &mut inner);
            ClientToScreen(hwnd, &mut origin);
            let (left, top) = (origin.x - outer.left, origin.y - outer.top);
            CreateRoundRectRgn(left, top, left + inner.right + 1, top + inner.bottom + 1, diameter, diameter)
        };
        if SetWindowRgn(hwnd, region, 1) == 0 && !region.is_null() {
            DeleteObject(region);
        }
    }
    Ok(())
}

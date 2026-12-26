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
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};

    let hwnd = window.hwnd()?.0 as _;
    let size = window.outer_size()?;
    let diameter = (f64::from(radius.min(40)) * window.scale_factor()? * 2.0).round() as i32;
    let maximized = window.is_maximized()?;

    unsafe {
        let region = if maximized {
            std::ptr::null_mut()
        } else {
            CreateRoundRectRgn(0, 0, size.width as i32 + 1, size.height as i32 + 1, diameter, diameter)
        };
        if SetWindowRgn(hwnd, region, 1) == 0 && !region.is_null() {
            DeleteObject(region);
        }
    }
    Ok(())
}

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER},
};

fn fit(start: i32, end: i32, length: i32) -> (i32, i32) {
    let size = length.min(end - start);
    (start + (end - start - size) / 2, size)
}

// Only at startup. Use the outer frame and work area in the same physical pixels.
pub fn center(cc: &eframe::CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return;
    };
    let hwnd = win.hwnd.get() as *mut _;
    let mut rect = RECT::default();
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the creation context owns the live HWND on this thread. Both
    // output buffers are local and valid for the duration of the Win32 calls.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null()
            || GetMonitorInfoW(monitor, &mut info) == 0
            || GetWindowRect(hwnd, &mut rect) == 0
        {
            return;
        }
        let work = info.rcWork;
        let (x, width) = fit(work.left, work.right, rect.right - rect.left);
        let (y, height) = fit(work.top, work.bottom, rect.bottom - rect.top);
        if width > 0 && height > 0 {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}
#[test]
fn centers_with_taskbar_scaling_and_negative_monitor_coordinates() {
    assert_eq!(fit(0, 1920, 1456), (232, 1456));
    assert_eq!(fit(0, 1020, 972), (24, 972));
    assert_eq!(fit(-1920, 0, 1150), (-1535, 1150));
    assert_eq!(fit(48, 1080, 741), (193, 741));
    assert_eq!(fit(0, 720, 972), (0, 720));
}

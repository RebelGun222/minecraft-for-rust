//! Windows may cascade a new game window partially behind its taskbar. Fit the
//! outer frame to this monitor's *working* area once, never take focus, never
//! change global display settings, never hide the taskbar or reposition others.
#[cfg(any(test, windows))]
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(any(test, windows))]
fn fit(win: Rect, work: Rect) -> Option<Rect> {
    let available_w = work.right.checked_sub(work.left)?;
    let available_h = work.bottom.checked_sub(work.top)?;
    let w = win.right.checked_sub(win.left)?.min(available_w);
    let h = win.bottom.checked_sub(win.top)?.min(available_h);
    if w <= 0 || h <= 0 {
        return None;
    }
    let left = win.left.clamp(work.left, work.right - w);
    let top = win.top.clamp(work.top, work.bottom - h);
    let r = Rect {
        left,
        top,
        right: left + w,
        bottom: top + h,
    };
    (r != win).then_some(r)
}

#[cfg(windows)]
pub fn fit_client_once() {
    use std::{ffi::c_void, mem, ptr};
    #[repr(C)]
    #[derive(Default)]
    struct Info {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> *mut c_void;
        fn GetWindowRect(hwnd: *mut c_void, out: *mut Rect) -> i32;
        fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(mon: *mut c_void, info: *mut Info) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            after: *mut c_void,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            flags: u32,
        ) -> i32;
    }
    // SAFETY: GetActiveWindow is restricted to this UI thread's input queue.
    // All out pointers are valid for their documented Win32 struct sizes.
    // No owned handles, stored pointers, z-order changes or foreground requests.
    unsafe {
        let hwnd = GetActiveWindow();
        if hwnd.is_null() {
            return;
        }
        let mon = MonitorFromWindow(hwnd, 2);
        let mut win = Rect::default();
        let mut info = Info {
            size: mem::size_of::<Info>() as u32,
            ..Info::default()
        };
        if mon.is_null()
            || GetMonitorInfoW(mon, &mut info) == 0
            || GetWindowRect(hwnd, &mut win) == 0
        {
            return;
        }
        if let Some(r) = fit(win, info.work) {
            // SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER
            let ok = SetWindowPos(
                hwnd,
                ptr::null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                0x214,
            );
            if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
                eprintln!(
                    "Atomic initial window: {win:?} -> {r:?}, work={:?} adjusted={}",
                    info.work,
                    ok != 0
                );
            }
        }
    }
}
#[cfg(not(windows))]
pub fn fit_client_once() {}
#[cfg(test)]
mod tests {
    use super::*;
    fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
    #[test]
    fn preserves_size_and_moves_away_from_bottom_or_side_taskbars() {
        let screen = r(0, 0, 1024, 720);
        assert_eq!(fit(r(10, 70, 1016, 719), screen), Some(r(8, 1, 1016, 719)));
        assert_eq!(
            fit(r(-1910, 22, 1016, 719), r(-1872, 0, 1872, 1080)),
            Some(r(-1872, 22, 1016, 719))
        );
        assert_eq!(fit(r(200, 250, 1016, 719), r(0, 30, 1920, 1050)), None);
    }
    #[test]
    fn fits_small_work_area_without_changing_monitors_or_resolution() {
        assert_eq!(
            fit(r(20, 40, 1016, 719), r(0, 36, 800, 564)),
            Some(r(0, 36, 800, 564))
        );
        assert_eq!(fit(r(20, 40, 3, 3), r(1, 1, 0, 0)), None);
    }
}

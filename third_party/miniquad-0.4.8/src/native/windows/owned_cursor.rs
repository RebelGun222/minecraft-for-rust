//! Atomic patch: one owned clip, validated on the actual native window.
//! No position writes, input hooks, camera changes or other-window requests.
#[cfg(any(test, windows))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[cfg(any(test, windows))]
impl Rect {
    fn inset(self) -> Option<Self> {
        // Keep more than the native witness's 24px edge guard. Right/bottom
        // are exclusive Win32 client bounds; negative desktop origins work.
        let r = Self {
            left: self.left.checked_add(32)?,
            top: self.top.checked_add(32)?,
            right: self.right.checked_sub(32)?,
            bottom: self.bottom.checked_sub(32)?,
        };
        (r.left < r.right && r.top < r.bottom).then_some(r)
    }
    fn intersect(self, other: Self) -> Option<Self> {
        let r = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (r.left < r.right && r.top < r.bottom).then_some(r)
    }
}
#[cfg(windows)]
type Hwnd = *mut std::ffi::c_void;
#[cfg(windows)]
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[cfg(windows)]
#[derive(Default)]
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}
#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> Hwnd;
    fn GetForegroundWindow() -> Hwnd;
    fn GetFocus() -> Hwnd;
    fn GetGUIThreadInfo(thread: u32, info: *mut GuiThreadInfo) -> i32;
    fn GetWindowThreadProcessId(window: Hwnd, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: Hwnd) -> i32;
    fn IsIconic(window: Hwnd) -> i32;
    fn IsChild(parent: Hwnd, child: Hwnd) -> i32;
    fn GetClientRect(window: Hwnd, out: *mut Rect) -> i32;
    fn ClientToScreen(window: Hwnd, point: *mut Point) -> i32;
    fn MonitorFromWindow(window: Hwnd, flags: u32) -> Hwnd;
    fn GetMonitorInfoW(monitor: Hwnd, info: *mut MonitorInfo) -> i32;
    fn WindowFromPoint(point: Point) -> Hwnd;
    fn GetClipCursor(out: *mut Rect) -> i32;
    fn ClipCursor(rect: *const Rect) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
}
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
}

#[cfg(windows)]
#[derive(Default)]
#[repr(C)]
struct GuiThreadInfo {
    size: u32,
    flags: u32,
    active: Hwnd,
    focus: Hwnd,
    capture: Hwnd,
    menu_owner: Hwnd,
    move_size: Hwnd,
    caret: Hwnd,
    caret_rect: Rect,
}
#[cfg(windows)]
fn own_foreground(hwnd: Hwnd) -> bool {
    // SAFETY: hwnd comes from this instance of WindowsDisplay, not from
    // discovery of another app. Query only foreground/active/thread/process.
    unsafe {
        if hwnd.is_null()
            || hwnd != GetActiveWindow()
            || hwnd != GetForegroundWindow()
            || IsIconic(hwnd) != 0
            || IsWindowVisible(hwnd) == 0
        {
            return false;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, &mut pid);
        if thread != GetCurrentThreadId() || pid != GetCurrentProcessId() {
            return false;
        }
        let focus = GetFocus();
        if focus != hwnd && (focus.is_null() || IsChild(hwnd, focus) == 0) {
            return false;
        }
        let mut info = GuiThreadInfo {
            size: std::mem::size_of::<GuiThreadInfo>() as u32,
            ..Default::default()
        };
        // GUI_INMOVESIZE | GUI_INMENUMODE | GUI_SYSTEMMENUMODE |
        // GUI_POPUPMENUMODE (caption resize/system menus suspend confinement).
        GetGUIThreadInfo(thread, &mut info) != 0 && info.active == hwnd && info.flags & 0x1e == 0
    }
}
#[cfg(windows)]
fn client_rect(hwnd: Hwnd, inset: bool) -> Option<Rect> {
    // SAFETY: out-parameters match Win32 POINT/RECT/MONITORINFO ABI; hwnd was
    // verified as our visible, currently active client in this GUI thread.
    unsafe {
        let mut rect = Rect::default();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let mut lo = Point {
            x: rect.left,
            y: rect.top,
        };
        let mut hi = Point {
            x: rect.right,
            y: rect.bottom,
        };
        if ClientToScreen(hwnd, &mut lo) == 0 || ClientToScreen(hwnd, &mut hi) == 0 {
            return None;
        }
        let client = Rect {
            left: lo.x,
            top: lo.y,
            right: hi.x,
            bottom: hi.y,
        };
        if client.left >= client.right || client.top >= client.bottom {
            return None;
        }
        // Legacy/native practice uses its previous full client dimensions,
        // but now also respects ownership and idempotent release.
        if !inset {
            return Some(client);
        }
        let client = client.inset()?;
        let mon = MonitorFromWindow(hwnd, 2);
        let mut info = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as u32,
            ..Default::default()
        };
        if mon.is_null() || GetMonitorInfoW(mon, &mut info) == 0 {
            return None;
        }
        let inside = client.intersect(info.work)?;
        let x = inside.left;
        let y = inside.top;
        let r = inside.right - 1;
        let b = inside.bottom - 1;
        // Do not claim an inset behind a taskbar/other topmost window. Only
        // compare hit-test IDs; never query that other app's contents.
        for point in [
            Point { x, y },
            Point { x: r, y },
            Point { x, y: b },
            Point { x: r, y: b },
            Point {
                x: x + (r - x) / 2,
                y: y + (b - y) / 2,
            },
        ] {
            let hit = WindowFromPoint(point);
            if hit != hwnd && (hit.is_null() || IsChild(hwnd, hit) == 0) {
                return None;
            }
        }
        Some(inside)
    }
}
#[cfg(windows)]
fn current_clip() -> Option<Rect> {
    let mut rect = Rect::default();
    (unsafe { GetClipCursor(&mut rect) } != 0).then_some(rect)
}
#[cfg(windows)]
fn desktop_rect() -> Option<Rect> {
    // SM_X/YVIRTUALSCREEN, SM_CX/CYVIRTUALSCREEN; no cursor-position tracking.
    let (x, y, w, h) = unsafe {
        (
            GetSystemMetrics(76),
            GetSystemMetrics(77),
            GetSystemMetrics(78),
            GetSystemMetrics(79),
        )
    };
    (w > 0 && h > 0).then(|| Rect {
        left: x,
        top: y,
        right: x.saturating_add(w),
        bottom: y.saturating_add(h),
    })
}
#[cfg(any(test, windows))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Plan {
    Keep,
    Claim,
    Forget,
}
#[cfg(any(test, windows))]
fn plan(current: Rect, owned: Option<Rect>, desktop: Option<Rect>, wanted: Rect) -> Plan {
    if current == wanted && owned == Some(current) {
        Plan::Keep
    } else if owned == Some(current) || desktop == Some(current) {
        Plan::Claim
    } else {
        Plan::Forget
    }
}
#[cfg(any(test, windows))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Release {
    Retry,
    Unclip,
    Forget,
}
#[cfg(any(test, windows))]
fn release_plan(owned: Rect, current: Option<Rect>) -> Release {
    match current {
        None => Release::Retry,
        Some(actual) if actual == owned => Release::Unclip,
        Some(_) => Release::Forget,
    }
}

#[cfg(windows)]
#[derive(Default)]
pub(super) struct OwnedClip {
    owned: Option<Rect>,
    validated: Option<(bool, std::time::Instant)>,
}
#[cfg(windows)]
impl OwnedClip {
    pub(super) fn invalidate(&mut self) {
        self.validated = None;
    }
    pub(super) fn release(&mut self) {
        self.invalidate();
        // Do not emit ClipCursor(NULL) for never-owned title/launcher/menu
        // windows or when another app already replaced our exact rectangle.
        if let Some(owned) = self.owned {
            match release_plan(owned, current_clip()) {
                Release::Retry => return,
                Release::Unclip => {
                    if unsafe { ClipCursor(std::ptr::null()) } == 0 {
                        return;
                    }
                }
                Release::Forget => {}
            }
            self.owned = None;
        }
    }
    pub(super) fn refresh(&mut self, hwnd: Hwnd, grabbed: bool, inset: bool) {
        if !grabbed || !own_foreground(hwnd) {
            self.release();
            return;
        }
        let Some(current) = current_clip() else {
            return;
        };
        // Macroquad issues grab every frame. In steady play retain ownership
        // and recheck current focus/actual clip, without repeating monitor and
        // five point hit-tests. Geometry/focus events invalidate immediately;
        // periodic full validation covers work-area/topmost/DPI changes too.
        if self.owned == Some(current)
            && self.validated.is_some_and(|(mode, when)| {
                mode == inset && when.elapsed() < std::time::Duration::from_millis(250)
            })
        {
            return;
        }
        let Some(rect) = client_rect(hwnd, inset) else {
            self.release();
            return;
        };
        self.validated = Some((inset, std::time::Instant::now()));
        match plan(current, self.owned, desktop_rect(), rect) {
            Plan::Keep => {}
            Plan::Forget => self.owned = None,
            Plan::Claim => {
                if own_foreground(hwnd) && unsafe { ClipCursor(&rect) } != 0 {
                    self.owned = Some(rect);
                }
            }
        }
    }
}
#[cfg(windows)]
impl Drop for OwnedClip {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(l: i32, t: i32, r: i32, b: i32) -> Rect {
        Rect {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }
    #[test]
    fn inset_excludes_observed_windows_edge_and_supports_negative_monitors() {
        assert_eq!(r(0, 0, 1000, 680).inset(), Some(r(32, 32, 968, 648)));
        assert_eq!(
            r(-1920, -50, -920, 630).inset(),
            Some(r(-1888, -18, -952, 598))
        );
        assert_eq!(r(2, 2, 66, 70).inset(), None);
        assert_eq!(r(i32::MAX - 8, 0, i32::MAX, 900).inset(), None);
    }
    #[test]
    fn repeated_grab_keeps_one_owner_and_never_overrides_foreign_clip() {
        let desktop = r(0, 0, 1920, 1080);
        let ours = r(32, 32, 968, 648);
        let moved = r(64, 64, 1000, 680);
        let foreign = r(200, 100, 400, 400);
        assert_eq!(plan(desktop, None, Some(desktop), ours), Plan::Claim);
        assert_eq!(plan(ours, Some(ours), Some(desktop), ours), Plan::Keep);
        assert_eq!(plan(ours, Some(ours), Some(desktop), moved), Plan::Claim);
        assert_eq!(
            plan(foreign, Some(ours), Some(desktop), moved),
            Plan::Forget
        );
        assert_eq!(plan(foreign, None, Some(desktop), ours), Plan::Forget);
        assert_eq!(plan(ours, None, Some(desktop), ours), Plan::Forget);
    }
    #[test]
    fn release_is_only_our_matching_rectangle_or_retry() {
        let ours = r(32, 32, 968, 648);
        assert_eq!(release_plan(ours, Some(ours)), Release::Unclip);
        assert_eq!(
            release_plan(ours, Some(r(0, 0, 1920, 1080))),
            Release::Forget
        );
        assert_eq!(
            release_plan(ours, Some(r(100, 200, 500, 600))),
            Release::Forget
        );
        assert_eq!(release_plan(ours, None), Release::Retry);
    }
    #[test]
    fn clips_only_inside_work_area_and_never_fabricates_nonempty_rect() {
        let c = r(-100, 0, 900, 680).inset().unwrap();
        assert_eq!(c.intersect(r(0, 0, 1024, 640)), Some(r(0, 32, 868, 640)));
        assert_eq!(c.intersect(r(1024, 0, 2048, 960)), None);
    }
}

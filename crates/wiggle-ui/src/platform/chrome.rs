//! Native window chrome for the frameless Slint window.
//!
//! Ported from the old C# launcher, which was verified in the installed app:
//! real frame styles plus a zero non-client area gives Windows'
//! own maximise animation, snap layouts, DWM border and restore placement while
//! the UI still draws edge to edge.
//!
//! One deliberate change: resize edges are answered from `WM_NCHITTEST` instead
//! of eight child grip windows. That is how a native frame reports them, caps
//! are handled for free, and there are no child windows to fight the renderer.

use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};

use slint::{Timer, TimerMode, Weak};
use windows::Win32::Foundation::{BOOL, LPARAM, LRESULT, POINT, RECT, WPARAM, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, ScreenToClient};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, CallWindowProcW, DefWindowProcW,
    GetWindowThreadProcessId, IsWindowVisible, GetWindowTextW, EnumWindows,
    SendMessageW, PostMessageW, SetWindowPos, IsZoomed, ShowWindow, SW_MAXIMIZE,
    GWLP_WNDPROC, GWL_STYLE,
    WS_POPUP, WS_CHILD, WS_BORDER, WS_DLGFRAME, WS_CAPTION, WS_THICKFRAME,
    WS_SYSMENU, WS_MINIMIZEBOX, WS_MAXIMIZEBOX, WS_CLIPSIBLINGS, WS_CLIPCHILDREN,
    WM_SYSCOMMAND, WM_CLOSE, WM_NCLBUTTONDOWN, HTCAPTION,
    SET_WINDOW_POS_FLAGS,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_FRAMECHANGED,
    WNDPROC, MINMAXINFO, NCCALCSIZE_PARAMS,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;

use crate::AppWindow;

const SC_MINIMIZE: usize = 0xF020;
const SC_MAXIMIZE: usize = 0xF030;
const SC_RESTORE: usize = 0xF120;

const HT_CLIENT: isize = 1;
const HT_LEFT: isize = 10;
const HT_RIGHT: isize = 11;
const HT_TOP: isize = 12;
const HT_TOPLEFT: isize = 13;
const HT_TOPRIGHT: isize = 14;
const HT_BOTTOM: isize = 15;
const HT_BOTTOMLEFT: isize = 16;
const HT_BOTTOMRIGHT: isize = 17;

static OLD_PROC: AtomicIsize = AtomicIsize::new(0);
static HWND_SLOT: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    /// The window proc runs on the UI thread, so the weak handle can live here
    /// and let `WM_SIZE` push the maximise glyph immediately.
    static UI_WEAK: RefCell<Option<Weak<AppWindow>>> = const { RefCell::new(None) };
}

/// DWM frame colours in RGB order, taken from the resolved palette so the
/// native frame never introduces a colour of its own.
#[derive(Clone, Copy)]
pub struct FrameColors {
    pub caption: (u8, u8, u8),
    pub text: (u8, u8, u8),
}

impl FrameColors {
    pub fn from_palette(palette: &crate::core::palette::Palette) -> Self {
        Self {
            caption: (palette.panel.0, palette.panel.1, palette.panel.2),
            text: (palette.text.0, palette.text.1, palette.text.2),
        }
    }
}

/// DWM colour attributes take COLORREF (`0x00BBGGRR`), not RGB.
fn colorref((red, green, blue): (u8, u8, u8)) -> u32 {
    ((blue as u32) << 16) | ((green as u32) << 8) | red as u32
}

fn window() -> Option<HWND> {
    let raw = HWND_SLOT.load(Ordering::Relaxed);
    if raw == 0 {
        None
    } else {
        Some(HWND(raw as *mut std::ffi::c_void))
    }
}

pub fn install(ui: Weak<AppWindow>, frame: FrameColors) {
    attempt_install(ui, frame, 0);
}

/// `Window::show()` returns before Windows has mapped and titled the window.
/// Retry from the event loop (never by sleeping here) so the loop still starts
/// and the window actually becomes visible.
fn attempt_install(ui: Weak<AppWindow>, frame: FrameColors, attempt: u32) {
    if let Some(hwnd) = find_window() {
        attach(ui, hwnd, frame);
        return;
    }
    if attempt >= 40 {
        eprintln!("wiggle-ui: could not find its own window; leaving the frame to the toolkit");
        return;
    }
    let weak = ui.clone();
    Timer::single_shot(std::time::Duration::from_millis(50), move || {
        attempt_install(weak, frame, attempt + 1);
    });
}

fn attach(ui: Weak<AppWindow>, hwnd: HWND, frame: FrameColors) {
    HWND_SLOT.store(hwnd.0 as isize, Ordering::Relaxed);
    UI_WEAK.with(|slot| *slot.borrow_mut() = Some(ui.clone()));

    FRAME_COLORS.with(|slot| *slot.borrow_mut() = Some(frame));

    unsafe {
        apply_frame_styles(hwnd);
        apply_dwm(hwnd, frame);

        // Every launch opens maximized. The stock restore size is a sliver, so
        // a restored first frame would be unusable; the caption's restore
        // button still works from here.
        let _ = ShowWindow(hwnd, SW_MAXIMIZE);

        let proc_address = window_proc as *const () as usize as isize;
        let previous = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        if previous != 0 && previous != proc_address {
            OLD_PROC.store(previous, Ordering::Relaxed);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc_address);
        }
    }

    // `WM_SIZE` updates the glyph synchronously; this slower timer is only a
    // safety net for window state changes that arrive without a size message.
    let timer = Timer::default();
    timer.start(
        TimerMode::Repeated,
        std::time::Duration::from_millis(200),
        move || {
            if let Some(hwnd) = window() {
                sync_maximized(hwnd);
            }
        },
    );
    std::mem::forget(timer);
}

/// Mirror the real zoom state into the UI so the caption glyph cannot go stale.
fn sync_maximized(hwnd: HWND) {
    let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
    UI_WEAK.with(|slot| {
        let upgraded = slot.borrow().as_ref().and_then(|weak| weak.upgrade());
        if let Some(ui) = upgraded {
            if ui.get_is_maximized() != zoomed {
                ui.set_is_maximized(zoomed);
            }
        }
    });
}

pub fn minimize() {
    if let Some(hwnd) = window() {
        unsafe {
            let _ = SendMessageW(
                hwnd,
                WM_SYSCOMMAND,
                WPARAM(SC_MINIMIZE),
                LPARAM(0),
            );
        }
    }
}

pub fn toggle_maximize() {
    if let Some(hwnd) = window() {
        let command = if unsafe { IsZoomed(hwnd) }.as_bool() {
            SC_RESTORE
        } else {
            SC_MAXIMIZE
        };
        unsafe {
            let _ = SendMessageW(hwnd, WM_SYSCOMMAND, WPARAM(command), LPARAM(0));
        }
    }
}

pub fn begin_drag() {
    if let Some(hwnd) = window() {
        unsafe {
            let _ = ReleaseCapture();
            let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
        }
    }
}

pub fn close() {
    if let Some(hwnd) = window() {
        unsafe {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe fn apply_frame_styles(hwnd: HWND) {
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    let cleared = style
        & !(WS_POPUP.0
            | WS_CHILD.0
            | WS_BORDER.0
            | WS_DLGFRAME.0
            | WS_CAPTION.0
            | WS_THICKFRAME.0);
    let framed = cleared
        | WS_CAPTION.0
        | WS_THICKFRAME.0
        | WS_SYSMENU.0
        | WS_MINIMIZEBOX.0
        | WS_MAXIMIZEBOX.0
        | WS_CLIPSIBLINGS.0
        | WS_CLIPCHILDREN.0;
    if framed != style {
        SetWindowLongPtrW(hwnd, GWL_STYLE, framed as isize);
        let _ = SetWindowPos(
            hwnd,
            HWND(std::ptr::null_mut()),
            0,
            0,
            0,
            0,
            SET_WINDOW_POS_FLAGS(
                SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_FRAMECHANGED.0,
            ),
        );
    }
}

unsafe fn apply_dwm(hwnd: HWND, frame: FrameColors) {
    let dark: i32 = 1;
    let corner: i32 = 2;
    // DWMWA_COLOR_NONE. DWM was painting its own 1px frame around the whole
    // window, which read as a stray line along the bottom edge under both
    // columns. The UI draws its own edges, so the system border is off.
    let no_border: u32 = 0xFFFF_FFFE;
    let caption = colorref(frame.caption);
    let text = colorref(frame.text);

    let verbose = std::env::var_os("WIGGLE_UI_DIAG").is_some();
    let set = |attribute: i32, data: *const std::ffi::c_void| {
        let result = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(attribute), data, 4);
        if verbose {
            eprintln!(
                "wiggle-ui: dwm set {attribute} -> {:?}",
                result.map(|_| 0).unwrap_or_else(|error| error.code().0)
            );
        }
    };
    set(20, &dark as *const i32 as *const _);
    set(19, &dark as *const i32 as *const _);
    set(33, &corner as *const i32 as *const _);
    set(34, &no_border as *const u32 as *const _);
    set(35, &caption as *const u32 as *const _);
    set(36, &text as *const u32 as *const _);
}

thread_local! {
    /// Kept so WM_SIZE can re-apply the frame colours once the window is
    /// composited; DWM silently drops attributes set before the first paint.
    static FRAME_COLORS: RefCell<Option<FrameColors>> = const { RefCell::new(None) };
}

fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // WM_SIZE arrives for every maximise, restore and resize, so the glyph
        // is correct by the time the frame is painted.
        _ if message == 0x0005 => {
            sync_maximized(hwnd);
            if let Some(frame) = FRAME_COLORS.with(|slot| *slot.borrow()) {
                unsafe { apply_dwm(hwnd, frame) };
            }
        }
        // WM_NCCALCSIZE: no non-client area, except that a maximized window is
        // inset to the monitor work area. Without that, the client covers the
        // invisible resize borders and clips ~9px of caption on every side.
        _ if message == 0x0083 && wparam.0 != 0 => {
            if unsafe { IsZoomed(hwnd) }.as_bool() {
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    params.rgrc[0] = info.rcWork;
                }
            }
            return LRESULT(0);
        }
        _ if message == 0x0084 => {
            let scale = dpi_scale(hwnd);
            let border = (5.0 * scale).round() as i32;
            let corner = (12.0 * scale).round() as i32;

            let mut point = POINT {
                x: (lparam.0 & 0xffff) as u16 as i16 as i32,
                y: ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut point);
            let mut rect = RECT::default();
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect) };
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;

            let left = point.x < border;
            let right = point.x >= width - border;
            let top = point.y < border;
            let bottom = point.y >= height - border;
            let hit = match (left, right, top, bottom) {
                (true, _, true, _) => HT_TOPLEFT,
                (_, true, true, _) => HT_TOPRIGHT,
                (true, _, _, true) => HT_BOTTOMLEFT,
                (_, true, _, true) => HT_BOTTOMRIGHT,
                (true, _, _, _) => HT_LEFT,
                (_, true, _, _) => HT_RIGHT,
                (_, _, true, _) => HT_TOP,
                (_, _, _, true) => HT_BOTTOM,
                _ => HT_CLIENT,
            };
            if hit != HT_CLIENT {
                let in_corner = point.x < corner
                    || point.x >= width - corner
                    || point.y < corner
                    || point.y >= height - corner;
                if hit != HT_TOP || in_corner || (point.x >= border && point.x < width - border) {
                    return LRESULT(hit);
                }
            }
            return LRESULT(HT_CLIENT);
        }
        _ if message == 0x0024 => {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                let minmax = &mut *(lparam.0 as *mut MINMAXINFO);
                let work = info.rcWork;
                let full = info.rcMonitor;
                minmax.ptMaxPosition.x = work.left - full.left;
                minmax.ptMaxPosition.y = work.top - full.top;
                minmax.ptMaxSize.x = work.right - work.left;
                minmax.ptMaxSize.y = work.bottom - work.top;
                minmax.ptMaxTrackSize.x = full.right - full.left;
                minmax.ptMaxTrackSize.y = full.bottom - full.top;
                return LRESULT(0);
            }
        }
        _ => {}
    }

    let old = OLD_PROC.load(Ordering::Relaxed);
    if old != 0 {
        let previous: WNDPROC = std::mem::transmute::<isize, WNDPROC>(old);
        return CallWindowProcW(previous, hwnd, message, wparam, lparam);
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

fn find_window() -> Option<HWND> {
    struct Search {
        pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn inspect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Search);
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != search.pid || !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buffer = [0u16; 256];
        let length = GetWindowTextW(hwnd, &mut buffer);
        if length <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buffer[..length as usize]);
        if title.contains("Tervixa Wiggle") {
            search.found = hwnd;
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut search = Search {
        pid: std::process::id(),
        found: HWND(std::ptr::null_mut()),
    };
    unsafe {
        let _ = EnumWindows(
            Some(inspect),
            LPARAM(&mut search as *mut Search as isize),
        );
    }
    if search.found.0.is_null() {
        None
    } else {
        Some(search.found)
    }
}

//! Window position at the right screen edge, the part that catches the mouse, and the screen capture for the glass effect.
use base64::Engine;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::w;

pub const WIDTH: f64 = 384.0;
pub const HEIGHT: f64 = 560.0;

fn hwnd(app: &AppHandle) -> Option<HWND> {
    app.get_webview_window("widget")?.hwnd().ok().map(|h| HWND(h.0 as _))
}

pub fn tidy(app: &AppHandle) {
    let Some(h) = hwnd(app) else { return };
    unsafe {
        let g = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, g | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
    }
}

/// Top left corner of the window on the screen
pub fn corner(app: &AppHandle) -> (i32, i32) {
    let mut r = RECT::default();
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    (r.left, r.top)
}

/// Are Windows transparency effects on? If not, the panel uses a plain color.
fn transparency_on() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe {
        let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n));
    }
    v != 0
}

/// Move the window to the screen with the cursor, and capture the screen behind it.
/// The capture is scaled down and blurred right away, lives only in memory, and is never saved.
pub fn prepare(app: &AppHandle) -> (Option<String>, bool) {
    let Some(h) = hwnd(app) else { return (None, true) };
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (s, k) = (dx as f64 / 96.0, i.rcWork);
        let (lw, th) = ((WIDTH * s).round() as i32, ((HEIGHT * s).round() as i32).min(k.bottom - k.top));
        let (x, y) = (k.right - lw, (k.top + k.bottom - th) / 2);
        // Already visible (for example the result panel): do not capture ourselves
        if IsWindowVisible(h).as_bool() {
            let _ = ShowWindow(h, SW_HIDE);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        // Twice: moving to a screen with another scale makes Windows change the size
        for _ in 0..2 {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, lw, th, SWP_NOACTIVATE);
        }
        let t = transparency_on();
        (if t { capture(x, y, lw, th) } else { None }, !t)
    }
}

unsafe fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<String> {
    let (kw, kh) = (w / 8, h / 8);
    let dc = GetDC(None);
    let mem = CreateCompatibleDC(Some(dc));
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: kw, biHeight: -kh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = std::ptr::null_mut();
    let Ok(b) = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut px, None, 0) else {
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        return None;
    };
    let previous = SelectObject(mem, b.into());
    SetStretchBltMode(mem, HALFTONE);
    let ok = StretchBlt(mem, 0, 0, kw, kh, Some(dc), x, y, w, h, SRCCOPY).as_bool();
    let _ = GdiFlush();
    let rgb: Vec<u8> = std::slice::from_raw_parts(px as *const u8, (kw * kh * 4) as usize).chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    SelectObject(mem, previous);
    let _ = DeleteObject(b.into());
    let _ = DeleteDC(mem);
    ReleaseDC(None, dc);
    if !ok {
        return None;
    }
    let mut j = vec![];
    jpeg_encoder::Encoder::new(&mut j, 88).encode(&rgb, kw as u16, kh as u16, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(j)))
}

pub fn show(app: &AppHandle) {
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

/// The user's window before typing a size; it gets the focus back afterwards.
static PREVIOUS: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Does not use tao's `set_focusable` on purpose: that function also hides the window.
pub fn typing(app: &AppHandle, allowed: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(h) = hwnd(app) else { return };
    unsafe {
        let g = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let n = WS_EX_NOACTIVATE.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if allowed { g & !n } else { g | n });
        let front = GetForegroundWindow();
        if allowed {
            PREVIOUS.store(front.0 as isize, Relaxed);
            // Windows only allows a focus change after some input; a tap on Alt counts as input
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY, 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
            let ok = SetForegroundWindow(h).as_bool();
            if let Some(w) = app.get_webview_window("widget") {
                let _ = w.as_ref().set_focus();
            }
            crate::log(format!("TYPING {ok}"));
        } else {
            let s = HWND(PREVIOUS.swap(0, Relaxed) as _);
            if front == h && !s.is_invalid() && IsWindow(Some(s)).as_bool() {
                let _ = SetForegroundWindow(s);
            }
        }
    }
}

/// Limit the part of the window that catches the mouse, so the window behind it stays usable.
/// `margin` leaves room for the shadow.
pub fn area(app: &AppHandle, [x, y, w, h]: [f64; 4], panel: bool) {
    let Some(j) = hwnd(app) else { return };
    let s = unsafe { GetDpiForWindow(j) } as f64 / 96.0;
    let p = if panel { 24.0 } else { 18.0 };
    let q = |v: f64| (v * s).round() as i32;
    unsafe {
        let r = CreateRectRgn(q(x - p), q(y - p), q(x + w + p + 4.0), q(y + h + p + 8.0));
        SetWindowRgn(j, Some(r), true);
        let mut k = RECT::default();
        let _ = GetWindowRect(j, &mut k);
        crate::drag::cover(k.left + q(x), k.top + q(y), q(w), q(h));
        crate::log(format!("AREA {} {} {} {} {}", if panel { "panel" } else { "tab" }, k.left + q(x), k.top + q(y), q(w), q(h)));
    }
}

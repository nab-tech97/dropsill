//! Letak jendela di tepi kanan layar, bagian yang menangkap mouse, dan potret layar untuk efek kaca.
use base64::Engine;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::w;

pub const LEBAR: f64 = 384.0;
pub const TINGGI: f64 = 560.0;

fn hwnd(app: &AppHandle) -> Option<HWND> {
    app.get_webview_window("widget")?.hwnd().ok().map(|h| HWND(h.0 as _))
}

pub fn rapikan(app: &AppHandle) {
    let Some(h) = hwnd(app) else { return };
    unsafe {
        let g = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, g | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
    }
}

/// Pojok kiri atas jendela di layar
pub fn pojok(app: &AppHandle) -> (i32, i32) {
    let mut r = RECT::default();
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    (r.left, r.top)
}

/// Efek transparansi Windows menyala? Kalau mati, panel memakai warna polos.
fn tembus() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe {
        let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n));
    }
    v != 0
}

/// Pindahkan jendela ke layar tempat kursor berada, dan potret layar di belakangnya.
/// Potretnya langsung diperkecil dan diburamkan, hanya ada di memori, dan tidak pernah disimpan.
pub fn siapkan(app: &AppHandle) -> (Option<String>, bool) {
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
        let (lw, th) = ((LEBAR * s).round() as i32, ((TINGGI * s).round() as i32).min(k.bottom - k.top));
        let (x, y) = (k.right - lw, (k.top + k.bottom - th) / 2);
        // Sudah tampak (misalnya panel hasil): jangan memotret dirinya sendiri
        if IsWindowVisible(h).as_bool() {
            let _ = ShowWindow(h, SW_HIDE);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        // Dua kali: pindah ke layar dengan skala lain membuat Windows mengubah ukurannya
        for _ in 0..2 {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, lw, th, SWP_NOACTIVATE);
        }
        let t = tembus();
        (if t { potret(x, y, lw, th) } else { None }, !t)
    }
}

unsafe fn potret(x: i32, y: i32, w: i32, h: i32) -> Option<String> {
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
    let lama = SelectObject(mem, b.into());
    SetStretchBltMode(mem, HALFTONE);
    let ok = StretchBlt(mem, 0, 0, kw, kh, Some(dc), x, y, w, h, SRCCOPY).as_bool();
    let _ = GdiFlush();
    let rgb: Vec<u8> = std::slice::from_raw_parts(px as *const u8, (kw * kh * 4) as usize).chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    SelectObject(mem, lama);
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

pub fn munculkan(app: &AppHandle) {
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
    }
}

pub fn sembunyikan(app: &AppHandle) {
    if let Some(h) = hwnd(app) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

/// Jendela kerja pengguna sebelum mengetik ukuran; fokusnya dikembalikan setelah selesai.
static SEBELUM: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Sengaja tidak memakai `set_focusable` milik tao: fungsi itu ikut menyembunyikan jendela ini.
pub fn ketik(app: &AppHandle, boleh: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(h) = hwnd(app) else { return };
    unsafe {
        let g = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let n = WS_EX_NOACTIVATE.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if boleh { g & !n } else { g | n });
        let depan = GetForegroundWindow();
        if boleh {
            SEBELUM.store(depan.0 as isize, Relaxed);
            // Windows hanya mengizinkan pindah fokus setelah ada masukan; ketukan Alt memenuhi syarat itu
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY, 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
            let ok = SetForegroundWindow(h).as_bool();
            if let Some(w) = app.get_webview_window("widget") {
                let _ = w.as_ref().set_focus();
            }
            crate::catat(format!("KETIK {ok}"));
        } else {
            let s = HWND(SEBELUM.swap(0, Relaxed) as _);
            if depan == h && !s.is_invalid() && IsWindow(Some(s)).as_bool() {
                let _ = SetForegroundWindow(s);
            }
        }
    }
}

/// Batasi bagian jendela yang menangkap mouse, supaya jendela di belakangnya tetap bisa dipakai.
/// `pinggir` menyisakan ruang untuk bayangan.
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
        crate::seret::tutupi(k.left + q(x), k.top + q(y), q(w), q(h));
        crate::catat(format!("AREA {} {} {} {} {}", if panel { "panel" } else { "tab" }, k.left + q(x), k.top + q(y), q(w), q(h)));
    }
}

//! Tahu kapan pengguna mulai menyeret file PDF di Windows, tanpa memasang hook.
//! Caranya: saat Windows menampilkan gambar bayangan seretan ("SysDragImage"), sebuah jendela umpan yang nyaris
//! tak terlihat diletakkan sekejap di bawah kursor untuk menanyakan apa yang sedang diseret, lalu langsung hilang.
use crate::{catat, kerja, layar};
use serde_json::json;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{implement, w, Ref};

/// Sedang menyeret hasil keluar dari widget ini sendiri
pub static SENDIRI: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Keadaan {
    umpan: HWND,
    tekan: bool,
    tanda: bool,
    selesai_cek: bool,
    cara_b: bool,
    tampil: bool,
    awal: POINT,
    mulai: u64,
    coba: u32,
    umpan_pada: Option<u64>,
}
thread_local! {
    static S: RefCell<Keadaan> = RefCell::default();
    static APP: RefCell<Option<AppHandle>> = const { RefCell::new(None) };
}

#[implement(IDropTarget)]
struct Umpan;

#[allow(non_snake_case)]
impl IDropTarget_Impl for Umpan_Impl {
    fn DragEnter(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_NONE };
        let baru = S.with_borrow_mut(|s| !std::mem::replace(&mut s.selesai_cek, true));
        if baru {
            let pdf = d.as_ref().map(jalur_file).unwrap_or_default();
            catat(format!("DISERET {} pdf", pdf.len()));
            if !pdf.is_empty() {
                S.with_borrow_mut(|s| s.tampil = true);
                // Dikerjakan setelah umpan disembunyikan, supaya seretannya tidak tersendat
                let app = APP.with_borrow(|a| a.clone());
                std::thread::spawn(move || app.map(|a| tampilkan(&a, pdf)));
            }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_NONE };
        Ok(())
    }
    fn DragLeave(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn Drop(&self, _: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_NONE };
        Ok(())
    }
}

fn tampilkan(app: &AppHandle, pdf: Vec<PathBuf>) {
    if kerja::sedang_bekerja(app) {
        return;
    }
    let (gambar, polos) = layar::siapkan(app);
    let mut d = kerja::ringkas(&pdf);
    d["gambar"] = json!(gambar);
    d["polos"] = json!(polos);
    let _ = app.emit("seret-mulai", d);
    layar::munculkan(app);
}

fn jalur_file(d: &IDataObject) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let mut hasil = vec![];
    unsafe {
        if d.QueryGetData(&f) != S_OK {
            return hasil;
        }
        let Ok(mut m) = d.GetData(&f) else { return hasil };
        let h = HDROP(m.u.hGlobal.0);
        for i in 0..DragQueryFileW(h, u32::MAX, None) {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
            let p = PathBuf::from(std::ffi::OsString::from_wide(&b[..n]));
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                hasil.push(p);
            }
        }
        ReleaseStgMedium(&mut m);
    }
    hasil
}

fn ada_tanda() -> bool {
    let mut h = None;
    unsafe {
        while let Ok(n) = FindWindowExW(None, h, w!("SysDragImage"), None) {
            if IsWindowVisible(n).as_bool() {
                return true;
            }
            h = Some(n);
        }
    }
    false
}

fn kabar(n: &str) {
    APP.with_borrow(|a| {
        if let Some(a) = a {
            let _ = a.emit(n, ());
        }
    });
}

/// Dipanggil terus-menerus. Mengembalikan jeda (ms) sampai panggilan berikutnya.
unsafe fn detak() -> u32 {
    let kini = GetTickCount64();
    let tombol = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
    let turun = GetAsyncKeyState(tombol.0 as i32) < 0;
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    // Pinjaman tidak boleh dipegang saat memanggil fungsi jendela, karena bisa memicu DragEnter
    let mut sembunyi = None;
    let mut pasang = None;
    let mut pesan = None;
    S.with_borrow_mut(|s| {
        if turun && !s.tekan {
            *s = Keadaan { umpan: s.umpan, umpan_pada: s.umpan_pada, tekan: true, awal: p, mulai: kini, selesai_cek: SENDIRI.load(Relaxed), ..Default::default() };
            GetAsyncKeyState(VK_ESCAPE.0 as i32);
        }
        if s.umpan_pada.is_some_and(|t| s.selesai_cek || !turun || kini - t > 200) {
            s.umpan_pada = None;
            sembunyi = Some(s.umpan);
        }
        if turun {
            if SENDIRI.load(Relaxed) {
                s.selesai_cek = true;
            }
            let (dx, dy) = ((p.x - s.awal.x) as i64, (p.y - s.awal.y) as i64);
            let jauh = dx * dx + dy * dy > 120 * 120;
            if !s.tanda && !s.selesai_cek && ada_tanda() {
                (s.tanda, s.cara_b, s.coba) = (true, false, 0);
            }
            if !s.selesai_cek && s.umpan_pada.is_none() {
                let b = !s.tanda && s.coba == 0 && jauh && kini - s.mulai > 250;
                if (s.tanda && s.coba < 6) || b {
                    s.cara_b |= b;
                    s.coba += 1;
                    s.umpan_pada = Some(kini);
                    pasang = Some(s.umpan);
                }
            }
            if s.tampil && GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0 {
                s.tampil = false;
                pesan = Some("seret-batal");
            }
        } else if s.tekan {
            s.tekan = false;
            if std::mem::take(&mut s.tampil) {
                pesan = Some("seret-selesai");
            }
        }
    });
    if let Some(h) = sembunyi {
        let _ = ShowWindow(h, SW_HIDE);
    }
    if let Some(h) = pasang {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), p.x - 12, p.y - 12, 24, 24, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    if let Some(n) = pesan {
        kabar(n);
    }
    if turun { 15 } else { 40 }
}

unsafe extern "system" fn proses(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => {
            let j = detak();
            SetTimer(Some(h), 1, j, None);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, w, l),
    }
}

pub fn jalankan(app: AppHandle) {
    std::thread::spawn(move || unsafe {
        if OleInitialize(None).is_err() {
            return catat("GAGAL OleInitialize");
        }
        APP.with_borrow_mut(|a| *a = Some(app));
        let i: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let k = WNDCLASSW { lpfnWndProc: Some(proses), hInstance: i, lpszClassName: w!("WidgetFileUmpan"), ..Default::default() };
        RegisterClassW(&k);
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, k.lpszClassName, w!("Umpan"), WS_POPUP, 0, 0, 24, 24, None, None, Some(i), None) else {
            return catat("GAGAL membuat umpan");
        };
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
        S.with_borrow_mut(|s| s.umpan = h);
        let t: IDropTarget = Umpan.into();
        catat(format!("PENDETEKSI {:?}", RegisterDragDrop(h, &t).is_ok()));
        SetTimer(Some(h), 1, 40, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });
}

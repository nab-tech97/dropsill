//! Knows when the user starts dragging a PDF or image in Windows, without installing a hook.
//! How: when Windows shows the ghost image of a drag ("SysDragImage"), a nearly invisible bait window
//! is placed under the cursor for a moment to ask what is being dragged, and then disappears.
//!
//! A second window (the "receiver") covers the tab or panel during the drag and takes the files. Tauri's own drop
//! handler is not used: it is installed once at startup, and WebView2 sometimes replaces it while still loading.
use crate::{log, jobs, screen};
use serde_json::json;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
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

/// Dragging a result out of this widget itself
pub static OWN_DRAG: AtomicBool = AtomicBool::new(false);
/// A file drag is being offered to the widget
static ACTIVE: AtomicBool = AtomicBool::new(false);
static DOWN: AtomicBool = AtomicBool::new(false);
static RECEIVER: AtomicIsize = AtomicIsize::new(0);

fn receiver() -> HWND {
    HWND(RECEIVER.load(Relaxed) as _)
}

/// Put the receiver right on top of the tab or panel. Called whenever the widget changes shape.
pub fn cover(x: i32, y: i32, w: i32, h: i32) {
    if ACTIVE.load(Relaxed) && !receiver().is_invalid() {
        unsafe {
            let _ = SetWindowPos(receiver(), Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
        }
    }
}

#[derive(Default)]
struct State {
    bait: HWND,
    pressed: bool,
    drag_image: bool,
    checked: bool,
    fallback: bool,
    shown: bool,
    origin: POINT,
    since: u64,
    tries: u32,
    bait_at: Option<u64>,
    released_at: u64,
}
thread_local! {
    static S: RefCell<State> = RefCell::default();
    static APP: RefCell<Option<AppHandle>> = const { RefCell::new(None) };
}

#[implement(IDropTarget)]
struct Bait;

#[allow(non_snake_case)]
impl IDropTarget_Impl for Bait_Impl {
    fn DragEnter(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_NONE };
        let first = S.with_borrow_mut(|s| !std::mem::replace(&mut s.checked, true));
        if first {
            let file = d.as_ref().map(file_paths).unwrap_or_default();
            log(format!("DRAGGED {} files", file.len()));
            if !file.is_empty() {
                S.with_borrow_mut(|s| s.shown = true);
                // Done after the bait is hidden, so the drag does not stutter
                let app = APP.with_borrow(|a| a.clone());
                std::thread::spawn(move || app.map(|a| show_tab(&a, file)));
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

/// Passes file movement over the tab or panel to the interface
#[implement(IDropTarget)]
struct Receiver(std::cell::Cell<(i32, i32)>);

impl Receiver {
    fn send(&self, kind: &str, p: Option<&POINTL>) {
        let p = p.map_or((0, 0), |p| (p.x, p.y));
        if self.0.replace(p) == p && kind == "over" {
            return;
        }
        APP.with_borrow(|a| {
            if let Some(a) = a {
                let (x, y) = screen::corner(a);
                let _ = a.emit("drag-move", json!({ "type": kind, "position": { "x": p.0 - x, "y": p.1 - y } }));
            }
        });
        if kind != "over" {
            log(format!("RECEIVER {kind}"));
        }
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Receiver_Impl {
    fn DragEnter(&self, _: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_COPY };
        self.send("enter", Some(p));
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        unsafe { *e = DROPEFFECT_COPY };
        self.send("over", Some(p));
        Ok(())
    }
    fn DragLeave(&self) -> windows_core::Result<()> {
        self.send("leave", None);
        Ok(())
    }
    fn Drop(&self, _: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        // Always "copy", so Explorer does not delete the original
        unsafe { *e = DROPEFFECT_COPY };
        self.send("drop", Some(p));
        ACTIVE.store(false, Relaxed);
        Ok(())
    }
}

fn show_tab(app: &AppHandle, file: Vec<PathBuf>) {
    if jobs::is_busy(app) {
        return;
    }
    if jobs::LISTING.load(Relaxed) {
        // The panel stays in place; new files go to the open list
        ACTIVE.store(true, Relaxed);
        let _ = app.emit("drag-add", jobs::summary(&file));
        if !DOWN.load(Relaxed) {
            let _ = app.emit("drag-done", ());
        }
        return;
    }
    let (image, plain) = screen::prepare(app);
    ACTIVE.store(true, Relaxed);
    let mut d = jobs::summary(&file);
    d["image"] = json!(image);
    d["plain"] = json!(plain);
    let _ = app.emit("drag-start", d);
    screen::show(app);
    // Very quick drag: the button was released before the tab could appear
    if !DOWN.load(Relaxed) {
        let _ = app.emit("drag-done", ());
    }
}

fn file_paths(d: &IDataObject) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let mut result = vec![];
    unsafe {
        if d.QueryGetData(&f) != S_OK {
            return result;
        }
        let Ok(mut m) = d.GetData(&f) else { return result };
        let h = HDROP(m.u.hGlobal.0);
        for i in 0..DragQueryFileW(h, u32::MAX, None) {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
            let p = PathBuf::from(std::ffi::OsString::from_wide(&b[..n]));
            if jobs::is_supported(&p) {
                result.push(p);
            }
        }
        ReleaseStgMedium(&mut m);
    }
    result
}

fn has_drag_image() -> bool {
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

fn notify(n: &str) {
    APP.with_borrow(|a| {
        if let Some(a) = a {
            let _ = a.emit(n, ());
        }
    });
}

/// Called continuously. Returns the delay (ms) until the next call.
unsafe fn tick() -> u32 {
    let current = GetTickCount64();
    let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
    let down = GetAsyncKeyState(button.0 as i32) < 0;
    DOWN.store(down, Relaxed);
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    // The borrow must not be held while calling window functions, because they can trigger DragEnter
    let mut to_hide = None;
    let mut to_place = None;
    let mut message = None;
    S.with_borrow_mut(|s| {
        if down && !s.pressed {
            *s = State { bait: s.bait, bait_at: s.bait_at, released_at: s.released_at, pressed: true, origin: p, since: current, checked: OWN_DRAG.load(Relaxed), ..Default::default() };
            GetAsyncKeyState(VK_ESCAPE.0 as i32);
        }
        if s.bait_at.is_some_and(|t| s.checked || !down || current - t > 200) {
            s.bait_at = None;
            to_hide = Some(s.bait);
        }
        if down {
            if OWN_DRAG.load(Relaxed) {
                s.checked = true;
            }
            let (dx, dy) = ((p.x - s.origin.x) as i64, (p.y - s.origin.y) as i64);
            let far = dx * dx + dy * dy > 120 * 120;
            if !s.drag_image && !s.checked && has_drag_image() {
                (s.drag_image, s.fallback, s.tries) = (true, false, 0);
            }
            if !s.checked && s.bait_at.is_none() {
                let b = !s.drag_image && s.tries == 0 && far && current - s.since > 250;
                if (s.drag_image && s.tries < 6) || b {
                    s.fallback |= b;
                    s.tries += 1;
                    s.bait_at = Some(current);
                    to_place = Some(s.bait);
                }
            }
            if s.shown && GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0 {
                s.shown = false;
                ACTIVE.store(false, Relaxed);
                message = Some("drag-cancel");
            }
        } else if s.pressed {
            (s.pressed, s.released_at) = (false, current);
            if std::mem::take(&mut s.shown) {
                message = Some("drag-done");
            }
        }
    });
    if let Some(h) = to_hide {
        let _ = ShowWindow(h, SW_HIDE);
    }
    if let Some(h) = to_place {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), p.x - 12, p.y - 12, 24, 24, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    let t = receiver();
    if IsWindowVisible(t).as_bool() {
        let expired = !down && current - S.with_borrow(|s| s.released_at) > 400; // give Windows time to deliver the "drop"
        if expired {
            ACTIVE.store(false, Relaxed);
        }
        if ACTIVE.load(Relaxed) {
            let _ = SetWindowPos(t, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
        } else {
            let _ = ShowWindow(t, SW_HIDE);
        }
    } else if !down && current - S.with_borrow(|s| s.released_at) > 1000 {
        ACTIVE.store(false, Relaxed);
    }
    if let Some(n) = message {
        notify(n);
    }
    if down { 15 } else { 40 }
}

unsafe extern "system" fn window_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => {
            let j = tick();
            SetTimer(Some(h), 1, j, None);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, w, l),
    }
}

pub fn run(app: AppHandle) {
    std::thread::spawn(move || unsafe {
        if OleInitialize(None).is_err() {
            return log("FAILED OleInitialize");
        }
        APP.with_borrow_mut(|a| *a = Some(app));
        let i: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let k = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: i, lpszClassName: w!("WidgetFileBait"), ..Default::default() };
        RegisterClassW(&k);
        let make = |n| {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, k.lpszClassName, n, WS_POPUP, 0, 0, 24, 24, None, None, Some(i), None)?;
            SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA)?;
            windows_core::Result::Ok(h)
        };
        let (Ok(h), Ok(r)) = (make(w!("Bait")), make(w!("Receiver"))) else {
            return log("FAILED to create the bait window");
        };
        RECEIVER.store(r.0 as isize, Relaxed);
        let tr: IDropTarget = Receiver(Default::default()).into();
        S.with_borrow_mut(|s| s.bait = h);
        let t: IDropTarget = Bait.into();
        log(format!("DETECTOR {:?}", RegisterDragDrop(h, &t).is_ok() && RegisterDragDrop(r, &tr).is_ok()));
        SetTimer(Some(h), 1, 40, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });
}

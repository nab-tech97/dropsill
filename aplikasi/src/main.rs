#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod kerja;
#[cfg(windows)]
mod layar;
#[cfg(windows)]
mod seret;
#[cfg(not(windows))]
#[path = "layar_lain.rs"]
mod layar;

use serde_json::json;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

/// Catatan untuk robot uji. Hanya aktif kalau WIDGET_LOG diisi; tidak pernah aktif pada pemakaian biasa.
pub fn catat(s: impl AsRef<str>) {
    if let Some(p) = std::env::var_os("WIDGET_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{}", s.as_ref());
        }
    }
}

/// Panel sambutan: saat pertama dipasang, saat ikon tray diklik, dan saat aplikasi dibuka lagi
pub fn sambut(app: &AppHandle) {
    if kerja::sedang_bekerja(app) {
        return;
    }
    let (gambar, polos) = layar::siapkan(app);
    let otomatis = app.autolaunch().is_enabled().unwrap_or(false);
    let _ = app.emit("awal", json!({ "otomatis": otomatis, "gambar": gambar, "polos": polos }));
    layar::munculkan(app);
}

pub fn pilih_file(app: &AppHandle) {
    let a = app.clone();
    app.dialog().file().add_filter("PDF dan gambar", &kerja::EKSTENSI).set_title("Pilih file").pick_files(move |f| {
        let jalur: Vec<_> = f.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).collect();
        if jalur.is_empty() {
            return;
        }
        if kerja::MENDAFTAR.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = a.emit("tambah", jalur);
            return;
        }
        let (gambar, polos) = layar::siapkan(&a);
        let mut d = kerja::ringkas(&jalur);
        d["gambar"] = json!(gambar);
        d["polos"] = json!(polos);
        let _ = a.emit("dipilih", d);
        layar::munculkan(&a);
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| sambut(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args(["--diam"]).build())
        .plugin(tauri_plugin_dialog::init())
        .manage(kerja::Meja::default())
        .invoke_handler(tauri::generate_handler![
            kerja::siap, kerja::buka, kerja::kompres, kerja::daftar, kerja::gabung, kerja::simpan, kerja::batal, kerja::folder, kerja::seret_keluar,
            kerja::area, kerja::ketik, kerja::sembunyi, kerja::pilihfile, kerja::otomatis
        ])
        .setup(|app| {
            let h = app.handle();
            WebviewWindowBuilder::new(app, "widget", WebviewUrl::default())
                .title("Widget File")
                .inner_size(layar::LEBAR, layar::TINGGI)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focusable(false)
                .focused(false)
                .visible(false)
                .build()?;
            layar::rapikan(h);

            let nyala = app.autolaunch().is_enabled().unwrap_or(false);
            let pilih = MenuItem::with_id(app, "pilih", "Pilih file…", true, None::<&str>)?;
            let auto = CheckMenuItem::with_id(app, "auto", "Nyala bersama Windows", true, nyala, None::<&str>)?;
            let keluar = MenuItem::with_id(app, "keluar", "Keluar", true, None::<&str>)?;
            let centang = auto.clone();
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Widget File: seret PDF atau gambar ke tepi kanan layar")
                .menu(&Menu::with_items(app, &[&pilih, &auto, &keluar])?)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "pilih" => pilih_file(app),
                    "auto" => {
                        let l = app.autolaunch();
                        let _ = if l.is_enabled().unwrap_or(false) { l.disable() } else { l.enable() };
                        let _ = centang.set_checked(l.is_enabled().unwrap_or(false));
                    }
                    _ => app.exit(0),
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        sambut(t.app_handle());
                    }
                })
                .build(app)?;
            app.manage(auto);
            #[cfg(windows)]
            seret::jalankan(h.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("aplikasi gagal dijalankan");
}

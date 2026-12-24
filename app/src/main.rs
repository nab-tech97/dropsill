#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod jobs;
mod lang;
#[cfg(windows)]
mod place;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod drag;
#[cfg(not(windows))]
#[path = "screen_other.rs"]
mod screen;

use lang::pick;
use serde_json::json;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

/// Log for the test robot. Only active when WIDGET_LOG is set; never active in normal use.
pub fn log(s: impl AsRef<str>) {
    if let Some(p) = std::env::var_os("WIDGET_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{}", s.as_ref());
        }
    }
}

/// Clock time of a step while starting, so the test robot can see which step is slow
pub fn mark(step: &str) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    log(format!("TIME {step} {}", t.as_millis()));
}

/// Welcome panel: on first install, when the tray icon is clicked, and when the app is opened again
pub fn welcome(app: &AppHandle) {
    if jobs::is_busy(app) {
        return;
    }
    let (image, plain) = screen::prepare(app);
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let _ = app.emit("welcome", json!({ "autostart": autostart, "image": image, "plain": plain }));
    screen::show(app);
}

pub fn pick_file(app: &AppHandle) {
    let a = app.clone();
    app.dialog().file().add_filter(pick("PDFs and images", "PDF dan gambar"), &jobs::EXTENSIONS).set_title(pick("Choose files", "Pilih file")).pick_files(move |f| {
        let paths: Vec<_> = f.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).collect();
        if paths.is_empty() {
            return;
        }
        if jobs::LISTING.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = a.emit("add", paths);
            return;
        }
        let (image, plain) = screen::prepare(&a);
        let mut d = jobs::summary(&paths);
        d["image"] = json!(image);
        d["plain"] = json!(plain);
        let _ = a.emit("picked", d);
        screen::show(&a);
    });
}

/// Tray menu items whose text or check mark can change
pub struct Tray {
    pick: MenuItem<Wry>,
    pub auto: CheckMenuItem<Wry>,
    language: Submenu<Wry>,
    english: CheckMenuItem<Wry>,
    indonesian: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

/// Put the current language into the tray menu
fn relabel(app: &AppHandle) {
    let t = app.state::<Tray>();
    let _ = t.pick.set_text(pick("Choose files…", "Pilih file…"));
    let _ = t.auto.set_text(pick("Start with Windows", "Nyala bersama Windows"));
    let _ = t.language.set_text(pick("Language", "Bahasa"));
    let _ = t.quit.set_text(pick("Quit", "Keluar"));
    let _ = t.english.set_checked(!lang::indonesian());
    let _ = t.indonesian.set_checked(lang::indonesian());
    if let Some(i) = app.tray_by_id("tray") {
        let _ = i.set_tooltip(Some(pick("Widget File: drag a PDF or image to the right edge of the screen", "Widget File: seret PDF atau gambar ke tepi kanan layar")));
    }
}

fn set_language(app: &AppHandle, id: bool) {
    lang::choose(app, id);
    relabel(app);
    let _ = app.emit("language", lang::code());
    log(format!("LANGUAGE {}", lang::code()));
}

fn main() {
    mark("main");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| welcome(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args(["--quiet"]).build())
        .plugin(tauri_plugin_dialog::init())
        .manage(jobs::Desk::default())
        .invoke_handler(tauri::generate_handler![
            jobs::ready, jobs::open, jobs::compress, jobs::list, jobs::merge, jobs::album, jobs::convert, jobs::leaves, jobs::picture, jobs::split, jobs::save, jobs::cancel, jobs::folder, jobs::drag_out,
            jobs::area, jobs::typing, jobs::hide, jobs::pickfile, jobs::autostart
        ])
        .setup(|app| {
            let h = app.handle();
            lang::load(h);
            WebviewWindowBuilder::new(app, "widget", WebviewUrl::default())
                .initialization_script(format!("window.LANGUAGE = '{}'", lang::code()))
                .title("Widget File")
                .inner_size(screen::WIDTH, screen::HEIGHT)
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
            screen::tidy(h);
            mark("window");

            let on = app.autolaunch().is_enabled().unwrap_or(false);
            if on {
                let _ = app.autolaunch().enable(); // keep the start options up to date after an update
            }
            let none = None::<&str>;
            let english = CheckMenuItem::with_id(app, "en", "English", true, true, none)?;
            let indonesian = CheckMenuItem::with_id(app, "id", "Bahasa Indonesia", true, false, none)?;
            let t = Tray {
                pick: MenuItem::with_id(app, "pick", "", true, none)?,
                auto: CheckMenuItem::with_id(app, "auto", "", true, on, none)?,
                language: Submenu::with_items(app, "", true, &[&english, &indonesian])?,
                quit: MenuItem::with_id(app, "quit", "", true, none)?,
                english,
                indonesian,
            };
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&Menu::with_items(app, &[&t.pick, &t.auto, &t.language, &t.quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "pick" => pick_file(app),
                    "auto" => {
                        let l = app.autolaunch();
                        let _ = if l.is_enabled().unwrap_or(false) { l.disable() } else { l.enable() };
                        let _ = app.state::<Tray>().auto.set_checked(l.is_enabled().unwrap_or(false));
                    }
                    "en" => set_language(app, false),
                    "id" => set_language(app, true),
                    _ => app.exit(0),
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        welcome(t.app_handle());
                    }
                })
                .build(app)?;
            app.manage(t);
            relabel(h);
            #[cfg(windows)]
            drag::run(h.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

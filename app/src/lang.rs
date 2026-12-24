//! Language of the app. English is the default; Indonesian can be chosen in the tray menu.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tauri::{AppHandle, Manager};

static INDONESIAN: AtomicBool = AtomicBool::new(false);

pub fn indonesian() -> bool {
    INDONESIAN.load(Relaxed)
}

/// Language code for the interface
pub fn code() -> &'static str {
    pick("en", "id")
}

pub fn pick(en: &'static str, id: &'static str) -> &'static str {
    if indonesian() { id } else { en }
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("language.txt"))
}

pub fn load(app: &AppHandle) {
    let saved = file(app).and_then(|f| std::fs::read_to_string(f).ok());
    INDONESIAN.store(saved.is_some_and(|s| s.trim() == "id"), Relaxed);
}

pub fn choose(app: &AppHandle, id: bool) {
    INDONESIAN.store(id, Relaxed);
    if let Some(f) = file(app) {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, code());
    }
}

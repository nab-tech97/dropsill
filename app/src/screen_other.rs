//! Temporary stand-in for systems other than Windows: a normal window without glass and without drag detection.
use tauri::{AppHandle, Manager};
pub const WIDTH: f64 = 384.0;
pub const HEIGHT: f64 = 560.0;
pub fn tidy(_: &AppHandle) {}
pub fn prepare(_: &AppHandle) -> (Option<String>, bool) {
    (None, true)
}
pub fn show(app: &AppHandle) {
    let _ = app.get_webview_window("widget").map(|w| w.show());
}
pub fn hide(app: &AppHandle) {
    let _ = app.get_webview_window("widget").map(|w| w.hide());
}
pub fn typing(_: &AppHandle, _: bool) {}
pub fn area(_: &AppHandle, _: [f64; 4], _: bool) {}

//! Pengganti sementara untuk sistem selain Windows: jendela biasa tanpa kaca dan tanpa deteksi seret.
use tauri::{AppHandle, Manager};
pub const LEBAR: f64 = 384.0;
pub const TINGGI: f64 = 560.0;
pub fn rapikan(_: &AppHandle) {}
pub fn siapkan(_: &AppHandle) -> (Option<String>, bool) {
    (None, true)
}
pub fn munculkan(app: &AppHandle) {
    let _ = app.get_webview_window("widget").map(|w| w.show());
}
pub fn sembunyikan(app: &AppHandle) {
    let _ = app.get_webview_window("widget").map(|w| w.hide());
}
pub fn ketik(_: &AppHandle, _: bool) {}
pub fn area(_: &AppHandle, _: [f64; 4], _: bool) {}

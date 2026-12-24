//! Commands called by the interface: open PDFs and images, shrink, merge, split, convert, save, and drag the result out.
use crate::{log, lang::pick, screen};
use base64::Engine;
use engine::{AnyFile, Format, Photo, Preview, EngineError, Control, Mode, Status};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

struct OpenFile {
    path: PathBuf,
    doc: AnyFile,
}
struct Pending {
    path: PathBuf,
    suffix: String,
    extension: &'static str,
    data: Vec<u8>,
}

/// The list of PDFs or images is open: dragged or picked files are added to it
pub static LISTING: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct Desk {
    files: Mutex<Vec<Arc<OpenFile>>>,
    /// Number of files that could not be opened among other good ones
    skipped: AtomicU32,
    /// Results waiting for the user's approval before they are written
    pending: Mutex<Vec<Pending>>,
    outputs: Mutex<Vec<PathBuf>>,
    /// The PDF whose pages are being picked
    preview: Mutex<Option<Arc<Preview>>>,
    cancel: Mutex<Arc<AtomicBool>>,
    turn: AtomicU64,
    busy: AtomicU32,
}

#[derive(Serialize)]
pub struct Outcome {
    status: &'static str,
    after: usize,
    before: usize,
    file: Vec<String>,
    changed: bool,
    suggestion: Option<usize>,
    sample: Option<String>,
    note: Option<String>,
    pages: Option<usize>,
    /// The new folder, when every page became a file of its own
    folder: Option<String>,
}

pub fn is_busy(app: &AppHandle) -> bool {
    app.state::<Desk>().busy.load(SeqCst) > 0
}

pub fn summary(paths: &[PathBuf]) -> Value {
    let total: u64 = paths.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    json!({ "kind": kind(paths), "paths": paths, "name": paths[0].file_stem().unwrap_or_default().to_string_lossy(), "total": total })
}

pub const EXTENSIONS: [&str; 8] = ["pdf", "jpg", "jpeg", "png", "webp", "heic", "heif", "hif"];
/// Pixels of opened images that may stay in memory; the rest is opened again when needed
const KEEP_OPEN: usize = 500_000_000;

fn extension_of(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn is_supported(p: &Path) -> bool {
    EXTENSIONS.contains(&extension_of(p).as_str())
}

fn kind(paths: &[PathBuf]) -> &'static str {
    match paths.iter().filter(|p| extension_of(p) == "pdf").count() {
        0 => "image",
        n if n == paths.len() => "pdf",
        _ => "mixed",
    }
}

fn code(g: EngineError) -> String {
    match g {
        EngineError::Password => "locked".into(),
        EngineError::Damaged(s) => {
            log(format!("DAMAGED {s}"));
            "damaged".into()
        }
        EngineError::Animated => "animated".into(),
        EngineError::TooLarge => "toolarge".into(),
        EngineError::Cancelled => "cancel".into(),
    }
}

async fn background<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    // A panic inside a library must not close the app
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|_| Err("damaged".into()))
}

fn image_url(b: Vec<u8>) -> String {
    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
}

impl Desk {
    fn new_cancel(&self) -> Arc<AtomicBool> {
        let mut b = self.cancel.lock().unwrap();
        b.store(true, SeqCst);
        *b = Arc::new(AtomicBool::new(false));
        b.clone()
    }
}

#[tauri::command]
pub async fn open(app: AppHandle, paths: Vec<PathBuf>, turn: u64) -> Result<Value, String> {
    let desk = app.state::<Desk>();
    desk.turn.store(turn, SeqCst);
    let cancel = desk.new_cancel();
    desk.files.lock().unwrap().clear();
    let a = app.clone();
    let (files, info) = background(move || {
        let (mut v, mut bad, mut used) = (vec![], None, 0);
        for p in paths {
            if cancel.load(SeqCst) {
                return Err("cancel".into());
            }
            match std::fs::read(&p).map_err(|_| "damaged".to_string()).and_then(|b| AnyFile::open(b).map_err(code)) {
                Ok(AnyFile::Image(f)) if used + f.memory() > KEEP_OPEN && !v.is_empty() => v.push(Arc::new(OpenFile { path: p, doc: AnyFile::Later(f.into_original()) })),
                Ok(doc) => {
                    if let AnyFile::Image(f) = &doc {
                        used += f.memory();
                    }
                    v.push(Arc::new(OpenFile { path: p, doc }))
                }
                Err(e) => bad = Some((bad.map_or(0, |(n, _)| n) + 1, e)),
            }
        }
        if v.is_empty() {
            return Err(bad.map_or("damaged".into(), |(_, e)| e));
        }
        a.state::<Desk>().skipped.store(bad.map_or(0, |(n, _)| n), SeqCst);
        let mini = match &v[..] {
            [one] => match &one.doc {
                AnyFile::Image(f) => Photo::mini(f, 144).map(image_url),
                _ => None,
            },
            _ => None,
        };
        let all: Vec<_> = v.iter().map(|b| b.path.clone()).collect();
        let total: usize = v.iter().map(|b| b.doc.size()).sum();
        let info = json!({ "n": v.len(), "name": v[0].path.file_stem().unwrap_or_default().to_string_lossy(), "total": total,
            "signed": v.iter().any(|b| b.doc.signed()), "kind": kind(&all), "mini": mini, "ready": true });
        // Size estimates follow one by one and do not hold up the panel
        let w = v.clone();
        std::thread::spawn(move || {
            for (n, m) in [("small", Mode::Small), ("balanced", Mode::Balanced), ("sharp", Mode::Sharp)] {
                let mut t = 0;
                for b in &w {
                    match b.doc.estimate(m, &cancel) {
                        Ok(u) => t += u,
                        Err(_) => return,
                    }
                }
                let _ = a.emit("estimate", json!({ "turn": turn, "mode": n, "size": t }));
            }
        });
        Ok((v, info))
    })
    .await?;
    if desk.turn.load(SeqCst) != turn {
        return Err("cancel".into());
    }
    *desk.files.lock().unwrap() = files;
    Ok(info)
}

struct BusyGuard(AppHandle);
impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.state::<Desk>().busy.fetch_sub(1, SeqCst);
    }
}

#[tauri::command]
pub async fn compress(app: AppHandle, mode: String, kb: f64) -> Result<Outcome, String> {
    let desk = app.state::<Desk>();
    let files = desk.files.lock().unwrap().clone();
    if files.is_empty() {
        return Err("damaged".into());
    }
    let cancel = desk.new_cancel();
    desk.busy.fetch_add(1, SeqCst);
    let guard = BusyGuard(app.clone());
    let (m, suffix) = match mode.as_str() {
        "small" => (Mode::Small, pick("small", "kecil").to_string()),
        "balanced" => (Mode::Balanced, pick("balanced", "seimbang").into()),
        "sharp" => (Mode::Sharp, pick("sharp", "tajam").into()),
        _ => {
            let b = (kb.max(1.0) * 1000.0) as usize;
            (Mode::Limit(b), size_text(b))
        }
    };
    let a = app.clone();
    let cancel2 = cancel.clone();
    let (result, before, written) = background(move || {
        let _guard = guard;
        let (n, mut v, mut write, mut before) = (files.len() as f32, vec![], vec![], 0);
        let last = Mutex::new(-1.0f32);
        for (i, b) in files.iter().enumerate() {
            let advance = |p: f32| {
                let p = (i as f32 + p) / n;
                let mut t = last.lock().unwrap();
                if p - *t >= 0.01 || p >= 1.0 {
                    *t = p;
                    let _ = a.emit("progress", p);
                }
            };
            let h = b.doc.compress(m, &Control { progress: &advance, cancel: &cancel2 }).map_err(code)?;
            before += b.doc.size();
            log(format!("MADE {:?} {} {}", h.status, b.doc.size(), h.data.len()));
            v.push(Made { path: b.path.clone(), len_before: b.doc.size(), h });
        }
        // Nothing to ask: save right away
        if v.iter().all(|Made { h, .. }| h.status == Status::Done && !h.hard_to_read || h.status == Status::AlreadySmall) {
            for Made { path: p, h, .. } in v.iter().filter(|j| j.h.status == Status::Done) {
                if cancel2.load(SeqCst) {
                    return Err("cancel".into());
                }
                write.push(write_copy(&a, p, &suffix, h.extension, &h.data)?);
            }
        }
        Ok(((v, suffix), before, write))
    })
    .await?;
    let ((v, suffix), n) = (result, written.len());
    let after = v.iter().map(|j| j.h.data.len()).sum();
    let file: Vec<String> = written.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    let unchanged = v.iter().filter(|j| j.h.status == Status::AlreadySmall).count();
    let missed = v.iter().any(|j| j.h.status == Status::LimitMissed);
    let blurry = v.iter().find(|j| j.h.hard_to_read);
    let mut r = Outcome { status: "result", after, before, file, changed: true, suggestion: None, sample: None, note: None, pages: None, folder: None };
    if n > 0 {
        r.note = note(&v, desk.skipped.load(SeqCst));
        *desk.outputs.lock().unwrap() = written;
        return Ok(r);
    }
    if unchanged == v.len() {
        r.status = "unchanged";
        return Ok(r);
    }
    if missed {
        r.status = "missed";
        r.changed = v.iter().any(|j| j.h.data.len() < j.len_before);
    } else if let Some(Made { h, .. }) = blurry {
        r.status = "blurry";
        r.suggestion = v.iter().filter_map(|j| j.h.suggestion).max();
        r.sample = h.sample.as_ref().map(|(b, _)| image_url(b.clone()));
    }
    r.note = note(&v, desk.skipped.load(SeqCst));
    *desk.pending.lock().unwrap() = v
        .into_iter()
        .filter(|j| j.h.data.len() < j.len_before)
        .map(|j| {
            // The limit was missed: use the real size in the name
            let suffix = if j.h.status == Status::LimitMissed { size_text(j.h.data.len()) } else { suffix.clone() };
            Pending { path: j.path, suffix, extension: j.h.extension, data: j.h.data }
        })
        .collect();
    Ok(r)
}

/// What the user should know about the copies
fn note(v: &[Made], skipped: u32) -> Option<String> {
    let mut c = vec![];
    let unchanged = v.iter().filter(|j| j.h.status == Status::AlreadySmall).count();
    if v.iter().any(|j| j.h.extension == "jpg" && extension_of(&j.path) == "png" && j.h.data.len() < j.len_before) {
        c.push(pick("PNG photos are saved as JPG, which is much smaller.", "Foto PNG disimpan sebagai JPG supaya jauh lebih kecil.").to_string());
    }
    if v.iter().any(|j| j.h.extension == "jpg" && is_heic(&j.path) && j.h.data.len() < j.len_before) {
        c.push(heic_note().into());
    }
    if unchanged > 0 {
        c.push(if crate::lang::indonesian() { format!("{unchanged} file sudah kecil, jadi tidak dibuatkan salinan.") } else if unchanged == 1 { "1 file was already small, so it was not copied.".into() } else { format!("{unchanged} files were already small, so they were not copied.") });
    }
    c.extend(skipped_note(skipped));
    (!c.is_empty()).then(|| c.join(" "))
}

fn skipped_note(n: u32) -> Option<String> {
    (n > 0).then(|| if crate::lang::indonesian() { format!("{n} file dilewati karena tidak bisa dibuka.") } else if n == 1 { "1 file was skipped because it could not be opened.".into() } else { format!("{n} files were skipped because they could not be opened.") })
}

fn is_heic(p: &Path) -> bool {
    matches!(extension_of(p).as_str(), "heic" | "heif" | "hif")
}

fn heic_note() -> &'static str {
    pick("HEIC photos are saved as JPG, which opens anywhere.", "Foto HEIC disimpan sebagai JPG supaya bisa dibuka di mana saja.")
}

struct Made {
    path: PathBuf,
    len_before: usize,
    h: engine::Outcome,
}

fn size_text(b: usize) -> String {
    let kb = (b as f64 / 1000.0).round();
    if kb < 1000.0 { format!("{kb:.0} KB") } else { format!("{} MB", (kb / 100.0).round() / 10.0).replace('.', pick(".", ",")) }
}

#[tauri::command]
pub async fn save(app: AppHandle) -> Result<Outcome, String> {
    let desk = app.state::<Desk>();
    let t = std::mem::take(&mut *desk.pending.lock().unwrap());
    let convert = t.iter().any(|t| t.extension == "jpg" && extension_of(&t.path) == "png").then(|| pick("PNG photos are saved as JPG, which is much smaller.", "Foto PNG disimpan sebagai JPG supaya jauh lebih kecil.").to_string()).or(t.iter().any(|t| t.extension == "jpg" && is_heic(&t.path)).then(|| heic_note().to_string()));
    let before = desk.files.lock().unwrap().iter().map(|b| b.doc.size()).sum();
    let a = app.clone();
    let (write, after) = background(move || {
        let after = t.iter().map(|t| t.data.len()).sum::<usize>();
        let r: Result<Vec<_>, String> = t.iter().map(|t| write_copy(&a, &t.path, &t.suffix, t.extension, &t.data)).collect();
        Ok((r?, after))
    })
    .await?;
    let file = write.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    *desk.outputs.lock().unwrap() = write;
    Ok(Outcome { status: "result", after, before, file, changed: true, suggestion: None, sample: None, note: convert, pages: None, folder: None })
}

/// Content of the list: page count of each PDF or a small picture of each image, or why it cannot be used
#[tauri::command]
pub async fn list(app: AppHandle, paths: Vec<PathBuf>) -> Result<Vec<Value>, String> {
    app.state::<Desk>().new_cancel(); // stop size estimates that are still running
    background(move || {
        Ok(paths
            .iter()
            .map(|p| {
                let name = p.file_stem().unwrap_or_default().to_string_lossy();
                if extension_of(p) != "pdf" {
                    return match std::fs::read(p).map_err(|_| "damaged".to_string()).and_then(|b| Ok((b.len(), engine::peek(b, 96).map_err(code)?))) {
                        Ok((size, mini)) => json!({ "path": p, "name": name, "size": size, "mini": image_url(mini) }),
                        Err(e) => json!({ "path": p, "name": name, "error": e }),
                    };
                }
                match std::fs::read(p).map_err(|_| "damaged".to_string()).and_then(|b| engine::inspect(&b).map_err(code)) {
                    Ok((n, signed)) => json!({ "path": p, "name": name, "pages": n, "signed": signed }),
                    Err(e) => json!({ "path": p, "name": name, "error": e }),
                }
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn merge(app: AppHandle, paths: Vec<PathBuf>) -> Result<Outcome, String> {
    combine(app, paths, pick("merged", "gabungan"), |parts, k| engine::merge(parts, k)).await
}

/// Images to one PDF, one image per page
#[tauri::command]
pub async fn album(app: AppHandle, paths: Vec<PathBuf>, a4: bool) -> Result<Outcome, String> {
    let suffix = if paths.len() > 1 { pick("images", "gambar") } else { "" };
    combine(app, paths, suffix, move |parts, k| engine::images_to_pdf(parts, a4, k)).await
}

async fn combine(app: AppHandle, paths: Vec<PathBuf>, suffix: &'static str, f: impl Fn(&[engine::Part], &Control) -> Result<Vec<u8>, EngineError> + Send + 'static) -> Result<Outcome, String> {
    let desk = app.state::<Desk>();
    let cancel = desk.new_cancel();
    desk.busy.fetch_add(1, SeqCst);
    let guard = BusyGuard(app.clone());
    let a = app.clone();
    let (p, after, before, pages) = background(move || {
        let _guard = guard;
        let mut parts = vec![];
        for p in &paths {
            let data = std::fs::read(p).map_err(|_| "damaged")?;
            parts.push(engine::Part { name: p.file_stem().unwrap_or_default().to_string_lossy().into(), data });
        }
        let advance = |p: f32| drop(a.emit("progress", p));
        let data = f(&parts, &Control { progress: &advance, cancel: &cancel }).map_err(code)?;
        if cancel.load(SeqCst) {
            return Err("cancel".into());
        }
        let pages = engine::inspect(&data).map_err(code)?.0;
        let p = write_copy(&a, paths.first().ok_or("damaged")?, suffix, "pdf", &data)?;
        Ok((p, data.len(), parts.iter().map(|b| b.data.len()).sum(), pages))
    })
    .await?;
    let file = vec![p.file_name().unwrap_or_default().to_string_lossy().into()];
    *desk.outputs.lock().unwrap() = vec![p];
    Ok(Outcome { status: "result", after, before, file, changed: true, suggestion: None, sample: None, note: None, pages: Some(pages), folder: None })
}

/// Images to another format, one at a time so that many photos do not fill the memory
#[tauri::command]
pub async fn convert(app: AppHandle, paths: Vec<PathBuf>, to: String) -> Result<Outcome, String> {
    let to = match to.as_str() {
        "jpg" => Format::Jpg,
        "png" => Format::Png,
        _ => Format::Webp,
    };
    let desk = app.state::<Desk>();
    let cancel = desk.new_cancel(); // stops opening and size estimates that are still running
    desk.busy.fetch_add(1, SeqCst);
    let guard = BusyGuard(app.clone());
    let a = app.clone();
    let (write, after, before, note) = background(move || {
        let _guard = guard;
        let (mut write, mut after, mut before) = (vec![], 0, 0);
        let (mut same, mut skipped, mut white, mut error) = (0, 0, false, None);
        let r = (|| {
            for (i, p) in paths.iter().enumerate() {
                if cancel.load(SeqCst) {
                    return Err("cancel".to_string());
                }
                let made = std::fs::read(p).map_err(|_| "damaged".to_string()).and_then(|b| {
                    let f = Photo::open(b).map_err(code)?;
                    // A file with the wrong extension is still made anew
                    if f.format() == to && extension_of(p).replace("jpeg", "jpg") == to.extension() {
                        return Ok(None);
                    }
                    Ok(Some((f.convert(to).map_err(code)?, f.size(), f.is_transparent())))
                });
                match made {
                    Ok(None) => same += 1,
                    Ok(Some((data, size, transparent))) => {
                        if cancel.load(SeqCst) {
                            return Err("cancel".into());
                        }
                        write.push(write_copy(&a, p, "", to.extension(), &data)?);
                        after += data.len();
                        before += size;
                        white |= transparent && to == Format::Jpg;
                    }
                    Err(e) => {
                        skipped += 1;
                        error = Some(e);
                    }
                }
                let _ = a.emit("progress", (i + 1) as f32 / paths.len() as f32);
            }
            Ok(())
        })();
        if let Err(e) = r {
            write.iter().for_each(|f| drop(std::fs::remove_file(f))); // only the copies we just made ourselves
            return Err(e);
        }
        if write.is_empty() {
            return Err(error.unwrap_or("same".into()));
        }
        let mut c = vec![];
        if white {
            c.push(pick("JPG has no transparency, so those parts became white.", "JPG tidak bisa transparan, jadi bagian itu menjadi putih.").to_string());
        }
        if to == Format::Png && after > before * 3 / 2 {
            c.push(pick("PNG keeps every detail, so photos take more space.", "PNG menyimpan semua detail, jadi foto memakan lebih banyak tempat.").into());
        }
        if same > 0 {
            let name = to.extension().to_uppercase().replace("WEBP", "WebP");
            c.push(if crate::lang::indonesian() { format!("{same} file sudah {name}, jadi dilewati.") } else if same == 1 { format!("1 file was already {name}, so it was skipped.") } else { format!("{same} files were already {name}, so they were skipped.") });
        }
        c.extend(skipped_note(skipped));
        Ok((write, after, before, (!c.is_empty()).then(|| c.join(" "))))
    })
    .await?;
    let file = write.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    *desk.outputs.lock().unwrap() = write;
    Ok(Outcome { status: "result", after, before, file, changed: true, suggestion: None, sample: None, note, pages: None, folder: None })
}

/// Page count of one PDF; its page pictures can be asked for afterwards
#[tauri::command]
pub async fn leaves(app: AppHandle, path: PathBuf) -> Result<Value, String> {
    let desk = app.state::<Desk>();
    let cancel = desk.new_cancel(); // stop size estimates that are still running
    let (preview, info) = background(move || {
        let b = std::fs::read(&path).map_err(|_| "damaged")?;
        let (n, signed) = engine::inspect(&b).map_err(code)?;
        // Without pictures the pages can still be picked by number
        let preview = big_stack(move || Preview::open(b)).flatten().filter(|p| p.pages() == n);
        Ok((preview, json!({ "pages": n, "signed": signed })))
    })
    .await?;
    if cancel.load(SeqCst) {
        return Err("cancel".into());
    }
    *desk.preview.lock().unwrap() = preview.map(Arc::new);
    Ok(info)
}

#[tauri::command]
pub async fn picture(app: AppHandle, page: usize) -> Result<String, String> {
    let p = app.state::<Desk>().preview.lock().unwrap().clone().ok_or("gone")?;
    background(move || big_stack(move || p.jpeg(page - 1, 168)).flatten().map(image_url).ok_or("damaged".into())).await
}

/// Oddly nested PDFs need more room than a normal thread has
fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::Builder::new().stack_size(32 << 20).spawn(f).ok()?.join().ok()
}

/// "1-3, 5"
fn ranges(pages: &[usize]) -> Vec<String> {
    pages.chunk_by(|a, b| a + 1 == *b).map(|c| if c.len() > 1 { format!("{}-{}", c[0], c[c.len() - 1]) } else { c[0].to_string() }).collect()
}

/// Copy pages (counted from 1) into one PDF, or each into its own PDF in a new folder
#[tauri::command]
pub async fn split(app: AppHandle, path: PathBuf, pages: Vec<usize>, each: bool) -> Result<Outcome, String> {
    let desk = app.state::<Desk>();
    let cancel = desk.new_cancel();
    desk.busy.fetch_add(1, SeqCst);
    let guard = BusyGuard(app.clone());
    let a = app.clone();
    let n = pages.len();
    let (write, after, before, folder) = background(move || {
        let _guard = guard;
        let b = std::fs::read(&path).map_err(|_| "damaged")?;
        let index: Vec<_> = pages.iter().map(|p| p.saturating_sub(1)).collect();
        let word = |n: usize| if n == 1 { pick("page", "halaman") } else { pick("pages", "halaman") };
        let advance = |p: f32| drop(a.emit("progress", p));
        if !each || n < 2 {
            let data = engine::extract(&b, &index, &Control { progress: &advance, cancel: &cancel }).map_err(code)?;
            if cancel.load(SeqCst) {
                return Err("cancel".into());
            }
            let r = ranges(&pages);
            let suffix = if r.len() > 3 { word(n).to_string() } else { format!("{} {}", word(n), r.join(", ")) };
            return Ok((vec![write_copy(&a, &path, &suffix, "pdf", &data)?], data.len(), b.len(), None));
        }
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let folder = new_folder(&a, &path, &format!("{name} {}", word(n)))?;
        let digits = pages.iter().max().map_or(1, |m| m.to_string().len());
        let (mut write, mut after) = (vec![], 0);
        let r = (|| {
            for (i, p) in index.iter().enumerate() {
                let data = engine::extract(&b, &[*p], &Control { progress: &|_| {}, cancel: &cancel }).map_err(code)?;
                if cancel.load(SeqCst) {
                    return Err("cancel".to_string());
                }
                let f = folder.join(format!("{name} {} {:0digits$}.pdf", word(1), p + 1));
                write.push(f.clone());
                std::fs::write(&f, &data).map_err(|_| "save")?;
                after += data.len();
                advance((i + 1) as f32 / n as f32);
            }
            Ok(())
        })();
        if let Err(e) = r {
            // Only what we just made ourselves; the folder goes only when it is empty
            write.iter().for_each(|f| drop(std::fs::remove_file(f)));
            let _ = std::fs::remove_dir(&folder);
            return Err(e);
        }
        log(format!("SAVED {}", folder.display()));
        Ok((write, after, b.len(), Some(folder.file_name().unwrap_or_default().to_string_lossy().into())))
    })
    .await?;
    let file = write.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    *desk.outputs.lock().unwrap() = write;
    Ok(Outcome { status: "result", after, before, file, changed: true, suggestion: None, sample: None, note: None, pages: Some(n), folder })
}

/// A new folder next to the original, or in Downloads if that place is read-only
fn new_folder(app: &AppHandle, original: &Path, name: &str) -> Result<PathBuf, String> {
    for f in [original.parent().map(Path::to_path_buf), app.path().download_dir().ok()].into_iter().flatten() {
        for i in 1..1000 {
            let p = f.join(if i == 1 { name.to_string() } else { format!("{name} ({i})") });
            match std::fs::create_dir(&p) {
                Ok(()) => return Ok(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => break,
            }
        }
    }
    Err("save".into())
}

/// Write next to the original, or in Downloads if that folder is read-only. Never overwrites a file.
fn write_copy(app: &AppHandle, original: &Path, suffix: &str, extension: &str, data: &[u8]) -> Result<PathBuf, String> {
    let own_ext = extension_of(original);
    let extension = if own_ext == "jpeg" && extension == "jpg" { "jpeg" } else { extension };
    let name = original.file_stem().unwrap_or_default().to_string_lossy();
    let folder = [original.parent().map(Path::to_path_buf), app.path().download_dir().ok()];
    for f in folder.into_iter().flatten() {
        for i in 1..1000 {
            let name = if suffix.is_empty() { name.to_string() } else { format!("{name} {suffix}") };
            let p = f.join(if i == 1 { format!("{name}.{extension}") } else { format!("{name} ({i}).{extension}") });
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(mut b) => {
                    if std::io::Write::write_all(&mut b, data).is_ok() {
                        log(format!("SAVED {}", p.display()));
                        return Ok(p);
                    }
                    drop(b);
                    let _ = std::fs::remove_file(&p); // our own half-written leftover, for example when the disk is full
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => break,
            }
        }
    }
    Err("save".into())
}

#[tauri::command]
pub fn cancel(desk: State<Desk>) {
    desk.cancel.lock().unwrap().store(true, SeqCst);
}

#[tauri::command]
pub fn hide(app: AppHandle, desk: State<Desk>) {
    LISTING.store(false, SeqCst);
    screen::hide(&app);
    desk.cancel.lock().unwrap().store(true, SeqCst);
    // Release the file contents from memory
    desk.turn.store(0, SeqCst);
    desk.files.lock().unwrap().clear();
    desk.pending.lock().unwrap().clear();
    *desk.preview.lock().unwrap() = None;
    log("HIDDEN");
}

#[tauri::command]
pub fn folder(desk: State<Desk>) -> Result<(), String> {
    let p = desk.outputs.lock().unwrap().first().cloned().ok_or("gone")?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    let _ = p;
    Ok(())
}

#[tauri::command]
pub fn drag_out(app: AppHandle, desk: State<Desk>) -> Result<(), String> {
    let f: Vec<PathBuf> = desk.outputs.lock().unwrap().iter().filter(|p| p.exists()).cloned().collect();
    if f.is_empty() {
        return Err("gone".into());
    }
    let a = app.clone();
    app.run_on_main_thread(move || {
        let Some(w) = a.get_webview_window("widget") else { return };
        #[cfg(windows)]
        crate::drag::OWN_DRAG.store(true, SeqCst);
        let icon: &[u8] = if kind(&f) == "image" { include_bytes!("../icons/drag-image.png") } else { include_bytes!("../icons/drag.png") };
        let image = drag::Image::Raw(icon.to_vec());
        let r = drag::start_drag(&w, drag::DragItem::Files(f), image, |h, _| log(format!("OUT {}", matches!(h, drag::DragResult::Dropped))), drag::Options::default());
        if let Err(e) = r {
            log(format!("FAILED drag out {e:?}"));
        }
        #[cfg(windows)]
        crate::drag::OWN_DRAG.store(false, SeqCst);
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn area(app: AppHandle, x: f64, y: f64, w: f64, h: f64, panel: bool, list: bool) {
    LISTING.store(list, SeqCst);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || screen::area(&a, [x, y, w, h], panel));
}

/// The panel never takes focus, except when the user wants to type a size
#[tauri::command]
pub fn typing(app: AppHandle, allowed: bool) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || screen::typing(&a, allowed));
}

#[tauri::command]
pub fn pickfile(app: AppHandle) {
    crate::pick_file(&app);
}

#[tauri::command]
pub fn autostart(app: AppHandle, on: bool) -> bool {
    let l = app.autolaunch();
    let _ = if on { l.enable() } else { l.disable() };
    let v = l.is_enabled().unwrap_or(false);
    let _ = app.state::<crate::Tray>().auto.set_checked(v);
    v
}

/// The interface has loaded. The welcome panel shows unless Windows started the app automatically.
#[tauri::command]
pub fn ready(app: AppHandle) {
    log("READY");
    crate::mark("ready");
    if !std::env::args().any(|a| a == "--quiet") {
        std::thread::spawn(move || crate::welcome(&app));
    }
}

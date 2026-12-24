//! Perintah yang dipanggil antarmuka: membuka PDF dan gambar, mengecilkan, menggabungkan, menyimpan, dan menyeret hasil keluar.
use crate::{catat, layar};
use base64::Engine;
use mesin::{Berkas as Isi, Foto, Galat, Kendali, Mode, Status};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

struct Berkas {
    jalur: PathBuf,
    dok: Isi,
}
struct Tunda {
    jalur: PathBuf,
    ekor: String,
    ekstensi: &'static str,
    data: Vec<u8>,
}

/// Daftar gabungan sedang terbuka: file yang diseret atau dipilih ditambahkan ke sana
pub static MENDAFTAR: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct Meja {
    berkas: Mutex<Vec<Arc<Berkas>>>,
    /// Banyaknya file yang tidak bisa dibuka di antara file lain yang baik
    lewat: AtomicU32,
    /// Hasil yang menunggu persetujuan pengguna sebelum ditulis
    tunda: Mutex<Vec<Tunda>>,
    keluaran: Mutex<Vec<PathBuf>>,
    batal: Mutex<Arc<AtomicBool>>,
    giliran: AtomicU64,
    bekerja: AtomicU32,
}

#[derive(Serialize)]
pub struct Hasil {
    status: &'static str,
    baru: usize,
    lama: usize,
    file: Vec<String>,
    berubah: bool,
    saran: Option<usize>,
    contoh: Option<String>,
    catatan: Option<String>,
    halaman: Option<usize>,
}

pub fn sedang_bekerja(app: &AppHandle) -> bool {
    app.state::<Meja>().bekerja.load(SeqCst) > 0
}

pub fn ringkas(jalur: &[PathBuf]) -> Value {
    let total: u64 = jalur.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    json!({ "jenis": jenis(jalur), "jalur": jalur, "nama": jalur[0].file_stem().unwrap_or_default().to_string_lossy(), "total": total })
}

pub const EKSTENSI: [&str; 5] = ["pdf", "jpg", "jpeg", "png", "webp"];

fn akhiran(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn didukung(p: &Path) -> bool {
    EKSTENSI.contains(&akhiran(p).as_str())
}

fn jenis(jalur: &[PathBuf]) -> &'static str {
    match jalur.iter().filter(|p| akhiran(p) == "pdf").count() {
        0 => "gambar",
        n if n == jalur.len() => "pdf",
        _ => "campur",
    }
}

fn kode(g: Galat) -> String {
    match g {
        Galat::KataSandi => "sandi".into(),
        Galat::Rusak(s) => {
            catat(format!("RUSAK {s}"));
            "rusak".into()
        }
        Galat::Animasi => "animasi".into(),
        Galat::Dibatalkan => "batal".into(),
    }
}

async fn latar<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    // Galat di dalam pustaka tidak boleh menutup aplikasi
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|_| Err("rusak".into()))
}

fn gambar_url(b: Vec<u8>) -> String {
    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
}

impl Meja {
    fn batal_baru(&self) -> Arc<AtomicBool> {
        let mut b = self.batal.lock().unwrap();
        b.store(true, SeqCst);
        *b = Arc::new(AtomicBool::new(false));
        b.clone()
    }
}

#[tauri::command]
pub async fn buka(app: AppHandle, jalur: Vec<PathBuf>, giliran: u64) -> Result<Value, String> {
    let meja = app.state::<Meja>();
    meja.giliran.store(giliran, SeqCst);
    let batal = meja.batal_baru();
    meja.berkas.lock().unwrap().clear();
    let a = app.clone();
    let (berkas, info) = latar(move || {
        let (mut v, mut salah) = (vec![], None);
        for p in jalur {
            if batal.load(SeqCst) {
                return Err("batal".into());
            }
            match std::fs::read(&p).map_err(|_| "rusak".to_string()).and_then(|b| Isi::buka(b).map_err(kode)) {
                Ok(dok) => v.push(Arc::new(Berkas { jalur: p, dok })),
                Err(e) => salah = Some((salah.map_or(0, |(n, _)| n) + 1, e)),
            }
        }
        if v.is_empty() {
            return Err(salah.map_or("rusak".into(), |(_, e)| e));
        }
        a.state::<Meja>().lewat.store(salah.map_or(0, |(n, _)| n), SeqCst);
        let mini = match &v[..] {
            [satu] => match &satu.dok {
                Isi::Gambar(f) => Foto::mini(f, 144).map(gambar_url),
                _ => None,
            },
            _ => None,
        };
        let semua: Vec<_> = v.iter().map(|b| b.jalur.clone()).collect();
        let total: usize = v.iter().map(|b| b.dok.ukuran()).sum();
        let info = json!({ "n": v.len(), "nama": v[0].jalur.file_stem().unwrap_or_default().to_string_lossy(), "total": total,
            "tanda": v.iter().any(|b| b.dok.bertanda_tangan()), "jenis": jenis(&semua), "mini": mini, "siap": true });
        // Perkiraan ukuran menyusul satu per satu, tidak menahan panel
        let w = v.clone();
        std::thread::spawn(move || {
            for (n, m) in [("kecil", Mode::Kecil), ("seimbang", Mode::Seimbang), ("tajam", Mode::Tajam)] {
                let mut t = 0;
                for b in &w {
                    match b.dok.taksir(m, &batal) {
                        Ok(u) => t += u,
                        Err(_) => return,
                    }
                }
                let _ = a.emit("taksir", json!({ "giliran": giliran, "mode": n, "ukuran": t }));
            }
        });
        Ok((v, info))
    })
    .await?;
    if meja.giliran.load(SeqCst) != giliran {
        return Err("batal".into());
    }
    *meja.berkas.lock().unwrap() = berkas;
    Ok(info)
}

struct Bekerja(AppHandle);
impl Drop for Bekerja {
    fn drop(&mut self) {
        self.0.state::<Meja>().bekerja.fetch_sub(1, SeqCst);
    }
}

#[tauri::command]
pub async fn kompres(app: AppHandle, mode: String, kb: f64) -> Result<Hasil, String> {
    let meja = app.state::<Meja>();
    let berkas = meja.berkas.lock().unwrap().clone();
    if berkas.is_empty() {
        return Err("rusak".into());
    }
    let batal = meja.batal_baru();
    meja.bekerja.fetch_add(1, SeqCst);
    let jaga = Bekerja(app.clone());
    let (m, ekor) = match mode.as_str() {
        "kecil" => (Mode::Kecil, "kecil".to_string()),
        "seimbang" => (Mode::Seimbang, "seimbang".into()),
        "tajam" => (Mode::Tajam, "tajam".into()),
        _ => {
            let b = (kb.max(1.0) * 1000.0) as usize;
            (Mode::Batas(b), teks_ukuran(b))
        }
    };
    let a = app.clone();
    let batal2 = batal.clone();
    let (hasil, lama, tertulis) = latar(move || {
        let _jaga = jaga;
        let (n, mut v, mut tulis, mut lama) = (berkas.len() as f32, vec![], vec![], 0);
        let akhir = Mutex::new(-1.0f32);
        for (i, b) in berkas.iter().enumerate() {
            let maju = |p: f32| {
                let p = (i as f32 + p) / n;
                let mut t = akhir.lock().unwrap();
                if p - *t >= 0.01 || p >= 1.0 {
                    *t = p;
                    let _ = a.emit("progres", p);
                }
            };
            let h = b.dok.kompres(m, &Kendali { progres: &maju, batal: &batal2 }).map_err(kode)?;
            lama += b.dok.ukuran();
            catat(format!("JADI {:?} {} {}", h.status, b.dok.ukuran(), h.data.len()));
            v.push(Jadi { jalur: b.jalur.clone(), asal: b.dok.ukuran(), h });
        }
        // Tidak ada yang perlu ditanyakan: langsung simpan
        if v.iter().all(|Jadi { h, .. }| h.status == Status::Selesai && !h.sulit_dibaca || h.status == Status::SudahKecil) {
            for Jadi { jalur: p, h, .. } in v.iter().filter(|j| j.h.status == Status::Selesai) {
                if batal2.load(SeqCst) {
                    return Err("batal".into());
                }
                tulis.push(tulis_salinan(&a, p, &ekor, h.ekstensi, &h.data)?);
            }
        }
        Ok(((v, ekor), lama, tulis))
    })
    .await?;
    let ((v, ekor), n) = (hasil, tertulis.len());
    let baru = v.iter().map(|j| j.h.data.len()).sum();
    let file: Vec<String> = tertulis.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    let tetap = v.iter().filter(|j| j.h.status == Status::SudahKecil).count();
    let mentok = v.iter().any(|j| j.h.status == Status::Mentok);
    let sulit = v.iter().find(|j| j.h.sulit_dibaca);
    let mut r = Hasil { status: "hasil", baru, lama, file, berubah: true, saran: None, contoh: None, catatan: None, halaman: None };
    if n > 0 {
        r.catatan = catatan(&v, meja.lewat.load(SeqCst));
        *meja.keluaran.lock().unwrap() = tertulis;
        return Ok(r);
    }
    if tetap == v.len() {
        r.status = "tetap";
        return Ok(r);
    }
    if mentok {
        r.status = "mentok";
        r.berubah = v.iter().any(|j| j.h.data.len() < j.asal);
    } else if let Some(Jadi { h, .. }) = sulit {
        r.status = "sulit";
        r.saran = v.iter().filter_map(|j| j.h.saran).max();
        r.contoh = h.contoh.as_ref().map(|(b, _)| gambar_url(b.clone()));
    }
    r.catatan = catatan(&v, meja.lewat.load(SeqCst));
    *meja.tunda.lock().unwrap() = v
        .into_iter()
        .filter(|j| j.h.data.len() < j.asal)
        .map(|j| {
            // Batasnya tidak tercapai: namanya memakai ukuran yang sebenarnya
            let ekor = if j.h.status == Status::Mentok { teks_ukuran(j.h.data.len()) } else { ekor.clone() };
            Tunda { jalur: j.jalur, ekor, ekstensi: j.h.ekstensi, data: j.h.data }
        })
        .collect();
    Ok(r)
}

/// Hal yang perlu diketahui pengguna tentang salinannya
fn catatan(v: &[Jadi], lewat: u32) -> Option<String> {
    let mut c = vec![];
    let tetap = v.iter().filter(|j| j.h.status == Status::SudahKecil).count();
    if v.iter().any(|j| j.h.ekstensi == "jpg" && akhiran(&j.jalur) == "png" && j.h.data.len() < j.asal) {
        c.push("Foto PNG disimpan sebagai JPG supaya jauh lebih kecil.".to_string());
    }
    if tetap > 0 {
        c.push(format!("{tetap} file sudah kecil, jadi tidak dibuatkan salinan."));
    }
    if lewat > 0 {
        c.push(format!("{lewat} file dilewati karena tidak bisa dibuka."));
    }
    (!c.is_empty()).then(|| c.join(" "))
}

struct Jadi {
    jalur: PathBuf,
    asal: usize,
    h: mesin::Hasil,
}

fn teks_ukuran(b: usize) -> String {
    let kb = (b as f64 / 1000.0).round();
    if kb < 1000.0 { format!("{kb:.0} KB") } else { format!("{} MB", (kb / 100.0).round() / 10.0).replace('.', ",") }
}

#[tauri::command]
pub async fn simpan(app: AppHandle) -> Result<Hasil, String> {
    let meja = app.state::<Meja>();
    let t = std::mem::take(&mut *meja.tunda.lock().unwrap());
    let ubah = t.iter().any(|t| t.ekstensi == "jpg" && akhiran(&t.jalur) == "png").then(|| "Foto PNG disimpan sebagai JPG supaya jauh lebih kecil.".to_string());
    let lama = meja.berkas.lock().unwrap().iter().map(|b| b.dok.ukuran()).sum();
    let a = app.clone();
    let (tulis, baru) = latar(move || {
        let baru = t.iter().map(|t| t.data.len()).sum::<usize>();
        let r: Result<Vec<_>, String> = t.iter().map(|t| tulis_salinan(&a, &t.jalur, &t.ekor, t.ekstensi, &t.data)).collect();
        Ok((r?, baru))
    })
    .await?;
    let file = tulis.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into()).collect();
    *meja.keluaran.lock().unwrap() = tulis;
    Ok(Hasil { status: "hasil", baru, lama, file, berubah: true, saran: None, contoh: None, catatan: ubah, halaman: None })
}

/// Isi daftar gabungan: jumlah halaman tiap PDF, atau alasan file itu tidak bisa dipakai
#[tauri::command]
pub async fn daftar(app: AppHandle, jalur: Vec<PathBuf>) -> Result<Vec<Value>, String> {
    app.state::<Meja>().batal_baru(); // hentikan perkiraan ukuran yang masih berjalan
    latar(move || {
        Ok(jalur
            .iter()
            .map(|p| {
                let nama = p.file_stem().unwrap_or_default().to_string_lossy();
                match std::fs::read(p).map_err(|_| "rusak".to_string()).and_then(|b| mesin::periksa(&b).map_err(kode)) {
                    Ok((n, tanda)) => json!({ "jalur": p, "nama": nama, "hal": n, "tanda": tanda }),
                    Err(e) => json!({ "jalur": p, "nama": nama, "galat": e }),
                }
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn gabung(app: AppHandle, jalur: Vec<PathBuf>) -> Result<Hasil, String> {
    let meja = app.state::<Meja>();
    let batal = meja.batal_baru();
    meja.bekerja.fetch_add(1, SeqCst);
    let jaga = Bekerja(app.clone());
    let a = app.clone();
    let (p, baru, lama, halaman) = latar(move || {
        let _jaga = jaga;
        let mut bagian = vec![];
        for p in &jalur {
            let data = std::fs::read(p).map_err(|_| "rusak")?;
            bagian.push(mesin::Bagian { nama: p.file_stem().unwrap_or_default().to_string_lossy().into(), data });
        }
        let maju = |p: f32| drop(a.emit("progres", p));
        let data = mesin::gabung(&bagian, &Kendali { progres: &maju, batal: &batal }).map_err(kode)?;
        if batal.load(SeqCst) {
            return Err("batal".into());
        }
        let halaman = mesin::periksa(&data).map_err(kode)?.0;
        let p = tulis_salinan(&a, jalur.first().ok_or("rusak")?, "gabungan", "pdf", &data)?;
        Ok((p, data.len(), bagian.iter().map(|b| b.data.len()).sum(), halaman))
    })
    .await?;
    let file = vec![p.file_name().unwrap_or_default().to_string_lossy().into()];
    *meja.keluaran.lock().unwrap() = vec![p];
    Ok(Hasil { status: "hasil", baru, lama, file, berubah: true, saran: None, contoh: None, catatan: None, halaman: Some(halaman) })
}

/// Tulis di samping file asli, atau di Download kalau foldernya tidak bisa ditulisi. Tidak pernah menimpa file.
fn tulis_salinan(app: &AppHandle, asli: &Path, ekor: &str, ekstensi: &str, data: &[u8]) -> Result<PathBuf, String> {
    let lama = akhiran(asli);
    let ekstensi = if lama == "jpeg" && ekstensi == "jpg" { "jpeg" } else { ekstensi };
    let nama = asli.file_stem().unwrap_or_default().to_string_lossy();
    let folder = [asli.parent().map(Path::to_path_buf), app.path().download_dir().ok()];
    for f in folder.into_iter().flatten() {
        for i in 1..1000 {
            let p = f.join(if i == 1 { format!("{nama} {ekor}.{ekstensi}") } else { format!("{nama} {ekor} ({i}).{ekstensi}") });
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(mut b) => {
                    if std::io::Write::write_all(&mut b, data).is_ok() {
                        catat(format!("TERSIMPAN {}", p.display()));
                        return Ok(p);
                    }
                    drop(b);
                    let _ = std::fs::remove_file(&p); // sisa setengah jadi buatan kita sendiri, misalnya disk penuh
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => break,
            }
        }
    }
    Err("simpan".into())
}

#[tauri::command]
pub fn batal(meja: State<Meja>) {
    meja.batal.lock().unwrap().store(true, SeqCst);
}

#[tauri::command]
pub fn sembunyi(app: AppHandle, meja: State<Meja>) {
    MENDAFTAR.store(false, SeqCst);
    layar::sembunyikan(&app);
    meja.batal.lock().unwrap().store(true, SeqCst);
    // Lepaskan isi PDF dari memori
    meja.giliran.store(0, SeqCst);
    meja.berkas.lock().unwrap().clear();
    meja.tunda.lock().unwrap().clear();
    catat("SEMBUNYI");
}

#[tauri::command]
pub fn folder(meja: State<Meja>) -> Result<(), String> {
    let p = meja.keluaran.lock().unwrap().first().cloned().ok_or("Belum ada hasil")?;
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
pub fn seret_keluar(app: AppHandle, meja: State<Meja>) -> Result<(), String> {
    let f: Vec<PathBuf> = meja.keluaran.lock().unwrap().iter().filter(|p| p.exists()).cloned().collect();
    if f.is_empty() {
        return Err("File hasilnya sudah dipindah atau dihapus.".into());
    }
    let a = app.clone();
    app.run_on_main_thread(move || {
        let Some(w) = a.get_webview_window("widget") else { return };
        #[cfg(windows)]
        crate::seret::SENDIRI.store(true, SeqCst);
        let ikon: &[u8] = if jenis(&f) == "gambar" { include_bytes!("../icons/seret-gambar.png") } else { include_bytes!("../icons/seret.png") };
        let gambar = drag::Image::Raw(ikon.to_vec());
        let r = drag::start_drag(&w, drag::DragItem::Files(f), gambar, |h, _| catat(format!("KELUAR {}", matches!(h, drag::DragResult::Dropped))), drag::Options::default());
        if let Err(e) = r {
            catat(format!("GAGAL seret keluar {e:?}"));
        }
        #[cfg(windows)]
        crate::seret::SENDIRI.store(false, SeqCst);
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn area(app: AppHandle, x: f64, y: f64, w: f64, h: f64, panel: bool, daftar: bool) {
    MENDAFTAR.store(daftar, SeqCst);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || layar::area(&a, [x, y, w, h], panel));
}

/// Panel tidak pernah merebut fokus, kecuali saat pengguna mau mengetik ukuran
#[tauri::command]
pub fn ketik(app: AppHandle, boleh: bool) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || layar::ketik(&a, boleh));
}

#[tauri::command]
pub fn pilihfile(app: AppHandle) {
    crate::pilih_file(&app);
}

#[tauri::command]
pub fn otomatis(app: AppHandle, nyala: bool) -> bool {
    let l = app.autolaunch();
    let _ = if nyala { l.enable() } else { l.disable() };
    let v = l.is_enabled().unwrap_or(false);
    let _ = app.state::<tauri::menu::CheckMenuItem<tauri::Wry>>().set_checked(v);
    v
}

/// Antarmuka selesai dimuat. Sambutan muncul kecuali aplikasi dinyalakan otomatis oleh Windows.
#[tauri::command]
pub fn siap(app: AppHandle) {
    catat("SIAP");
    if !std::env::args().any(|a| a == "--diam") {
        std::thread::spawn(move || crate::sambut(&app));
    }
}

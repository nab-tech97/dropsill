//! Kompres PDF dan gambar di komputer sendiri. Di PDF hanya gambarnya yang dikecilkan, teks dan garis tidak disentuh.
mod foto;
mod gabung;
mod gambar;
mod isi;

pub use foto::{Format, Foto};
pub use gabung::{gabung, periksa, Bagian};
use gambar::{mekarkan, padatkan, Sumber};
use qpdf::{ObjectStreamMode, QPdf, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfObjectType as Jenis, QPdfStream, StreamDecodeLevel};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Di bawah kepadatan ini teks hasil scan mulai sulit dibaca (hasil uji OCR).
pub const DPI_TERBACA: u32 = 100;
const DPI_AMAN: u32 = 110;
const BANYAK_TINGKAT: usize = 64;

/// Tangga kualitas untuk batas ukuran: dari (300 dpi, mutu 85) ke (50 dpi, mutu 20).
fn tangga(i: usize) -> Setelan {
    let f = i as f64 / (BANYAK_TINGKAT - 1) as f64;
    Setelan { dpi: (300.0 * (50.0f64 / 300.0).powf(f)).round() as u32, mutu: (85.0 - 65.0 * f).round() as u8 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Setelan {
    pub dpi: u32,
    pub mutu: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Kecil,
    Seimbang,
    Tajam,
    /// Batas ukuran dalam byte
    Batas(usize),
}

impl Mode {
    fn setelan(self) -> Option<Setelan> {
        match self {
            Mode::Kecil => Some(Setelan { dpi: 110, mutu: 42 }),
            Mode::Seimbang => Some(Setelan { dpi: 150, mutu: 64 }),
            Mode::Tajam => Some(Setelan { dpi: 220, mutu: 82 }),
            Mode::Batas(_) => None,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Galat {
    KataSandi,
    Rusak(String),
    /// Gambar bergerak belum didukung
    Animasi,
    Dibatalkan,
}

pub struct Kendali<'a> {
    /// Dipanggil dengan angka 0 sampai 1 yang selalu naik
    pub progres: &'a (dyn Fn(f32) + Sync),
    pub batal: &'a AtomicBool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    /// Selesai sesuai permintaan
    Selesai,
    /// Tidak bisa lebih kecil lagi, jadi isinya sama dengan aslinya
    SudahKecil,
    /// Batas ukuran tidak bisa tercapai; hasilnya ukuran terkecil yang masih jelas dibaca
    Mentok,
}

pub struct Hasil {
    pub data: Vec<u8>,
    pub status: Status,
    pub setelan: Option<Setelan>,
    /// Ada halaman scan yang teksnya akan sulit dibaca
    pub sulit_dibaca: bool,
    /// Batas ukuran terdekat (byte) yang teksnya masih jelas
    pub saran: Option<usize>,
    /// JPEG potongan hasil pada halaman scan, dan kepadatannya
    pub contoh: Option<(Vec<u8>, u32)>,
    /// Akhiran nama file yang cocok dengan isinya
    pub ekstensi: &'static str,
}

/// Satu file yang dibuka, apa pun jenisnya
pub enum Berkas {
    Pdf(Dokumen),
    Gambar(Foto),
}

impl Berkas {
    pub fn buka(b: Vec<u8>) -> Result<Berkas, Galat> {
        match Format::kenali(&b) {
            Some(_) => Foto::buka(b).map(Berkas::Gambar),
            None => Dokumen::buka(b).map(Berkas::Pdf),
        }
    }
    pub fn ukuran(&self) -> usize {
        match self {
            Berkas::Pdf(d) => d.ukuran(),
            Berkas::Gambar(f) => f.ukuran(),
        }
    }
    pub fn bertanda_tangan(&self) -> bool {
        matches!(self, Berkas::Pdf(d) if d.bertanda_tangan)
    }
    pub fn taksir(&self, m: Mode, batal: &AtomicBool) -> Result<usize, Galat> {
        match self {
            Berkas::Pdf(d) => d.taksir(m, batal),
            Berkas::Gambar(f) => f.taksir(m, batal),
        }
    }
    pub fn kompres(&self, m: Mode, k: &Kendali) -> Result<Hasil, Galat> {
        match self {
            Berkas::Pdf(d) => d.kompres(m, k),
            Berkas::Gambar(f) => f.kompres(m, k),
        }
    }
}

struct Gambar {
    id: (u32, u32),
    sumber: Sumber,
    w: u32,
    /// Ukuran tampil terbesar dalam inci
    inci: (f64, f64),
    lama: usize,
    ke_rgb: bool,
    /// Ruang warna dasar palet
    warna_palet: bool,
}

struct Baru {
    data: Vec<u8>,
    w: u32,
    h: u32,
    rgb: bool,
}

/// PDF yang sudah dibuka dan dipelajari. Bisa dipakai berkali-kali dan dari banyak utas.
pub struct Dokumen {
    asli: Vec<u8>,
    gambar: Vec<Gambar>,
    /// Stream yang bisa dipadatkan tanpa mengubah isinya
    padat: Vec<((u32, u32), Vec<u8>)>,
    /// Ukuran setelah pemadatan tanpa rugi
    dasar: usize,
    pub halaman: u32,
    pub bertanda_tangan: bool,
    /// Gambar halaman scan: indeks di `gambar`
    scan: Vec<usize>,
}

fn rusak(e: qpdf::QPdfError) -> Galat {
    if e.error_code() == qpdf::QPdfErrorCode::InvalidPassword {
        Galat::KataSandi
    } else {
        Galat::Rusak(e.to_string())
    }
}

/// Angka ratusan digit membuat sebagian pembaca PDF gagal membaca seluruh kelompok objek yang memuatnya
fn cara_simpan(b: &[u8]) -> ObjectStreamMode {
    match b.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()).any(|c| c.len() > 250 && c[0].is_ascii_digit()) {
        true => ObjectStreamMode::Disable,
        false => ObjectStreamMode::Generate,
    }
}
fn kamus(o: Option<QPdfObject>) -> Option<QPdfDictionary> {
    o.filter(|o| o.get_type() == Jenis::Dictionary).map(Into::into)
}
fn angka(d: &QPdfDictionary, k: &str) -> Option<f64> {
    let o = d.get(k)?;
    matches!(o.get_type(), Jenis::Integer | Jenis::Real).then(|| qpdf::QPdfScalar::from(o).as_f64())
}
fn nama(d: &QPdfDictionary, k: &str) -> Option<String> {
    d.get(k).filter(|o| o.get_type() == Jenis::Name).map(|o| o.as_name())
}
fn larik(o: Option<QPdfObject>) -> Option<Vec<QPdfObject>> {
    let a: qpdf::QPdfArray = o.filter(|o| o.get_type() == Jenis::Array)?.into();
    Some((0..a.len()).filter_map(|i| a.get(i)).collect())
}
fn angka_larik(o: Option<QPdfObject>) -> Vec<f64> {
    larik(o).unwrap_or_default().into_iter().filter(|o| matches!(o.get_type(), Jenis::Integer | Jenis::Real)).map(|o| qpdf::QPdfScalar::from(o).as_f64()).collect()
}
fn bertanda(pdf: &QPdf) -> bool {
    pdf.get_root().and_then(|r| kamus(r.get("/AcroForm"))).and_then(|f| angka(&f, "/SigFlags")).is_some_and(|v| v as i64 & 1 == 1)
}
fn saringan(d: &QPdfDictionary) -> Vec<String> {
    nama(d, "/Filter").map(|n| vec![n]).unwrap_or_else(|| larik(d.get("/Filter")).unwrap_or_default().iter().map(|o| o.as_name()).collect())
}
/// Nilai yang bisa diwarisi dari induk halaman
fn warisan(hal: &QPdfDictionary, k: &str) -> Option<QPdfObject> {
    let mut kini: Option<QPdfDictionary> = None;
    for _ in 0..50 {
        let d = kini.as_ref().unwrap_or(hal);
        if let Some(o) = d.get(k) {
            return Some(o);
        }
        kini = Some(kamus(d.get("/Parent"))?);
    }
    None
}

enum Warna {
    Kanal(u8),
    Cmyk,
    Palet(Vec<u8>, u8),
}

/// Jenis ruang warna. None berarti gambarnya dibiarkan apa adanya.
fn ruang_warna(o: Option<QPdfObject>, dalam: u8) -> Option<Warna> {
    let o = o?;
    let icc = |a: &[QPdfObject]| -> Option<Warna> {
        let s: QPdfStream = a.get(1).filter(|o| o.get_type() == Jenis::Stream)?.clone().into();
        match angka(&s.get_dictionary(), "/N")? as u8 {
            4 => Some(Warna::Cmyk),
            n @ (1 | 3) => Some(Warna::Kanal(n)),
            _ => None,
        }
    };
    if o.get_type() == Jenis::Name {
        return match o.as_name().as_str() {
            "/DeviceGray" | "/G" | "/CalGray" => Some(Warna::Kanal(1)),
            "/DeviceRGB" | "/RGB" | "/CalRGB" => Some(Warna::Kanal(3)),
            "/DeviceCMYK" | "/CMYK" => Some(Warna::Cmyk),
            _ => None,
        };
    }
    let a = larik(Some(o))?;
    match a.first()?.as_name().as_str() {
        "/ICCBased" => icc(&a),
        "/CalRGB" => Some(Warna::Kanal(3)),
        "/CalGray" | "/Separation" => Some(Warna::Kanal(1)),
        "/Indexed" | "/I" if dalam == 0 => {
            let Some(Warna::Kanal(n)) = ruang_warna(a.get(1).cloned(), 1) else { return None };
            let t = a.get(3)?;
            let b = if t.get_type() == Jenis::Stream {
                QPdfStream::from(t.clone()).get_data(StreamDecodeLevel::Generalized).ok()?.to_vec()
            } else {
                t.as_binary_string()
            };
            Some(Warna::Palet(b, n))
        }
        _ => None,
    }
}

impl Dokumen {
    pub fn buka(asli: Vec<u8>) -> Result<Dokumen, Galat> {
        let pdf = QPdf::read_from_memory(&asli).map_err(rusak)?;
        let halaman = pdf.get_pages().map_err(rusak)?;
        let mut temu = Temu::default();
        for h in &halaman {
            let mut hasil_hal = Halaman::default();
            let kotak = angka_larik(warisan(h, "/MediaBox"));
            if let Ok(b) = h.get_page_content_data() {
                telusur(&mut temu, &mut hasil_hal, &b, kamus(warisan(h, "/Resources")), [1., 0., 0., 1.], 0);
            }
            if kotak.len() == 4 && !hasil_hal.teks {
                let luas = ((kotak[2] - kotak[0]) * (kotak[3] - kotak[1])).abs() / 5184.0;
                temu.scan.extend(hasil_hal.gambar.iter().filter(|(_, l)| *l > luas * 0.5).map(|(id, _)| *id));
            }
        }
        let mut gambar: Vec<Gambar> = vec![];
        for id in &temu.urut {
            let (o, w, h) = &temu.gambar[id];
            if let Some(g) = pelajari(*id, o, (*w, *h)) {
                gambar.push(g);
            }
        }
        let mut scan: Vec<usize> = temu.scan.iter().filter_map(|id| gambar.iter().position(|g| g.id == *id)).collect();
        scan.sort_unstable();
        scan.dedup();

        // Padatkan ulang stream biasa tanpa mengubah isinya
        let jumlah = pdf.get_trailer().and_then(|t| angka(&t, "/Size")).unwrap_or(0.0).min(3_000_000.0) as u32;
        let mut mentah = vec![];
        for i in 1..jumlah {
            let Some(o) = pdf.get_object_by_id(i, 0).filter(|o| o.get_type() == Jenis::Stream) else { continue };
            if gambar.iter().any(|g| g.id == (i, 0)) {
                continue; // akan ditulis ulang sebagai JPEG
            }
            let s: QPdfStream = o.into();
            let d = s.get_dictionary();
            if saringan(&d) == ["/FlateDecode"] && !matches!(nama(&d, "/Type").as_deref(), Some("/XRef" | "/ObjStm")) {
                if let Ok(b) = s.get_data(StreamDecodeLevel::None) {
                    mentah.push(((i, 0), b.to_vec()));
                }
            }
        }
        let padat: Vec<_> = mentah
            .into_par_iter()
            .filter_map(|(id, b)| {
                let isi = mekarkan(&b, 400 << 20)?;
                let p = padatkan(&isi, if isi.len() > 2 << 20 { 9 } else { 12 });
                (p.len() < b.len()).then_some((id, p))
            })
            .collect();
        let bertanda_tangan = bertanda(&pdf);
        let mut dok = Dokumen { asli, gambar, padat, dasar: 0, halaman: halaman.len() as u32, bertanda_tangan, scan };
        dok.dasar = dok.tulis(&[])?.len();
        Ok(dok)
    }

    pub fn ukuran(&self) -> usize {
        self.asli.len()
    }

    /// Dokumen berisi halaman scan, yaitu gambar besar tanpa teks yang bisa dipilih
    pub fn ada_scan(&self) -> bool {
        !self.scan.is_empty()
    }

    fn tulis(&self, baru: &[Option<Baru>]) -> Result<Vec<u8>, Galat> {
        // Selalu dari berkas asli supaya nomor objeknya tetap sama
        let pdf = QPdf::read_from_memory(&self.asli).map_err(rusak)?;
        for (id, b) in &self.padat {
            if let Some(o) = pdf.get_object_by_id(id.0, id.1) {
                let s: QPdfStream = o.into();
                let d = s.get_dictionary();
                let p = d.get("/DecodeParms").unwrap_or_else(|| pdf.new_null());
                s.replace_data(b, pdf.new_name("/FlateDecode"), p);
            }
        }
        for (g, b) in self.gambar.iter().zip(baru) {
            let (Some(b), Some(o)) = (b, pdf.get_object_by_id(g.id.0, g.id.1)) else { continue };
            let s: QPdfStream = o.into();
            s.replace_data(&b.data, pdf.new_name("/DCTDecode"), pdf.new_null());
            let d = s.get_dictionary();
            for k in ["/DecodeParms", "/DL"] {
                d.remove(k);
            }
            d.set("/Width", pdf.new_integer(b.w as i64));
            d.set("/Height", pdf.new_integer(b.h as i64));
            d.set("/BitsPerComponent", pdf.new_integer(8));
            if g.ke_rgb {
                d.remove("/Decode");
                d.set("/ColorSpace", pdf.new_name("/DeviceRGB"));
            } else if g.warna_palet {
                if let Some(w) = larik(d.get("/ColorSpace")).and_then(|a| a.get(1).cloned()) {
                    d.set("/ColorSpace", w);
                }
            } else if matches!(g.sumber, Sumber::Jpeg2000(_)) && d.get("/ColorSpace").is_none() {
                d.set("/ColorSpace", pdf.new_name(if b.rgb { "/DeviceRGB" } else { "/DeviceGray" }));
            }
        }
        // Gambar mini dan data pribadi aplikasi pembuat tidak pernah tampil
        for h in pdf.get_pages().map_err(rusak)? {
            h.remove("/Thumb");
            h.remove("/PieceInfo");
        }
        pdf.writer().compress_streams(true).object_stream_mode(cara_simpan(&self.asli)).write_to_memory().map_err(rusak)
    }

    fn ubah(&self, i: usize, s: Setelan) -> Option<Baru> {
        let g = &self.gambar[i];
        let p = g.sumber.buka()?;
        let k = (g.inci.0 * s.dpi as f64 / p.w as f64).max(g.inci.1 * s.dpi as f64 / p.h as f64);
        let p = if k < 1.0 { p.kecilkan(k)? } else { p };
        let data = p.jpeg(s.mutu)?;
        // Selisih kecil tidak sepadan dengan turunnya mutu
        (data.len() * 100 < g.lama * 97).then_some(Baru { w: p.w, h: p.h, rgb: p.kanal == 3, data })
    }

    /// Ubah gambar yang dipilih. Indeks di luar pilihan berisi None.
    fn ubah_semua(&self, pilih: &[usize], s: Setelan, k: &Kendali, rentang: (f32, f32)) -> Result<Vec<Option<Baru>>, Galat> {
        let selesai = AtomicUsize::new(0);
        let hasil: HashMap<usize, Baru> = pilih
            .par_iter()
            .filter_map(|&i| {
                if k.batal.load(Relaxed) {
                    return None;
                }
                let b = self.ubah(i, s);
                let n = selesai.fetch_add(1, Relaxed) + 1;
                (k.progres)(rentang.0 + (rentang.1 - rentang.0) * n as f32 / pilih.len() as f32);
                b.map(|b| (i, b))
            })
            .collect();
        if k.batal.load(Relaxed) {
            return Err(Galat::Dibatalkan);
        }
        let mut hasil = hasil;
        Ok((0..self.gambar.len()).map(|i| hasil.remove(&i)).collect())
    }

    /// Beberapa gambar terbesar ditambah sebaran merata, untuk perkiraan cepat
    fn cuplikan(&self, n: usize) -> Vec<usize> {
        let mut u: Vec<usize> = (0..self.gambar.len()).collect();
        if u.len() <= n {
            return u;
        }
        u.sort_by_key(|&i| std::cmp::Reverse(self.gambar[i].lama));
        let mut p: Vec<usize> = u[..n / 3].to_vec();
        let sisa = &u[n / 3..];
        let m = n - p.len();
        p.extend((0..m).map(|j| sisa[j * sisa.len() / m]));
        p
    }

    /// Taksiran ukuran dari sebagian gambar: byte lama dan byte baru pada cuplikan, diratakan ke sisanya
    fn taksir_dari(&self, pilih: &[usize], baru: &[Option<Baru>]) -> usize {
        let total: usize = self.gambar.iter().map(|g| g.lama).sum();
        let (mut a, mut b) = (0usize, 0usize);
        for &i in pilih {
            a += self.gambar[i].lama;
            b += baru[i].as_ref().map_or(self.gambar[i].lama, |x| x.data.len());
        }
        if a == 0 {
            return self.dasar;
        }
        let nisbah = b as f64 / a as f64;
        self.dasar.saturating_sub(total) + (total as f64 * nisbah) as usize
    }

    /// Perkiraan cepat ukuran hasil untuk satu tingkat.
    pub fn taksir(&self, mode: Mode, batal: &AtomicBool) -> Result<usize, Galat> {
        let Some(s) = mode.setelan() else { return Ok(self.dasar) };
        let p = self.cuplikan(6);
        let b = self.ubah_semua(&p, s, &Kendali { progres: &|_| {}, batal }, (0., 1.))?;
        Ok(self.taksir_dari(&p, &b).min(self.asli.len()))
    }

    pub fn kompres(&self, mode: Mode, k: &Kendali) -> Result<Hasil, Galat> {
        let semua: Vec<usize> = (0..self.gambar.len()).collect();
        let h = match mode {
            Mode::Batas(b) => self.ke_batas(b, &semua, k)?,
            _ => {
                let s = mode.setelan().unwrap();
                let baru = self.ubah_semua(&semua, s, k, (0.02, 0.92))?;
                let berubah = baru.iter().any(Option::is_some);
                let data = self.tulis(&baru)?;
                // Hemat kurang dari 3%: salinannya tidak ada gunanya
                let sia = data.len() * 100 > self.asli.len() * 97;
                self.jadi(if sia { self.asli.clone() } else { data }, Status::Selesai, berubah.then_some(s))
            }
        };
        (k.progres)(1.0);
        Ok(h)
    }

    fn jadi(&self, data: Vec<u8>, status: Status, setelan: Option<Setelan>) -> Hasil {
        // Jangan pernah mengembalikan file yang lebih besar
        if data.len() >= self.asli.len() {
            let status = if status == Status::Mentok { status } else { Status::SudahKecil };
            return Hasil { data: self.asli.clone(), status, setelan: None, sulit_dibaca: false, saran: None, contoh: None, ekstensi: "pdf" };
        }
        Hasil { data, status, setelan, sulit_dibaca: false, saran: None, contoh: None, ekstensi: "pdf" }
    }

    fn ke_batas(&self, batas: usize, semua: &[usize], k: &Kendali) -> Result<Hasil, Galat> {
        if self.asli.len() <= batas {
            return Ok(self.jadi(self.asli.clone(), Status::SudahKecil, None));
        }
        if self.dasar <= batas || self.gambar.is_empty() {
            let st = if self.dasar <= batas { Status::Selesai } else { Status::Mentok };
            return Ok(self.jadi(self.tulis(&[])?, st, None));
        }
        // 1. Cari tingkat dengan cuplikan
        let p = self.cuplikan(12);
        let lengkap = p.len() == semua.len();
        let mut simpanan: HashMap<usize, Vec<Option<Baru>>> = HashMap::new();
        let (mut lo, mut hi, mut n) = (0, BANYAK_TINGKAT - 1, 0);
        while lo < hi {
            let m = (lo + hi) / 2;
            let b = self.ubah_semua(&p, tangga(m), k, (0.02 + 0.08 * n as f32, 0.02 + 0.08 * (n + 1) as f32))?;
            n += 1;
            if self.taksir_dari(&p, &b) <= batas {
                hi = m;
            } else {
                lo = m + 1;
            }
            if lengkap {
                simpanan.insert(m, b);
            }
        }
        // 2. Buat hasil penuh, lalu geser setingkat demi setingkat kalau taksirannya meleset
        let mut di = 0.5f32;
        let mut buat = |t: usize| -> Result<Vec<u8>, Galat> {
            let sampai = di + (0.97 - di) * 0.6;
            let b = match simpanan.remove(&t) {
                Some(b) => b,
                None => self.ubah_semua(semua, tangga(t), k, (di, sampai))?,
            };
            di = sampai;
            (k.progres)(di);
            self.tulis(&b)
        };
        let mut t = lo;
        let mut hasil = buat(t)?;
        if hasil.len() > batas {
            while hasil.len() > batas && t < BANYAK_TINGKAT - 1 {
                // Loncat lebih jauh kalau lewatnya banyak
                let lewat = hasil.len() as f64 / batas as f64;
                t = (t + ((lewat.ln() * 14.0) as usize).max(1)).min(BANYAK_TINGKAT - 1);
                hasil = buat(t)?;
            }
        } else {
            while t > 0 && hasil.len() * 100 < batas * 97 {
                let coba = buat(t - 1)?;
                if coba.len() > batas {
                    break;
                }
                (t, hasil) = (t - 1, coba);
            }
        }
        if hasil.len() > batas {
            // Tidak akan pernah muat. Tawarkan ukuran terkecil yang masih jelas, bukan yang paling hancur.
            let s = Mode::Kecil.setelan().unwrap();
            let b = self.ubah_semua(semua, s, k, (0.97, 0.99))?;
            return Ok(self.jadi(self.tulis(&b)?, Status::Mentok, Some(s)));
        }
        let mut h = self.jadi(hasil, Status::Selesai, Some(tangga(t)));
        if h.setelan.is_some_and(|s| s.dpi < DPI_TERBACA) {
            self.periksa_teks(&mut h, tangga(t), &p, k)?;
        }
        Ok(h)
    }

    /// Kalau halaman scan terlalu kasar, siapkan contoh dan saran batas ukuran yang masih jelas
    fn periksa_teks(&self, h: &mut Hasil, s: Setelan, p: &[usize], k: &Kendali) -> Result<(), Galat> {
        // Kepadatan nyata, karena sumbernya sendiri bisa sudah kasar sejak awal
        let turun = |&&i: &&usize| {
            let g = &self.gambar[i];
            g.w as f64 / g.inci.0 > s.dpi as f64 * 1.05
        };
        let Some(&i) = self.scan.iter().find(turun) else { return Ok(()) };
        let Some(b) = self.ubah(i, s) else { return Ok(()) };
        h.sulit_dibaca = true;
        if let Some(q) = Sumber::Jpeg(b.data).buka() {
            let c = q.potong_ramai((s.dpi as f64 * 3.1) as u32, s.dpi);
            h.contoh = c.jpeg(95).map(|j| (j, s.dpi));
        }
        let aman = (0..BANYAK_TINGKAT).rev().find(|&t| tangga(t).dpi >= DPI_AMAN).unwrap_or(0);
        let b = self.ubah_semua(p, tangga(aman), &Kendali { progres: &|_| {}, batal: k.batal }, (0., 1.))?;
        let perlu = self.taksir_dari(p, &b) as f64 * 1.03;
        // Bulatkan ke angka yang enak dibaca
        let satuan = if perlu < 1e6 { 1e5 } else { 5e5 };
        let saran = ((perlu / satuan).ceil() * satuan) as usize;
        h.saran = (saran < self.asli.len()).then_some(saran);
        Ok(())
    }
}

#[derive(Default)]
struct Temu {
    urut: Vec<(u32, u32)>,
    gambar: HashMap<(u32, u32), (QPdfObject, f64, f64)>,
    scan: Vec<(u32, u32)>,
}
#[derive(Default)]
struct Halaman {
    teks: bool,
    gambar: Vec<((u32, u32), f64)>,
}

fn catat(t: &mut Temu, o: QPdfObject, w: f64, h: f64) {
    let id = (o.get_id(), o.get_generation());
    if id.0 == 0 {
        return;
    }
    let e = t.gambar.entry(id).or_insert_with(|| {
        t.urut.push(id);
        (o, 0., 0.)
    });
    (e.1, e.2) = (e.1.max(w), e.2.max(h));
}

fn telusur(t: &mut Temu, hal: &mut Halaman, b: &[u8], res: Option<QPdfDictionary>, awal: isi::Matriks, dalam: u8) {
    let i = isi::baca(b, awal);
    hal.teks |= i.teks_terlihat;
    let Some(x) = res.as_ref().and_then(|r| kamus(r.get("/XObject"))) else { return };
    for p in i.pakai {
        let Some(o) = x.get(&p.nama).filter(|o| o.get_type() == Jenis::Stream) else { continue };
        let s: QPdfStream = o.clone().into();
        let d = s.get_dictionary();
        match nama(&d, "/Subtype").as_deref() {
            Some("/Image") => {
                let m = p.matriks;
                let (w, h) = (m[0].hypot(m[1]) / 72., m[2].hypot(m[3]) / 72.);
                hal.gambar.push(((o.get_id(), o.get_generation()), w * h));
                if let Some(sm) = d.get("/SMask").filter(|o| o.get_type() == Jenis::Stream) {
                    if QPdfStream::from(sm.clone()).get_dictionary().get("/Matte").is_none() {
                        catat(t, sm, w, h);
                        catat(t, o, w, h);
                    }
                } else {
                    catat(t, o, w, h);
                }
            }
            Some("/Form") if dalam < 8 => {
                let m = angka_larik(d.get("/Matrix"));
                let m = if m.len() == 6 { [m[0], m[1], m[2], m[3]] } else { [1., 0., 0., 1.] };
                if let Ok(b) = s.get_data(StreamDecodeLevel::Generalized) {
                    let r = kamus(d.get("/Resources")).or_else(|| res.as_ref().and_then(|r| kamus(Some(r.as_object().clone()))));
                    telusur(t, hal, &b, r, isi::kali(m, p.matriks), dalam + 1);
                }
            }
            _ => {}
        }
    }
}

/// Apakah gambar ini aman diubah, dan bagaimana membukanya
fn pelajari(id: (u32, u32), o: &QPdfObject, inci: (f64, f64)) -> Option<Gambar> {
    let s: QPdfStream = o.clone().into();
    let d = s.get_dictionary();
    let (w, h) = (angka(&d, "/Width")? as u32, angka(&d, "/Height")? as u32);
    let layak = inci.0 > 0.01 && inci.1 > 0.01 && w > 0 && h > 0 && (w as u64 * h as u64) < 250_000_000;
    let topeng = d.get("/ImageMask").is_some_and(|o| o.as_bool()) || d.get("/Mask").is_some_and(|o| o.get_type() == Jenis::Array);
    if !layak || topeng {
        return None;
    }
    let f = saringan(&d);
    let mentah = s.get_data(StreamDecodeLevel::None).ok()?;
    let lama = mentah.len();
    if lama < 2048 {
        return None;
    }
    let buat = |sumber, ke_rgb, warna_palet| Some(Gambar { id, sumber, w, inci, lama, ke_rgb, warna_palet });
    if f == ["/JPXDecode"] {
        let ok = d.get("/ColorSpace").is_none() || matches!(ruang_warna(d.get("/ColorSpace"), 0), Some(Warna::Kanal(_)));
        return if ok && d.get("/SMaskInData").is_none() { buat(Sumber::Jpeg2000(mentah.to_vec()), false, false) } else { None };
    }
    let warna = ruang_warna(d.get("/ColorSpace"), 0)?;
    if let (true, Warna::Kanal(_)) = (f == ["/DCTDecode"], &warna) {
        return buat(Sumber::Jpeg(mentah.to_vec()), false, false);
    }
    if f.iter().any(|n| matches!(n.as_str(), "/CCITTFaxDecode" | "/JBIG2Decode" | "/JPXDecode" | "/Crypt")) {
        return None;
    }
    let bit = angka(&d, "/BitsPerComponent").unwrap_or(8.) as u8;
    if !matches!(bit, 1 | 2 | 4 | 8) {
        return None;
    }
    let balik = angka_larik(d.get("/Decode")).first() == Some(&1.0);
    let (kanal, palet, cmyk) = match warna {
        Warna::Kanal(n) => (n, None, false),
        Warna::Cmyk => (4, None, true),
        Warna::Palet(p, n) => {
            if d.get("/Decode").is_some() {
                return None;
            }
            (1, Some((p, n)), false)
        }
    };
    let b = s.get_data(StreamDecodeLevel::All).ok()?;
    let ada_palet = palet.is_some();
    if b.len() < (w as usize * kanal as usize * bit as usize).div_ceil(8) * h as usize {
        return None;
    }
    buat(Sumber::Mentah { padat: padatkan(&b, 1), w, h, bit, kanal, palet, cmyk_balik: balik }, cmyk, ada_palet)
}

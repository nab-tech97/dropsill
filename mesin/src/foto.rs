//! Kompres gambar JPG, PNG, dan WebP. Data lokasi dan kamera tidak ikut ke salinan; arah foto dan profil warna dijaga.
use crate::gambar::Piksel;
use crate::{Galat, Hasil, Kendali, Mode, Setelan, Status};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// Sisi terpanjang di bawah ini membuat tulisan dan wajah di foto mulai buram
const SISI_JELAS: u32 = 900;
const SISI_TERKECIL: f64 = 400.0;
const TANGGA: usize = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Jpg,
    Png,
    Webp,
}

impl Format {
    pub fn ekstensi(self) -> &'static str {
        match self {
            Format::Jpg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
        }
    }
    pub fn kenali(b: &[u8]) -> Option<Format> {
        match b {
            [0xFF, 0xD8, 0xFF, ..] => Some(Format::Jpg),
            [0x89, b'P', b'N', b'G', ..] => Some(Format::Png),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(Format::Webp),
            _ => None,
        }
    }
}

pub struct Foto {
    asli: Vec<u8>,
    pub format: Format,
    /// Format salinannya. PNG berisi foto disimpan sebagai JPG.
    pub hasil: Format,
    px: Piksel,
    icc: Option<Vec<u8>>,
    /// Hasil tiap tingkat dari saat menaksir, supaya tidak dikerjakan dua kali
    simpanan: Mutex<[Option<Vec<u8>>; 3]>,
}

/// Satu cara menyimpan gambar
#[derive(Clone, Copy, Debug)]
struct Cara {
    sisi: u32,
    mutu: u8,
    /// Untuk PNG: jumlah warna, 0 berarti semua warna dipertahankan
    warna: usize,
}

impl Foto {
    pub fn buka(asli: Vec<u8>) -> Result<Foto, Galat> {
        let rusak = |s: &str| Galat::Rusak(s.into());
        let format = Format::kenali(&asli).ok_or(rusak("format gambar tidak dikenal"))?;
        let (px, icc, exif) = match format {
            Format::Jpg => buka_jpg(&asli),
            Format::Png => buka_png(&asli),
            Format::Webp => buka_webp(&asli),
        }?;
        let px = tanpa_alfa_kosong(px);
        let px = putar(px, exif.as_deref().and_then(arah).unwrap_or(1));
        let hasil = if format == Format::Png && seperti_foto(&px) { Format::Jpg } else { format };
        Ok(Foto { asli, format, hasil, px, icc, simpanan: Mutex::default() })
    }

    pub fn ukuran(&self) -> usize {
        self.asli.len()
    }

    /// Gambar kecil untuk kepala panel
    pub fn mini(&self, sisi: u32) -> Option<Vec<u8>> {
        self.sebesar(sisi).as_ref().di_atas_putih().jpeg(80)
    }

    fn sisi(&self) -> u32 {
        self.px.w.max(self.px.h)
    }

    fn sebesar(&self, sisi: u32) -> Cow<'_, Piksel> {
        if sisi >= self.sisi() {
            return Cow::Borrowed(&self.px);
        }
        self.px.kecilkan(sisi as f64 / self.sisi() as f64).map_or(Cow::Borrowed(&self.px), Cow::Owned)
    }

    fn cara(&self, m: Mode) -> Cara {
        let (sisi, mutu, warna) = match m {
            Mode::Kecil => (1280, 58, 128),
            Mode::Seimbang => (1920, 74, 256),
            _ => (u32::MAX, 84, 0),
        };
        // Logo dan tangkapan layar cepat buram kalau dikecilkan, jadi ukurannya dipertahankan di dua tingkat teratas
        let sisi = if self.hasil == Format::Png && m != Mode::Kecil { u32::MAX } else { sisi };
        Cara { sisi: sisi.min(self.sisi()), mutu, warna }
    }

    /// Tangga untuk batas ukuran: makin tinggi angkanya makin kecil hasilnya
    fn tangga(&self, i: usize) -> Cara {
        let f = i as f64 / (TANGGA - 1) as f64;
        let penuh = self.sisi() as f64;
        let ujung = SISI_TERKECIL.min(penuh);
        if self.hasil == Format::Png {
            // Kurangi warna dulu, baru ukurannya
            let warna = [0, 256, 128, 64][i.min(3)];
            let g = i.saturating_sub(3) as f64 / (TANGGA - 4) as f64;
            return Cara { sisi: (penuh * (ujung / penuh).powf(g)).round() as u32, mutu: 0, warna };
        }
        Cara { sisi: (penuh * (ujung / penuh).powf(f.powf(1.25))).round() as u32, mutu: (90.0 - 48.0 * f).round() as u8, warna: 0 }
    }

    fn tulis(&self, c: Cara) -> Option<Vec<u8>> {
        let p = self.sebesar(c.sisi);
        let icc = self.icc.as_deref();
        match self.hasil {
            Format::Jpg => p.jpeg_icc(c.mutu, icc),
            Format::Webp => tulis_webp(&p, c.mutu, icc),
            Format::Png => tulis_png(&p, c.warna, icc),
        }
    }

    fn tingkat(&self, m: Mode) -> Option<Vec<u8>> {
        let i = match m {
            Mode::Kecil => 0,
            Mode::Seimbang => 1,
            _ => 2,
        };
        if let Some(d) = &self.simpanan.lock().unwrap()[i] {
            return Some(d.clone());
        }
        let d = self.tulis(self.cara(m))?;
        self.simpanan.lock().unwrap()[i] = Some(d.clone());
        Some(d)
    }

    pub fn taksir(&self, m: Mode, batal: &AtomicBool) -> Result<usize, Galat> {
        if batal.load(Relaxed) {
            return Err(Galat::Dibatalkan);
        }
        Ok(self.tingkat(m).map_or(self.asli.len(), |d| d.len().min(self.asli.len())))
    }

    pub fn kompres(&self, m: Mode, k: &Kendali) -> Result<Hasil, Galat> {
        let gagal = || Galat::Rusak("gambar tidak bisa ditulis".into());
        let cek = || if k.batal.load(Relaxed) { Err(Galat::Dibatalkan) } else { Ok(()) };
        let Mode::Batas(batas) = m else {
            (k.progres)(0.1);
            let c = self.cara(m);
            let d = self.tingkat(m).ok_or_else(gagal)?;
            cek()?;
            (k.progres)(1.0);
            let sia = d.len() * 100 > self.asli.len() * 97;
            return Ok(self.jadi(d, if sia { Status::SudahKecil } else { Status::Selesai }, c));
        };
        if self.asli.len() <= batas {
            return Ok(self.jadi(vec![], Status::SudahKecil, self.tangga(0)));
        }
        let (mut lo, mut hi, mut baik, mut n) = (0, TANGGA, None, 0);
        while lo < hi {
            cek()?;
            let t = (lo + hi) / 2;
            let d = self.tulis(self.tangga(t)).ok_or_else(gagal)?;
            n += 1;
            (k.progres)((n as f32 / 6.5).min(0.98));
            if d.len() <= batas {
                (hi, baik) = (t, Some((t, d)));
            } else {
                lo = t + 1;
            }
        }
        (k.progres)(1.0);
        let Some((t, d)) = baik else {
            let c = self.cara(Mode::Kecil);
            return Ok(self.jadi(self.tingkat(Mode::Kecil).ok_or_else(gagal)?, Status::Mentok, c));
        };
        let c = self.tangga(t);
        let mut h = self.jadi(d, Status::Selesai, c);
        if c.sisi < SISI_JELAS && self.sisi() as f64 > c.sisi as f64 * 1.05 {
            self.contoh(&mut h, c)?;
        }
        Ok(h)
    }

    /// Hasilnya buram: siapkan potongan contoh dan saran batas yang masih jelas
    fn contoh(&self, h: &mut Hasil, c: Cara) -> Result<(), Galat> {
        h.sulit_dibaca = true;
        let p = self.sebesar(c.sisi);
        let p = p.di_atas_putih();
        let mutu = if c.mutu == 0 { 90 } else { c.mutu };
        let q = p.jpeg(mutu).and_then(|j| crate::gambar::Sumber::Jpeg(j).buka());
        h.contoh = q.and_then(|q| q.potong_ramai(300, 105).jpeg(95)).map(|j| (j, 0));
        let aman = (0..TANGGA).rev().find(|&t| self.tangga(t).sisi >= SISI_JELAS).unwrap_or(0);
        let perlu = self.tulis(self.tangga(aman)).map_or(usize::MAX, |d| d.len());
        let satuan = if perlu < 100_000 { 1e4 } else if perlu < 1_000_000 { 5e4 } else { 5e5 };
        if perlu < self.asli.len() {
            let s = ((perlu as f64 / satuan).ceil() * satuan) as usize;
            h.saran = (s < self.asli.len()).then_some(s);
        }
        Ok(())
    }

    fn jadi(&self, data: Vec<u8>, status: Status, c: Cara) -> Hasil {
        if status == Status::SudahKecil || data.len() >= self.asli.len() {
            let status = if status == Status::Mentok { status } else { Status::SudahKecil };
            return Hasil { data: self.asli.clone(), status, setelan: None, sulit_dibaca: false, saran: None, contoh: None, ekstensi: self.format.ekstensi() };
        }
        Hasil { data, status, setelan: Some(Setelan { dpi: c.sisi, mutu: c.mutu }), sulit_dibaca: false, saran: None, contoh: None, ekstensi: self.hasil.ekstensi() }
    }
}

type Buka = Result<(Piksel, Option<Vec<u8>>, Option<Vec<u8>>), Galat>;

fn buka_jpg(b: &[u8]) -> Buka {
    let r = |e: &dyn std::fmt::Debug| Galat::Rusak(format!("{e:?}"));
    let o = DecoderOptions::default().set_strict_mode(false).set_max_width(65_000).set_max_height(65_000);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), o);
    d.decode_headers().map_err(|e| r(&e))?;
    let asal = d.input_colorspace().ok_or(r(&"warna"))?;
    let cetak = matches!(asal, ColorSpace::CMYK | ColorSpace::YCCK);
    let kanal = if asal == ColorSpace::Luma { 1 } else { 3 };
    d.set_options(o.jpeg_set_out_colorspace(if kanal == 1 { ColorSpace::Luma } else { ColorSpace::RGB }));
    let data = d.decode().map_err(|e| r(&e))?;
    let i = d.info().ok_or(r(&"ukuran"))?;
    let (w, h) = (i.width as u32, i.height as u32);
    if data.len() != w as usize * h as usize * kanal as usize {
        return Err(r(&"jumlah piksel"));
    }
    // Profil warna cetak tidak berlaku lagi setelah diubah ke RGB
    let icc = if cetak { None } else { d.icc_profile() };
    let exif = d.exif().cloned();
    Ok((Piksel { w, h, kanal, data }, icc, exif))
}

fn buka_png(b: &[u8]) -> Buka {
    let r = |e: png::DecodingError| Galat::Rusak(e.to_string());
    let mut d = png::Decoder::new_with_limits(std::io::Cursor::new(b), png::Limits { bytes: 2 << 30 });
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut d = d.read_info().map_err(r)?;
    if d.info().animation_control.is_some_and(|a| a.num_frames > 1) {
        return Err(Galat::Animasi);
    }
    let (icc, exif) = (d.info().icc_profile.as_ref().map(|c| c.to_vec()), d.info().exif_metadata.as_ref().map(|c| c.to_vec()));
    let mut data = vec![0; d.output_buffer_size().ok_or(Galat::Rusak("terlalu besar".into()))?];
    let f = d.next_frame(&mut data).map_err(r)?;
    data.truncate(f.buffer_size());
    let (kanal, data) = match f.color_type {
        png::ColorType::Grayscale => (1, data),
        png::ColorType::Rgb => (3, data),
        png::ColorType::Rgba => (4, data),
        png::ColorType::GrayscaleAlpha => (4, data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()),
        png::ColorType::Indexed => return Err(Galat::Rusak("palet".into())),
    };
    // Profil abu-abu tidak cocok untuk piksel RGBA
    let abu = matches!(f.color_type, png::ColorType::GrayscaleAlpha);
    Ok((Piksel { w: f.width, h: f.height, kanal, data }, icc.filter(|_| !abu), exif))
}

fn buka_webp(b: &[u8]) -> Buka {
    let r = |e: image_webp::DecodingError| Galat::Rusak(e.to_string());
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).map_err(r)?;
    if d.is_animated() {
        return Err(Galat::Animasi);
    }
    let kanal = if d.has_alpha() { 4 } else { 3 };
    let (w, h) = d.dimensions();
    let mut data = vec![0; d.output_buffer_size().ok_or(Galat::Rusak("terlalu besar".into()))?];
    d.read_image(&mut data).map_err(r)?;
    Ok((Piksel { w, h, kanal, data }, d.icc_profile().ok().flatten(), d.exif_metadata().ok().flatten()))
}

/// Arah foto (1 sampai 8) dari data EXIF
fn arah(e: &[u8]) -> Option<u8> {
    let e = e.strip_prefix(b"Exif\0\0").unwrap_or(e);
    let kecil = match e.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let dua = |i: usize| e.get(i..i + 2).map(|b| if kecil { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let empat = e.get(4..8).map(|b| <[u8; 4]>::try_from(b).unwrap()).map(|b| if kecil { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })? as usize;
    (0..dua(empat)? as usize).map(|i| empat + 2 + i * 12).find(|&i| dua(i) == Some(0x0112)).and_then(|i| dua(i + 8)).filter(|v| (1..=8).contains(v)).map(|v| v as u8)
}

fn putar(p: Piksel, a: u8) -> Piksel {
    if a <= 1 {
        return p;
    }
    let (w, h, k) = (p.w as usize, p.h as usize, p.kanal as usize);
    let (nw, nh) = if a >= 5 { (h, w) } else { (w, h) };
    let mut data = Vec::with_capacity(p.data.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match a {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let i = (sy * w + sx) * k;
            data.extend_from_slice(&p.data[i..i + k]);
        }
    }
    Piksel { w: nw as u32, h: nh as u32, kanal: p.kanal, data }
}

fn tanpa_alfa_kosong(p: Piksel) -> Piksel {
    if p.kanal != 4 || p.data.chunks_exact(4).any(|c| c[3] != 255) {
        return p;
    }
    Piksel { data: p.data.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect(), kanal: 3, ..p }
}

/// Foto punya banyak warna dan hampir tidak punya bidang rata; logo dan tangkapan layar kebalikannya.
fn seperti_foto(p: &Piksel) -> bool {
    let k = p.kanal as usize;
    if k == 4 {
        return false;
    }
    let baris = p.w as usize * k;
    let langkah = (p.h as usize / 400).max(1);
    let (mut sama, mut semua) = (0usize, 0usize);
    let mut warna = std::collections::HashSet::new();
    for r in p.data.chunks_exact(baris).step_by(langkah) {
        for (a, b) in r.chunks_exact(k).zip(r.chunks_exact(k).skip(1)) {
            semua += 1;
            sama += (a == b) as usize;
            if warna.len() < 3000 {
                warna.insert((a[0], a[k / 2], a[k - 1]));
            }
        }
    }
    semua > 0 && sama * 100 < semua * 40 && warna.len() >= if k == 1 { 120 } else { 3000 }
}

fn tulis_webp(p: &Piksel, mutu: u8, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let tiga = (p.kanal == 1).then(|| p.data.iter().flat_map(|&v| [v; 3]).collect::<Vec<u8>>());
    let px = tiga.as_ref().unwrap_or(&p.data);
    let k = if p.kanal == 4 { 4 } else { 3 };
    if p.w > 16383 || p.h > 16383 || px.len() != p.w as usize * p.h as usize * k {
        return None;
    }
    let (w, h, baris) = (p.w as i32, p.h as i32, (p.w as usize * k) as i32);
    let mut o = std::ptr::null_mut();
    // Aman: panjang px sudah dicocokkan dengan lebar, tinggi, dan jumlah kanalnya
    let m = unsafe {
        let n = if k == 4 { libwebp_sys::WebPEncodeRGBA(px.as_ptr(), w, h, baris, mutu as f32, &mut o) } else { libwebp_sys::WebPEncodeRGB(px.as_ptr(), w, h, baris, mutu as f32, &mut o) };
        if n == 0 || o.is_null() {
            return None;
        }
        let m = std::slice::from_raw_parts(o, n).to_vec();
        libwebp_sys::WebPFree(o as _);
        m
    };
    let Some(icc) = icc else { return Some(m) };
    // Bungkus ulang dengan kepala VP8X supaya profil warnanya ikut
    let mut isi = b"WEBP".to_vec();
    let mut tambah = |id: &[u8], d: &[u8]| {
        isi.extend_from_slice(id);
        isi.extend_from_slice(&(d.len() as u32).to_le_bytes());
        isi.extend_from_slice(d);
        if d.len() % 2 == 1 {
            isi.push(0);
        }
    };
    let mut kepala = vec![0x20 | if p.kanal == 4 { 0x10 } else { 0 }, 0, 0, 0];
    kepala.extend_from_slice(&(p.w - 1).to_le_bytes()[..3]);
    kepala.extend_from_slice(&(p.h - 1).to_le_bytes()[..3]);
    tambah(b"VP8X", &kepala);
    tambah(b"ICCP", icc);
    let mut i = 12;
    while i + 8 <= m.len() {
        let n = u32::from_le_bytes(m[i + 4..i + 8].try_into().ok()?) as usize;
        if &m[i..i + 4] != b"VP8X" {
            tambah(&m[i..i + 4], m.get(i + 8..i + 8 + n)?);
        }
        i += 8 + n + (n & 1);
    }
    let mut o = b"RIFF".to_vec();
    o.extend_from_slice(&(isi.len() as u32).to_le_bytes());
    o.extend_from_slice(&isi);
    Some(o)
}

fn tulis_png(p: &Piksel, warna: usize, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut o = vec![];
    let mut i = png::Info::with_size(p.w, p.h);
    i.icc_profile = icc.map(|b| Cow::Owned(b.to_vec()));
    i.bit_depth = png::BitDepth::Eight;
    i.color_type = match p.kanal {
        1 => png::ColorType::Grayscale,
        3 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    };
    let kurang = (warna > 0).then(|| kurangi_warna(p, warna)).flatten();
    if let Some((palet, _)) = &kurang {
        i.color_type = png::ColorType::Indexed;
        i.palette = Some(Cow::Owned(palet.iter().flat_map(|c| [c[0], c[1], c[2]]).collect()));
        i.trns = Some(Cow::Owned(palet.iter().map(|c| c[3]).collect()));
    }
    {
        let mut e = png::Encoder::with_info(&mut o, i).ok()?;
        e.set_compression(png::Compression::Fast);
        let mut w = e.write_header().ok()?;
        w.write_image_data(kurang.as_ref().map_or(&p.data, |k| &k.1)).ok()?;
    }
    let mut ops = oxipng::Options::from_preset(if p.data.len() > 3_000_000 { 1 } else { 2 });
    ops.strip = oxipng::StripChunks::Safe;
    Some(oxipng::optimize_from_memory(&o, &ops).unwrap_or(o))
}

type Palet = Vec<[u8; 4]>;
fn kurangi_warna(p: &Piksel, n: usize) -> Option<(Palet, Vec<u8>)> {
    let k = p.kanal as usize;
    let ambil = |c: &[u8]| match k {
        1 => [c[0], c[0], c[0], 255],
        3 => [c[0], c[1], c[2], 255],
        // Piksel tembus total tidak perlu punya warna sendiri-sendiri
        _ if c[3] == 0 => [0; 4],
        _ => [c[0], c[1], c[2], c[3]],
    };
    let mut hitung = std::collections::HashMap::<[u8; 4], usize>::new();
    p.data.chunks_exact(k).for_each(|c| *hitung.entry(ambil(c)).or_default() += 1);
    if hitung.len() <= n {
        let palet: Palet = hitung.into_keys().collect();
        let di: std::collections::HashMap<_, _> = palet.iter().enumerate().map(|(i, c)| (*c, i as u8)).collect();
        let d = p.data.chunks_exact(k).map(|c| di[&ambil(c)]).collect();
        return Some((palet, d));
    }
    let warna = |c: &[u8; 4]| exoquant::Color::new(c[0], c[1], c[2], c[3]);
    let h: exoquant::Histogram = hitung.iter().flat_map(|(c, &j)| std::iter::repeat_n(warna(c), 1 + (j as f64).sqrt() as usize)).collect();
    let ruang = exoquant::SimpleColorSpace::default();
    use exoquant::ColorSpace as _;
    let palet = exoquant::generate_palette(&h, &ruang, &exoquant::optimizer::KMeans, n);
    let peta = exoquant::ColorMap::new(&palet, &ruang);
    // Satu warna asal selalu jadi satu warna hasil: bidang rata tetap rata dan filenya kecil
    let di: std::collections::HashMap<_, _> = hitung.keys().map(|c| (*c, peta.find_nearest(ruang.to_float(warna(c))) as u8)).collect();
    let d = p.data.chunks_exact(k).map(|c| di[&ambil(c)]).collect();
    Some((palet.iter().map(|c| [c.r, c.g, c.b, c.a]).collect(), d))
}

#[cfg(test)]
mod uji {
    use super::*;
    fn sampel(kanal: u8) -> Piksel {
        let (w, h) = (900u32, 600u32);
        let mut a = 7u32;
        let data = (0..w * h).flat_map(|i| {
            a = a.wrapping_mul(1664525).wrapping_add(1013904223);
            let (x, y, d) = (i % w, i / w, (a >> 28) as u8);
            [(x / 5) as u8 + d, (y / 3) as u8 + d, ((x + y) / 8) as u8 + d, if x < 100 { 0 } else { 255 }].into_iter().take(kanal as usize)
        }).collect();
        Piksel { w, h, kanal, data }
    }
    const DIAM: AtomicBool = AtomicBool::new(false);
    #[test]
    fn arah_dibaca_dan_dipakai() {
        let e = [b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0".as_slice()].concat();
        assert_eq!(arah(&e), Some(6));
        // 6 = putar 90 derajat searah jarum jam: kiri bawah pindah ke kiri atas
        let p = putar(Piksel { w: 2, h: 3, kanal: 1, data: vec![1, 2, 3, 4, 5, 6] }, 6);
        assert_eq!((p.w, p.h, p.data), (3, 2, vec![5, 3, 1, 6, 4, 2]));
    }
    #[test]
    fn foto_png_jadi_jpg_dan_batas_dipatuhi() {
        let f = Foto::buka(tulis_png(&sampel(3), 0, None).unwrap()).unwrap();
        assert_eq!(f.hasil, Format::Jpg);
        let batal = DIAM;
        let h = f.kompres(Mode::Batas(40_000), &Kendali { progres: &|_| {}, batal: &batal }).unwrap();
        assert!(h.status == Status::Selesai && h.data.len() <= 40_000 && h.ekstensi == "jpg");
    }
    #[test]
    fn transparan_tetap_png_dan_webp_menyimpan_profil() {
        let f = Foto::buka(tulis_png(&sampel(4), 0, None).unwrap()).unwrap();
        assert_eq!(f.hasil, Format::Png);
        let batal = DIAM;
        let h = f.kompres(Mode::Kecil, &Kendali { progres: &|_| {}, batal: &batal }).unwrap();
        assert_eq!(Foto::buka(h.data).unwrap().px.kanal, 4);
        let w = Foto::buka(tulis_webp(&sampel(4), 80, Some(b"profil!")).unwrap()).unwrap();
        assert_eq!((w.px.kanal, w.icc.as_deref()), (4, Some(b"profil!".as_slice())));
    }
}

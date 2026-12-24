//! Menggabungkan beberapa PDF. Isi halaman disalin apa adanya; tautan, daftar isi, lapisan, dan formulir tetap berfungsi.
use crate::{bertanda, cara_simpan, kamus, larik, nama, rusak, Galat, Kendali};
use qpdf::{ObjectStreamMode, QPdf, QPdfArray, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfObjectType as Jenis};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;

pub struct Bagian {
    /// Dipakai sebagai judul di daftar isi
    pub nama: String,
    pub data: Vec<u8>,
}

/// Jumlah halaman dan ada tidaknya tanda tangan digital, tanpa membaca isi halamannya
pub fn periksa(b: &[u8]) -> Result<(usize, bool), Galat> {
    let pdf = QPdf::read_from_memory(b).map_err(rusak)?;
    match pdf.get_num_pages().map_err(rusak)? {
        0 => Err(Galat::Rusak("tidak ada halaman".into())),
        n => Ok((n as usize, bertanda(&pdf))),
    }
}

pub fn gabung(bagian: &[Bagian], k: &Kendali) -> Result<Vec<u8>, Galat> {
    let hasil = QPdf::empty();
    let akar = hasil.get_root().ok_or(Galat::Rusak("dokumen kosong".into()))?;
    let (mut bab, mut isian, mut versi) = (vec![], vec![], "1.5".to_string());
    let (sumber_font, lapisan) = (hasil.new_dictionary(), Lapisan::baru(&hasil));
    let mut da = None;
    for (i, b) in bagian.iter().enumerate() {
        if k.batal.load(Relaxed) {
            return Err(Galat::Dibatalkan);
        }
        let asal = QPdf::read_from_memory(&b.data).map_err(rusak)?;
        let v = asal.get_pdf_version();
        if v.len() == versi.len() && v > versi {
            versi = v;
        }
        let induk = asal.get_root().ok_or(Galat::Rusak("akar".into()))?;
        let semua = asal.get_pages().map_err(rusak)?;
        let tujuan = tujuan_bernama(&induk);
        for h in &semua {
            for a in larik(h.get("/Annots")).unwrap_or_default().into_iter().filter_map(|a| kamus(Some(a))) {
                jelaskan(&a, &tujuan);
            }
            // Milik struktur dokumen lama yang tidak ikut, atau tidak pernah tampil
            for x in ["/StructParents", "/Thumb", "/PieceInfo", "/B"] {
                h.remove(x);
            }
        }
        let garis = kamus(induk.get("/Outlines"));
        if let Some(g) = &garis {
            telusuri_garis(g, &tujuan);
        }
        let mulai = hasil.get_num_pages().map_err(rusak)?;
        for h in &semua {
            hasil.add_page(h, false).map_err(rusak)?;
        }
        let awal = hasil.get_page(mulai).ok_or(Galat::Rusak("halaman".into()))?;
        bab.push(buat_bab(&hasil, garis.as_ref(), &awal, &b.nama));
        lapisan.tambah(&hasil, &induk);
        if let Some(f) = kamus(induk.get("/AcroForm")) {
            if let Some(o) = salin_isian(&hasil, &f, i) {
                isian.push(o);
                da = da.or(f.get("/DA").map(|o| hasil.copy_from_foreign(&o)));
                gabung_font(&hasil, &sumber_font, kamus(f.get("/DR")));
            }
        }
        (k.progres)(0.8 * (i + 1) as f32 / bagian.len() as f32);
    }
    let garis: QPdfDictionary = hasil.new_dictionary_from([("/Type", hasil.new_name("/Outlines"))]).into_indirect().into();
    rangkai(&hasil, &garis, &bab);
    akar.set("/Outlines", &garis);
    if !isian.is_empty() {
        let f = hasil.new_dictionary_from([("/Fields", QPdfObject::from(hasil.new_array_from(isian))), ("/DR", sumber_font.into())]);
        if let Some(d) = da {
            f.set("/DA", d);
        }
        akar.set("/AcroForm", f.into_indirect());
    }
    lapisan.pasang(&hasil, &akar);
    if k.batal.load(Relaxed) {
        return Err(Galat::Dibatalkan);
    }
    let cara = bagian.iter().map(|b| cara_simpan(&b.data)).find(|c| *c == ObjectStreamMode::Disable).unwrap_or(ObjectStreamMode::Generate);
    let r = hasil.writer().compress_streams(true).object_stream_mode(cara).minimum_pdf_version(&versi).write_to_memory().map_err(rusak);
    (k.progres)(1.0);
    r
}

type Tujuan = HashMap<Vec<u8>, QPdfObject>;

/// Tujuan tautan yang ditulis sebagai nama. Nama yang sama di dua PDF bisa menunjuk halaman berbeda.
fn tujuan_bernama(akar: &QPdfDictionary) -> Tujuan {
    let mut t = Tujuan::new();
    if let Some(d) = kamus(akar.get("/Dests")) {
        for n in d.keys() {
            if let Some(o) = d.get(&n) {
                t.insert(n.trim_start_matches('/').as_bytes().to_vec(), o);
            }
        }
    }
    let mut antre: Vec<_> = kamus(akar.get("/Names")).and_then(|n| kamus(n.get("/Dests"))).into_iter().collect();
    let mut sudah = HashSet::new();
    while let Some(d) = antre.pop() {
        if d.is_indirect() && !sudah.insert(d.get_id()) {
            continue;
        }
        for p in larik(d.get("/Names")).unwrap_or_default().chunks_exact(2) {
            if p[0].get_type() == Jenis::String {
                t.insert(p[0].as_binary_string(), p[1].clone());
            }
        }
        antre.extend(larik(d.get("/Kids")).unwrap_or_default().into_iter().filter_map(|o| kamus(Some(o))));
    }
    t
}

/// Ganti tujuan bernama dengan halaman yang sebenarnya
fn jelaskan(d: &QPdfDictionary, t: &Tujuan) {
    let ganti = |d: &QPdfDictionary, k: &str| {
        let Some(o) = d.get(k) else { return };
        let n = match o.get_type() {
            Jenis::String => o.as_binary_string(),
            Jenis::Name => o.as_name().trim_start_matches('/').as_bytes().to_vec(),
            _ => return,
        };
        match t.get(&n).and_then(|o| kamus(Some(o.clone())).and_then(|d| d.get("/D")).or(Some(o.clone()))) {
            Some(o) if o.get_type() == Jenis::Array => d.set(k, o),
            _ => d.remove(k),
        }
    };
    ganti(d, "/Dest");
    if let Some(a) = kamus(d.get("/A")).filter(|a| nama(a, "/S").as_deref() == Some("/GoTo")) {
        ganti(&a, "/D");
    }
}

/// Semua butir daftar isi, dengan penjaga terhadap daftar yang berputar
fn telusuri_garis(akar: &QPdfDictionary, t: &Tujuan) {
    let (mut antre, mut sudah) = (vec![akar.get("/First")], HashSet::new());
    while let Some(o) = antre.pop() {
        let Some(d) = kamus(o) else { continue };
        if !sudah.insert(d.get_id()) || sudah.len() > 100_000 {
            continue;
        }
        jelaskan(&d, t);
        d.remove("/SE");
        antre.push(d.get("/Next"));
        antre.push(d.get("/First"));
    }
}

/// Satu bab per file; daftar isi lamanya menjadi isi bab itu
fn buat_bab(p: &QPdf, garis: Option<&QPdfDictionary>, awal: &QPdfDictionary, judul: &str) -> QPdfDictionary {
    let b: QPdfDictionary = p.new_dictionary().into_indirect().into();
    b.set("/Title", p.new_utf8_string(judul));
    b.set("/Dest", p.new_array_from([awal.as_object().clone(), p.new_name("/Fit")]));
    let Some(g) = garis.filter(|g| g.get("/First").is_some_and(|o| o.is_indirect())) else { return b };
    let Some(g) = kamus(Some(p.copy_from_foreign(g))) else { return b };
    let (mut kini, mut n, mut sudah) = (kamus(g.get("/First")), 0, HashSet::new());
    while let Some(d) = kini {
        if !sudah.insert(d.get_id()) {
            break;
        }
        d.set("/Parent", &b);
        n += 1;
        kini = kamus(d.get("/Next"));
    }
    if let (Some(a), Some(z)) = (g.get("/First"), g.get("/Last")) {
        b.set("/First", a);
        b.set("/Last", z);
        b.set("/Count", p.new_integer(-n)); // tertutup sampai diklik
    }
    b
}

fn rangkai(p: &QPdf, akar: &QPdfDictionary, bab: &[QPdfDictionary]) {
    for (i, b) in bab.iter().enumerate() {
        b.set("/Parent", akar);
        if i > 0 {
            b.set("/Prev", &bab[i - 1]);
        }
        if let Some(n) = bab.get(i + 1) {
            b.set("/Next", n);
        }
    }
    if let (Some(a), Some(z)) = (bab.first(), bab.last()) {
        akar.set("/First", a);
        akar.set("/Last", z);
        akar.set("/Count", p.new_integer(bab.len() as i64));
    }
}

/// Isian satu file dibungkus satu induk, supaya nama yang sama di dua formulir tidak saling menimpa.
/// Tanda tangan digital tidak ikut karena pasti tidak berlaku lagi; gambarnya tetap tampil di halaman.
fn salin_isian(p: &QPdf, f: &QPdfDictionary, ke: usize) -> Option<QPdfObject> {
    let induk: QPdfDictionary = p.new_dictionary_from([("/T", p.new_utf8_string(&format!("file{}", ke + 1)))]).into_indirect().into();
    let anak: QPdfArray = p.new_array();
    for o in larik(f.get("/Fields")).unwrap_or_default() {
        if !o.is_indirect() || kamus(Some(o.clone())).is_none_or(|d| nama(&d, "/FT").as_deref() == Some("/Sig")) {
            continue;
        }
        let Some(d) = kamus(Some(p.copy_from_foreign(&o))) else { continue };
        d.set("/Parent", &induk);
        anak.push(&d);
    }
    if anak.is_empty() {
        return None;
    }
    induk.set("/Kids", anak);
    Some(induk.into())
}

fn gabung_font(p: &QPdf, ke: &QPdfDictionary, dari: Option<QPdfDictionary>) {
    let Some(dari) = dari else { return };
    for jenis in dari.keys() {
        let Some(isi) = kamus(dari.get(&jenis)) else { continue };
        if kamus(ke.get(&jenis)).is_none() {
            ke.set(&jenis, p.new_dictionary());
        }
        let Some(wadah) = kamus(ke.get(&jenis)) else { continue };
        for n in isi.keys().into_iter().filter(|n| !wadah.has(n)) {
            if let Some(o) = isi.get(&n).filter(|o| o.is_indirect()) {
                wadah.set(&n, p.copy_from_foreign(&o));
            }
        }
    }
}

/// Lapisan yang disembunyikan di file asal harus tetap tersembunyi
struct Lapisan {
    semua: QPdfArray,
    mati: QPdfArray,
    urutan: QPdfArray,
}

impl Lapisan {
    fn baru(p: &QPdf) -> Lapisan {
        Lapisan { semua: p.new_array(), mati: p.new_array(), urutan: p.new_array() }
    }
    fn tambah(&self, p: &QPdf, akar: &QPdfDictionary) {
        let Some(o) = kamus(akar.get("/OCProperties")) else { return };
        let semua: Vec<_> = larik(o.get("/OCGs")).unwrap_or_default().into_iter().filter(|o| o.is_indirect()).collect();
        let d = kamus(o.get("/D"));
        let ambil = |k: &str| larik(d.as_ref().and_then(|d| d.get(k))).unwrap_or_default().iter().map(|o| o.get_id()).collect::<HashSet<_>>();
        let (nyala, mati) = (ambil("/ON"), ambil("/OFF"));
        let dasar_mati = d.as_ref().and_then(|d| nama(d, "/BaseState")).as_deref() == Some("/OFF");
        for g in semua {
            let baru = p.copy_from_foreign(&g);
            if mati.contains(&g.get_id()) || dasar_mati && !nyala.contains(&g.get_id()) {
                self.mati.push(&baru);
            }
            self.semua.push(&baru);
            self.urutan.push(&baru);
        }
    }
    fn pasang(self, p: &QPdf, akar: &QPdfDictionary) {
        if self.semua.is_empty() {
            return;
        }
        let d = p.new_dictionary_from([("/Order", self.urutan), ("/OFF", self.mati)]);
        akar.set("/OCProperties", p.new_dictionary_from([("/OCGs", QPdfObject::from(self.semua)), ("/D", d.into())]));
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn contoh(lebar: &[i64]) -> Vec<u8> {
        let p = QPdf::empty();
        for l in lebar {
            let k = p.new_array_from([0, 0, *l, 400].map(|v| QPdfObject::from(p.new_integer(v))));
            p.add_page(p.new_dictionary_from([("/Type", p.new_name("/Page")), ("/MediaBox", k.into())]).into_indirect(), false).unwrap();
        }
        p.writer().write_to_memory().unwrap()
    }
    fn satukan(b: Vec<Vec<u8>>) -> Result<Vec<u8>, Galat> {
        let b: Vec<_> = b.into_iter().map(|data| Bagian { nama: "Ijazah é".into(), data }).collect();
        gabung(&b, &Kendali { progres: &|_| {}, batal: &AtomicBool::new(false) })
    }

    #[test]
    fn urutan_dan_daftar_isi() {
        let h = satukan(vec![contoh(&[300]), contoh(&[310, 311]), contoh(&[320])]).unwrap();
        assert_eq!(periksa(&h).unwrap(), (4, false));
        let p = QPdf::read_from_memory(&h).unwrap();
        let l: Vec<_> = p.get_pages().unwrap().iter().map(|h| crate::angka_larik(h.get("/MediaBox"))[2] as i64).collect();
        assert_eq!(l, [300, 310, 311, 320]);
        let g = kamus(p.get_root().unwrap().get("/Outlines")).unwrap();
        assert_eq!(crate::angka(&g, "/Count"), Some(3.0));
        assert_eq!(kamus(g.get("/First")).unwrap().get("/Title").unwrap().as_string(), "Ijazah é");
    }

    #[test]
    fn file_rusak_ditolak() {
        assert!(matches!(satukan(vec![contoh(&[300]), b"%PDF-1.4 bukan pdf".to_vec()]), Err(Galat::Rusak(_))));
        assert!(periksa(b"bukan pdf").is_err());
    }
}

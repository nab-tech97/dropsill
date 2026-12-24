//! Membaca urutan perintah halaman PDF: gambar mana ditampilkan sebesar apa, dan apakah ada teks yang terlihat.

pub type Matriks = [f64; 4];

pub fn kali(a: Matriks, b: Matriks) -> Matriks {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]]
}

pub struct Pakai {
    pub nama: String,
    pub matriks: Matriks,
}

#[derive(Default)]
pub struct Isi {
    pub pakai: Vec<Pakai>,
    pub teks_terlihat: bool,
}

enum Operan {
    Angka(f64),
    Nama(String),
    Lain,
}

fn spasi(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}
fn pemisah(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

pub fn baca(b: &[u8], awal: Matriks) -> Isi {
    let mut hasil = Isi::default();
    let (mut ctm, mut mode) = (awal, 0i32);
    let mut tumpuk: Vec<(Matriks, i32)> = vec![];
    let mut op: Vec<Operan> = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if spasi(c) {
            i += 1;
        } else if c == b'%' {
            while i < b.len() && b[i] != 10 && b[i] != 13 {
                i += 1;
            }
        } else if c == b'(' {
            let mut dalam = 0;
            while i < b.len() {
                match b[i] {
                    b'\\' => i += 1,
                    b'(' => dalam += 1,
                    b')' => dalam -= 1,
                    _ => {}
                }
                i += 1;
                if dalam == 0 {
                    break;
                }
            }
            op.push(Operan::Lain);
        } else if c == b'<' && b.get(i + 1) != Some(&b'<') {
            while i < b.len() && b[i] != b'>' {
                i += 1;
            }
            i += 1;
            op.push(Operan::Lain);
        } else if c == b'/' {
            let m = i;
            i += 1;
            while i < b.len() && !spasi(b[i]) && !pemisah(b[i]) {
                i += 1;
            }
            op.push(Operan::Nama(urai_nama(&b[m..i])));
        } else if pemisah(c) {
            i += 1;
        } else {
            let m = i;
            while i < b.len() && !spasi(b[i]) && !pemisah(b[i]) {
                i += 1;
            }
            let kata = &b[m..i];
            if matches!(kata[0], b'0'..=b'9' | b'+' | b'-' | b'.') {
                let v = std::str::from_utf8(kata).ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                op.push(Operan::Angka(v));
                continue;
            }
            match kata {
                b"q" if tumpuk.len() < 10_000 => tumpuk.push((ctm, mode)),
                b"Q" => {
                    if let Some(t) = tumpuk.pop() {
                        (ctm, mode) = t;
                    }
                }
                b"cm" => {
                    let n: Vec<f64> = op.iter().filter_map(|o| if let Operan::Angka(v) = o { Some(*v) } else { None }).collect();
                    if n.len() >= 6 {
                        let n = &n[n.len() - 6..];
                        ctm = kali([n[0], n[1], n[2], n[3]], ctm);
                    }
                }
                b"Tr" => {
                    if let Some(Operan::Angka(v)) = op.last() {
                        mode = *v as i32;
                    }
                }
                // Mode 3 dan 7 tidak tergambar, misalnya lapisan OCR di atas hasil scan
                b"Tj" | b"TJ" | b"'" | b"\"" if mode != 3 && mode != 7 => hasil.teks_terlihat = true,
                b"Do" => {
                    if let Some(Operan::Nama(n)) = op.last() {
                        hasil.pakai.push(Pakai { nama: n.clone(), matriks: ctm });
                    }
                }
                b"ID" => {
                    // gambar sisipan: lompat sampai "EI" yang diapit spasi
                    i += 1;
                    while i + 1 < b.len() {
                        if b[i] == b'E' && b[i + 1] == b'I' && spasi(b[i - 1]) && b.get(i + 2).map_or(true, |c| spasi(*c)) {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                _ => {}
            }
            if !matches!(kata, b"true" | b"false" | b"null") {
                op.clear();
            }
        }
    }
    hasil
}

fn urai_nama(b: &[u8]) -> String {
    let mut o = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'#', Some(a), Some(z)) => {
                o.push((a * 16 + z) as u8);
                i += 3;
            }
            (c, ..) => {
                o.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn ukuran_dan_teks() {
        let i = baca(b"q 2 0 0 2 0 0 cm q 100 0 0 50 1 1 cm /Im#31 Do Q /B Do Q BT 3 Tr (a\\)b(c)) Tj ET", [1., 0., 0., 1.]);
        assert_eq!(i.pakai.len(), 2);
        assert_eq!((i.pakai[0].nama.as_str(), i.pakai[0].matriks), ("/Im1", [200., 0., 0., 100.]));
        assert_eq!(i.pakai[1].matriks, [2., 0., 0., 2.]);
        assert!(!i.teks_terlihat);
        assert!(baca(b"BT [(a) 3 (b)] TJ ET", [1., 0., 0., 1.]).teks_terlihat);
    }
    #[test]
    fn gambar_sisipan_dilompati() {
        let i = baca(b"BI /W 2 /H 2 ID \x01(EI)\x02q EI Q /X Do", [1., 0., 0., 1.]);
        assert_eq!(i.pakai.len(), 1);
    }
}

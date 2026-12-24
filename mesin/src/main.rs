//! Alat baris perintah untuk menguji mesin: mesin gabung keluar.pdf a.pdf b.pdf ..., atau mesin masuk keluar <kecil|seimbang|tajam|KB>
use mesin::{Berkas, Kendali, Mode};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "gabung" {
        let b: Vec<_> = a[3..].iter().map(|p| mesin::Bagian { nama: std::path::Path::new(p).file_stem().unwrap().to_string_lossy().into(), data: std::fs::read(p).unwrap() }).collect();
        let (t, batal) = (Instant::now(), AtomicBool::new(false));
        match mesin::gabung(&b, &Kendali { progres: &|_| {}, batal: &batal }) {
            Ok(d) => {
                println!("Selesai|{} byte|{} ms", d.len(), t.elapsed().as_millis());
                std::fs::write(&a[2], d).unwrap()
            }
            Err(e) => println!("GALAT|{e:?}"),
        }
        return;
    }
    let mode = match a[3].as_str() {
        "kecil" => Mode::Kecil,
        "seimbang" => Mode::Seimbang,
        "tajam" => Mode::Tajam,
        n => Mode::Batas((n.parse::<f64>().expect("angka KB") * 1000.) as usize),
    };
    let (t, batal) = (Instant::now(), AtomicBool::new(false));
    let d = match Berkas::buka(std::fs::read(&a[1]).expect("file tidak terbaca")) {
        Ok(d) => d,
        Err(e) => return println!("GALAT|{e:?}"),
    };
    let buka = t.elapsed().as_millis();
    let taksir = d.taksir(mode, &batal).unwrap_or(0);
    let tt = t.elapsed().as_millis() - buka;
    match d.kompres(mode, &Kendali { progres: &|_| {}, batal: &batal }) {
        Ok(h) => {
            std::fs::write(&a[2], &h.data).unwrap();
            if let Some((c, _)) = &h.contoh {
                std::fs::write(format!("{}.contoh.jpg", a[2]), c).unwrap();
            }
            println!("{:?}|asal {}|hasil {}|taksir {}|{:?}|{}|sulit {}|saran {:?}|buka {} ms|taksir {} ms|total {} ms", h.status, d.ukuran(), h.data.len(), taksir, h.setelan, h.ekstensi, h.sulit_dibaca, h.saran, buka, tt, t.elapsed().as_millis());
        }
        Err(e) => println!("GALAT|{e:?}"),
    }
}

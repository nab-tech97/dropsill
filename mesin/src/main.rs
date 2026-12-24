//! Alat baris perintah untuk menguji mesin: mesin masuk.pdf keluar.pdf <kecil|seimbang|tajam|KB>
use mesin::{Dokumen, Kendali, Mode};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mode = match a[3].as_str() {
        "kecil" => Mode::Kecil,
        "seimbang" => Mode::Seimbang,
        "tajam" => Mode::Tajam,
        n => Mode::Batas((n.parse::<f64>().expect("angka KB") * 1000.) as usize),
    };
    let (t, batal) = (Instant::now(), AtomicBool::new(false));
    let d = match Dokumen::buka(std::fs::read(&a[1]).expect("file tidak terbaca")) {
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
            println!("{:?}|asal {}|hasil {}|taksir {}|{:?}|scan {}|sulit {}|saran {:?}|buka {} ms|taksir {} ms|total {} ms", h.status, d.ukuran(), h.data.len(), taksir, h.setelan, d.ada_scan(), h.sulit_dibaca, h.saran, buka, tt, t.elapsed().as_millis());
        }
        Err(e) => println!("GALAT|{e:?}"),
    }
}

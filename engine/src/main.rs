//! Command line tool to test the engine: engine merge out.pdf a.pdf b.pdf ..., engine split in.pdf out.pdf 1 2 5,
//! engine convert in out.<jpg|png|webp>, engine album out.pdf <a4|fit> a.jpg b.png ..., engine preview in.pdf outdir, or engine in out <small|balanced|sharp|KB>
use engine::{AnyFile, Control, Mode};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "merge" {
        let b: Vec<_> = a[3..].iter().map(|p| engine::Part { name: std::path::Path::new(p).file_stem().unwrap().to_string_lossy().into(), data: std::fs::read(p).unwrap() }).collect();
        let (t, cancel) = (Instant::now(), AtomicBool::new(false));
        match engine::merge(&b, &Control { progress: &|_| {}, cancel: &cancel }) {
            Ok(d) => {
                println!("Done|{} bytes|{} ms", d.len(), t.elapsed().as_millis());
                std::fs::write(&a[2], d).unwrap()
            }
            Err(e) => println!("ERROR|{e:?}"),
        }
        return;
    }
    if a[1] == "convert" {
        let t = Instant::now();
        let f = match engine::Photo::open(std::fs::read(&a[2]).unwrap()) {
            Ok(f) => f,
            Err(e) => return println!("ERROR|{e:?}"),
        };
        let open = t.elapsed().as_millis();
        let to = match a[3].rsplit('.').next() {
            Some("png") => engine::Format::Png,
            Some("webp") => engine::Format::Webp,
            _ => engine::Format::Jpg,
        };
        return match f.convert(to) {
            Ok(d) => {
                println!("Done|{} bytes|open {open} ms|total {} ms", d.len(), t.elapsed().as_millis());
                std::fs::write(&a[3], d).unwrap()
            }
            Err(e) => println!("ERROR|{e:?}"),
        };
    }
    if a[1] == "album" {
        let b: Vec<_> = a[4..].iter().map(|p| engine::Part { name: String::new(), data: std::fs::read(p).unwrap() }).collect();
        let (t, cancel) = (Instant::now(), AtomicBool::new(false));
        return match engine::images_to_pdf(&b, a[3] == "a4", &Control { progress: &|_| {}, cancel: &cancel }) {
            Ok(d) => {
                println!("Done|{} bytes|{} ms", d.len(), t.elapsed().as_millis());
                std::fs::write(&a[2], d).unwrap()
            }
            Err(e) => println!("ERROR|{e:?}"),
        };
    }
    if a[1] == "split" {
        let pages: Vec<usize> = a[4..].iter().map(|n| n.parse::<usize>().unwrap() - 1).collect();
        let (t, cancel, b) = (Instant::now(), AtomicBool::new(false), std::fs::read(&a[2]).unwrap());
        return match engine::extract(&b, &pages, &Control { progress: &|_| {}, cancel: &cancel }) {
            Ok(d) => {
                println!("Done|{} bytes|{} ms", d.len(), t.elapsed().as_millis());
                std::fs::write(&a[3], d).unwrap()
            }
            Err(e) => println!("ERROR|{e:?}"),
        };
    }
    if a[1] == "preview" {
        let t = Instant::now();
        let Some(p) = engine::Preview::open(std::fs::read(&a[2]).unwrap()) else { return println!("ERROR|preview") };
        for i in 0..p.pages().min(12) {
            let tt = Instant::now();
            match p.jpeg(i, 160) {
                Some(j) => std::fs::write(format!("{}/{}.jpg", a[3], i + 1), j).unwrap(),
                None => println!("no picture of page {}", i + 1),
            }
            println!("page {} {} ms", i + 1, tt.elapsed().as_millis());
        }
        return println!("Done|{} pages|{} ms", p.pages(), t.elapsed().as_millis());
    }
    let mode = match a[3].as_str() {
        "small" => Mode::Small,
        "balanced" => Mode::Balanced,
        "sharp" => Mode::Sharp,
        n => Mode::Limit((n.parse::<f64>().expect("a number of KB") * 1000.) as usize),
    };
    let (t, cancel) = (Instant::now(), AtomicBool::new(false));
    let d = match AnyFile::open(std::fs::read(&a[1]).expect("the file cannot be read")) {
        Ok(d) => d,
        Err(e) => return println!("ERROR|{e:?}"),
    };
    let open = t.elapsed().as_millis();
    let estimate = d.estimate(mode, &cancel).unwrap_or(0);
    let tt = t.elapsed().as_millis() - open;
    match d.compress(mode, &Control { progress: &|_| {}, cancel: &cancel }) {
        Ok(h) => {
            std::fs::write(&a[2], &h.data).unwrap();
            if let Some((c, _)) = &h.sample {
                std::fs::write(format!("{}.sample.jpg", a[2]), c).unwrap();
            }
            println!("{:?}|before {}|after {}|estimate {}|{:?}|{}|hard to read {}|suggestion {:?}|open {} ms|estimate {} ms|total {} ms", h.status, d.size(), h.data.len(), estimate, h.setting, h.extension, h.hard_to_read, h.suggestion, open, tt, t.elapsed().as_millis());
        }
        Err(e) => println!("ERROR|{e:?}"),
    }
}

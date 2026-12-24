//! Command line tool to test the engine: engine merge out.pdf a.pdf b.pdf ..., or engine in out <small|balanced|sharp|KB>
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

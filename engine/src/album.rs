//! Puts images in a PDF, one per page. JPG and PNG data goes in as it is, so no quality is lost;
//! only location and camera data is left out.
use crate::photo::{looks_like_photo, orientation, write_png, Format, Photo};
use crate::pixels::{deflate, inflate};
use crate::{Control, EngineError, Part};
use qpdf::{ObjectStreamMode, QPdf, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfStream, StreamDecodeLevel};
use std::sync::atomic::Ordering::Relaxed;

const A4: (f64, f64) = (595.276, 841.89);
/// About 8 mm, so that printers do not cut anything off
const MARGIN: f64 = 24.0;
/// One pixel is at most 1/96 inch, so small images are not blown up
const PIXEL: f64 = 0.75;

/// Image data that a PDF reader understands directly
struct Picture {
    data: Vec<u8>,
    jpeg: bool,
    w: u32,
    h: u32,
    bits: u8,
    channels: u8,
    palette: Option<Vec<u8>>,
    icc: Option<Vec<u8>>,
    orientation: u8,
}

pub fn images_to_pdf(parts: &[Part], a4: bool, k: &Control) -> Result<Vec<u8>, EngineError> {
    let p = QPdf::empty();
    for (i, b) in parts.iter().enumerate() {
        if k.cancel.load(Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let g = read(&b.data)?;
        let image = embed(&p, &g);
        let (w, h) = if g.orientation >= 5 { (g.h as f64, g.w as f64) } else { (g.w as f64, g.h as f64) };
        let (page, scale) = if a4 {
            let page = if w > h { (A4.1, A4.0) } else { A4 };
            (page, ((page.0 - 2.0 * MARGIN) / w).min((page.1 - 2.0 * MARGIN) / h).min(PIXEL))
        } else {
            // As wide as A4 at most; long screenshots simply give a long page
            let f = PIXEL.min(A4.0 / w.min(h)).min(14_000.0 / w.max(h));
            ((w * f, h * f), f)
        };
        let (iw, ih) = (w * scale, h * scale);
        let m = placement(g.orientation, (page.0 - iw) / 2.0, (page.1 - ih) / 2.0, iw, ih);
        let content = p.new_stream(format!("q {} cm /I Do Q", m.map(|v| format!("{v:.4}")).join(" ")));
        let number = |v: f64| QPdfObject::from(p.new_real(v, 3));
        let page = p.new_dictionary_from([
            ("/Type", p.new_name("/Page")),
            ("/MediaBox", p.new_array_from([number(0.0), number(0.0), number(page.0), number(page.1)]).into()),
            ("/Resources", p.new_dictionary_from([("/XObject", p.new_dictionary_from([("/I", image)]))]).into()),
            ("/Contents", content.into_indirect()),
        ]);
        p.add_page(page.into_indirect(), false).map_err(crate::damaged)?;
        (k.progress)(0.9 * (i + 1) as f32 / parts.len() as f32);
    }
    // The image data is already packed; qpdf must not open it up again
    let r = p.writer().compress_streams(true).stream_decode_level(StreamDecodeLevel::None).object_stream_mode(ObjectStreamMode::Generate).minimum_pdf_version("1.5").write_to_memory().map_err(crate::damaged);
    (k.progress)(1.0);
    r
}

/// Small picture for the list; also proves that the whole image can be read
pub fn peek(b: Vec<u8>, side: u32) -> Result<Vec<u8>, EngineError> {
    Photo::open(b)?.mini(side).ok_or(EngineError::Damaged("no preview".into()))
}

/// Matrix that puts the stored image upright in a box
fn placement(orientation: u8, x: f64, y: f64, w: f64, h: f64) -> [f64; 6] {
    match orientation {
        2 => [-w, 0., 0., h, x + w, y],
        3 => [-w, 0., 0., -h, x + w, y + h],
        4 => [w, 0., 0., -h, x, y + h],
        5 => [0., -h, -w, 0., x + w, y + h],
        6 => [0., -h, w, 0., x, y + h],
        7 => [0., h, w, 0., x, y],
        8 => [0., h, -w, 0., x + w, y],
        _ => [w, 0., 0., h, x, y],
    }
}

fn read(b: &[u8]) -> Result<Picture, EngineError> {
    let direct = match Format::detect(b) {
        Some(Format::Jpg) => read_jpg(b),
        Some(Format::Png) => read_png(b),
        _ => None,
    };
    if let Some(g) = direct {
        return Ok(g);
    }
    // Everything a PDF cannot hold directly: WebP, HEIC, transparency, print colors, unusual variants
    let failed = || EngineError::Damaged("the image cannot be placed".into());
    let f = Photo::open(b.to_vec())?;
    let px = f.px.on_white();
    if matches!(f.format, Format::Jpg | Format::Heic) || looks_like_photo(&px) {
        return px.jpeg_icc(92, f.icc.as_deref()).and_then(|j| read_jpg(&j)).ok_or_else(failed);
    }
    write_png(&px, 0, f.icc.as_deref(), false).and_then(|b| read_png(&b)).ok_or_else(failed)
}

/// Keeps the image data and drops every note around it, including pictures or video that some phones append
fn read_jpg(b: &[u8]) -> Option<Picture> {
    let (mut o, mut icc, mut frame, mut turned, mut adobe) = (vec![0xFF, 0xD8], vec![], None, 1, false);
    let mut i = 2;
    loop {
        while *b.get(i)? == 0xFF && *b.get(i + 1)? == 0xFF {
            i += 1; // padding
        }
        if b[i] != 0xFF {
            return None;
        }
        let kind = *b.get(i + 1)?;
        if kind == 0xD9 {
            break;
        }
        let n = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize;
        let d = b.get(i + 4..i + 2 + n)?;
        match kind {
            0xC0..=0xC2 => {
                let ids: Vec<u8> = d.get(6..)?.chunks(3).map(|c| c[0]).collect();
                frame = Some((d[0], u16::from_be_bytes([d[1], d[2]]) as u32, u16::from_be_bytes([d[3], d[4]]) as u32, d[5], ids == *b"RGB"));
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xE1 if d.starts_with(b"Exif\0\0") => turned = orientation(d).unwrap_or(turned),
            0xE2 if d.starts_with(b"ICC_PROFILE\0") => icc.push((*d.get(12)?, d.get(14..)?)),
            0xEE => adobe |= d.starts_with(b"Adobe"),
            _ => {}
        }
        if !matches!(kind, 0xE1..=0xED | 0xEF | 0xFE) {
            o.extend_from_slice(b.get(i..i + 2 + n)?);
        }
        i += 2 + n;
        if kind == 0xDA {
            let start = i;
            while !(*b.get(i)? == 0xFF && !matches!(*b.get(i + 1)?, 0 | 0xD0..=0xD7 | 0xFF)) {
                i += 1;
            }
            o.extend_from_slice(&b[start..i]);
        }
    }
    o.extend_from_slice(&[0xFF, 0xD9]);
    let (bits, h, w, channels, named_rgb) = frame?;
    if bits != 8 || w == 0 || h == 0 || !matches!(channels, 1 | 3) || named_rgb && !adobe {
        return None;
    }
    icc.sort_by_key(|c| c.0);
    let icc: Vec<u8> = icc.into_iter().flat_map(|c| c.1.to_vec()).collect();
    Some(Picture { data: o, jpeg: true, w, h, bits, channels, palette: None, icc: Some(icc), orientation: turned })
}

/// The packed pixels of a PNG are valid PDF image data, unless it is interlaced or transparent
fn read_png(b: &[u8]) -> Option<Picture> {
    let (mut data, mut palette, mut icc, mut turned, mut head, mut i) = (vec![], None, None, 1, None, 8);
    loop {
        let n = u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize;
        let d = b.get(i + 8..(i + 8).checked_add(n)?)?;
        match &b[i + 4..i + 8] {
            b"IHDR" => head = Some(<[u8; 13]>::try_from(d).ok()?),
            b"PLTE" => palette = Some(d.to_vec()),
            b"IDAT" => data.extend_from_slice(d),
            b"tRNS" | b"acTL" => return None,
            b"iCCP" => icc = d.iter().position(|v| *v == 0).and_then(|z| inflate(d.get(z + 2..)?, 8 << 20)),
            b"eXIf" => turned = orientation(d).unwrap_or(turned),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + n;
    }
    let head = head?;
    let size = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let channels = match head[9] {
        0 => 1,
        2 => 3,
        3 if palette.is_some() => 1,
        _ => return None,
    };
    if head[12] != 0 {
        return None;
    }
    let palette = palette.filter(|_| head[9] == 3);
    Some(Picture { data, jpeg: false, w: size(0), h: size(4), bits: head[8], channels, palette, icc, orientation: turned })
}

fn embed(p: &QPdf, g: &Picture) -> QPdfObject {
    let int = |v: u32| QPdfObject::from(p.new_integer(v as i64));
    // An indexed PNG has one number per pixel, but its palette holds RGB
    let channels = if g.palette.is_some() { 3 } else { g.channels };
    let (plain, kind): (_, &[u8]) = if channels == 1 { ("/DeviceGray", b"GRAY") } else { ("/DeviceRGB", b"RGB ") };
    let profile = g.icc.as_ref().filter(|c| c.get(16..20) == Some(kind) && c.get(36..40) == Some(b"acsp"));
    let mut color: QPdfObject = match profile {
        Some(c) => {
            let s: QPdfStream = packed(p, &deflate(c, 9), "/FlateDecode");
            s.get_dictionary().set("/N", int(channels as u32));
            p.new_array_from([p.new_name("/ICCBased"), s.into_indirect()]).into()
        }
        None => p.new_name(plain),
    };
    if let Some(c) = &g.palette {
        let last = (c.len() / 3).clamp(1, 1 << g.bits.min(8)) - 1;
        color = p.new_array_from([p.new_name("/Indexed"), color, int(last as u32), p.new_binary_string(&c[..(last + 1) * 3]).into()]).into();
    }
    let s = packed(p, &g.data, if g.jpeg { "/DCTDecode" } else { "/FlateDecode" });
    let d: QPdfDictionary = s.get_dictionary();
    for (n, o) in [("/Type", p.new_name("/XObject")), ("/Subtype", p.new_name("/Image")), ("/Width", int(g.w)), ("/Height", int(g.h)), ("/BitsPerComponent", int(g.bits as u32)), ("/ColorSpace", color)] {
        d.set(n, o);
    }
    if !g.jpeg {
        d.set("/DecodeParms", p.new_dictionary_from([("/Predictor", int(15)), ("/Colors", int(g.channels as u32)), ("/BitsPerComponent", int(g.bits as u32)), ("/Columns", int(g.w))]));
    }
    s.into_indirect()
}

fn packed(p: &QPdf, b: &[u8], filter: &str) -> QPdfStream {
    let s = p.new_stream([]);
    s.replace_data(b, p.new_name(filter), p.new_null());
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    /// Every orientation must look the same in the PDF as in the photo itself
    #[test]
    fn photos_are_upright() {
        let (w, h) = (160u32, 96u32);
        let data = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); if x < 50 && y < 30 { [255, 0, 0] } else if x > 110 && y > 60 { [0, 0, 255] } else { [240, 240, 240] } }).collect();
        let plain = crate::pixels::Pixels { w, h, channels: 3, data }.jpeg(95).unwrap();
        for a in 1..=8u8 {
            let mut e = b"\xFF\xE1\0\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
            e.extend_from_slice(&[a, 0, 0, 0, 0, 0, 0]);
            let n = e.len() as u16 - 2;
            e[2..4].copy_from_slice(&n.to_be_bytes());
            let b = [&plain[..2], &e, &plain[2..], b"private video"].concat();
            let want = Photo::open(b.clone()).unwrap();
            let pdf = images_to_pdf(&[Part { name: String::new(), data: b }], false, &Control { progress: &|_| {}, cancel: &AtomicBool::new(false) }).unwrap();
            assert!(!pdf.windows(7).any(|v| v == b"private" ) && !pdf.windows(4).any(|v| v == b"Exif"));
            let got = Photo::open(crate::Preview::open(pdf).unwrap().jpeg(0, 160).unwrap()).unwrap();
            assert_eq!((got.px.w, got.px.h), (want.px.w, want.px.h), "orientation {a}");
            for (x, y) in [(8, 8), (want.px.w - 9, 8), (8, want.px.h - 9), (want.px.w - 9, want.px.h - 9)] {
                let at = |f: &Photo| { let i = ((y * f.px.w + x) * 3) as usize; [f.px.data[i], f.px.data[i + 1], f.px.data[i + 2]].map(|v| v > 128) };
                assert_eq!(at(&got), at(&want), "orientation {a} at {x},{y}");
            }
        }
    }
}

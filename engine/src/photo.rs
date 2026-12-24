//! Compresses and converts JPG, PNG, WebP and HEIC images. Location and camera data stay out of the copy; orientation and color profile are kept.
use crate::pixels::Pixels;
use crate::{EngineError, Outcome, Control, Mode, Setting, Status};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// A longest side below this makes text and faces in photos blurry
const CLEAR_SIDE: u32 = 900;
const MIN_SIDE: f64 = 400.0;
const STEPS: usize = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Jpg,
    Png,
    Webp,
    /// Photos from iPhones and some cameras. Only read, never written.
    Heic,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Heic => "heic",
        }
    }
    pub fn detect(b: &[u8]) -> Option<Format> {
        match b {
            [0xFF, 0xD8, 0xFF, ..] => Some(Format::Jpg),
            [0x89, b'P', b'N', b'G', ..] => Some(Format::Png),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(Format::Webp),
            [_, _, _, _, b'f', b't', b'y', b'p', a @ .., ] if matches!(a.get(..4), Some(b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"heif")) => Some(Format::Heic),
            _ => None,
        }
    }
}

pub struct Photo {
    original: Vec<u8>,
    pub format: Format,
    /// Format of the copy. A PNG that holds a photo and every HEIC is saved as JPG.
    pub result: Format,
    pub(crate) px: Pixels,
    pub(crate) icc: Option<Vec<u8>>,
    /// Results per level from the estimates, so the work is not done twice
    cache: Mutex<[Option<Vec<u8>>; 3]>,
}

/// One way to save the image
#[derive(Clone, Copy, Debug)]
struct Recipe {
    side: u32,
    quality: u8,
    /// For PNG: number of colors, 0 keeps every color
    colors: usize,
}

impl Photo {
    pub fn open(original: Vec<u8>) -> Result<Photo, EngineError> {
        let damaged = |s: &str| EngineError::Damaged(s.into());
        let format = Format::detect(&original).ok_or(damaged("unknown image format"))?;
        let (px, icc, exif) = match format {
            Format::Jpg => open_jpg(&original),
            Format::Png => open_png(&original),
            Format::Webp => open_webp(&original),
            Format::Heic => open_heic(&original),
        }?;
        let px = drop_opaque_alpha(px);
        let px = rotate(px, exif.as_deref().and_then(orientation).unwrap_or(1));
        let result = match format {
            Format::Png if looks_like_photo(&px) => Format::Jpg,
            Format::Heic if px.channels == 4 => Format::Png,
            Format::Heic => Format::Jpg,
            other => other,
        };
        Ok(Photo { original, format, result, px, icc, cache: Mutex::default() })
    }

    pub fn size(&self) -> usize {
        self.original.len()
    }

    /// Small picture for the panel header
    pub fn mini(&self, side: u32) -> Option<Vec<u8>> {
        self.at_side(side).as_ref().on_white().jpeg(80)
    }

    fn side(&self) -> u32 {
        self.px.w.max(self.px.h)
    }

    fn at_side(&self, side: u32) -> Cow<'_, Pixels> {
        if side >= self.side() {
            return Cow::Borrowed(&self.px);
        }
        self.px.shrink(side as f64 / self.side() as f64).map_or(Cow::Borrowed(&self.px), Cow::Owned)
    }

    fn recipe(&self, m: Mode) -> Recipe {
        let (side, quality, colors) = match m {
            Mode::Small => (1280, 58, 128),
            Mode::Balanced => (1920, 74, 256),
            _ => (u32::MAX, 84, 0),
        };
        // Logos and screenshots blur quickly when scaled down, so the top two levels keep their size
        let side = if self.result == Format::Png && m != Mode::Small { u32::MAX } else { side };
        Recipe { side: side.min(self.side()), quality, colors }
    }

    /// Ladder for a size limit: the higher the step, the smaller the result
    fn ladder(&self, i: usize) -> Recipe {
        let f = i as f64 / (STEPS - 1) as f64;
        let full = self.side() as f64;
        let end = MIN_SIDE.min(full);
        if self.result == Format::Png {
            // Reduce colors first, dimensions later
            let colors = [0, 256, 128, 64][i.min(3)];
            let g = i.saturating_sub(3) as f64 / (STEPS - 4) as f64;
            return Recipe { side: (full * (end / full).powf(g)).round() as u32, quality: 0, colors };
        }
        Recipe { side: (full * (end / full).powf(f.powf(1.25))).round() as u32, quality: (90.0 - 48.0 * f).round() as u8, colors: 0 }
    }

    fn write(&self, c: Recipe) -> Option<Vec<u8>> {
        let p = self.at_side(c.side);
        let icc = self.icc.as_deref();
        match self.result {
            Format::Jpg | Format::Heic => p.jpeg_icc(c.quality, icc),
            Format::Webp => write_webp(&p, Some(c.quality), icc),
            Format::Png => write_png(&p, c.colors, icc, false),
        }
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// Bytes of memory the opened pixels take
    pub fn memory(&self) -> usize {
        self.px.data.len()
    }

    pub fn into_original(self) -> Vec<u8> {
        self.original
    }

    pub fn is_transparent(&self) -> bool {
        self.px.channels == 4
    }

    /// The same image in another format, at its full size
    pub fn convert(&self, to: Format) -> Result<Vec<u8>, EngineError> {
        let icc = self.icc.as_deref();
        let d = match to {
            Format::Webp if self.side() > 16383 => return Err(EngineError::TooLarge),
            // Flat colors and text in a PNG would get smudges; without loss they are small anyway
            Format::Webp if self.format == Format::Png && self.result == Format::Png => write_webp(&self.px, None, icc),
            Format::Webp => write_webp(&self.px, Some(90), icc),
            Format::Png => write_png(&self.px, 0, icc, matches!(self.format, Format::Jpg | Format::Heic) || looks_like_photo(&self.px)),
            Format::Jpg | Format::Heic => self.px.on_white().jpeg_icc(92, icc),
        };
        d.ok_or(EngineError::Damaged("the image cannot be written".into()))
    }

    fn level(&self, m: Mode) -> Option<Vec<u8>> {
        let i = match m {
            Mode::Small => 0,
            Mode::Balanced => 1,
            _ => 2,
        };
        if let Some(d) = &self.cache.lock().unwrap()[i] {
            return Some(d.clone());
        }
        let d = self.write(self.recipe(m))?;
        self.cache.lock().unwrap()[i] = Some(d.clone());
        Some(d)
    }

    pub fn estimate(&self, m: Mode, cancel: &AtomicBool) -> Result<usize, EngineError> {
        if cancel.load(Relaxed) {
            return Err(EngineError::Cancelled);
        }
        Ok(self.level(m).map_or(self.original.len(), |d| d.len().min(self.original.len())))
    }

    pub fn compress(&self, m: Mode, k: &Control) -> Result<Outcome, EngineError> {
        let failed = || EngineError::Damaged("the image cannot be written".into());
        let check = || if k.cancel.load(Relaxed) { Err(EngineError::Cancelled) } else { Ok(()) };
        let Mode::Limit(limit) = m else {
            (k.progress)(0.1);
            let c = self.recipe(m);
            let d = self.level(m).ok_or_else(failed)?;
            check()?;
            (k.progress)(1.0);
            let pointless = d.len() * 100 > self.original.len() * 97;
            return Ok(self.finish(d, if pointless { Status::AlreadySmall } else { Status::Done }, c));
        };
        if self.original.len() <= limit {
            return Ok(self.finish(vec![], Status::AlreadySmall, self.ladder(0)));
        }
        let (mut lo, mut hi, mut best, mut n) = (0, STEPS, None, 0);
        while lo < hi {
            check()?;
            let t = (lo + hi) / 2;
            let d = self.write(self.ladder(t)).ok_or_else(failed)?;
            n += 1;
            (k.progress)((n as f32 / 6.5).min(0.98));
            if d.len() <= limit {
                (hi, best) = (t, Some((t, d)));
            } else {
                lo = t + 1;
            }
        }
        (k.progress)(1.0);
        let Some((t, d)) = best else {
            let c = self.recipe(Mode::Small);
            return Ok(self.finish(self.level(Mode::Small).ok_or_else(failed)?, Status::LimitMissed, c));
        };
        let c = self.ladder(t);
        let mut h = self.finish(d, Status::Done, c);
        if c.side < CLEAR_SIDE && self.side() as f64 > c.side as f64 * 1.05 {
            self.sample(&mut h, c)?;
        }
        Ok(h)
    }

    /// The result is blurry: prepare a sample crop and suggest a limit that stays clear
    fn sample(&self, h: &mut Outcome, c: Recipe) -> Result<(), EngineError> {
        h.hard_to_read = true;
        let p = self.at_side(c.side);
        let p = p.on_white();
        let quality = if c.quality == 0 { 90 } else { c.quality };
        let q = p.jpeg(quality).and_then(|j| crate::pixels::Source::Jpeg(j).open());
        h.sample = q.and_then(|q| q.crop_busiest(300, 105).jpeg(95)).map(|j| (j, 0));
        let safe = (0..STEPS).rev().find(|&t| self.ladder(t).side >= CLEAR_SIDE).unwrap_or(0);
        let needed = self.write(self.ladder(safe)).map_or(usize::MAX, |d| d.len());
        let unit = if needed < 100_000 { 1e4 } else if needed < 1_000_000 { 5e4 } else { 5e5 };
        if needed < self.original.len() {
            let s = ((needed as f64 / unit).ceil() * unit) as usize;
            h.suggestion = (s < self.original.len()).then_some(s);
        }
        Ok(())
    }

    fn finish(&self, data: Vec<u8>, status: Status, c: Recipe) -> Outcome {
        if status == Status::AlreadySmall || data.len() >= self.original.len() {
            let status = if status == Status::LimitMissed { status } else { Status::AlreadySmall };
            return Outcome { data: self.original.clone(), status, setting: None, hard_to_read: false, suggestion: None, sample: None, extension: self.format.extension() };
        }
        Outcome { data, status, setting: Some(Setting { dpi: c.side, quality: c.quality }), hard_to_read: false, suggestion: None, sample: None, extension: self.result.extension() }
    }
}

type Opened = Result<(Pixels, Option<Vec<u8>>, Option<Vec<u8>>), EngineError>;

fn open_jpg(b: &[u8]) -> Opened {
    let r = |e: &dyn std::fmt::Debug| EngineError::Damaged(format!("{e:?}"));
    let o = DecoderOptions::default().set_strict_mode(false).set_max_width(65_000).set_max_height(65_000);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), o);
    d.decode_headers().map_err(|e| r(&e))?;
    let source = d.input_colorspace().ok_or(r(&"color"))?;
    let printed = matches!(source, ColorSpace::CMYK | ColorSpace::YCCK);
    let channels = if source == ColorSpace::Luma { 1 } else { 3 };
    d.set_options(o.jpeg_set_out_colorspace(if channels == 1 { ColorSpace::Luma } else { ColorSpace::RGB }));
    let data = d.decode().map_err(|e| r(&e))?;
    let i = d.info().ok_or(r(&"size"))?;
    let (w, h) = (i.width as u32, i.height as u32);
    if data.len() != w as usize * h as usize * channels as usize {
        return Err(r(&"pixel count"));
    }
    // A print color profile no longer applies after conversion to RGB
    let icc = if printed { None } else { d.icc_profile() };
    let exif = d.exif().cloned();
    Ok((Pixels { w, h, channels, data }, icc, exif))
}

fn open_png(b: &[u8]) -> Opened {
    let r = |e: png::DecodingError| EngineError::Damaged(e.to_string());
    let mut d = png::Decoder::new_with_limits(std::io::Cursor::new(b), png::Limits { bytes: 2 << 30 });
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut d = d.read_info().map_err(r)?;
    if d.info().animation_control.is_some_and(|a| a.num_frames > 1) {
        return Err(EngineError::Animated);
    }
    let (icc, exif) = (d.info().icc_profile.as_ref().map(|c| c.to_vec()), d.info().exif_metadata.as_ref().map(|c| c.to_vec()));
    let mut data = vec![0; d.output_buffer_size().ok_or(EngineError::Damaged("too large".into()))?];
    let f = d.next_frame(&mut data).map_err(r)?;
    data.truncate(f.buffer_size());
    let (channels, data) = match f.color_type {
        png::ColorType::Grayscale => (1, data),
        png::ColorType::Rgb => (3, data),
        png::ColorType::Rgba => (4, data),
        png::ColorType::GrayscaleAlpha => (4, data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()),
        png::ColorType::Indexed => return Err(EngineError::Damaged("palette".into())),
    };
    // A gray profile does not fit RGBA pixels
    let gray = matches!(f.color_type, png::ColorType::GrayscaleAlpha);
    Ok((Pixels { w: f.width, h: f.height, channels, data }, icc.filter(|_| !gray), exif))
}

fn open_webp(b: &[u8]) -> Opened {
    let r = |e: image_webp::DecodingError| EngineError::Damaged(e.to_string());
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).map_err(r)?;
    if d.is_animated() {
        return Err(EngineError::Animated);
    }
    let channels = if d.has_alpha() { 4 } else { 3 };
    let (w, h) = d.dimensions();
    let mut data = vec![0; d.output_buffer_size().ok_or(EngineError::Damaged("too large".into()))?];
    d.read_image(&mut data).map_err(r)?;
    Ok((Pixels { w, h, channels, data }, d.icc_profile().ok().flatten(), d.exif_metadata().ok().flatten()))
}

/// Colors become sRGB: iPhones use Display P3 or HDR, which many apps show wrong. Rotation is applied by the reader.
fn open_heic(b: &[u8]) -> Opened {
    let mut o = heifer::Options::default();
    o.fallback_to_coded_color = true;
    let r = |e: heifer::Error| EngineError::Damaged(format!("{e:?}"));
    let g = if ordinary_colors(b) { heifer::decode_rgba8(b, &o) } else { heifer::decode_srgb_rgba8(b, &o) }.map_err(r)?;
    Ok((Pixels { w: g.width as u32, h: g.height as u32, channels: 4, data: g.data }, None, None))
}

/// Many Android photos are labeled as video colors (BT.709) but meant as sRGB. Converting them, as the
/// label asks, makes the shadows too light; other programs show them as they are.
fn ordinary_colors(b: &[u8]) -> bool {
    use heifer_isobmff::boxes::{ColorInfo, Property};
    let Ok(f) = heifer::HeifFile::parse(b) else { return false };
    // Photos are often a grid of tiles; the label may be on the tiles only
    let tile = f.referenced_items(f.primary_id, b"dimg").first().copied();
    for id in [Some(f.primary_id), tile].into_iter().flatten() {
        for p in f.item_properties(id).into_iter().flatten() {
            match p {
                Property::Color(ColorInfo::Icc(_)) => return false,
                Property::Color(ColorInfo::Nclx { primaries, transfer, .. }) => return matches!(primaries, 1 | 2 | 5 | 6) && matches!(transfer, 1 | 2 | 6 | 13..=15),
                _ => {}
            }
        }
    }
    // No label at all: only HDR needs converting, and that never has just 8 bits
    heifer::read_info(b).is_ok_and(|i| i.bit_depth == 8)
}

/// Photo orientation (1 to 8) from the EXIF data
pub(crate) fn orientation(e: &[u8]) -> Option<u8> {
    let e = e.strip_prefix(b"Exif\0\0").unwrap_or(e);
    let little = match e.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let two_bytes = |i: usize| e.get(i..i + 2).map(|b| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let four_bytes = e.get(4..8).map(|b| <[u8; 4]>::try_from(b).unwrap()).map(|b| if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })? as usize;
    (0..two_bytes(four_bytes)? as usize).map(|i| four_bytes + 2 + i * 12).find(|&i| two_bytes(i) == Some(0x0112)).and_then(|i| two_bytes(i + 8)).filter(|v| (1..=8).contains(v)).map(|v| v as u8)
}

fn rotate(p: Pixels, a: u8) -> Pixels {
    if a <= 1 {
        return p;
    }
    let (w, h, k) = (p.w as usize, p.h as usize, p.channels as usize);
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
    Pixels { w: nw as u32, h: nh as u32, channels: p.channels, data }
}

fn drop_opaque_alpha(p: Pixels) -> Pixels {
    if p.channels != 4 || p.data.chunks_exact(4).any(|c| c[3] != 255) {
        return p;
    }
    Pixels { data: p.data.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect(), channels: 3, ..p }
}

/// Photos have many colors and almost no flat areas; logos and screenshots are the opposite.
pub(crate) fn looks_like_photo(p: &Pixels) -> bool {
    let k = p.channels as usize;
    if k == 4 {
        return false;
    }
    let row = p.w as usize * k;
    let stride = (p.h as usize / 400).max(1);
    let (mut same, mut all) = (0usize, 0usize);
    let mut colors = std::collections::HashSet::new();
    for r in p.data.chunks_exact(row).step_by(stride) {
        for (a, b) in r.chunks_exact(k).zip(r.chunks_exact(k).skip(1)) {
            all += 1;
            same += (a == b) as usize;
            if colors.len() < 3000 {
                colors.insert((a[0], a[k / 2], a[k - 1]));
            }
        }
    }
    all > 0 && same * 100 < all * 40 && colors.len() >= if k == 1 { 120 } else { 3000 }
}

/// Without a quality the image is stored without any loss
fn write_webp(p: &Pixels, quality: Option<u8>, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let expanded = (p.channels == 1).then(|| p.data.iter().flat_map(|&v| [v; 3]).collect::<Vec<u8>>());
    let px = expanded.as_ref().unwrap_or(&p.data);
    let k = if p.channels == 4 { 4 } else { 3 };
    if p.w > 16383 || p.h > 16383 || px.len() != p.w as usize * p.h as usize * k {
        return None;
    }
    let (w, h, row) = (p.w as i32, p.h as i32, (p.w as usize * k) as i32);
    let mut o = std::ptr::null_mut();
    // Safe: the length of px has been checked against the width, height and channel count
    let m = unsafe {
        let n = match (quality, k) {
            (Some(q), 4) => libwebp_sys::WebPEncodeRGBA(px.as_ptr(), w, h, row, q as f32, &mut o),
            (Some(q), _) => libwebp_sys::WebPEncodeRGB(px.as_ptr(), w, h, row, q as f32, &mut o),
            (None, 4) => libwebp_sys::WebPEncodeLosslessRGBA(px.as_ptr(), w, h, row, &mut o),
            (None, _) => libwebp_sys::WebPEncodeLosslessRGB(px.as_ptr(), w, h, row, &mut o),
        };
        if n == 0 || o.is_null() {
            return None;
        }
        let m = std::slice::from_raw_parts(o, n).to_vec();
        libwebp_sys::WebPFree(o as _);
        m
    };
    let Some(icc) = icc else { return Some(m) };
    // Wrap it again with a VP8X header so the color profile comes along
    let mut content = b"WEBP".to_vec();
    let mut append = |id: &[u8], d: &[u8]| {
        content.extend_from_slice(id);
        content.extend_from_slice(&(d.len() as u32).to_le_bytes());
        content.extend_from_slice(d);
        if d.len() % 2 == 1 {
            content.push(0);
        }
    };
    let mut header = vec![0x20 | if p.channels == 4 { 0x10 } else { 0 }, 0, 0, 0];
    header.extend_from_slice(&(p.w - 1).to_le_bytes()[..3]);
    header.extend_from_slice(&(p.h - 1).to_le_bytes()[..3]);
    append(b"VP8X", &header);
    append(b"ICCP", icc);
    let mut i = 12;
    while i + 8 <= m.len() {
        let n = u32::from_le_bytes(m[i + 4..i + 8].try_into().ok()?) as usize;
        if &m[i..i + 4] != b"VP8X" {
            append(&m[i..i + 4], m.get(i + 8..i + 8 + n)?);
        }
        i += 8 + n + (n & 1);
    }
    let mut o = b"RIFF".to_vec();
    o.extend_from_slice(&(content.len() as u32).to_le_bytes());
    o.extend_from_slice(&content);
    Some(o)
}

/// Photos hardly get smaller with more effort, so those are written quickly
pub(crate) fn write_png(p: &Pixels, colors: usize, icc: Option<&[u8]>, quick: bool) -> Option<Vec<u8>> {
    let mut o = vec![];
    let mut i = png::Info::with_size(p.w, p.h);
    i.icc_profile = icc.map(|b| Cow::Owned(b.to_vec()));
    i.bit_depth = png::BitDepth::Eight;
    i.color_type = match p.channels {
        1 => png::ColorType::Grayscale,
        3 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    };
    let reduced = (colors > 0).then(|| reduce_colors(p, colors)).flatten();
    if let Some((palette, _)) = &reduced {
        i.color_type = png::ColorType::Indexed;
        i.palette = Some(Cow::Owned(palette.iter().flat_map(|c| [c[0], c[1], c[2]]).collect()));
        i.trns = Some(Cow::Owned(palette.iter().map(|c| c[3]).collect()));
    }
    {
        let mut e = png::Encoder::with_info(&mut o, i).ok()?;
        e.set_compression(png::Compression::Fast);
        let mut w = e.write_header().ok()?;
        w.write_image_data(reduced.as_ref().map_or(&p.data, |k| &k.1)).ok()?;
    }
    let mut ops = oxipng::Options::from_preset(if p.data.len() > 3_000_000 { 1 } else { 2 });
    if quick {
        ops.filters = [oxipng::FilterStrategy::Bigrams].into_iter().collect();
        ops.deflater = oxipng::Deflater::Libdeflater { compression: 7 };
    }
    ops.strip = oxipng::StripChunks::Safe;
    Some(oxipng::optimize_from_memory(&o, &ops).unwrap_or(o))
}

type Palette = Vec<[u8; 4]>;
fn reduce_colors(p: &Pixels, n: usize) -> Option<(Palette, Vec<u8>)> {
    let k = p.channels as usize;
    let take = |c: &[u8]| match k {
        1 => [c[0], c[0], c[0], 255],
        3 => [c[0], c[1], c[2], 255],
        // Fully transparent pixels do not need separate colors
        _ if c[3] == 0 => [0; 4],
        _ => [c[0], c[1], c[2], c[3]],
    };
    let mut counts = std::collections::HashMap::<[u8; 4], usize>::new();
    p.data.chunks_exact(k).for_each(|c| *counts.entry(take(c)).or_default() += 1);
    if counts.len() <= n {
        let palette: Palette = counts.into_keys().collect();
        let at: std::collections::HashMap<_, _> = palette.iter().enumerate().map(|(i, c)| (*c, i as u8)).collect();
        let d = p.data.chunks_exact(k).map(|c| at[&take(c)]).collect();
        return Some((palette, d));
    }
    let colors = |c: &[u8; 4]| exoquant::Color::new(c[0], c[1], c[2], c[3]);
    let h: exoquant::Histogram = counts.iter().flat_map(|(c, &j)| std::iter::repeat_n(colors(c), 1 + (j as f64).sqrt() as usize)).collect();
    let space = exoquant::SimpleColorSpace::default();
    use exoquant::ColorSpace as _;
    let palette = exoquant::generate_palette(&h, &space, &exoquant::optimizer::KMeans, n);
    let map = exoquant::ColorMap::new(&palette, &space);
    // One source color always maps to one result color: flat areas stay flat and the file stays small
    let at: std::collections::HashMap<_, _> = counts.keys().map(|c| (*c, map.find_nearest(space.to_float(colors(c))) as u8)).collect();
    let d = p.data.chunks_exact(k).map(|c| at[&take(c)]).collect();
    Some((palette.iter().map(|c| [c.r, c.g, c.b, c.a]).collect(), d))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example(channels: u8) -> Pixels {
        let (w, h) = (900u32, 600u32);
        let mut a = 7u32;
        let data = (0..w * h).flat_map(|i| {
            a = a.wrapping_mul(1664525).wrapping_add(1013904223);
            let (x, y, d) = (i % w, i / w, (a >> 28) as u8);
            [(x / 5) as u8 + d, (y / 3) as u8 + d, ((x + y) / 8) as u8 + d, if x < 100 { 0 } else { 255 }].into_iter().take(channels as usize)
        }).collect();
        Pixels { w, h, channels, data }
    }
    const IDLE: AtomicBool = AtomicBool::new(false);
    #[test]
    fn orientation_is_read_and_applied() {
        let e = [b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0".as_slice()].concat();
        assert_eq!(orientation(&e), Some(6));
        // 6 = rotate 90 degrees clockwise: bottom left moves to top left
        let p = rotate(Pixels { w: 2, h: 3, channels: 1, data: vec![1, 2, 3, 4, 5, 6] }, 6);
        assert_eq!((p.w, p.h, p.data), (3, 2, vec![5, 3, 1, 6, 4, 2]));
    }
    #[test]
    fn png_photo_becomes_jpg_and_limit_is_met() {
        let f = Photo::open(write_png(&example(3), 0, None, false).unwrap()).unwrap();
        assert_eq!(f.result, Format::Jpg);
        let cancel = IDLE;
        let h = f.compress(Mode::Limit(40_000), &Control { progress: &|_| {}, cancel: &cancel }).unwrap();
        assert!(h.status == Status::Done && h.data.len() <= 40_000 && h.extension == "jpg");
    }
    #[test]
    fn transparent_stays_png_and_webp_keeps_profile() {
        let f = Photo::open(write_png(&example(4), 0, None, false).unwrap()).unwrap();
        assert_eq!(f.result, Format::Png);
        let cancel = IDLE;
        let h = f.compress(Mode::Small, &Control { progress: &|_| {}, cancel: &cancel }).unwrap();
        assert_eq!(Photo::open(h.data).unwrap().px.channels, 4);
        let w = Photo::open(write_webp(&example(4), Some(80), Some(b"profile")).unwrap()).unwrap();
        assert_eq!((w.px.channels, w.icc.as_deref()), (4, Some(b"profile".as_slice())));
    }
    #[test]
    fn heic_is_upright_without_metadata_and_can_be_converted() {
        let b = include_bytes!("sample.heic").to_vec();
        let f = Photo::open(b.clone()).unwrap();
        // Stored as 96 x 64 with a red top left corner, meant to be shown a quarter turn clockwise
        assert_eq!((f.format, f.result, f.px.w, f.px.h), (Format::Heic, Format::Jpg, 64, 96));
        for to in [Format::Jpg, Format::Png, Format::Webp] {
            let d = f.convert(to).unwrap();
            assert_eq!(Format::detect(&d), Some(to));
            assert!(!d.windows(5).any(|w| w == b"Robot"));
            let g = Photo::open(d).unwrap();
            let at = |x: usize, y: usize| g.px.data[(y * 64 + x) * 3];
            assert!(g.px.w == 64 && at(50, 10) > 220 && at(10, 10) < 80 && at(50, 80) < 80);
        }
        let cancel = IDLE;
        let k = Control { progress: &|_| {}, cancel: &cancel };
        let (a, b) = (f.compress(Mode::Limit(500), &k).unwrap(), crate::AnyFile::Later(b).compress(Mode::Limit(500), &k).unwrap());
        assert_eq!((a.data, a.extension), (b.data, b.extension));
    }
    #[test]
    fn convert_keeps_or_fills_transparency() {
        let f = Photo::open(write_png(&example(4), 0, None, false).unwrap()).unwrap();
        // Logos stay exactly the same in WebP, except for colors under fully transparent pixels
        let g = Photo::open(f.convert(Format::Webp).unwrap()).unwrap();
        assert!(f.px.data.chunks_exact(4).zip(g.px.data.chunks_exact(4)).all(|(a, b)| a == b || a[3] == 0 && b[3] == 0));
        assert!(Photo::open(f.convert(Format::Jpg).unwrap()).unwrap().px.data[..3].iter().all(|&v| v > 250));
        let wide = Photo::open(write_png(&Pixels { w: 17_000, h: 2, channels: 3, data: vec![9; 102_000] }, 0, None, false).unwrap()).unwrap();
        assert!(matches!(wide.convert(Format::Webp), Err(EngineError::TooLarge)));
    }
}

//! Compresses, merges and splits PDFs, compresses and converts images, and turns images into a PDF, on the user's own computer. In a PDF only the images shrink; text and lines are untouched.
mod photo;
mod merge;
mod pixels;
mod content;
mod split;
mod album;
mod preview;

pub use photo::{Format, Photo};
pub use merge::{merge, inspect, Part};
pub use split::extract;
pub use album::{images_to_pdf, peek};
pub use preview::Preview;
use pixels::{inflate, deflate, Source};
use qpdf::{ObjectStreamMode, QPdf, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfObjectType as Kind, QPdfStream, StreamDecodeLevel};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Below this density, scanned text becomes hard to read (measured with OCR).
pub const READABLE_DPI: u32 = 100;
const SAFE_DPI: u32 = 110;
const LEVELS: usize = 64;

/// Quality ladder for a size limit: from (300 dpi, quality 85) down to (50 dpi, quality 20).
fn ladder(i: usize) -> Setting {
    let f = i as f64 / (LEVELS - 1) as f64;
    Setting { dpi: (300.0 * (50.0f64 / 300.0).powf(f)).round() as u32, quality: (85.0 - 65.0 * f).round() as u8 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Setting {
    pub dpi: u32,
    pub quality: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Small,
    Balanced,
    Sharp,
    /// Size limit in bytes
    Limit(usize),
}

impl Mode {
    fn setting(self) -> Option<Setting> {
        match self {
            Mode::Small => Some(Setting { dpi: 110, quality: 42 }),
            Mode::Balanced => Some(Setting { dpi: 150, quality: 64 }),
            Mode::Sharp => Some(Setting { dpi: 220, quality: 82 }),
            Mode::Limit(_) => None,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum EngineError {
    Password,
    Damaged(String),
    /// Animated images are not supported yet
    Animated,
    /// WebP cannot be larger than 16383 pixels on a side
    TooLarge,
    Cancelled,
}

pub struct Control<'a> {
    /// Called with a number from 0 to 1 that only goes up
    pub progress: &'a (dyn Fn(f32) + Sync),
    pub cancel: &'a AtomicBool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    /// Finished as requested
    Done,
    /// Cannot get any smaller, so the content is the same as the original
    AlreadySmall,
    /// The size limit is out of reach; the result is the smallest size that is still easy to read
    LimitMissed,
}

pub struct Outcome {
    pub data: Vec<u8>,
    pub status: Status,
    pub setting: Option<Setting>,
    /// Some scanned pages will have text that is hard to read
    pub hard_to_read: bool,
    /// The nearest size limit (bytes) at which the text stays clear
    pub suggestion: Option<usize>,
    /// JPEG crop of the result on a scanned page, and its density
    pub sample: Option<(Vec<u8>, u32)>,
    /// File extension that matches the content
    pub extension: &'static str,
}

/// One opened file, whatever its kind
pub enum AnyFile {
    Pdf(Document),
    Image(Photo),
    /// An image that is opened again when needed, because many open photos would fill the memory
    Later(Vec<u8>),
}

impl AnyFile {
    pub fn open(b: Vec<u8>) -> Result<AnyFile, EngineError> {
        match Format::detect(&b) {
            Some(_) => Photo::open(b).map(AnyFile::Image),
            None => Document::open(b).map(AnyFile::Pdf),
        }
    }
    pub fn size(&self) -> usize {
        match self {
            AnyFile::Pdf(d) => d.size(),
            AnyFile::Image(f) => f.size(),
            AnyFile::Later(b) => b.len(),
        }
    }
    pub fn signed(&self) -> bool {
        matches!(self, AnyFile::Pdf(d) if d.signed)
    }
    pub fn estimate(&self, m: Mode, cancel: &AtomicBool) -> Result<usize, EngineError> {
        match self {
            AnyFile::Pdf(d) => d.estimate(m, cancel),
            AnyFile::Image(f) => f.estimate(m, cancel),
            AnyFile::Later(_) if cancel.load(std::sync::atomic::Ordering::Relaxed) => Err(EngineError::Cancelled),
            AnyFile::Later(b) => Photo::open(b.clone())?.estimate(m, cancel),
        }
    }
    pub fn compress(&self, m: Mode, k: &Control) -> Result<Outcome, EngineError> {
        match self {
            AnyFile::Pdf(d) => d.compress(m, k),
            AnyFile::Image(f) => f.compress(m, k),
            AnyFile::Later(b) => Photo::open(b.clone())?.compress(m, k),
        }
    }
}

struct Image {
    id: (u32, u32),
    source: Source,
    w: u32,
    /// Largest displayed size in inches
    inches: (f64, f64),
    old_len: usize,
    to_rgb: bool,
    /// Color space under the palette
    palette_base: bool,
}

struct Replacement {
    data: Vec<u8>,
    w: u32,
    h: u32,
    rgb: bool,
}

/// A PDF that has been opened and inspected. It can be used many times and from many threads.
pub struct Document {
    original: Vec<u8>,
    images: Vec<Image>,
    /// Streams that can be packed tighter without changing their content
    packed: Vec<((u32, u32), Vec<u8>)>,
    /// Size after lossless packing
    baseline: usize,
    pub pages: u32,
    pub signed: bool,
    /// Images of scanned pages: indexes into `images`
    scan: Vec<usize>,
}

fn damaged(e: qpdf::QPdfError) -> EngineError {
    if e.error_code() == qpdf::QPdfErrorCode::InvalidPassword {
        EngineError::Password
    } else {
        EngineError::Damaged(e.to_string())
    }
}

/// Numbers with hundreds of digits make some PDF readers reject the whole object stream that holds them
fn save_mode(b: &[u8]) -> ObjectStreamMode {
    match b.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()).any(|c| c.len() > 250 && c[0].is_ascii_digit()) {
        true => ObjectStreamMode::Disable,
        false => ObjectStreamMode::Generate,
    }
}
fn dict(o: Option<QPdfObject>) -> Option<QPdfDictionary> {
    o.filter(|o| o.get_type() == Kind::Dictionary).map(Into::into)
}
fn number(d: &QPdfDictionary, k: &str) -> Option<f64> {
    let o = d.get(k)?;
    matches!(o.get_type(), Kind::Integer | Kind::Real).then(|| qpdf::QPdfScalar::from(o).as_f64())
}
fn name(d: &QPdfDictionary, k: &str) -> Option<String> {
    d.get(k).filter(|o| o.get_type() == Kind::Name).map(|o| o.as_name())
}
fn array(o: Option<QPdfObject>) -> Option<Vec<QPdfObject>> {
    let a: qpdf::QPdfArray = o.filter(|o| o.get_type() == Kind::Array)?.into();
    Some((0..a.len()).filter_map(|i| a.get(i)).collect())
}
fn number_array(o: Option<QPdfObject>) -> Vec<f64> {
    array(o).unwrap_or_default().into_iter().filter(|o| matches!(o.get_type(), Kind::Integer | Kind::Real)).map(|o| qpdf::QPdfScalar::from(o).as_f64()).collect()
}
fn is_signed(pdf: &QPdf) -> bool {
    pdf.get_root().and_then(|r| dict(r.get("/AcroForm"))).and_then(|f| number(&f, "/SigFlags")).is_some_and(|v| v as i64 & 1 == 1)
}
fn filters(d: &QPdfDictionary) -> Vec<String> {
    name(d, "/Filter").map(|n| vec![n]).unwrap_or_else(|| array(d.get("/Filter")).unwrap_or_default().iter().map(|o| o.as_name()).collect())
}
/// A value that can be inherited from the page's parents
fn inherited(page: &QPdfDictionary, k: &str) -> Option<QPdfObject> {
    let mut current: Option<QPdfDictionary> = None;
    for _ in 0..50 {
        let d = current.as_ref().unwrap_or(page);
        if let Some(o) = d.get(k) {
            return Some(o);
        }
        current = Some(dict(d.get("/Parent"))?);
    }
    None
}

enum Color {
    Channels(u8),
    Cmyk,
    Palette(Vec<u8>, u8),
}

/// The kind of color space. None means the image is left as it is.
fn color_space(o: Option<QPdfObject>, depth: u8) -> Option<Color> {
    let o = o?;
    let icc = |a: &[QPdfObject]| -> Option<Color> {
        let s: QPdfStream = a.get(1).filter(|o| o.get_type() == Kind::Stream)?.clone().into();
        match number(&s.get_dictionary(), "/N")? as u8 {
            4 => Some(Color::Cmyk),
            n @ (1 | 3) => Some(Color::Channels(n)),
            _ => None,
        }
    };
    if o.get_type() == Kind::Name {
        return match o.as_name().as_str() {
            "/DeviceGray" | "/G" | "/CalGray" => Some(Color::Channels(1)),
            "/DeviceRGB" | "/RGB" | "/CalRGB" => Some(Color::Channels(3)),
            "/DeviceCMYK" | "/CMYK" => Some(Color::Cmyk),
            _ => None,
        };
    }
    let a = array(Some(o))?;
    match a.first()?.as_name().as_str() {
        "/ICCBased" => icc(&a),
        "/CalRGB" => Some(Color::Channels(3)),
        "/CalGray" | "/Separation" => Some(Color::Channels(1)),
        "/Indexed" | "/I" if depth == 0 => {
            let Some(Color::Channels(n)) = color_space(a.get(1).cloned(), 1) else { return None };
            let t = a.get(3)?;
            let b = if t.get_type() == Kind::Stream {
                QPdfStream::from(t.clone()).get_data(StreamDecodeLevel::Generalized).ok()?.to_vec()
            } else {
                t.as_binary_string()
            };
            Some(Color::Palette(b, n))
        }
        _ => None,
    }
}

impl Document {
    pub fn open(original: Vec<u8>) -> Result<Document, EngineError> {
        let pdf = QPdf::read_from_memory(&original).map_err(damaged)?;
        let pages = pdf.get_pages().map_err(damaged)?;
        let mut found = Found::default();
        for h in &pages {
            let mut page_info = PageInfo::default();
            let bounds = number_array(inherited(h, "/MediaBox"));
            if let Ok(b) = h.get_page_content_data() {
                walk(&mut found, &mut page_info, &b, dict(inherited(h, "/Resources")), [1., 0., 0., 1.], 0);
            }
            if bounds.len() == 4 && !page_info.text {
                let area = ((bounds[2] - bounds[0]) * (bounds[3] - bounds[1])).abs() / 5184.0;
                found.scan.extend(page_info.images.iter().filter(|(_, l)| *l > area * 0.5).map(|(id, _)| *id));
            }
        }
        let mut images: Vec<Image> = vec![];
        for id in &found.order {
            let (o, w, h) = &found.images[id];
            if let Some(g) = inspect_image(*id, o, (*w, *h)) {
                images.push(g);
            }
        }
        let mut scan: Vec<usize> = found.scan.iter().filter_map(|id| images.iter().position(|g| g.id == *id)).collect();
        scan.sort_unstable();
        scan.dedup();

        // Repack ordinary streams without changing their content
        let count = pdf.get_trailer().and_then(|t| number(&t, "/Size")).unwrap_or(0.0).min(3_000_000.0) as u32;
        let mut raw = vec![];
        for i in 1..count {
            let Some(o) = pdf.get_object_by_id(i, 0).filter(|o| o.get_type() == Kind::Stream) else { continue };
            if images.iter().any(|g| g.id == (i, 0)) {
                continue; // will be rewritten as JPEG
            }
            let s: QPdfStream = o.into();
            let d = s.get_dictionary();
            if filters(&d) == ["/FlateDecode"] && !matches!(name(&d, "/Type").as_deref(), Some("/XRef" | "/ObjStm")) {
                if let Ok(b) = s.get_data(StreamDecodeLevel::None) {
                    raw.push(((i, 0), b.to_vec()));
                }
            }
        }
        let packed: Vec<_> = raw
            .into_par_iter()
            .filter_map(|(id, b)| {
                let content = inflate(&b, 400 << 20)?;
                let p = deflate(&content, if content.len() > 2 << 20 { 9 } else { 12 });
                (p.len() < b.len()).then_some((id, p))
            })
            .collect();
        let signed = is_signed(&pdf);
        let mut doc = Document { original, images, packed, baseline: 0, pages: pages.len() as u32, signed, scan };
        doc.baseline = doc.write(&[])?.len();
        Ok(doc)
    }

    pub fn size(&self) -> usize {
        self.original.len()
    }

    /// The document has scanned pages, meaning large images without selectable text
    pub fn has_scans(&self) -> bool {
        !self.scan.is_empty()
    }

    fn write(&self, replaced: &[Option<Replacement>]) -> Result<Vec<u8>, EngineError> {
        // Always start from the original file so that object numbers stay the same
        let pdf = QPdf::read_from_memory(&self.original).map_err(damaged)?;
        for (id, b) in &self.packed {
            if let Some(o) = pdf.get_object_by_id(id.0, id.1) {
                let s: QPdfStream = o.into();
                let d = s.get_dictionary();
                let p = d.get("/DecodeParms").unwrap_or_else(|| pdf.new_null());
                s.replace_data(b, pdf.new_name("/FlateDecode"), p);
            }
        }
        for (g, b) in self.images.iter().zip(replaced) {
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
            if g.to_rgb {
                d.remove("/Decode");
                d.set("/ColorSpace", pdf.new_name("/DeviceRGB"));
            } else if g.palette_base {
                if let Some(w) = array(d.get("/ColorSpace")).and_then(|a| a.get(1).cloned()) {
                    d.set("/ColorSpace", w);
                }
            } else if matches!(g.source, Source::Jpeg2000(_)) && d.get("/ColorSpace").is_none() {
                d.set("/ColorSpace", pdf.new_name(if b.rgb { "/DeviceRGB" } else { "/DeviceGray" }));
            }
        }
        // Thumbnails and private data of the authoring app are never displayed
        for h in pdf.get_pages().map_err(damaged)? {
            h.remove("/Thumb");
            h.remove("/PieceInfo");
        }
        pdf.writer().compress_streams(true).object_stream_mode(save_mode(&self.original)).write_to_memory().map_err(damaged)
    }

    fn convert(&self, i: usize, s: Setting) -> Option<Replacement> {
        let g = &self.images[i];
        let p = g.source.open()?;
        let k = (g.inches.0 * s.dpi as f64 / p.w as f64).max(g.inches.1 * s.dpi as f64 / p.h as f64);
        let p = if k < 1.0 { p.shrink(k)? } else { p };
        let data = p.jpeg(s.quality)?;
        // A small gain is not worth the loss in quality
        (data.len() * 100 < g.old_len * 97).then_some(Replacement { w: p.w, h: p.h, rgb: p.channels == 3, data })
    }

    /// Convert the picked images. Indexes that were not picked hold None.
    fn convert_all(&self, picked: &[usize], s: Setting, k: &Control, span: (f32, f32)) -> Result<Vec<Option<Replacement>>, EngineError> {
        let done = AtomicUsize::new(0);
        let result: HashMap<usize, Replacement> = picked
            .par_iter()
            .filter_map(|&i| {
                if k.cancel.load(Relaxed) {
                    return None;
                }
                let b = self.convert(i, s);
                let n = done.fetch_add(1, Relaxed) + 1;
                (k.progress)(span.0 + (span.1 - span.0) * n as f32 / picked.len() as f32);
                b.map(|b| (i, b))
            })
            .collect();
        if k.cancel.load(Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let mut result = result;
        Ok((0..self.images.len()).map(|i| result.remove(&i)).collect())
    }

    /// A few of the largest images plus an even spread, for a quick estimate
    fn subset(&self, n: usize) -> Vec<usize> {
        let mut u: Vec<usize> = (0..self.images.len()).collect();
        if u.len() <= n {
            return u;
        }
        u.sort_by_key(|&i| std::cmp::Reverse(self.images[i].old_len));
        let mut p: Vec<usize> = u[..n / 3].to_vec();
        let rest = &u[n / 3..];
        let m = n - p.len();
        p.extend((0..m).map(|j| rest[j * rest.len() / m]));
        p
    }

    /// Estimate the size from some of the images: bytes before and after on the subset, applied to the rest
    fn estimate_from(&self, picked: &[usize], replaced: &[Option<Replacement>]) -> usize {
        let total: usize = self.images.iter().map(|g| g.old_len).sum();
        let (mut a, mut b) = (0usize, 0usize);
        for &i in picked {
            a += self.images[i].old_len;
            b += replaced[i].as_ref().map_or(self.images[i].old_len, |x| x.data.len());
        }
        if a == 0 {
            return self.baseline;
        }
        let ratio = b as f64 / a as f64;
        self.baseline.saturating_sub(total) + (total as f64 * ratio) as usize
    }

    /// Quick estimate of the result size for one level.
    pub fn estimate(&self, mode: Mode, cancel: &AtomicBool) -> Result<usize, EngineError> {
        let Some(s) = mode.setting() else { return Ok(self.baseline) };
        let p = self.subset(6);
        let b = self.convert_all(&p, s, &Control { progress: &|_| {}, cancel }, (0., 1.))?;
        Ok(self.estimate_from(&p, &b).min(self.original.len()))
    }

    pub fn compress(&self, mode: Mode, k: &Control) -> Result<Outcome, EngineError> {
        let all: Vec<usize> = (0..self.images.len()).collect();
        let h = match mode {
            Mode::Limit(b) => self.to_limit(b, &all, k)?,
            _ => {
                let s = mode.setting().unwrap();
                let replaced = self.convert_all(&all, s, k, (0.02, 0.92))?;
                let changed = replaced.iter().any(Option::is_some);
                let data = self.write(&replaced)?;
                // Saves less than 3%: the copy would be useless
                let pointless = data.len() * 100 > self.original.len() * 97;
                self.finish(if pointless { self.original.clone() } else { data }, Status::Done, changed.then_some(s))
            }
        };
        (k.progress)(1.0);
        Ok(h)
    }

    fn finish(&self, data: Vec<u8>, status: Status, setting: Option<Setting>) -> Outcome {
        // Never return a larger file
        if data.len() >= self.original.len() {
            let status = if status == Status::LimitMissed { status } else { Status::AlreadySmall };
            return Outcome { data: self.original.clone(), status, setting: None, hard_to_read: false, suggestion: None, sample: None, extension: "pdf" };
        }
        Outcome { data, status, setting, hard_to_read: false, suggestion: None, sample: None, extension: "pdf" }
    }

    fn to_limit(&self, limit: usize, all: &[usize], k: &Control) -> Result<Outcome, EngineError> {
        if self.original.len() <= limit {
            return Ok(self.finish(self.original.clone(), Status::AlreadySmall, None));
        }
        if self.baseline <= limit || self.images.is_empty() {
            let st = if self.baseline <= limit { Status::Done } else { Status::LimitMissed };
            return Ok(self.finish(self.write(&[])?, st, None));
        }
        // 1. Find the level using the subset
        let p = self.subset(12);
        let complete = p.len() == all.len();
        let mut cache: HashMap<usize, Vec<Option<Replacement>>> = HashMap::new();
        let (mut lo, mut hi, mut n) = (0, LEVELS - 1, 0);
        while lo < hi {
            let m = (lo + hi) / 2;
            let b = self.convert_all(&p, ladder(m), k, (0.02 + 0.08 * n as f32, 0.02 + 0.08 * (n + 1) as f32))?;
            n += 1;
            if self.estimate_from(&p, &b) <= limit {
                hi = m;
            } else {
                lo = m + 1;
            }
            if complete {
                cache.insert(m, b);
            }
        }
        // 2. Build the full result, then move one level at a time if the estimate was off
        let mut at = 0.5f32;
        let mut make = |t: usize| -> Result<Vec<u8>, EngineError> {
            let until = at + (0.97 - at) * 0.6;
            let b = match cache.remove(&t) {
                Some(b) => b,
                None => self.convert_all(all, ladder(t), k, (at, until))?,
            };
            at = until;
            (k.progress)(at);
            self.write(&b)
        };
        let mut t = lo;
        let mut result = make(t)?;
        if result.len() > limit {
            while result.len() > limit && t < LEVELS - 1 {
                // Jump further when it is far over the limit
                let over = result.len() as f64 / limit as f64;
                t = (t + ((over.ln() * 14.0) as usize).max(1)).min(LEVELS - 1);
                result = make(t)?;
            }
        } else {
            while t > 0 && result.len() * 100 < limit * 97 {
                let attempt = make(t - 1)?;
                if attempt.len() > limit {
                    break;
                }
                (t, result) = (t - 1, attempt);
            }
        }
        if result.len() > limit {
            // It will never fit. Offer the smallest size that is still clear, not the most ruined one.
            let s = Mode::Small.setting().unwrap();
            let b = self.convert_all(all, s, k, (0.97, 0.99))?;
            return Ok(self.finish(self.write(&b)?, Status::LimitMissed, Some(s)));
        }
        let mut h = self.finish(result, Status::Done, Some(ladder(t)));
        if h.setting.is_some_and(|s| s.dpi < READABLE_DPI) {
            self.check_text(&mut h, ladder(t), &p, k)?;
        }
        Ok(h)
    }

    /// When a scanned page gets too coarse, prepare a sample and suggest a limit that stays clear
    fn check_text(&self, h: &mut Outcome, s: Setting, p: &[usize], k: &Control) -> Result<(), EngineError> {
        // The real density, because the source itself may already be coarse
        let is_coarser = |&&i: &&usize| {
            let g = &self.images[i];
            g.w as f64 / g.inches.0 > s.dpi as f64 * 1.05
        };
        let Some(&i) = self.scan.iter().find(is_coarser) else { return Ok(()) };
        let Some(b) = self.convert(i, s) else { return Ok(()) };
        h.hard_to_read = true;
        if let Some(q) = Source::Jpeg(b.data).open() {
            let c = q.crop_busiest((s.dpi as f64 * 3.1) as u32, s.dpi);
            h.sample = c.jpeg(95).map(|j| (j, s.dpi));
        }
        let safe = (0..LEVELS).rev().find(|&t| ladder(t).dpi >= SAFE_DPI).unwrap_or(0);
        let b = self.convert_all(p, ladder(safe), &Control { progress: &|_| {}, cancel: k.cancel }, (0., 1.))?;
        let needed = self.estimate_from(p, &b) as f64 * 1.03;
        // Round up to a number that reads well
        let unit = if needed < 1e6 { 1e5 } else { 5e5 };
        let suggestion = ((needed / unit).ceil() * unit) as usize;
        h.suggestion = (suggestion < self.original.len()).then_some(suggestion);
        Ok(())
    }
}

#[derive(Default)]
struct Found {
    order: Vec<(u32, u32)>,
    images: HashMap<(u32, u32), (QPdfObject, f64, f64)>,
    scan: Vec<(u32, u32)>,
}
#[derive(Default)]
struct PageInfo {
    text: bool,
    images: Vec<((u32, u32), f64)>,
}

fn note(t: &mut Found, o: QPdfObject, w: f64, h: f64) {
    let id = (o.get_id(), o.get_generation());
    if id.0 == 0 {
        return;
    }
    let e = t.images.entry(id).or_insert_with(|| {
        t.order.push(id);
        (o, 0., 0.)
    });
    (e.1, e.2) = (e.1.max(w), e.2.max(h));
}

fn walk(t: &mut Found, page: &mut PageInfo, b: &[u8], res: Option<QPdfDictionary>, start: content::Matrix, depth: u8) {
    let i = content::read(b, start);
    page.text |= i.visible_text;
    let Some(x) = res.as_ref().and_then(|r| dict(r.get("/XObject"))) else { return };
    for p in i.placements {
        let Some(o) = x.get(&p.name).filter(|o| o.get_type() == Kind::Stream) else { continue };
        let s: QPdfStream = o.clone().into();
        let d = s.get_dictionary();
        match name(&d, "/Subtype").as_deref() {
            Some("/Image") => {
                let m = p.matrix;
                let (w, h) = (m[0].hypot(m[1]) / 72., m[2].hypot(m[3]) / 72.);
                page.images.push(((o.get_id(), o.get_generation()), w * h));
                if let Some(sm) = d.get("/SMask").filter(|o| o.get_type() == Kind::Stream) {
                    if QPdfStream::from(sm.clone()).get_dictionary().get("/Matte").is_none() {
                        note(t, sm, w, h);
                        note(t, o, w, h);
                    }
                } else {
                    note(t, o, w, h);
                }
            }
            Some("/Form") if depth < 8 => {
                let m = number_array(d.get("/Matrix"));
                let m = if m.len() == 6 { [m[0], m[1], m[2], m[3]] } else { [1., 0., 0., 1.] };
                if let Ok(b) = s.get_data(StreamDecodeLevel::Generalized) {
                    let r = dict(d.get("/Resources")).or_else(|| res.as_ref().and_then(|r| dict(Some(r.as_object().clone()))));
                    walk(t, page, &b, r, content::multiply(m, p.matrix), depth + 1);
                }
            }
            _ => {}
        }
    }
}

/// Whether this image can be changed safely, and how to open it
fn inspect_image(id: (u32, u32), o: &QPdfObject, inches: (f64, f64)) -> Option<Image> {
    let s: QPdfStream = o.clone().into();
    let d = s.get_dictionary();
    let (w, h) = (number(&d, "/Width")? as u32, number(&d, "/Height")? as u32);
    let usable = inches.0 > 0.01 && inches.1 > 0.01 && w > 0 && h > 0 && (w as u64 * h as u64) < 250_000_000;
    let masked = d.get("/ImageMask").is_some_and(|o| o.as_bool()) || d.get("/Mask").is_some_and(|o| o.get_type() == Kind::Array);
    if !usable || masked {
        return None;
    }
    let f = filters(&d);
    let raw = s.get_data(StreamDecodeLevel::None).ok()?;
    let old_len = raw.len();
    if old_len < 2048 {
        return None;
    }
    let make = |source, to_rgb, palette_base| Some(Image { id, source, w, inches, old_len, to_rgb, palette_base });
    if f == ["/JPXDecode"] {
        let ok = d.get("/ColorSpace").is_none() || matches!(color_space(d.get("/ColorSpace"), 0), Some(Color::Channels(_)));
        return if ok && d.get("/SMaskInData").is_none() { make(Source::Jpeg2000(raw.to_vec()), false, false) } else { None };
    }
    let color = color_space(d.get("/ColorSpace"), 0)?;
    if let (true, Color::Channels(_)) = (f == ["/DCTDecode"], &color) {
        return make(Source::Jpeg(raw.to_vec()), false, false);
    }
    if f.iter().any(|n| matches!(n.as_str(), "/CCITTFaxDecode" | "/JBIG2Decode" | "/JPXDecode" | "/Crypt")) {
        return None;
    }
    let bit = number(&d, "/BitsPerComponent").unwrap_or(8.) as u8;
    if !matches!(bit, 1 | 2 | 4 | 8) {
        return None;
    }
    let inverted = number_array(d.get("/Decode")).first() == Some(&1.0);
    let (channels, palette, cmyk) = match color {
        Color::Channels(n) => (n, None, false),
        Color::Cmyk => (4, None, true),
        Color::Palette(p, n) => {
            if d.get("/Decode").is_some() {
                return None;
            }
            (1, Some((p, n)), false)
        }
    };
    let b = s.get_data(StreamDecodeLevel::All).ok()?;
    let has_palette = palette.is_some();
    if b.len() < (w as usize * channels as usize * bit as usize).div_ceil(8) * h as usize {
        return None;
    }
    make(Source::Raw { packed: deflate(&b, 1), w, h, bit, channels, palette, cmyk_inverted: inverted }, cmyk, has_palette)
}

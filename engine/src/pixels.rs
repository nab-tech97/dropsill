//! Opens, shrinks and rewrites images.
use fast_image_resize as fr;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// 8-bit pixels: 1 channel (gray), 3 channels, or 4 channels (with transparency).
#[derive(Clone)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub channels: u8,
    pub data: Vec<u8>,
}

pub enum Source {
    Jpeg(Vec<u8>),
    Jpeg2000(Vec<u8>),
    /// Raw pixels, packed with zlib to save memory
    Raw { packed: Vec<u8>, w: u32, h: u32, bit: u8, channels: u8, palette: Option<(Vec<u8>, u8)>, cmyk_inverted: bool },
}

pub fn deflate(b: &[u8], level: i32) -> Vec<u8> {
    let mut c = libdeflater::Compressor::new(libdeflater::CompressionLvl::new(level).unwrap_or_default());
    let mut o = vec![0; c.zlib_compress_bound(b.len())];
    let n = c.zlib_compress(b, &mut o).unwrap_or(0);
    o.truncate(n);
    o
}

/// Unpack zlib without knowing the final size. None if it is damaged or larger than `limit`.
pub fn inflate(b: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut d = libdeflater::Decompressor::new();
    let mut n = (b.len() * 4).max(4096);
    loop {
        let mut o = vec![0; n.min(limit)];
        match d.zlib_decompress(b, &mut o) {
            Ok(k) => {
                o.truncate(k);
                return Some(o);
            }
            Err(libdeflater::DecompressionError::InsufficientSpace) if n < limit => n *= 4,
            Err(_) => return None,
        }
    }
}

impl Source {
    pub fn open(&self) -> Option<Pixels> {
        match self {
            Source::Jpeg(b) => {
                let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(&b[..]), DecoderOptions::default().set_strict_mode(false).set_max_width(60_000).set_max_height(60_000));
                d.decode_headers().ok()?;
                let channels = match d.input_colorspace()? {
                    ColorSpace::Luma => 1,
                    ColorSpace::YCbCr | ColorSpace::RGB => 3,
                    _ => return None,
                };
                let o = d.options_ref(channels);
                d.set_options(o);
                let data = d.decode().ok()?;
                let (w, h) = d.dimensions_u32()?;
                (data.len() == w as usize * h as usize * channels as usize).then_some(Pixels { w, h, channels, data })
            }
            Source::Jpeg2000(b) => {
                let g = hayro_jpeg2000::Image::new(b, &hayro_jpeg2000::DecodeSettings::default()).ok()?;
                let channels = g.color_space().num_channels();
                if g.has_alpha() || !matches!(channels, 1 | 3) {
                    return None;
                }
                let (w, h) = (g.width(), g.height());
                let mut ctx = hayro_jpeg2000::DecoderContext::default();
                let data = g.decode(&mut ctx).ok()?.data_u8().ok()?;
                (data.len() == w as usize * h as usize * channels as usize).then_some(Pixels { w, h, channels, data })
            }
            Source::Raw { packed, w, h, bit, channels, palette, cmyk_inverted } => {
                let row = (*w as usize * *channels as usize * *bit as usize).div_ceil(8);
                let b = inflate(packed, row * *h as usize + 65536)?;
                if b.len() < row * *h as usize || row == 0 {
                    return None;
                }
                let n = *w as usize * *channels as usize;
                let mut d = Vec::with_capacity(n * *h as usize);
                if *bit == 8 {
                    b.chunks_exact(row).take(*h as usize).for_each(|r| d.extend_from_slice(r));
                } else {
                    let (bit, max) = (*bit as usize, (1u16 << *bit) - 1);
                    for r in b.chunks_exact(row).take(*h as usize) {
                        for x in 0..n {
                            let v = (r[x * bit / 8] >> (8 - bit - x * bit % 8)) as u16 & max;
                            d.push(if palette.is_some() { v as u8 } else { (v * 255 / max) as u8 });
                        }
                    }
                }
                let (w, h) = (*w, *h);
                if let Some((p, pk)) = palette {
                    let pk = *pk as usize;
                    let mut o = Vec::with_capacity(d.len() * pk);
                    for v in d {
                        let a = v as usize * pk;
                        o.extend_from_slice(p.get(a..a + pk)?);
                    }
                    return Some(Pixels { w, h, channels: pk as u8, data: o });
                }
                if *channels == 4 {
                    return Some(Pixels { w, h, channels: 3, data: cmyk_to_rgb(&d, *cmyk_inverted) });
                }
                Some(Pixels { w, h, channels: *channels, data: d })
            }
        }
    }
}

trait Helpers {
    fn options_ref(&self, channels: u8) -> DecoderOptions;
    fn dimensions_u32(&self) -> Option<(u32, u32)>;
}
impl Helpers for zune_jpeg::JpegDecoder<ZCursor<&[u8]>> {
    fn options_ref(&self, channels: u8) -> DecoderOptions {
        DecoderOptions::default().set_strict_mode(false).set_max_width(60_000).set_max_height(60_000).jpeg_set_out_colorspace(if channels == 1 { ColorSpace::Luma } else { ColorSpace::RGB })
    }
    fn dimensions_u32(&self) -> Option<(u32, u32)> {
        self.info().map(|i| (i.width as u32, i.height as u32))
    }
}

/// Approximation for print colors from pdf.js (Apache-2.0).
fn cmyk_to_rgb(b: &[u8], inverted: bool) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len() / 4 * 3);
    for p in b.chunks_exact(4) {
        let f = |v: u8| if inverted { 1.0 - v as f32 / 255.0 } else { v as f32 / 255.0 };
        let (c, m, y, k) = (f(p[0]), f(p[1]), f(p[2]), f(p[3]));
        let r = 255.0 + c * (-4.387_332_4 * c + 54.486_15 * m + 18.822_905 * y + 212.256_62 * k - 285.233_1)
            + m * (1.714_976_3 * m - 5.609_673_7 * y - 17.873_87 * k - 5.497_006_4)
            + y * (-2.521_734 * y - 21.248_923 * k + 17.511_927) + k * (-21.861_221 * k - 189.481_81);
        let g = 255.0 + c * (8.841_041 * c + 60.118_027 * m + 6.871_425_6 * y + 31.159_1 * k - 79.297_084)
            + m * (-15.310_361 * m + 17.575_251 * y + 131.352_51 * k - 190.945_33)
            + y * (4.444_339 * y + 9.863_286 * k - 24.867_415) + k * (-20.737_326 * k - 187.804_54);
        let bl = 255.0 + c * (0.884_252_24 * c + 8.078_677_5 * m + 30.899_783 * y - 0.238_832_39 * k - 14.183_577)
            + m * (10.495_933 * m + 63.023_785 * y + 50.606_957 * k - 112.238_84)
            + y * (0.032_960_41 * y + 115.603_84 * k - 193.582_09) + k * (-22.338_168 * k - 180.126_14);
        o.extend([r, g, bl].map(|v| v.clamp(0.0, 255.0) as u8));
    }
    o
}

impl Pixels {
    pub fn shrink(&self, scale: f64) -> Option<Pixels> {
        let u = |v: u32| ((v as f64 * scale).round() as u32).max(1);
        let (w, h) = (u(self.w), u(self.h));
        let t = match self.channels {
            1 => fr::PixelType::U8,
            3 => fr::PixelType::U8x3,
            _ => fr::PixelType::U8x4,
        };
        let a = fr::images::ImageRef::new(self.w, self.h, &self.data, t).ok()?;
        let mut o = fr::images::Image::new(w, h, t);
        let options = fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3));
        fr::Resizer::new().resize(&a, &mut o, &options).ok()?;
        Some(Pixels { w, h, channels: self.channels, data: o.into_vec() })
    }

    /// Transparent areas become white, for formats that do not support transparency
    pub fn on_white(&self) -> std::borrow::Cow<'_, Pixels> {
        if self.channels != 4 {
            return std::borrow::Cow::Borrowed(self);
        }
        let data = self.data.chunks_exact(4).flat_map(|c| [0, 1, 2].map(|i| ((c[i] as u32 * c[3] as u32 + 255 * (255 - c[3] as u32) + 127) / 255) as u8)).collect();
        std::borrow::Cow::Owned(Pixels { w: self.w, h: self.h, channels: 3, data })
    }

    pub fn jpeg(&self, quality: u8) -> Option<Vec<u8>> {
        self.jpeg_icc(quality, None)
    }

    pub fn jpeg_icc(&self, quality: u8, icc: Option<&[u8]>) -> Option<Vec<u8>> {
        let mut o = vec![];
        let mut e = jpeg_encoder::Encoder::new(&mut o, quality);
        if let Some(p) = icc {
            let _ = e.add_icc_profile(p);
        }
        e.set_progressive(true);
        e.set_optimized_huffman_tables(true);
        let t = if self.channels == 1 { jpeg_encoder::ColorType::Luma } else { jpeg_encoder::ColorType::Rgb };
        e.encode(&self.data, u16::try_from(self.w).ok()?, u16::try_from(self.h).ok()?, t).ok()?;
        Some(o)
    }

    /// The busiest w x h crop (usually text), used as a readability sample.
    pub fn crop_busiest(&self, w: u32, h: u32) -> Pixels {
        let (w, h, k) = (w.min(self.w), h.min(self.h), self.channels as usize);
        let value = |x: u32, y: u32| self.data[(y as usize * self.w as usize + x as usize) * k] as i32;
        let (mut best, mut at) = (-1i64, (0, 0));
        for yi in 0..=12 {
            for xi in 0..=4 {
                let (x0, y0) = ((self.w - w) * xi / 4, (self.h - h) * yi / 12);
                let mut s = 0i64;
                for y in (y0..y0 + h).step_by(2) {
                    for x in x0..x0 + w - 1 {
                        s += ((value(x, y) - value(x + 1, y)).abs() > 24) as i64;
                    }
                }
                if s > best {
                    (best, at) = (s, (x0, y0));
                }
            }
        }
        let mut data = Vec::with_capacity(w as usize * h as usize * k);
        for y in at.1..at.1 + h {
            let a = (y as usize * self.w as usize + at.0 as usize) * k;
            data.extend_from_slice(&self.data[a..a + w as usize * k]);
        }
        Pixels { w, h, channels: self.channels, data }
    }
}

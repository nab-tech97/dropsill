//! Membuka, mengecilkan, dan menulis ulang gambar.
use fast_image_resize as fr;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// Piksel 8 bit: 1 kanal (abu-abu), 3 kanal, atau 4 kanal (dengan transparansi).
#[derive(Clone)]
pub struct Piksel {
    pub w: u32,
    pub h: u32,
    pub kanal: u8,
    pub data: Vec<u8>,
}

pub enum Sumber {
    Jpeg(Vec<u8>),
    Jpeg2000(Vec<u8>),
    /// Piksel mentah yang dipadatkan (zlib) supaya hemat memori
    Mentah { padat: Vec<u8>, w: u32, h: u32, bit: u8, kanal: u8, palet: Option<(Vec<u8>, u8)>, cmyk_balik: bool },
}

pub fn padatkan(b: &[u8], tingkat: i32) -> Vec<u8> {
    let mut c = libdeflater::Compressor::new(libdeflater::CompressionLvl::new(tingkat).unwrap_or_default());
    let mut o = vec![0; c.zlib_compress_bound(b.len())];
    let n = c.zlib_compress(b, &mut o).unwrap_or(0);
    o.truncate(n);
    o
}

/// Buka zlib tanpa tahu ukuran akhirnya. None kalau rusak atau lebih dari `batas`.
pub fn mekarkan(b: &[u8], batas: usize) -> Option<Vec<u8>> {
    let mut d = libdeflater::Decompressor::new();
    let mut n = (b.len() * 4).max(4096);
    loop {
        let mut o = vec![0; n.min(batas)];
        match d.zlib_decompress(b, &mut o) {
            Ok(k) => {
                o.truncate(k);
                return Some(o);
            }
            Err(libdeflater::DecompressionError::InsufficientSpace) if n < batas => n *= 4,
            Err(_) => return None,
        }
    }
}

impl Sumber {
    pub fn buka(&self) -> Option<Piksel> {
        match self {
            Sumber::Jpeg(b) => {
                let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(&b[..]), DecoderOptions::default().set_strict_mode(false).set_max_width(60_000).set_max_height(60_000));
                d.decode_headers().ok()?;
                let kanal = match d.input_colorspace()? {
                    ColorSpace::Luma => 1,
                    ColorSpace::YCbCr | ColorSpace::RGB => 3,
                    _ => return None,
                };
                let o = d.options_ref(kanal);
                d.set_options(o);
                let data = d.decode().ok()?;
                let (w, h) = d.dimensions_u32()?;
                (data.len() == w as usize * h as usize * kanal as usize).then_some(Piksel { w, h, kanal, data })
            }
            Sumber::Jpeg2000(b) => {
                let g = hayro_jpeg2000::Image::new(b, &hayro_jpeg2000::DecodeSettings::default()).ok()?;
                let kanal = g.color_space().num_channels();
                if g.has_alpha() || !matches!(kanal, 1 | 3) {
                    return None;
                }
                let (w, h) = (g.width(), g.height());
                let mut ctx = hayro_jpeg2000::DecoderContext::default();
                let data = g.decode(&mut ctx).ok()?.data_u8().ok()?;
                (data.len() == w as usize * h as usize * kanal as usize).then_some(Piksel { w, h, kanal, data })
            }
            Sumber::Mentah { padat, w, h, bit, kanal, palet, cmyk_balik } => {
                let baris = (*w as usize * *kanal as usize * *bit as usize).div_ceil(8);
                let b = mekarkan(padat, baris * *h as usize + 65536)?;
                if b.len() < baris * *h as usize || baris == 0 {
                    return None;
                }
                let n = *w as usize * *kanal as usize;
                let mut d = Vec::with_capacity(n * *h as usize);
                if *bit == 8 {
                    b.chunks_exact(baris).take(*h as usize).for_each(|r| d.extend_from_slice(r));
                } else {
                    let (bit, maks) = (*bit as usize, (1u16 << *bit) - 1);
                    for r in b.chunks_exact(baris).take(*h as usize) {
                        for x in 0..n {
                            let v = (r[x * bit / 8] >> (8 - bit - x * bit % 8)) as u16 & maks;
                            d.push(if palet.is_some() { v as u8 } else { (v * 255 / maks) as u8 });
                        }
                    }
                }
                let (w, h) = (*w, *h);
                if let Some((p, pk)) = palet {
                    let pk = *pk as usize;
                    let mut o = Vec::with_capacity(d.len() * pk);
                    for v in d {
                        let a = v as usize * pk;
                        o.extend_from_slice(p.get(a..a + pk)?);
                    }
                    return Some(Piksel { w, h, kanal: pk as u8, data: o });
                }
                if *kanal == 4 {
                    return Some(Piksel { w, h, kanal: 3, data: cmyk_ke_rgb(&d, *cmyk_balik) });
                }
                Some(Piksel { w, h, kanal: *kanal, data: d })
            }
        }
    }
}

trait Bantu {
    fn options_ref(&self, kanal: u8) -> DecoderOptions;
    fn dimensions_u32(&self) -> Option<(u32, u32)>;
}
impl Bantu for zune_jpeg::JpegDecoder<ZCursor<&[u8]>> {
    fn options_ref(&self, kanal: u8) -> DecoderOptions {
        DecoderOptions::default().set_strict_mode(false).set_max_width(60_000).set_max_height(60_000).jpeg_set_out_colorspace(if kanal == 1 { ColorSpace::Luma } else { ColorSpace::RGB })
    }
    fn dimensions_u32(&self) -> Option<(u32, u32)> {
        self.info().map(|i| (i.width as u32, i.height as u32))
    }
}

/// Rumus pendekatan warna cetak dari pdf.js (Apache-2.0).
fn cmyk_ke_rgb(b: &[u8], balik: bool) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len() / 4 * 3);
    for p in b.chunks_exact(4) {
        let f = |v: u8| if balik { 1.0 - v as f32 / 255.0 } else { v as f32 / 255.0 };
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

impl Piksel {
    pub fn kecilkan(&self, skala: f64) -> Option<Piksel> {
        let u = |v: u32| ((v as f64 * skala).round() as u32).max(1);
        let (w, h) = (u(self.w), u(self.h));
        let t = match self.kanal {
            1 => fr::PixelType::U8,
            3 => fr::PixelType::U8x3,
            _ => fr::PixelType::U8x4,
        };
        let a = fr::images::ImageRef::new(self.w, self.h, &self.data, t).ok()?;
        let mut o = fr::images::Image::new(w, h, t);
        let opsi = fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3));
        fr::Resizer::new().resize(&a, &mut o, &opsi).ok()?;
        Some(Piksel { w, h, kanal: self.kanal, data: o.into_vec() })
    }

    /// Bagian transparan diganti putih, untuk format yang tidak mengenal transparansi
    pub fn di_atas_putih(&self) -> std::borrow::Cow<'_, Piksel> {
        if self.kanal != 4 {
            return std::borrow::Cow::Borrowed(self);
        }
        let data = self.data.chunks_exact(4).flat_map(|c| [0, 1, 2].map(|i| ((c[i] as u32 * c[3] as u32 + 255 * (255 - c[3] as u32) + 127) / 255) as u8)).collect();
        std::borrow::Cow::Owned(Piksel { w: self.w, h: self.h, kanal: 3, data })
    }

    pub fn jpeg(&self, mutu: u8) -> Option<Vec<u8>> {
        self.jpeg_icc(mutu, None)
    }

    pub fn jpeg_icc(&self, mutu: u8, icc: Option<&[u8]>) -> Option<Vec<u8>> {
        let mut o = vec![];
        let mut e = jpeg_encoder::Encoder::new(&mut o, mutu);
        if let Some(p) = icc {
            let _ = e.add_icc_profile(p);
        }
        e.set_progressive(true);
        e.set_optimized_huffman_tables(true);
        let t = if self.kanal == 1 { jpeg_encoder::ColorType::Luma } else { jpeg_encoder::ColorType::Rgb };
        e.encode(&self.data, u16::try_from(self.w).ok()?, u16::try_from(self.h).ok()?, t).ok()?;
        Some(o)
    }

    /// Potongan w x h yang paling ramai (biasanya berisi teks), untuk contoh keterbacaan.
    pub fn potong_ramai(&self, w: u32, h: u32) -> Piksel {
        let (w, h, k) = (w.min(self.w), h.min(self.h), self.kanal as usize);
        let nilai = |x: u32, y: u32| self.data[(y as usize * self.w as usize + x as usize) * k] as i32;
        let (mut baik, mut di) = (-1i64, (0, 0));
        for yi in 0..=12 {
            for xi in 0..=4 {
                let (x0, y0) = ((self.w - w) * xi / 4, (self.h - h) * yi / 12);
                let mut s = 0i64;
                for y in (y0..y0 + h).step_by(2) {
                    for x in x0..x0 + w - 1 {
                        s += ((nilai(x, y) - nilai(x + 1, y)).abs() > 24) as i64;
                    }
                }
                if s > baik {
                    (baik, di) = (s, (x0, y0));
                }
            }
        }
        let mut data = Vec::with_capacity(w as usize * h as usize * k);
        for y in di.1..di.1 + h {
            let a = (y as usize * self.w as usize + di.0 as usize) * k;
            data.extend_from_slice(&self.data[a..a + w as usize * k]);
        }
        Piksel { w, h, kanal: self.kanal, data }
    }
}

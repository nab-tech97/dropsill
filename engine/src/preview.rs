//! Small pictures of PDF pages, so that people can see which pages they pick.
use hayro::{hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE};
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use jpeg_encoder::{ColorType, Encoder};

pub struct Preview(Pdf);

impl Preview {
    pub fn open(b: Vec<u8>) -> Option<Preview> {
        Pdf::new(b).ok().map(Preview)
    }
    pub fn pages(&self) -> usize {
        self.0.pages().len()
    }
    /// The page as a JPEG that fits in a square of this many pixels
    pub fn jpeg(&self, page: usize, side: u16) -> Option<Vec<u8>> {
        let page = self.0.pages().get(page)?;
        let (w, h) = page.render_dimensions();
        let f = side as f32 / w.max(h);
        if !f.is_finite() || w * f < 1.0 || h * f < 1.0 {
            return None;
        }
        let size = PixmapSettings { x_scale: f, y_scale: f, bg_color: WHITE };
        let p = render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &size);
        let mut b = vec![];
        Encoder::new(&mut b, 80).encode(p.data_as_u8_slice(), p.width(), p.height(), ColorType::Rgba).ok()?;
        Some(b)
    }
}

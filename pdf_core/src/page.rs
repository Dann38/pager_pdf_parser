use crate::objects::dict::PdfDict;

#[derive(Debug, Clone)]
pub struct Page {
    pub number: u32,
    pub media_box: Rect,
    pub crop_box: Option<Rect>,
    pub rotation: u16,
    pub resources: Option<PdfDict>,
    /// Decoded content stream bytes for this page (None if the page has no
    /// content or the stream could not be decoded).
    pub contents: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Page {
    pub fn width(&self) -> f64 {
        self.media_box.x1 - self.media_box.x0
    }

    pub fn height(&self) -> f64 {
        self.media_box.y1 - self.media_box.y0
    }

    /// Returns the CropBox if defined, falling back to the MediaBox.
    pub fn crop_box(&self) -> Rect {
        self.crop_box.unwrap_or(self.media_box)
    }
}

impl Rect {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
}

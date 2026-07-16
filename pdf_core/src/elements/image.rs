/// Image element extracted from a PDF page content stream.
///
/// Produced when a `Do` operator invokes an XObject that corresponds to an
/// image resource (subtype `Image`).
#[derive(Debug, Clone)]
pub struct ImageElement {
    /// Raw decoded image data (pixel content after decompression).
    pub image_data: Vec<u8>,

    /// Image width in pixels.
    pub width: u32,

    /// Image height in pixels.
    pub height: u32,

    /// Bits per component: `1`, `2`, `4`, `8`, or `16`.
    pub bits_per_component: u8,

    /// Color space name (e.g. `"DeviceRGB"`, `"DeviceGray"`, `"DeviceCMYK"`).
    pub color_space: String,

    /// Compression filter name (e.g. `"DCTDecode"`, `"FlateDecode"`).
    pub filter: String,

    /// Current transformation matrix at the time of the `Do` operator — 6
    /// values `[a, b, c, d, e, f]`.
    ///
    /// ```text
    /// [a b 0]
    /// [c d 0]
    /// [e f 1]
    /// ```
    pub ctm: [f64; 6],

    /// Bounding box of the image on the page `(x0, y0, x1, y1)` in page
    /// coordinates.
    pub bbox: (f64, f64, f64, f64),
}

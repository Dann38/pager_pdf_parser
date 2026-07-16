/// Text element extracted from a PDF page content stream.
///
/// Represents a single text show operation (`Tj`, `TJ`, `'`, `"`) rendered
/// with a specific font, size, color, and transformation matrix.
#[derive(Debug, Clone)]
pub struct TextElement {
    /// The extracted text string (decoded from PDF string encoding).
    pub text: String,

    /// The name of the font used (from the `Tf` operator, e.g. "/F1").
    pub font_name: Option<String>,

    /// The font size in user space units (from `Tf`).
    pub font_size: f64,

    /// RGB color of the text (0.0..1.0 per channel).
    pub color: (f64, f64, f64),

    /// The text matrix (`Tm`) — 6 values `[a, b, c, d, e, f]`.
    ///
    /// This matrix transforms text coordinates to user space:
    /// ```text
    /// [a b 0]
    /// [c d 0]
    /// [e f 1]
    /// ```
    pub matrix: [f64; 6],

    /// Bounding box `(x0, y0, x1, y1)` in page coordinates.
    pub bbox: (f64, f64, f64, f64),

    /// Position of the text baseline start `(x, y)` in page coordinates.
    ///
    /// Derived from the translation components `(e, f)` of the text matrix.
    pub position: (f64, f64),
}

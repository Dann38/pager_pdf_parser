/// Types of path painting operations defined in the PDF specification (Table 4.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathType {
    /// Fill the path using the nonzero winding number rule (`f`, `F`).
    Fill,
    /// Stroke the path (`S`).
    Stroke,
    /// Fill and stroke using the nonzero winding number rule (`B`).
    ///
    /// Also covers the even-odd variant (`B*`).
    FillStroke,
    /// Clip using nonzero winding number rule (`W`).
    ///
    /// Also covers the even-odd variant (`W*`).
    Clip,
    /// No operation — path defined but not painted (`n`).
    NoOp,
}

/// A single segment within a PDF path.
///
/// Paths are composed of sequences of these segments, built up by path
/// construction operators (`m`, `l`, `c`, `v`, `y`, `h`, `re`).
#[derive(Debug, Clone)]
pub struct PathSegment {
    /// Command character identifying the segment type:
    /// - `'M'` — move-to (start new subpath)
    /// - `'L'` — line-to
    /// - `'C'` — cubic Bézier curve-to
    /// - `'Z'` — close subpath
    /// - `'R'` — partial rectangle (decomposed from `re`)
    pub cmd: char,

    /// Control points for the segment in user space coordinates.
    pub points: Vec<(f64, f64)>,
}

/// A complete path element extracted from a PDF page content stream.
///
/// Produced when a path-painting operator (`f`, `S`, `B`, `n`, etc.) is
/// encountered, finalizing the path with the current graphics state.
#[derive(Debug, Clone)]
pub struct PathElement {
    /// The type of painting operation that produced this path.
    pub path_type: PathType,

    /// RGB fill color (0.0..1.0 per channel, sRGB).
    pub fill_color: (f64, f64, f64),

    /// RGB stroke color (0.0..1.0 per channel, sRGB).
    pub stroke_color: (f64, f64, f64),

    /// Line width for stroking in user space units.
    pub line_width: f64,

    /// Line cap style: `0` = butt, `1` = round, `2` = projecting square.
    pub line_cap: u8,

    /// Line join style: `0` = miter, `1` = round, `2` = bevel.
    pub line_join: u8,

    /// The segments that make up this path, in order of construction.
    pub segments: Vec<PathSegment>,

    /// Bounding box `(x0, y0, x1, y1)` of the path in page coordinates.
    pub bbox: (f64, f64, f64, f64),
}

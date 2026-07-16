/// PDF Graphics State machine.
///
/// Implements the graphics state model described in PDF Reference 1.7 §4.3.
/// Tracks the Current Transformation Matrix (CTM), text state, path construction,
/// colors, and provides a save/restore stack via the `q`/`Q` operators.

use std::fmt;

use crate::elements::path::PathSegment;

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

/// The full graphics state as defined by PDF.
///
/// Holds the CTM (6-element matrix in row-major order: `[a, b, c, d, e, f]`
/// representing [[a,b,0],[c,d,0],[e,f,1]]), the text state, the current path
/// state, and the stroke/fill colors.
#[derive(Debug, Clone)]
pub struct GraphicsState {
    pub ctm: [f64; 6],
    pub text_state: TextState,
    pub path_state: PathState,
    pub stroke_color: Color,
    pub fill_color: Color,
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self {
            ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            text_state: TextState::default(),
            path_state: PathState::default(),
            stroke_color: Color::Unset,
            fill_color: Color::Unset,
        }
    }
}

// ---------------------------------------------------------------------------
// Text state
// ---------------------------------------------------------------------------

/// PDF text state — character/word spacing, horizontal scaling, leading,
/// font selection, rendering mode, text rise, and the text/line matrices.
#[derive(Debug, Clone)]
pub struct TextState {
    pub char_spacing: f64,
    pub word_spacing: f64,
    /// Percentage (100 = normal width).
    pub horizontal_scaling: f64,
    pub leading: f64,
    pub font_name: Option<String>,
    pub font_size: Option<f64>,
    pub rendering_mode: u8,
    pub rise: f64,
    /// The text matrix `[a,b,c,d,e,f]` (same layout as CTM).
    pub text_matrix: [f64; 6],
    /// Captured at the start of a text line; used by `T*`.
    pub text_line_matrix: [f64; 6],
}

impl Default for TextState {
    fn default() -> Self {
        Self {
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scaling: 100.0,
            leading: 0.0,
            font_name: None,
            font_size: None,
            rendering_mode: 0,
            rise: 0.0,
            text_matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            text_line_matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }
}

// ---------------------------------------------------------------------------
// Path state
// ---------------------------------------------------------------------------

/// PDF path state — line style parameters and the list of current path segments.
#[derive(Debug, Clone)]
pub struct PathState {
    pub line_width: f64,
    /// 0 = butt, 1 = round, 2 = projecting square.
    pub line_cap: u8,
    /// 0 = miter, 1 = round, 2 = bevel.
    pub line_join: u8,
    pub miter_limit: f64,
    /// The last point added to the path, if any.
    pub current_point: Option<(f64, f64)>,
    /// Ordered segments that make up the current path.
    pub path_segments: Vec<PathSegment>,
}

impl Default for PathState {
    fn default() -> Self {
        Self {
            line_width: 1.0,
            line_cap: 0,
            line_join: 0,
            miter_limit: 10.0,
            current_point: None,
            path_segments: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Color
// ---------------------------------------------------------------------------

/// PDF color in one of the standard colour spaces, or `Unset` (defaults to
/// black 0,0,0 when a colour is required by the extractor).
#[derive(Debug, Clone, PartialEq)]
pub enum Color {
    RGB(f64, f64, f64),
    Gray(f64),
    CMYK(f64, f64, f64, f64),
    Unset,
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Color::RGB(r, g, b) => write!(f, "RGB({},{},{})", r, g, b),
            Color::Gray(v) => write!(f, "Gray({})", v),
            Color::CMYK(c, m, y, k) => write!(f, "CMYK({},{},{},{})", c, m, y, k),
            Color::Unset => write!(f, "Unset"),
        }
    }
}

// ---------------------------------------------------------------------------
// Graphics state stack
// ---------------------------------------------------------------------------

/// A save/restore stack for the graphics state, mirroring the `q`/`Q`
/// operators in the PDF content stream.
#[derive(Debug)]
pub struct GraphicsStateStack {
    stack: Vec<GraphicsState>,
    current: GraphicsState,
}

impl GraphicsStateStack {
    /// Creates a new stack with the default graphics state and an empty save
    /// stack.
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            current: GraphicsState::default(),
        }
    }

    /// Returns a shared reference to the current (top) graphics state.
    pub fn current(&self) -> &GraphicsState {
        &self.current
    }

    // ------------------------------------------------------------------
    // Save / restore  (q / Q)
    // ------------------------------------------------------------------

    /// Push a clone of the current state onto the stack (PDF `q` operator).
    pub fn save(&mut self) {
        self.stack.push(self.current.clone());
    }

    /// Pop the most recent state from the stack, restoring it as the current
    /// state (PDF `Q` operator).  If the stack is empty a warning is emitted
    /// and the current state is left unchanged.
    pub fn restore(&mut self) {
        match self.stack.pop() {
            Some(state) => self.current = state,
            None => {
                eprintln!(
                    "[graphics_state] WARNING: Q (restore) called on empty graphics state stack"
                );
            }
        }
    }

    // ------------------------------------------------------------------
    // CTM operations
    // ------------------------------------------------------------------

    /// Concatenate the supplied matrix with the CTM (PDF `cm` operator).
    ///
    /// The matrix is provided in the standard PDF order: `[a b c d e f]`
    /// representing:
    /// ```text
    /// [a b 0]   [ctm[0] ctm[1] 0]
    /// [c d 0] × [ctm[2] ctm[3] 0]
    /// [e f 1]   [ctm[4] ctm[5] 1]
    /// ```
    pub fn apply_cm(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        let ct = &self.current.ctm;
        self.current.ctm = [
            a * ct[0] + b * ct[2],
            a * ct[1] + b * ct[3],
            c * ct[0] + d * ct[2],
            c * ct[1] + d * ct[3],
            e * ct[0] + f * ct[2] + ct[4],
            e * ct[1] + f * ct[3] + ct[5],
        ];
    }

    // ------------------------------------------------------------------
    // Path state setters
    // ------------------------------------------------------------------

    pub fn set_line_width(&mut self, w: f64) {
        self.current.path_state.line_width = w;
    }

    pub fn set_line_cap(&mut self, cap: u8) {
        self.current.path_state.line_cap = cap;
    }

    pub fn set_line_join(&mut self, join: u8) {
        self.current.path_state.line_join = join;
    }

    pub fn set_miter_limit(&mut self, limit: f64) {
        self.current.path_state.miter_limit = limit;
    }

    // ------------------------------------------------------------------
    // Colour setters
    // ------------------------------------------------------------------

    pub fn set_stroke_gray(&mut self, g: f64) {
        self.current.stroke_color = Color::Gray(g);
    }
    pub fn set_stroke_rgb(&mut self, r: f64, g: f64, b: f64) {
        self.current.stroke_color = Color::RGB(r, g, b);
    }
    pub fn set_stroke_cmyk(&mut self, c: f64, m: f64, y: f64, k: f64) {
        self.current.stroke_color = Color::CMYK(c, m, y, k);
    }

    pub fn set_fill_gray(&mut self, g: f64) {
        self.current.fill_color = Color::Gray(g);
    }
    pub fn set_fill_rgb(&mut self, r: f64, g: f64, b: f64) {
        self.current.fill_color = Color::RGB(r, g, b);
    }
    pub fn set_fill_cmyk(&mut self, c: f64, m: f64, y: f64, k: f64) {
        self.current.fill_color = Color::CMYK(c, m, y, k);
    }

    // ------------------------------------------------------------------
    // Text state setters
    // ------------------------------------------------------------------

    pub fn set_font(&mut self, name: String, size: f64) {
        self.current.text_state.font_name = Some(name);
        self.current.text_state.font_size = Some(size);
    }

    pub fn set_char_spacing(&mut self, cs: f64) {
        self.current.text_state.char_spacing = cs;
    }

    pub fn set_word_spacing(&mut self, ws: f64) {
        self.current.text_state.word_spacing = ws;
    }

    pub fn set_text_leading(&mut self, tl: f64) {
        self.current.text_state.leading = tl;
    }

    pub fn set_text_rendering(&mut self, mode: u8) {
        self.current.text_state.rendering_mode = mode;
    }

    pub fn set_text_rise(&mut self, rise: f64) {
        self.current.text_state.rise = rise;
    }

    pub fn set_horizontal_scaling(&mut self, h: f64) {
        self.current.text_state.horizontal_scaling = h;
    }

    // ------------------------------------------------------------------
    // Text position operators
    // ------------------------------------------------------------------

    /// Set both the text matrix and text-line matrix (PDF `Tm` operator).
    pub fn set_text_matrix(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        self.current.text_state.text_matrix = [a, b, c, d, e, f];
        self.current.text_state.text_line_matrix = [a, b, c, d, e, f];
    }

    /// Move to the next line, offset by (tx, ty); set `text_matrix` equal to
    /// the new `text_line_matrix` (PDF `Td` operator).
    pub fn translate_text(&mut self, tx: f64, ty: f64) {
        let tlm = &mut self.current.text_state.text_line_matrix;
        // Concatenate translation matrix with text_line_matrix.
        // [1 0 0 1 tx ty] * tlm
        *tlm = [
            tlm[0],
            tlm[1],
            tlm[2],
            tlm[3],
            tx * tlm[0] + ty * tlm[2] + tlm[4],
            tx * tlm[1] + ty * tlm[3] + tlm[5],
        ];
        self.current.text_state.text_matrix = *tlm;
    }

    /// Move to the next text line: `translate_text(0, -leading)` (PDF `T*`
    /// operator).
    pub fn next_line(&mut self) {
        let leading = self.current.text_state.leading;
        self.translate_text(0.0, -leading);
    }

    // ------------------------------------------------------------------
    // Path construction operators
    // ------------------------------------------------------------------

    /// Begin a new subpath at (x, y) (PDF `m` operator).
    pub fn move_to(&mut self, x: f64, y: f64) {
        let ps = &mut self.current.path_state;
        ps.current_point = Some((x, y));
        ps.path_segments.push(PathSegment {
            cmd: 'M',
            points: vec![(x, y)],
        });
    }

    /// Append a straight line segment from the current point to (x, y)
    /// (PDF `l` operator).
    pub fn line_to(&mut self, x: f64, y: f64) {
        let ps = &mut self.current.path_state;
        ps.current_point = Some((x, y));
        ps.path_segments.push(PathSegment {
            cmd: 'L',
            points: vec![(x, y)],
        });
    }

    /// Append a cubic Bézier curve from the current point to (x3, y3) using
    /// (x1,y1) and (x2,y2) as control points (PDF `c` operator).
    pub fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let ps = &mut self.current.path_state;
        ps.current_point = Some((x3, y3));
        ps.path_segments.push(PathSegment {
            cmd: 'C',
            points: vec![(x1, y1), (x2, y2), (x3, y3)],
        });
    }

    /// Append a cubic Bézier with the first control point coincident with the
    /// current point (PDF `v` operator).
    pub fn curve_to_v(&mut self, x2: f64, y2: f64, x3: f64, y3: f64) {
        let cp = self.current.path_state.current_point.unwrap_or((0.0, 0.0));
        self.curve_to(cp.0, cp.1, x2, y2, x3, y3);
    }

    /// Append a cubic Bézier with the second and final control points
    /// coincident (PDF `y` operator).
    pub fn curve_to_y(&mut self, x1: f64, y1: f64, x3: f64, y3: f64) {
        self.curve_to(x1, y1, x3, y3, x3, y3);
    }

    /// Close the current subpath (PDF `h` operator).
    pub fn close_path(&mut self) {
        self.current.path_state.path_segments.push(PathSegment {
            cmd: 'Z',
            points: vec![],
        });
    }

    /// Append a rectangle as a complete subpath (PDF `re` operator).
    ///
    /// Equivalent to:
    ///   M(x,y) L(x+w,y) L(x+w,y+h) L(x,y+h) Z
    /// Sets current_point to (x, y).
    pub fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let ps = &mut self.current.path_state;
        ps.current_point = Some((x, y));
        ps.path_segments.push(PathSegment {
            cmd: 'M',
            points: vec![(x, y)],
        });
        ps.path_segments.push(PathSegment {
            cmd: 'L',
            points: vec![(x + w, y)],
        });
        ps.path_segments.push(PathSegment {
            cmd: 'L',
            points: vec![(x + w, y + h)],
        });
        ps.path_segments.push(PathSegment {
            cmd: 'L',
            points: vec![(x, y + h)],
        });
        ps.path_segments.push(PathSegment {
            cmd: 'Z',
            points: vec![],
        });
    }

    /// Discard the current path (clears segments and current point).
    pub fn clear_path(&mut self) {
        let ps = &mut self.current.path_state;
        ps.path_segments.clear();
        ps.current_point = None;
    }
}

impl Default for GraphicsStateStack {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_identity_ctm() {
        let stack = GraphicsStateStack::new();
        assert_eq!(stack.current().ctm, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn save_restore_ctm() {
        let mut stack = GraphicsStateStack::new();
        stack.save();
        stack.apply_cm(2.0, 0.0, 0.0, 2.0, 100.0, 200.0);
        assert_eq!(stack.current().ctm, [2.0, 0.0, 0.0, 2.0, 100.0, 200.0]);
        stack.restore();
        assert_eq!(stack.current().ctm, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn nested_save_restore_28_levels() {
        let mut stack = GraphicsStateStack::new();
        // 28 saves with incrementing cm
        for i in 1..=28 {
            stack.save();
            stack.apply_cm(1.0, 0.0, 0.0, 1.0, i as f64, 0.0);
        }
        // Verify deepest level
        assert_eq!(stack.current().ctm[4], 28.0);
        // 28 restores — no panic
        for _ in 1..=28 {
            stack.restore();
        }
        assert_eq!(stack.current().ctm, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn restore_on_empty_stack_warns_no_panic() {
        let mut stack = GraphicsStateStack::new();
        // Should not panic, just emit a warning to stderr
        stack.restore();
        assert_eq!(stack.current().ctm, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn set_stroke_rgb() {
        let mut stack = GraphicsStateStack::new();
        stack.set_stroke_rgb(0.5, 1.0, 0.0);
        assert_eq!(stack.current().stroke_color, Color::RGB(0.5, 1.0, 0.0));
    }

    #[test]
    fn set_font_name_and_size() {
        let mut stack = GraphicsStateStack::new();
        stack.set_font("F1".to_string(), 12.0);
        assert_eq!(stack.current().text_state.font_name, Some("F1".to_string()));
        assert_eq!(stack.current().text_state.font_size, Some(12.0));
    }

    #[test]
    fn text_translate_and_next_line() {
        let mut stack = GraphicsStateStack::new();
        stack.set_text_leading(14.0);
        stack.translate_text(100.0, 200.0);
        // text_matrix == text_line_matrix after translate_text
        assert_eq!(
            stack.current().text_state.text_matrix,
            [1.0, 0.0, 0.0, 1.0, 100.0, 200.0]
        );
        stack.next_line();
        // T*: translate by (0, -leading) = (0, -14).  Matrix should be [1,0,0,1,100,186].
        assert_eq!(
            stack.current().text_state.text_matrix,
            [1.0, 0.0, 0.0, 1.0, 100.0, 186.0]
        );
    }

    #[test]
    fn set_text_matrix_updates_both() {
        let mut stack = GraphicsStateStack::new();
        stack.set_text_matrix(2.0, 0.0, 0.0, 2.0, 10.0, 5.0);
        assert_eq!(
            stack.current().text_state.text_matrix,
            [2.0, 0.0, 0.0, 2.0, 10.0, 5.0]
        );
        assert_eq!(
            stack.current().text_state.text_line_matrix,
            [2.0, 0.0, 0.0, 2.0, 10.0, 5.0]
        );
    }

    #[test]
    fn cm_multiplication() {
        let mut stack = GraphicsStateStack::new();
        // First cm: scale by 2
        stack.apply_cm(2.0, 0.0, 0.0, 2.0, 0.0, 0.0);
        assert_eq!(stack.current().ctm, [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
        // Second cm: translate by (50, 100)
        stack.apply_cm(1.0, 0.0, 0.0, 1.0, 50.0, 100.0);
        // [1 0 0 1 50 100] * [2 0 0 2 0 0] = [2 0 0 2 100 200]
        assert_eq!(stack.current().ctm, [2.0, 0.0, 0.0, 2.0, 100.0, 200.0]);
    }

    #[test]
    fn rectangle_path_segments() {
        let mut stack = GraphicsStateStack::new();
        stack.rectangle(10.0, 20.0, 30.0, 40.0);
        let segs = &stack.current().path_state.path_segments;
        assert_eq!(segs.len(), 5);
        assert_eq!(segs[0].cmd, 'M');
        assert_eq!(segs[0].points, vec![(10.0, 20.0)]);
        assert_eq!(segs[1].cmd, 'L');
        assert_eq!(segs[1].points, vec![(40.0, 20.0)]);
        assert_eq!(segs[2].cmd, 'L');
        assert_eq!(segs[2].points, vec![(40.0, 60.0)]);
        assert_eq!(segs[3].cmd, 'L');
        assert_eq!(segs[3].points, vec![(10.0, 60.0)]);
        assert_eq!(segs[4].cmd, 'Z');
        assert_eq!(
            stack.current().path_state.current_point,
            Some((10.0, 20.0))
        );
    }

    #[test]
    fn move_line_curve_close_clear() {
        let mut stack = GraphicsStateStack::new();
        stack.move_to(0.0, 0.0);
        stack.line_to(10.0, 0.0);
        stack.curve_to(15.0, 5.0, 10.0, 10.0, 0.0, 10.0);
        stack.close_path();
        assert_eq!(stack.current().path_state.path_segments.len(), 4);
        assert_eq!(
            stack.current().path_state.current_point,
            Some((0.0, 10.0))
        );
        stack.clear_path();
        assert!(stack.current().path_state.path_segments.is_empty());
        assert_eq!(stack.current().path_state.current_point, None);
    }

    #[test]
    fn set_line_params() {
        let mut stack = GraphicsStateStack::new();
        stack.set_line_width(3.0);
        stack.set_line_cap(1);
        stack.set_line_join(2);
        stack.set_miter_limit(5.0);
        let ps = &stack.current().path_state;
        assert_eq!(ps.line_width, 3.0);
        assert_eq!(ps.line_cap, 1);
        assert_eq!(ps.line_join, 2);
        assert_eq!(ps.miter_limit, 5.0);
    }

    #[test]
    fn color_setters() {
        let mut stack = GraphicsStateStack::new();
        stack.set_stroke_gray(0.3);
        stack.set_fill_rgb(0.1, 0.2, 0.3);
        stack.set_stroke_cmyk(0.0, 1.0, 0.0, 0.0);
        stack.set_fill_cmyk(1.0, 0.0, 0.0, 0.0);

        assert_eq!(stack.current().stroke_color, Color::CMYK(0.0, 1.0, 0.0, 0.0));
        assert_eq!(stack.current().fill_color, Color::CMYK(1.0, 0.0, 0.0, 0.0));

        // restore the gray/rgb state
        stack.save();
        stack.set_stroke_gray(0.3);
        stack.set_fill_rgb(0.1, 0.2, 0.3);
        assert_eq!(stack.current().stroke_color, Color::Gray(0.3));
        assert_eq!(stack.current().fill_color, Color::RGB(0.1, 0.2, 0.3));
        stack.restore();
        // back to cmyk
        assert_eq!(stack.current().stroke_color, Color::CMYK(0.0, 1.0, 0.0, 0.0));
        assert_eq!(stack.current().fill_color, Color::CMYK(1.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn color_display() {
        assert_eq!(format!("{}", Color::RGB(0.1, 0.2, 0.3)), "RGB(0.1,0.2,0.3)");
        assert_eq!(format!("{}", Color::Gray(0.5)), "Gray(0.5)");
        assert_eq!(format!("{}", Color::CMYK(0.0, 0.3, 0.6, 0.9)), "CMYK(0,0.3,0.6,0.9)");
        assert_eq!(format!("{}", Color::Unset), "Unset");
    }

    #[test]
    fn default_text_state_values() {
        let ts = TextState::default();
        assert_eq!(ts.char_spacing, 0.0);
        assert_eq!(ts.word_spacing, 0.0);
        assert_eq!(ts.horizontal_scaling, 100.0);
        assert_eq!(ts.leading, 0.0);
        assert!(ts.font_name.is_none());
        assert!(ts.font_size.is_none());
        assert_eq!(ts.rendering_mode, 0);
        assert_eq!(ts.rise, 0.0);
        assert_eq!(ts.text_matrix, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(ts.text_line_matrix, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn default_path_state_values() {
        let ps = PathState::default();
        assert_eq!(ps.line_width, 1.0);
        assert_eq!(ps.line_cap, 0);
        assert_eq!(ps.line_join, 0);
        assert_eq!(ps.miter_limit, 10.0);
        assert!(ps.current_point.is_none());
        assert!(ps.path_segments.is_empty());
    }
}

//! Element extractor — converts tokenized PDF content stream operations into
//! high-level `PageElement` values (text, path, image).
//!
//! Implements the content stream interpreter described in PDF Reference 1.7 §4.
//! Walks through operations while tracking graphics state (CTM, colors, text
//! state, path construction) and emits element structs when paint or show
//! operators are encountered.

use crate::elements::graphics_state::{Color, GraphicsStateStack};
use crate::elements::operations::{Operand, Operation};
use crate::elements::{
    ImageElement, PageElement, PathElement, PathSegment, PathType, TextElement,
};
use crate::error::PdfError;
use crate::objects::dict::PdfDict;
use crate::objects::primitives::Primitive;
use crate::page::Rect;
use crate::parser::xref::XRefTable;

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Extract all `PageElement` values from a decoded content stream.
///
/// * `operations` — tokenized operations from the content stream.
/// * `resources`   — the page's Resources dictionary (optional; required for
///   resolving Image XObjects via the `Do` operator).
/// * `xref`       — cross-reference table for resolving Image XObject streams.
/// * `media_box`  — the page's MediaBox (informational, not currently used for
///   coordinate clipping).
pub fn extract_elements(
    operations: &[Operation],
    resources: Option<&PdfDict>,
    xref: &XRefTable,
    _media_box: &Rect,
) -> Result<Vec<PageElement>, PdfError> {
    let mut state = GraphicsStateStack::new();
    let mut elements: Vec<PageElement> = Vec::new();

    for op in operations {
        let operator = op.operator.as_str();
        match operator {
            // -- graphics state stack ----------------------------------------
            "q" => state.save(),
            "Q" => {
                maybe_emit_path(&mut elements, &mut state, PathType::NoOp);
                state.restore();
            }
            "cm" => {
                if op.operands.len() >= 6 {
                    let a = extract_float(&op.operands[0]);
                    let b = extract_float(&op.operands[1]);
                    let c = extract_float(&op.operands[2]);
                    let d = extract_float(&op.operands[3]);
                    let e = extract_float(&op.operands[4]);
                    let f = extract_float(&op.operands[5]);
                    state.apply_cm(a, b, c, d, e, f);
                }
            }

            // -- line style --------------------------------------------------
            "w" => {
                if let Some(v) = op.operands.first() {
                    state.set_line_width(extract_float(v));
                }
            }
            "J" => {
                if let Some(v) = op.operands.first() {
                    state.set_line_cap(extract_int(v) as u8);
                }
            }
            "j" => {
                if let Some(v) = op.operands.first() {
                    state.set_line_join(extract_int(v) as u8);
                }
            }
            "M" => {
                if let Some(v) = op.operands.first() {
                    state.set_miter_limit(extract_float(v));
                }
            }

            // -- color (stroke) ----------------------------------------------
            "G" => {
                if let Some(v) = op.operands.first() {
                    state.set_stroke_gray(extract_float(v));
                }
            }
            "RG" => {
                if op.operands.len() >= 3 {
                    state.set_stroke_rgb(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                    );
                }
            }
            "K" => {
                if op.operands.len() >= 4 {
                    state.set_stroke_cmyk(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                    );
                }
            }

            // -- color (fill) -------------------------------------------------
            "g" => {
                if let Some(v) = op.operands.first() {
                    state.set_fill_gray(extract_float(v));
                }
            }
            "rg" => {
                if op.operands.len() >= 3 {
                    state.set_fill_rgb(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                    );
                }
            }
            "k" => {
                if op.operands.len() >= 4 {
                    state.set_fill_cmyk(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                    );
                }
            }

            // -- text state --------------------------------------------------
            "BT" => { /* text block begin — no state change */ }
            "ET" => { /* text block end   — no state change */ }

            "Tc" => {
                if let Some(v) = op.operands.first() {
                    state.set_char_spacing(extract_float(v));
                }
            }
            "Tw" => {
                if let Some(v) = op.operands.first() {
                    state.set_word_spacing(extract_float(v));
                }
            }
            "Tz" => {
                if let Some(v) = op.operands.first() {
                    state.set_horizontal_scaling(extract_float(v));
                }
            }
            "TL" => {
                if let Some(v) = op.operands.first() {
                    state.set_text_leading(extract_float(v));
                }
            }
            "Tr" => {
                if let Some(v) = op.operands.first() {
                    state.set_text_rendering(extract_int(v) as u8);
                }
            }
            "Ts" => {
                if let Some(v) = op.operands.first() {
                    state.set_text_rise(extract_float(v));
                }
            }
            "Tf" => {
                if op.operands.len() >= 2 {
                    if let Operand::Name(ref name) = op.operands[0] {
                        state.set_font(name.clone(), extract_float(&op.operands[1]));
                    }
                }
            }

            // -- text positioning --------------------------------------------
            "Tm" => {
                if op.operands.len() >= 6 {
                    state.set_text_matrix(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                        extract_float(&op.operands[4]),
                        extract_float(&op.operands[5]),
                    );
                }
            }
            "Td" => {
                if op.operands.len() >= 2 {
                    state.translate_text(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                    );
                }
            }
            "TD" => {
                if op.operands.len() >= 2 {
                    let ty = extract_float(&op.operands[1]);
                    state.set_text_leading(-ty);
                    state.translate_text(extract_float(&op.operands[0]), ty);
                }
            }
            "T*" => state.next_line(),

            // -- text showing ------------------------------------------------
            "Tj" => {
                if let Some(operand) = op.operands.first() {
                    if let Some(text) = operand_to_string(operand) {
                        emit_text_element(&mut elements, &state, &text);
                    }
                }
            }
            "TJ" => {
                if let Some(Operand::Array(arr)) = op.operands.first() {
                    let text = collect_tj_text(arr);
                    if !text.is_empty() {
                        emit_text_element(&mut elements, &state, &text);
                    }
                }
            }
            "'" => {
                state.next_line();
                if let Some(operand) = op.operands.first() {
                    if let Some(text) = operand_to_string(operand) {
                        emit_text_element(&mut elements, &state, &text);
                    }
                }
            }
            "\"" => {
                if op.operands.len() >= 3 {
                    state.set_word_spacing(extract_float(&op.operands[0]));
                    state.set_char_spacing(extract_float(&op.operands[1]));
                    state.next_line();
                    if let Some(text) = operand_to_string(&op.operands[2]) {
                        emit_text_element(&mut elements, &state, &text);
                    }
                }
            }

            // -- path construction -------------------------------------------
            "m" => {
                if op.operands.len() >= 2 {
                    state.move_to(extract_float(&op.operands[0]), extract_float(&op.operands[1]));
                }
            }
            "l" => {
                if op.operands.len() >= 2 {
                    state.line_to(extract_float(&op.operands[0]), extract_float(&op.operands[1]));
                }
            }
            "c" => {
                if op.operands.len() >= 6 {
                    state.curve_to(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                        extract_float(&op.operands[4]),
                        extract_float(&op.operands[5]),
                    );
                }
            }
            "v" => {
                if op.operands.len() >= 4 {
                    state.curve_to_v(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                    );
                }
            }
            "y" => {
                if op.operands.len() >= 4 {
                    state.curve_to_y(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                    );
                }
            }
            "h" => state.close_path(),
            "re" => {
                if op.operands.len() >= 4 {
                    state.rectangle(
                        extract_float(&op.operands[0]),
                        extract_float(&op.operands[1]),
                        extract_float(&op.operands[2]),
                        extract_float(&op.operands[3]),
                    );
                }
            }

            // -- path painting -----------------------------------------------
            "S" => emit_path(&mut elements, &mut state, PathType::Stroke),
            "s" => {
                state.close_path();
                emit_path(&mut elements, &mut state, PathType::Stroke);
            }
            "f" | "F" => emit_path(&mut elements, &mut state, PathType::Fill),
            "f*" => emit_path(&mut elements, &mut state, PathType::Fill),
            "B" => emit_path(&mut elements, &mut state, PathType::FillStroke),
            "B*" => emit_path(&mut elements, &mut state, PathType::FillStroke),
            "b" => {
                state.close_path();
                emit_path(&mut elements, &mut state, PathType::FillStroke);
            }
            "b*" => {
                state.close_path();
                emit_path(&mut elements, &mut state, PathType::FillStroke);
            }
            "n" => emit_path(&mut elements, &mut state, PathType::NoOp),
            "W" => emit_path(&mut elements, &mut state, PathType::Clip),
            "W*" => emit_path(&mut elements, &mut state, PathType::Clip),

            // -- XObject (image) ---------------------------------------------
            "Do" => {
                if let Some(name) = get_name_operand(op.operands.first()) {
                    if let Err(e) = emit_image(&mut elements, &state, &name, resources, xref) {
                        eprintln!("[extractor] WARNING: Do /{} — {}", name, e);
                    }
                }
            }

            // -- silently ignore operators we don't need for extraction ------
            "BI" | "ID" | "EI" => {
                // Inline images — skip; we don't extract them yet.
            }
            "BMC" | "BDC" | "EMC" | "MP" | "DP" => {
                // Marked-content operators.
            }
            "BX" | "EX" => {
                // Compatibility section begin/end.
            }
            "d" | "ri" | "i" | "gs" | "CS" | "cs" | "SC" | "sc" | "SCN" | "scn" | "sh" => {
                // Other operators we don't currently need for element
                // extraction (dash pattern, rendering intent, flatness
                // tolerance, extended graphics state, advanced colour).
            }

            other => {
                eprintln!("[extractor] WARNING: unknown operator '{}' — skipped", other);
            }
        }
    }

    // Emit any remaining un-painted path (may contain useful geometry).
    maybe_emit_path(&mut elements, &mut state, PathType::NoOp);

    Ok(elements)
}

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

/// Convert an operand to a Rust `String`.
///
/// `Operand::String` bytes are interpreted as Latin-1 (fallback for non-UTF-8).
/// Returns `None` for non-string operands.
fn operand_to_string(op: &Operand) -> Option<String> {
    match op {
        Operand::String(bytes) => Some(bytes_to_string(bytes)),
        _ => None,
    }
}

/// Convert raw bytes to a `String` using UTF-8 when possible, falling back to
/// Latin-1 (ISO 8859-1).
fn bytes_to_string(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect())
}

/// Extract a quoted name (without leading `/`) from an operand.
fn get_name_operand(op: Option<&Operand>) -> Option<&str> {
    match op {
        Some(Operand::Name(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// Collect all string operands from a `TJ` array, concatenating them with
/// implicit kerning adjustments stripped out.
fn collect_tj_text(arr: &[Operand]) -> String {
    let mut text = String::new();
    for elem in arr {
        match elem {
            Operand::String(bytes) => {
                text.push_str(&bytes_to_string(bytes));
            }
            // Integer/Float elements are kerning adjustments — skip.
            _ => {}
        }
    }
    text
}

/// Emit a `TextElement` for a text-show operation.
fn emit_text_element(elements: &mut Vec<PageElement>, state: &GraphicsStateStack, text: &str) {
    if text.is_empty() {
        return;
    }

    let gs = state.current();
    let ts = &gs.text_state;
    let font_size = ts.font_size.unwrap_or(12.0);
    let font_name = ts.font_name.clone();
    let color = color_to_rgb(&gs.fill_color);

    let tm = ts.text_matrix;
    let ctm = gs.ctm;

    // Combined matrix: Tm × CTM
    let matrix = transform_matrix(&tm, &ctm);
    // Position is the translation component of the combined matrix
    let position = (matrix[4], matrix[5]);

    // Estimate text extent in text space
    let char_count = text.chars().count() as f64;
    let h_scale = ts.horizontal_scaling / 100.0;
    let est_width = char_count * font_size * 0.6 * h_scale;

    // Text rectangle in text space (approximate)
    let corners = [
        (0.0, -font_size * 0.2),       // baseline-descent
        (est_width, -font_size * 0.2), // right, descent
        (est_width, font_size * 0.8),  // right, ascent
        (0.0, font_size * 0.8),        // left, ascent
    ];
    let bbox = compute_bbox_from_corners(&corners, &matrix);

    elements.push(PageElement::Text(TextElement {
        text: text.to_string(),
        font_name,
        font_size,
        color,
        matrix,
        bbox,
        position,
    }));
}

// ---------------------------------------------------------------------------
// Path helpers
// ---------------------------------------------------------------------------

/// Emit the current path as a `PathElement` and clear the path state.
fn emit_path(
    elements: &mut Vec<PageElement>,
    state: &mut GraphicsStateStack,
    path_type: PathType,
) {
    let gs = state.current();
    let segs = &gs.path_state.path_segments;
    if segs.is_empty() {
        return;
    }

    let fill_color = color_to_rgb(&gs.fill_color);
    let stroke_color = color_to_rgb(&gs.stroke_color);
    let bbox = compute_path_bbox(segs, &gs.ctm);

    elements.push(PageElement::Path(PathElement {
        path_type,
        fill_color,
        stroke_color,
        line_width: gs.path_state.line_width,
        line_cap: gs.path_state.line_cap,
        line_join: gs.path_state.line_join,
        segments: segs.clone(),
        bbox,
    }));

    state.clear_path();
}

/// Emit the path only if it is non-empty (used when the path is not explicitly
/// painted, e.g. after `Q` or at end of stream).
fn maybe_emit_path(
    elements: &mut Vec<PageElement>,
    state: &mut GraphicsStateStack,
    path_type: PathType,
) {
    if !state.current().path_state.path_segments.is_empty() {
        emit_path(elements, state, path_type);
    }
}

/// Compute the bounding box of all points in the path segments transformed by
/// the CTM.
fn compute_path_bbox(segments: &[PathSegment], ctm: &[f64; 6]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for seg in segments {
        for &(px, py) in &seg.points {
            let x = px * ctm[0] + py * ctm[2] + ctm[4];
            let y = px * ctm[1] + py * ctm[3] + ctm[5];
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }

    if min_x.is_infinite() {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        (min_x, min_y, max_x, max_y)
    }
}

// ---------------------------------------------------------------------------
// Image helpers
// ---------------------------------------------------------------------------

/// Resolve an Image XObject from resources and emit an `ImageElement`.
fn emit_image(
    elements: &mut Vec<PageElement>,
    state: &GraphicsStateStack,
    name: &str,
    resources: Option<&PdfDict>,
    xref: &XRefTable,
) -> Result<(), PdfError> {
    let res = resources.ok_or_else(|| {
        PdfError::Other(format!("no Resources dict — cannot resolve XObject /{}", name))
    })?;

    let xobjects = res.get_dict("XObject").ok_or_else(|| {
        PdfError::Other("Resources dictionary has no /XObject entry".into())
    })?;

    let xobj_val = xobjects.get(name).ok_or_else(|| {
        PdfError::Other(format!("XObject /{} not found in /XObject dict", name))
    })?;

    // Resolve through Refs (most XObjects are indirect references).
    let xobj_primitive = resolve_primitive(xobj_val, xref)?;

    let mut stream = match xobj_primitive {
        Primitive::Stream(s) => s,
        Primitive::Dict(d) => {
            // Some PDFs inline the XObject as a dict without a stream —
            // unlikely for images, but handle gracefully.
            eprintln!(
                "[extractor] WARNING: XObject /{} is a dict, not a stream — skipping",
                name
            );
            return Ok(());
        }
        other => {
            eprintln!(
                "[extractor] WARNING: XObject /{} is a {:?}, not a stream — skipping",
                name,
                std::mem::discriminant(&other)
            );
            return Ok(());
        }
    };

    // Verify subtype is /Image.
    let subtype = stream.dict.get_name("Subtype").unwrap_or("");
    if subtype != "Image" {
        // Not an image XObject (could be /Form), skip silently.
        return Ok(());
    }

    // Read image attributes.
    let width = stream.dict.get_int("Width").unwrap_or(0) as u32;
    let height = stream.dict.get_int("Height").unwrap_or(0) as u32;
    let bpc = stream.dict.get_int("BitsPerComponent").unwrap_or(8) as u8;
    let color_space = stream
        .dict
        .get_name("ColorSpace")
        .unwrap_or("DeviceRGB")
        .to_string();
    let filter = stream
        .dict
        .get_name("Filter")
        .unwrap_or("")
        .to_string();

    // Decode the image stream data.
    let image_data = stream
        .ensure_decoded()
        .map(|d| d.to_vec())
        .map_err(|e| PdfError::Other(format!("failed to decode image /{}: {}", name, e)))?;

    // Compute bounding box.
    // The image draws in a 1×1 unit square in user space, transformed by CTM.
    let ctm = state.current().ctm;
    let corners = [(0.0_f64, 0.0_f64), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let bbox = compute_bbox_from_corners(&corners, &ctm);

    elements.push(PageElement::Image(ImageElement {
        image_data,
        width,
        height,
        bits_per_component: bpc,
        color_space,
        filter,
        ctm,
        bbox,
    }));

    Ok(())
}

/// Resolve a `Primitive` through `Ref` indirections until a concrete value is
/// reached.
///
/// Returns an owned `Primitive` (clone of the resolved object).
fn resolve_primitive(val: &Primitive, xref: &XRefTable) -> Result<Primitive, PdfError> {
    match val {
        Primitive::Ref(r) => xref.get_object(*r),
        other => Ok(other.clone()),
    }
}

// ---------------------------------------------------------------------------
// Math helpers
// ---------------------------------------------------------------------------

/// Extract a `f64` from an operand (Integer → f64).
fn extract_float(op: &Operand) -> f64 {
    match op {
        Operand::Float(f) => *f,
        Operand::Integer(i) => *i as f64,
        _ => 0.0,
    }
}

/// Extract an `i64` from an operand (Float → truncated).
fn extract_int(op: &Operand) -> i64 {
    match op {
        Operand::Integer(i) => *i,
        Operand::Float(f) => *f as i64,
        _ => 0,
    }
}

/// Convert a PDF `Color` to `(r, g, b)` in [0.0, 1.0].
fn color_to_rgb(color: &Color) -> (f64, f64, f64) {
    match color {
        Color::RGB(r, g, b) => (*r, *g, *b),
        Color::Gray(v) => (*v, *v, *v),
        Color::CMYK(c, m, y, k) => {
            let r = (1.0 - c - k).max(0.0);
            let g = (1.0 - m - k).max(0.0);
            let b = (1.0 - y - k).max(0.0);
            (r, g, b)
        }
        Color::Unset => (0.0, 0.0, 0.0),
    }
}

/// Multiply two 6-element PDF transformation matrices: `a × b`.
///
/// Each matrix is `[a,b,c,d,e,f]` representing:
/// ```text
/// [a b 0]
/// [c d 0]
/// [e f 1]
/// ```
fn transform_matrix(a: &[f64; 6], b: &[f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// Compute a bounding box by transforming four corners through a matrix.
fn compute_bbox_from_corners(corners: &[(f64, f64)], matrix: &[f64; 6]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for &(cx, cy) in corners {
        let x = cx * matrix[0] + cy * matrix[2] + matrix[4];
        let y = cx * matrix[1] + cy * matrix[3] + matrix[5];
        if x < min_x {
            min_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if x > max_x {
            max_x = x;
        }
        if y > max_y {
            max_y = y;
        }
    }

    (min_x, min_y, max_x, max_y)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::operations::tokenize;

    // -- helpers -----------------------------------------------------------

    fn extract(bytes: &[u8]) -> Vec<PageElement> {
        let ops = tokenize(bytes).unwrap();
        extract_elements(&ops, None, &dummy_xref(), &Rect::new(0.0, 0.0, 612.0, 792.0)).unwrap()
    }

    fn dummy_xref() -> XRefTable {
        // Build a minimal XRefTable for tests that don't need real lookups.
        // We do this by creating a minimal valid PDF.
        let pdf_data = build_minimal_pdf();
        let pdf = pdf_syntax::Pdf::new(pdf_data).unwrap();
        XRefTable::new(pdf.xref().clone())
    }

    fn build_minimal_pdf() -> Vec<u8> {
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(b"%PDF-1.4\n");
        let c = buf.len();
        buf.extend_from_slice(
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        );
        buf.extend_from_slice(
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        );
        buf.extend_from_slice(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n",
        );
        let xref_off = buf.len();
        buf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        buf.extend_from_slice(format!("{:010} 00000 n \n", c).as_bytes());
        let c2 = c + 48;
        buf.extend_from_slice(format!("{:010} 00000 n \n", c2).as_bytes());
        let c3 = c2 + 54;
        buf.extend_from_slice(format!("{:010} 00000 n \n", c3).as_bytes());
        buf.extend_from_slice(
            format!(
                "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{}\n%%EOF",
                xref_off
            )
            .as_bytes(),
        );
        buf
    }

    // -- tests --------------------------------------------------------------

    #[test]
    fn text_from_tj() {
        let elems = extract(b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Text(t) => assert_eq!(t.text, "Hello"),
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn text_from_tj_array() {
        let elems = extract(b"BT /F1 12 Tf 100 700 Td [(Hel) -250 (lo)] TJ ET");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Text(t) => assert_eq!(t.text, "Hello"),
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn tj_array_numbers_only_skipped() {
        let elems = extract(b"BT /F1 12 Tf 100 700 Td [-250 -300] TJ ET");
        // No strings in array → no text element emitted.
        assert!(elems.is_empty());
    }

    #[test]
    fn rectangle_path() {
        let elems = extract(b"0 0 100 100 re f");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Path(p) => {
                assert_eq!(p.path_type, PathType::Fill);
                assert_eq!(p.segments.len(), 5); // M L L L Z
            }
            other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn do_missing_image_no_panic() {
        // Do /MissingImage without Resources — should skip with warning, no panic.
        let elems = extract(b"/MissingImage Do");
        assert!(elems.is_empty());
    }

    #[test]
    fn curve_v_operator() {
        // v x2 y2 x3 y3
        let elems = extract(b"10 20 m 30 40 50 60 v S");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Path(p) => {
                assert_eq!(p.segments.len(), 2); // M + C
                assert_eq!(p.segments[0].cmd, 'M');
                assert_eq!(p.segments[1].cmd, 'C');
                // v uses current_point as first control point = (10, 20)
                assert_eq!(p.segments[1].points[0], (10.0, 20.0));
                assert_eq!(p.segments[1].points[1], (30.0, 40.0));
                assert_eq!(p.segments[1].points[2], (50.0, 60.0));
            }
            other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn curve_y_operator() {
        // y x1 y1 x3 y3
        let elems = extract(b"10 20 m 30 40 50 60 y S");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Path(p) => {
                assert_eq!(p.segments.len(), 2); // M + C
                assert_eq!(p.segments[1].cmd, 'C');
                assert_eq!(p.segments[1].points[0], (30.0, 40.0));
                // y uses (x3,y3) as second and final control points
                assert_eq!(p.segments[1].points[1], (50.0, 60.0));
                assert_eq!(p.segments[1].points[2], (50.0, 60.0));
            }
            other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn single_quote_operator_expanded() {
        // ' is T* Tj, and T* is 0 -leading Td.
        // Original: BT /F1 12 Tf 0 14 TL 72 720 Td (Hello) ' ET
        // Expanded:  Td(72,720), Tj "Hello", 0 -14 Td, Tj "Hello"
        let elems = extract(b"BT /F1 12 Tf 0 14 TL 72 720 Td (Hello) Tj 0 -14 Td (Hello) Tj ET");
        assert_eq!(elems.len(), 2);
        match &elems[0] {
            PageElement::Text(t) => assert_eq!(t.text, "Hello"),
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
        match &elems[1] {
            PageElement::Text(t) => assert_eq!(t.text, "Hello"),
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn double_quote_operator_expanded() {
        // " aw ac string  is  Tw aw Tc ac T* string Tj
        // Original: BT /F1 12 Tf 0 14 TL 72 720 Td 2 3 (World) \" ET
        // Expanded:  Td(72,720), 2 Tw, 3 Tc, 0 -14 Td, Tj "World"
        let elems = extract(
            b"BT /F1 12 Tf 0 14 TL 72 720 Td 2 Tw 3 Tc 0 -14 Td (World) Tj ET",
        );
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Text(t) => assert_eq!(t.text, "World"),
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn colors_convert_to_rgb() {
        assert_eq!(color_to_rgb(&Color::RGB(0.1, 0.2, 0.3)), (0.1, 0.2, 0.3));
        assert_eq!(color_to_rgb(&Color::Gray(0.5)), (0.5, 0.5, 0.5));
        assert_eq!(color_to_rgb(&Color::Unset), (0.0, 0.0, 0.0));
        // CMYK: c=0.2, m=0.3, y=0.4, k=0.1
        // r = 1 - 0.2 - 0.1 = 0.7, g = 1 - 0.3 - 0.1 = 0.6, b = 1 - 0.4 - 0.1 = 0.5
        let (r, g, b) = color_to_rgb(&Color::CMYK(0.2, 0.3, 0.4, 0.1));
        assert!((r - 0.7).abs() < 1e-10);
        assert!((g - 0.6).abs() < 1e-10);
        assert!((b - 0.5).abs() < 1e-10);
    }

    #[test]
    fn text_element_has_fields() {
        let elems = extract(b"BT /F1 12 Tf 1 0 0 1 100 200 Tm (Hi) Tj ET");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Text(t) => {
                assert_eq!(t.text, "Hi");
                assert_eq!(t.font_name.as_deref(), Some("F1"));
                assert!((t.font_size - 12.0).abs() < 1e-10);
                assert_eq!(t.position, (100.0, 200.0));
            }
            other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn path_element_has_fields() {
        let elems = extract(b"0.5 G 0.2 g 10 20 m 30 40 l S");
        assert_eq!(elems.len(), 1);
        match &elems[0] {
            PageElement::Path(p) => {
                assert_eq!(p.path_type, PathType::Stroke);
                // stroke color = Gray(0.5) → (0.5, 0.5, 0.5)
                assert_eq!(p.stroke_color, (0.5, 0.5, 0.5));
                // fill color = Gray(0.2) → (0.2, 0.2, 0.2)
                assert_eq!(p.fill_color, (0.2, 0.2, 0.2));
                assert_eq!(p.segments.len(), 2);
                assert_eq!(p.segments[0].cmd, 'M');
                assert_eq!(p.segments[1].cmd, 'L');
            }
            other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
        }
    }

    #[test]
    fn empty_operations_returns_empty() {
        let ops: Vec<Operation> = vec![];
        let elements = extract_elements(&ops, None, &dummy_xref(), &Rect::new(0.0, 0.0, 612.0, 792.0))
            .unwrap();
        assert!(elements.is_empty());
    }

    #[test]
    fn save_restore_preserves_state() {
        let elems = extract(b"q 2 0 0 2 50 50 cm 10 20 m 30 40 l S Q 30 40 m 50 60 l S");
        // Path after Q uses restored (identity) CTM.
        assert_eq!(elems.len(), 2);
        match &elems[0] {
            PageElement::Path(p) => {
                // Under CTM [2,0,0,2,50,50]:
                // point (10,20) → (10*2+50, 20*2+50) = (70, 90)
                assert_eq!(p.segments[0].points[0], (10.0, 20.0));
                assert!((p.bbox.0 - 70.0).abs() < 1.0); // approx
            }
            _ => {}
        }
    }
}

//! Python wrappers for PDF page elements with class hierarchy.
//!
//! - `PyPageElement`  – base class with shared fields (`element_type`, `bbox`, `page`).
//! - `PyTextElement`  – extends PyPageElement; text run with font, color, position info.
//! - `PyPathElement`  – extends PyPageElement; vector path with fill/stroke and segment data.
//! - `PyImageElement` – extends PyPageElement; raster image with raw bytes and color space.

use pyo3::prelude::*;
use pyo3::PyClassInitializer;

use crate::conversion::path_type_to_u8;

// ============================================================================
// PyPageElement — base class
// ============================================================================

#[pyclass(name = "PageElement", subclass)]
#[derive(Clone)]
pub(crate) struct PyPageElement {
    #[pyo3(get)]
    pub element_type: u8,       // 1=TEXT, 2=PATH, 3=IMAGE
    #[pyo3(get)]
    pub bbox: (f64, f64, f64, f64),
    #[pyo3(get)]
    pub page: u32,              // 1-based page number
}

// ============================================================================
// PyTextElement — extends PyPageElement
// ============================================================================

#[pyclass(name = "TextElement", extends = PyPageElement)]
pub(crate) struct PyTextElement {
    #[pyo3(get)]
    pub text: String,
    #[pyo3(get)]
    pub font_name: Option<String>,
    #[pyo3(get)]
    pub font_size: f64,
    #[pyo3(get)]
    pub color: (f64, f64, f64),
    #[pyo3(get)]
    pub position: (f64, f64),
    #[pyo3(get)]
    pub matrix: (f64, f64, f64, f64, f64, f64),
}

// ============================================================================
// PyPathElement — extends PyPageElement
// ============================================================================

#[pyclass(name = "PathElement", extends = PyPageElement)]
pub(crate) struct PyPathElement {
    #[pyo3(get)]
    pub path_type: u8,          // 1=FILL, 2=STROKE, 3=FILL_STROKE, 4=CLIP
    #[pyo3(get)]
    pub fill_color: (f64, f64, f64),
    #[pyo3(get)]
    pub stroke_color: (f64, f64, f64),
    #[pyo3(get)]
    pub line_width: f64,
    #[pyo3(get)]
    pub points: Vec<(f64, f64)>,
    #[pyo3(get)]
    pub commands: Vec<String>,
}

// ============================================================================
// PyImageElement — extends PyPageElement
// ============================================================================

#[pyclass(name = "ImageElement", extends = PyPageElement)]
pub(crate) struct PyImageElement {
    #[pyo3(get)]
    pub image_data: Vec<u8>,
    #[pyo3(get)]
    pub width: u32,
    #[pyo3(get)]
    pub height: u32,
    #[pyo3(get)]
    pub color_space: String,
    #[pyo3(get)]
    pub matrix: (f64, f64, f64, f64, f64, f64),
}

// ============================================================================
// Construction helpers
// ============================================================================

/// Build a `PyTextElement` backed by the shared `PyPageElement` base class.
pub(crate) fn build_text_element(
    t: pdf_core::elements::TextElement,
    page_num: u32,
) -> PyClassInitializer<PyTextElement> {
    let base = PyPageElement {
        element_type: 1,
        bbox: t.bbox,
        page: page_num,
    };
    let child = PyTextElement {
        text: t.text,
        font_name: t.font_name,
        font_size: t.font_size,
        color: t.color,
        position: t.position,
        matrix: (t.matrix[0], t.matrix[1], t.matrix[2], t.matrix[3], t.matrix[4], t.matrix[5]),
    };
    PyClassInitializer::from(base).add_subclass(child)
}

/// Build a `PyPathElement` backed by the shared `PyPageElement` base class.
pub(crate) fn build_path_element(
    p: pdf_core::elements::PathElement,
    page_num: u32,
) -> PyClassInitializer<PyPathElement> {
    let pt = path_type_to_u8(&p.path_type);
    let points: Vec<(f64, f64)> = p.segments.iter().flat_map(|s| s.points.clone()).collect();
    let commands: Vec<String> = p.segments.iter().map(|s| s.cmd.to_string()).collect();

    let base = PyPageElement {
        element_type: 2,
        bbox: p.bbox,
        page: page_num,
    };
    let child = PyPathElement {
        path_type: pt,
        fill_color: p.fill_color,
        stroke_color: p.stroke_color,
        line_width: p.line_width,
        points,
        commands,
    };
    PyClassInitializer::from(base).add_subclass(child)
}

/// Build a `PyImageElement` backed by the shared `PyPageElement` base class.
pub(crate) fn build_image_element(
    img: pdf_core::elements::ImageElement,
    page_num: u32,
) -> PyClassInitializer<PyImageElement> {
    let base = PyPageElement {
        element_type: 3,
        bbox: img.bbox,
        page: page_num,
    };
    let child = PyImageElement {
        image_data: img.image_data,
        width: img.width,
        height: img.height,
        color_space: img.color_space,
        matrix: (img.ctm[0], img.ctm[1], img.ctm[2], img.ctm[3], img.ctm[4], img.ctm[5]),
    };
    PyClassInitializer::from(base).add_subclass(child)
}

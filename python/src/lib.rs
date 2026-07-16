//! Python bindings for the pager_pdf_parser library.
//!
//! Exposes `Document`, `Page`, and element types (`PageElement`, `TextElement`,
//! `PathElement`, `ImageElement`) as Python classes backed by the Rust core.

mod content_stream;
mod conversion;
mod document;
mod elements;
mod error;
mod page;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};
use pyo3::wrap_pyfunction;

use crate::document::PyDocument;

#[pymodule]
#[pyo3(name = "_core")]
fn pager_pdf_parser(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<document::PyDocument>()?;
    m.add_class::<page::PyPage>()?;
    m.add_class::<elements::PyPageElement>()?;
    m.add_class::<elements::PyTextElement>()?;
    m.add_class::<elements::PyPathElement>()?;
    m.add_class::<elements::PyImageElement>()?;
    m.add_class::<content_stream::PyContentStream>()?;
    m.add_class::<content_stream::PyOperation>()?;
    m.add_function(wrap_pyfunction!(parse, m)?)?;

    let py = m.py();
    m.add("PDFParseError", py.get_type::<error::PDFParseError>())?;

    // Element type constants
    m.add("ELEMENT_TYPE_TEXT", 1u8)?;
    m.add("ELEMENT_TYPE_PATH", 2u8)?;
    m.add("ELEMENT_TYPE_IMAGE", 3u8)?;

    // Path type constants
    m.add("PATH_TYPE_FILL", 1u8)?;
    m.add("PATH_TYPE_STROKE", 2u8)?;
    m.add("PATH_TYPE_FILL_STROKE", 3u8)?;
    m.add("PATH_TYPE_CLIP", 4u8)?;
    m.add("PATH_TYPE_NO_OP", 5u8)?;

    m.add("__version__", "0.1.0")?;
    Ok(())
}

/// Parse a PDF from a file path (str or pathlib.Path) or raw bytes.
///
/// Returns a `Document` on success, raises `PDFParseError` for malformed
/// content, `FileNotFoundError` for missing files, and `TypeError` for
/// unsupported argument types.
#[pyfunction]
fn parse(filepath: &Bound<'_, PyAny>) -> PyResult<Py<PyDocument>> {
    let py = filepath.py();

    // Try pathlib.Path
    if let Ok(pathlib_mod) = py.import("pathlib") {
        if let Ok(path_cls) = pathlib_mod.getattr("Path") {
            if filepath.is_instance(&path_cls)? {
                let path_str: String = filepath.str()?.to_string();
                return parse_from_path(py, &path_str);
            }
        }
    }

    // Try str
    if let Ok(s) = filepath.downcast::<PyString>() {
        return parse_from_path(py, &s.to_string_lossy());
    }

    // Try bytes
    if let Ok(b) = filepath.downcast::<PyBytes>() {
        let data = b.as_bytes().to_vec();
        return parse_from_bytes(py, data);
    }

    Err(pyo3::exceptions::PyTypeError::new_err(
        "expected str, pathlib.Path, or bytes",
    ))
}

fn parse_from_path(py: Python<'_>, path: &str) -> PyResult<Py<PyDocument>> {
    let data = std::fs::read(path).map_err(|e| {
        pyo3::exceptions::PyFileNotFoundError::new_err(format!(
            "Failed to read file '{}': {}",
            path, e
        ))
    })?;
    parse_from_bytes(py, data)
}

fn parse_from_bytes(py: Python<'_>, data: Vec<u8>) -> PyResult<Py<PyDocument>> {
    use pdf_core::parser::Document;

    let doc = Document::parse(data).map_err(|e| {
        crate::error::PDFParseError::new_err(format!("Failed to parse PDF: {}", e))
    })?;

    Py::new(
        py,
        PyDocument {
            inner: std::sync::Arc::new(doc),
        },
    )
}

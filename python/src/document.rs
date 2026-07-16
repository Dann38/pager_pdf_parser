//! Python wrapper for a parsed PDF document.
//!
//! `PyDocument` is the entry point — it parses a PDF file and provides
//! access to pages, metadata, and the trailer dictionary.

use std::sync::Arc;
use std::fs;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use pdf_core::parser::Document;

use crate::conversion::primitive_to_py;
use crate::page::PyPage;

// ============================================================================
// PyDocument
// ============================================================================

#[pyclass(name = "Document")]
pub(crate) struct PyDocument {
    pub(crate) inner: Arc<Document>,
}

#[pymethods]
impl PyDocument {
    /// Parse a PDF document from a file path.
    ///
    /// Prefer the module-level `parse()` function which also supports
    /// `pathlib.Path` and raw `bytes`.
    #[staticmethod]
    fn parse(path: String) -> PyResult<Self> {
        let data = fs::read(&path).map_err(|e| {
            pyo3::exceptions::PyIOError::new_err(format!("Failed to read file '{}': {}", path, e))
        })?;
        let doc = Document::parse(data).map_err(|e| {
            pyo3::exceptions::PyValueError::new_err(format!("Failed to parse PDF: {}", e))
        })?;
        Ok(Self {
            inner: Arc::new(doc),
        })
    }

    #[getter]
    fn num_pages(&self) -> usize {
        self.inner.num_pages()
    }

    #[getter]
    fn header(&self) -> String {
        format!("PDF-{}", self.inner.version())
    }

    /// PDF version string (e.g. "1.4").
    ///
    /// Deprecated: use `header` instead.
    #[getter]
    fn version(&self) -> String {
        self.header()
    }

    /// Returns `True` if the document is encrypted (trailer contains `/Encrypt`).
    #[getter]
    fn is_encrypted(&self) -> bool {
        self.inner.is_encrypted()
    }

    #[getter]
    fn pages(&self) -> Vec<PyPage> {
        self.inner
            .pages()
            .iter()
            .enumerate()
            .map(|(i, p)| PyPage {
                number: p.number,
                media_box: (
                    p.media_box.x0,
                    p.media_box.y0,
                    p.media_box.x1,
                    p.media_box.y1,
                ),
                rotation: p.rotation,
                width: p.width(),
                height: p.height(),
                doc: Arc::clone(&self.inner),
                page_index: i,
            })
            .collect()
    }

    /// Access a page by index: `doc[0]` returns the first page.
    fn __getitem__(&self, index: usize) -> PyResult<PyPage> {
        let pages = self.inner.pages();
        let p = pages.get(index).ok_or_else(|| {
            pyo3::exceptions::PyIndexError::new_err("page index out of range")
        })?;
        Ok(PyPage {
            number: p.number,
            media_box: (p.media_box.x0, p.media_box.y0, p.media_box.x1, p.media_box.y1),
            rotation: p.rotation,
            width: p.width(),
            height: p.height(),
            doc: Arc::clone(&self.inner),
            page_index: index,
        })
    }

    fn trailer<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for (key, value) in self.inner.trailer().entries() {
            if let Some(py_val) = primitive_to_py(py, value) {
                let _ = dict.set_item(key.as_str(), py_val);
            }
        }
        Ok(dict)
    }

    fn metadata<'py>(&self, py: Python<'py>) -> Option<Py<PyAny>> {
        let d = self.inner.metadata()?;
        let py_dict = PyDict::new(py);
        for (key, value) in d.entries() {
            if let Some(py_val) = primitive_to_py(py, value) {
                let _ = py_dict.set_item(key.as_str(), py_val);
            }
        }
        Some(py_dict.into())
    }

    fn get_object<'py>(&self, py: Python<'py>, id: i32, gen: i32) -> Py<PyAny> {
        match self.inner.get_object(id, gen) {
            Ok(primitive) => primitive_to_py(py, &primitive).unwrap_or_else(|| py.None()),
            Err(_) => py.None(),
        }
    }
}

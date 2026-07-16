//! Python wrapper for a single PDF page.
//!
//! `PyPage` provides access to page metadata (number, media box, rotation)
//! and methods to extract text, path, and image elements. Each element is
//! returned as its correct Python subclass (`TextElement`, `PathElement`,
//! `ImageElement`) inheriting from `PageElement`.

use std::sync::Arc;

use pyo3::prelude::*;

use pdf_core::elements::PageElement;
use pdf_core::parser::Document;

use crate::content_stream::PyContentStream;
use crate::elements::{build_image_element, build_path_element, build_text_element,
                       PyImageElement, PyPathElement, PyTextElement};

// ============================================================================
// PyPage
// ============================================================================

#[pyclass(name = "Page")]
pub(crate) struct PyPage {
    #[pyo3(get)]
    pub(crate) number: u32,
    #[pyo3(get)]
    pub(crate) media_box: (f64, f64, f64, f64),
    #[pyo3(get)]
    pub(crate) rotation: u16,
    #[pyo3(get)]
    pub(crate) width: f64,
    #[pyo3(get)]
    pub(crate) height: f64,
    pub(crate) doc: Arc<Document>,
    pub(crate) page_index: usize,
}

#[pymethods]
impl PyPage {
    /// Return all PageElement objects for this page as a unified list.
    /// Each element is the correct subclass (TextElement, PathElement, ImageElement).
    fn elements<'py>(&self, py: Python<'py>) -> PyResult<Vec<PyObject>> {
        let elements = self
            .doc
            .extract_page_elements(self.page_index)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;

        let page_num = self.number;
        let mut result = Vec::with_capacity(elements.len());
        for elem in elements {
            let obj: PyObject = match elem {
                PageElement::Text(t) => {
                    Py::new(py, build_text_element(t, page_num))?.into()
                }
                PageElement::Path(p) => {
                    Py::new(py, build_path_element(p, page_num))?.into()
                }
                PageElement::Image(img) => {
                    Py::new(py, build_image_element(img, page_num))?.into()
                }
            };
            result.push(obj);
        }
        Ok(result)
    }

    /// Return only TextElements.
    fn text<'py>(&self, py: Python<'py>) -> PyResult<Vec<Py<PyTextElement>>> {
        let elements = self
            .doc
            .extract_page_elements(self.page_index)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;

        let page_num = self.number;
        let mut result = Vec::new();
        for elem in elements {
            if let PageElement::Text(t) = elem {
                result.push(Py::new(py, build_text_element(t, page_num))?);
            }
        }
        Ok(result)
    }

    /// Return only PathElements.
    fn paths<'py>(&self, py: Python<'py>) -> PyResult<Vec<Py<PyPathElement>>> {
        let elements = self
            .doc
            .extract_page_elements(self.page_index)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;

        let page_num = self.number;
        let mut result = Vec::new();
        for elem in elements {
            if let PageElement::Path(p) = elem {
                result.push(Py::new(py, build_path_element(p, page_num))?);
            }
        }
        Ok(result)
    }

    /// Return only ImageElements.
    fn images<'py>(&self, py: Python<'py>) -> PyResult<Vec<Py<PyImageElement>>> {
        let elements = self
            .doc
            .extract_page_elements(self.page_index)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;

        let page_num = self.number;
        let mut result = Vec::new();
        for elem in elements {
            if let PageElement::Image(img) = elem {
                result.push(Py::new(py, build_image_element(img, page_num))?);
            }
        }
        Ok(result)
    }

    /// Returns the CropBox if defined, falling back to the MediaBox.
    #[getter]
    fn crop_box(&self) -> (f64, f64, f64, f64) {
        let pages = self.doc.pages();
        let page = pages
            .get(self.page_index)
            .expect("page_index should always be valid");
        let cb = page.crop_box();
        (cb.x0, cb.y0, cb.x1, cb.y1)
    }

    /// Return a ContentStream object for this page.
    ///
    /// The ContentStream wraps raw bytes and provides eagerly-tokenized
    /// operations via its `.raw`, `.operations`, and `.length` properties.
    fn content_stream(&self) -> PyResult<PyContentStream> {
        let pages = self.doc.pages();
        let page = pages
            .get(self.page_index)
            .ok_or_else(|| pyo3::exceptions::PyValueError::new_err("page not found"))?;
        let raw = page.contents.as_deref().unwrap_or(&[]).to_vec();
        PyContentStream::from_raw(raw)
    }
}

//! Conversion helpers for translating between Rust PDF types and Python objects.
//!
//! Shared utility functions used by the `document` and `elements` modules.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyList};

use pdf_core::elements::PathType;
use pdf_core::objects::Primitive;

// ============================================================================
// path_type_to_u8
// ============================================================================

/// Map a [`PathType`] variant to its `u8` constant representation.
pub(crate) fn path_type_to_u8(pt: &PathType) -> u8 {
    match pt {
        PathType::Fill => 1,
        PathType::Stroke => 2,
        PathType::FillStroke => 3,
        PathType::Clip => 4,
        PathType::NoOp => 5,
    }
}

// ============================================================================
// primitive_to_py
// ============================================================================

/// Convert a PDF [`Primitive`] value into a Python object.
///
/// Returns `None` if the value cannot be represented in Python
/// (should not happen with standard primitives).
pub(crate) fn primitive_to_py(py: Python<'_>, primitive: &Primitive) -> Option<Py<PyAny>> {
    match primitive {
        Primitive::Null => Some(py.None()),
        Primitive::Bool(b) => {
            let obj: Py<PyBool> = PyBool::new(py, *b).into();
            Some(obj.into_any())
        }
        Primitive::Integer(i) => i.into_pyobject(py).ok().map(|b| b.unbind().into_any()),
        Primitive::Float(f) => f.into_pyobject(py).ok().map(|b| b.unbind().into_any()),
        Primitive::Name(n) => {
            let s = format!("/{}", n);
            s.into_pyobject(py).ok().map(|b| b.unbind().into_any())
        }
        Primitive::String(s) => {
            let obj: Py<PyBytes> = PyBytes::new(py, s).into();
            Some(obj.into_any())
        }
        Primitive::Ref(r) => {
            let s = format!("{} {} R", r.id, r.generation);
            s.into_pyobject(py).ok().map(|b| b.unbind().into_any())
        }
        Primitive::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                if let Some(py_val) = primitive_to_py(py, item) {
                    let _ = list.append(py_val);
                }
            }
            Some(list.into())
        }
        Primitive::Dict(d) => {
            let py_dict = PyDict::new(py);
            for (key, value) in d.entries() {
                if let Some(py_val) = primitive_to_py(py, value) {
                    let _ = py_dict.set_item(key.as_str(), py_val);
                }
            }
            Some(py_dict.into())
        }
        Primitive::Stream(s) => {
            let len = s.data.len();
            let dict_len = s.dict.len();
            let desc = format!("<Stream: {} bytes, dict has {} entries>", len, dict_len);
            desc.into_pyobject(py).ok().map(|b| b.unbind().into_any())
        }
    }
}

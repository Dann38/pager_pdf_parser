//! Python bindings for PDF content streams and their operations.
//!
//! - `ContentStream`  – wrapper around raw PDF content stream bytes, with eager tokenization.
//! - `Operation`      – a single content stream operation (operator + stringified operands).

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use pdf_core::elements::operations::{Operand, Operation};
use pdf_core::elements::tokenize;

// ============================================================================
// PyOperation
// ============================================================================

/// Python wrapper for a single PDF content stream operation.
///
/// Each operation consists of an operator keyword (e.g. ``"Tf"``, ``"Tj"``)
/// and zero or more operands (stringified for Python consumption).
#[derive(Clone)]
#[pyclass(name = "Operation")]
pub(crate) struct PyOperation {
    #[pyo3(get)]
    operator: String,
    #[pyo3(get)]
    operands: Vec<String>,
}

/// Convert a single [`Operand`] to its Python-friendly string representation.
fn operand_to_string(op: &Operand) -> String {
    match op {
        Operand::Integer(i) => i.to_string(),
        Operand::Float(f) => f.to_string(),
        Operand::Name(n) => format!("/{}", n),
        Operand::String(bytes) => {
            // Binary string: wrap in parentheses with lossy UTF-8 fallback.
            format!("({})", String::from_utf8_lossy(bytes))
        }
        Operand::Array(elems) => {
            let inner: Vec<String> = elems.iter().map(operand_to_string).collect();
            format!("[{}]", inner.join(" "))
        }
        Operand::Dict(entries) => {
            let inner: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("/{} {}", k, operand_to_string(v)))
                .collect();
            format!("<< {} >>", inner.join(" "))
        }
    }
}

#[pymethods]
impl PyOperation {
    fn __repr__(&self) -> String {
        if self.operands.is_empty() {
            self.operator.clone()
        } else {
            format!("{} {}", self.operands.join(" "), self.operator)
        }
    }
}

// ============================================================================
// PyContentStream
// ============================================================================

/// Python wrapper for a PDF content stream.
///
/// Operations are tokenized eagerly in the constructor via
/// [`tokenize`](pdf_core::elements::tokenize). The raw bytes and
/// parsed operations are accessible as Python properties.
#[pyclass(name = "ContentStream")]
pub(crate) struct PyContentStream {
    raw: Vec<u8>,
    operations: Vec<PyOperation>,
}

impl PyContentStream {
    /// Construct from raw content stream bytes, tokenizing eagerly.
    pub(crate) fn from_raw(raw: Vec<u8>) -> PyResult<Self> {
        let ops = tokenize(&raw).map_err(|e| {
            pyo3::exceptions::PyValueError::new_err(format!(
                "Failed to tokenize content stream: {}",
                e
            ))
        })?;
        let py_ops: Vec<PyOperation> = ops
            .into_iter()
            .map(|op| PyOperation {
                operator: op.operator,
                operands: op.operands.iter().map(operand_to_string).collect(),
            })
            .collect();
        Ok(Self {
            raw,
            operations: py_ops,
        })
    }
}

#[pymethods]
impl PyContentStream {
    #[new]
    fn new(raw: Vec<u8>) -> PyResult<Self> {
        Self::from_raw(raw)
    }

    #[getter]
    fn raw(&self, py: Python<'_>) -> Py<PyBytes> {
        PyBytes::new(py, &self.raw).into()
    }

    #[getter]
    fn operations(&self) -> Vec<PyOperation> {
        self.operations.clone()
    }

    #[getter]
    fn length(&self) -> usize {
        self.raw.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "ContentStream(length={}, operations={})",
            self.raw.len(),
            self.operations.len()
        )
    }
}

//! Custom Python exception for PDF parsing errors.
//!
//! `PDFParseError` is raised when a PDF document cannot be parsed
//! (malformed content, invalid structure). IO errors (file not found,
//! permission denied) are raised as standard Python `FileNotFoundError`.

use pyo3::create_exception;

create_exception!(
    pager_pdf_parser,
    PDFParseError,
    pyo3::exceptions::PyException
);

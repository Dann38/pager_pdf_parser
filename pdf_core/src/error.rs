use thiserror::Error;

#[derive(Error, Debug)]
pub enum PdfError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not a valid PDF: {0}")]
    InvalidFormat(String),

    #[error("xref table error: {0}")]
    XRef(String),

    #[error("object not found: {0} {1} R")]
    ObjectNotFound(i32, i32),

    #[error("stream decode error: {0}")]
    StreamDecode(String),

    #[error("encrypted document (not supported)")]
    Encrypted,

    #[error("unsupported feature: {0}")]
    Unsupported(String),

    #[error("{0}")]
    Other(String),
}

impl From<pdf_syntax::LoadPdfError> for PdfError {
    fn from(e: pdf_syntax::LoadPdfError) -> Self {
        match e {
            pdf_syntax::LoadPdfError::Invalid => {
                PdfError::InvalidFormat("invalid PDF file".into())
            }
            pdf_syntax::LoadPdfError::TooLarge(obj, pages) => {
                PdfError::InvalidFormat(format!(
                    "PDF too large: {} objects, {} pages",
                    obj, pages
                ))
            }
            pdf_syntax::LoadPdfError::Decryption(_) => PdfError::Encrypted,
        }
    }
}

use crate::error::PdfError;
use crate::objects::stream::PdfStream;

pub fn decode_page_content_stream(
    page: &pdf_syntax::page::Page<'_>,
) -> Result<Vec<u8>, PdfError> {
    match page.page_stream() {
        Some(data) => Ok(data.to_vec()),
        None => Ok(Vec::new()),
    }
}

pub fn decode_pdf_stream(stream: &mut PdfStream) -> Result<&[u8], PdfError> {
    stream.ensure_decoded()
}

pub fn decode_content_stream_bytes(data: &[u8]) -> Result<Vec<u8>, PdfError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    decode_stream_data(data)
}

fn decode_stream_data(data: &[u8]) -> Result<Vec<u8>, PdfError> {
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    let mut decoder = ZlibDecoder::new(data);
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|e| PdfError::StreamDecode(format!("zlib decode failed: {}", e)))?;
    Ok(decoded)
}

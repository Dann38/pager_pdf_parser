use crate::error::PdfError;
use crate::objects::dict::PdfDict;
use flate2::read::ZlibDecoder;
use std::io::Read;

#[derive(Debug, Clone)]
pub struct PdfStream {
    pub dict: PdfDict,
    pub data: Vec<u8>,
    pub decoded: Option<Vec<u8>>,
}

impl PdfStream {
    pub fn new(dict: PdfDict, data: Vec<u8>, decoded: Option<Vec<u8>>) -> Self {
        Self {
            dict,
            data,
            decoded,
        }
    }

    pub fn ensure_decoded(&mut self) -> Result<&[u8], PdfError> {
        if self.decoded.is_none() {
            self.decoded = Some(decode_stream(&self.dict, &self.data)?);
        }
        Ok(self.decoded.as_ref().unwrap())
    }

    pub fn decode(&mut self) -> Result<&[u8], PdfError> {
        self.ensure_decoded()
    }
}

pub fn decode_stream(dict: &PdfDict, data: &[u8]) -> Result<Vec<u8>, PdfError> {
    let filter = dict.get_name("Filter");

    match filter {
        None => {
            if data.is_empty() {
                return Ok(Vec::new());
            }
            Ok(data.to_vec())
        }
        Some("FlateDecode") => {
            let mut decoder = ZlibDecoder::new(data);
            let mut decoded = Vec::new();
            decoder
                .read_to_end(&mut decoded)
                .map_err(|e| PdfError::StreamDecode(format!("FlateDecode failed: {}", e)))?;
            Ok(decoded)
        }
        Some(filter_name) => Err(PdfError::Unsupported(format!(
            "unsupported filter: {}",
            filter_name
        ))),
    }
}

//! PDF content stream tokenizer.
//!
//! Parses a raw PDF content stream (bytes) into a sequence of `Operation` values.
//! Each operation consists of zero or more operands followed by an alphabetic
//! operator keyword, as defined by the PDF spec §7.8.2.

use memchr::memchr2;

use crate::error::PdfError;

// ---------------------------------------------------------------------------
// Public data model
// ---------------------------------------------------------------------------

/// A single PDF content-stream operation: an operator keyword and its operands.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub operator: String,
    pub operands: Vec<Operand>,
}

/// A PDF operand value.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    Integer(i64),
    Float(f64),
    Name(String),
    /// Raw bytes of a literal or hex string (escape sequences already resolved).
    String(Vec<u8>),
    Array(Vec<Operand>),
    Dict(Vec<(String, Operand)>), // key is the Name without leading '/'
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Tokenize a PDF content stream into a sequence of `Operation` values.
///
/// Returns `Ok(vec![])` for empty input.
pub fn tokenize(data: &[u8]) -> Result<Vec<Operation>, PdfError> {
    let mut parser = Parser::new(data);
    parser.parse()
}

// ---------------------------------------------------------------------------
// Internal parser state
// ---------------------------------------------------------------------------

struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    // -- top-level parse loop -----------------------------------------------

    fn parse(&mut self) -> Result<Vec<Operation>, PdfError> {
        let mut operations: Vec<Operation> = Vec::new();
        let mut operands: Vec<Operand> = Vec::new();

        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= self.data.len() {
                break;
            }

            let ch = self.data[self.pos];

            if ch.is_ascii_alphabetic() {
                // Operator keyword — flush accumulated operands.
                let op = self.read_operator();
                operations.push(Operation {
                    operator: op,
                    operands: std::mem::take(&mut operands),
                });
            } else if ch == b'/' {
                operands.push(self.parse_name()?);
            } else if ch == b'(' {
                operands.push(self.parse_literal_string()?);
            } else if ch == b'<' {
                if self.pos + 1 < self.data.len() && self.data[self.pos + 1] == b'<' {
                    operands.push(self.parse_inline_dict()?);
                } else {
                    operands.push(self.parse_hex_string()?);
                }
            } else if ch == b'[' {
                operands.push(self.parse_array()?);
            } else if ch.is_ascii_digit() || ch == b'.' || ch == b'-' || ch == b'+' {
                operands.push(self.parse_number()?);
            } else {
                return Err(PdfError::Other(format!(
                    "unexpected byte 0x{:02x} at position {}",
                    ch, self.pos
                )));
            }
        }

        Ok(operations)
    }

    // -- generic operand (used inside arrays / dict values) -----------------

    /// Parse one operand without creating an `Operation`.
    fn parse_operand(&mut self) -> Result<Operand, PdfError> {
        self.skip_whitespace_and_comments();
        if self.pos >= self.data.len() {
            return Err(PdfError::Other("unexpected end of data while parsing operand".into()));
        }

        let ch = self.data[self.pos];

        if ch == b'/' {
            self.parse_name()
        } else if ch == b'(' {
            self.parse_literal_string()
        } else if ch == b'<' {
            if self.pos + 1 < self.data.len() && self.data[self.pos + 1] == b'<' {
                self.parse_inline_dict()
            } else {
                self.parse_hex_string()
            }
        } else if ch == b'[' {
            self.parse_array()
        } else if ch.is_ascii_digit() || ch == b'.' || ch == b'-' || ch == b'+' {
            self.parse_number()
        } else {
            Err(PdfError::Other(format!(
                "unexpected byte 0x{:02x} at position {}",
                ch, self.pos
            )))
        }
    }

    // -- whitespace & comments ----------------------------------------------

    fn skip_whitespace_and_comments(&mut self) {
        while self.pos < self.data.len() {
            let ch = self.data[self.pos];
            if ch.is_ascii_whitespace() || ch == b'\x00' {
                self.pos += 1;
            } else if ch == b'%' {
                // skip comment to end of line (or end of data)
                self.pos += 1; // consume '%'
                if let Some(offset) = memchr2(b'\n', b'\r', &self.data[self.pos..]) {
                    self.pos += offset;
                    // consume the newline sequence
                    if self.data[self.pos] == b'\r'
                        && self.pos + 1 < self.data.len()
                        && self.data[self.pos + 1] == b'\n'
                    {
                        self.pos += 2;
                    } else {
                        self.pos += 1;
                    }
                } else {
                    self.pos = self.data.len();
                }
                // loop continues to skip any following whitespace
            } else {
                break;
            }
        }
    }

    // -- operator -----------------------------------------------------------

    fn read_operator(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos].is_ascii_alphabetic() {
            self.pos += 1;
        }
        // SAFETY: we only advance over ASCII alphabetic bytes which are valid UTF-8.
        unsafe { std::str::from_utf8_unchecked(&self.data[start..self.pos]) }.to_string()
    }

    // -- number -------------------------------------------------------------

    fn parse_number(&mut self) -> Result<Operand, PdfError> {
        let start = self.pos;
        let mut end = self.pos;
        let mut has_dot = false;
        let mut has_exp = false;

        // optional sign
        if end < self.data.len() && (self.data[end] == b'-' || self.data[end] == b'+') {
            end += 1;
        }

        // digits, dot, exponent
        while end < self.data.len() {
            let ch = self.data[end];
            if ch.is_ascii_digit() {
                end += 1;
            } else if ch == b'.' && !has_dot && !has_exp {
                has_dot = true;
                end += 1;
            } else if (ch == b'e' || ch == b'E') && !has_exp {
                has_exp = true;
                end += 1;
                // optional exponent sign
                if end < self.data.len()
                    && (self.data[end] == b'-' || self.data[end] == b'+')
                {
                    end += 1;
                }
            } else {
                break;
            }
        }

        let num_slice = &self.data[start..end];
        let num_str = std::str::from_utf8(num_slice)
            .map_err(|_| PdfError::Other("invalid UTF-8 in number token".into()))?;

        if has_dot || has_exp {
            let value: f64 = num_str
                .parse()
                .map_err(|_| PdfError::Other(format!("invalid float: {}", num_str)))?;
            self.pos = end;
            Ok(Operand::Float(value))
        } else {
            let value: i64 = num_str
                .parse()
                .map_err(|_| PdfError::Other(format!("invalid integer: {}", num_str)))?;
            self.pos = end;
            Ok(Operand::Integer(value))
        }
    }

    // -- name ---------------------------------------------------------------

    fn parse_name(&mut self) -> Result<Operand, PdfError> {
        self.pos += 1; // consume '/'
        let start = self.pos;

        while self.pos < self.data.len() {
            let ch = self.data[self.pos];
            if ch.is_ascii_whitespace() || ch == b'\x00' || is_delimiter(ch) {
                break;
            }
            self.pos += 1;
        }

        let name = std::str::from_utf8(&self.data[start..self.pos])
            .map_err(|_| PdfError::Other("invalid UTF-8 in Name token".into()))?
            .to_string();

        Ok(Operand::Name(name))
    }

    // -- literal string -----------------------------------------------------

    fn parse_literal_string(&mut self) -> Result<Operand, PdfError> {
        self.pos += 1; // consume '('
        let mut bytes: Vec<u8> = Vec::new();
        let mut depth: u32 = 1;

        while self.pos < self.data.len() && depth > 0 {
            let ch = self.data[self.pos];
            if ch == b'\\' {
                self.pos += 1; // skip backslash
                if self.pos >= self.data.len() {
                    return Err(PdfError::Other(
                        "unterminated escape sequence in literal string".into(),
                    ));
                }
                let escaped = self.data[self.pos];
                match escaped {
                    b'n' => bytes.push(b'\n'),
                    b'r' => bytes.push(b'\r'),
                    b't' => bytes.push(b'\t'),
                    b'b' => bytes.push(0x08),
                    b'f' => bytes.push(0x0C),
                    b'(' => bytes.push(b'('),
                    b')' => bytes.push(b')'),
                    b'\\' => bytes.push(b'\\'),
                    b'\r' | b'\n' => {
                        // escaped newline = line continuation (produces no byte)
                        if escaped == b'\r'
                            && self.pos + 1 < self.data.len()
                            && self.data[self.pos + 1] == b'\n'
                        {
                            self.pos += 1; // skip LF after CR
                        }
                    }
                    b'0'..=b'7' => {
                        let mut val: u32 = (escaped - b'0') as u32;
                        let mut count = 1;
                        while count < 3 && self.pos + 1 < self.data.len() {
                            let next = self.data[self.pos + 1];
                            if next >= b'0' && next <= b'7' {
                                self.pos += 1;
                                val = val * 8 + (next - b'0') as u32;
                                count += 1;
                            } else {
                                break;
                            }
                        }
                        bytes.push(val as u8);
                    }
                    _ => {
                        // unknown escape → literal char
                        bytes.push(escaped);
                    }
                }
                self.pos += 1; // skip the escaped character itself
            } else if ch == b'(' {
                depth += 1;
                bytes.push(ch);
                self.pos += 1;
            } else if ch == b')' {
                depth -= 1;
                if depth > 0 {
                    bytes.push(ch);
                }
                self.pos += 1;
            } else {
                bytes.push(ch);
                self.pos += 1;
            }
        }

        if depth > 0 {
            return Err(PdfError::Other("unterminated literal string".into()));
        }

        Ok(Operand::String(bytes))
    }

    // -- hex string ---------------------------------------------------------

    fn parse_hex_string(&mut self) -> Result<Operand, PdfError> {
        self.pos += 1; // consume '<'
        let mut hex: String = String::new();

        while self.pos < self.data.len() {
            let ch = self.data[self.pos];
            if ch == b'>' {
                self.pos += 1;
                break;
            }
            if ch.is_ascii_whitespace() || ch == b'\x00' {
                self.pos += 1;
                continue;
            }
            if ch.is_ascii_hexdigit() {
                hex.push(ch as char);
                self.pos += 1;
            } else {
                return Err(PdfError::Other(format!(
                    "invalid hex digit 0x{:02x} at position {}",
                    ch, self.pos
                )));
            }
        }

        // odd length → pad with final '0'
        if hex.len() % 2 != 0 {
            hex.push('0');
        }

        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for i in (0..hex.len()).step_by(2) {
            let byte = u8::from_str_radix(&hex[i..i + 2], 16)
                .map_err(|_| PdfError::Other("invalid hex byte".into()))?;
            bytes.push(byte);
        }

        Ok(Operand::String(bytes))
    }

    // -- array --------------------------------------------------------------

    fn parse_array(&mut self) -> Result<Operand, PdfError> {
        self.pos += 1; // consume '['
        let mut elements: Vec<Operand> = Vec::new();

        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= self.data.len() {
                return Err(PdfError::Other("unterminated array: missing ']'".into()));
            }
            if self.data[self.pos] == b']' {
                self.pos += 1;
                break;
            }
            elements.push(self.parse_operand()?);
        }

        Ok(Operand::Array(elements))
    }

    // -- inline dict --------------------------------------------------------

    fn parse_inline_dict(&mut self) -> Result<Operand, PdfError> {
        self.pos += 2; // consume '<<'
        let mut entries: Vec<(String, Operand)> = Vec::new();

        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= self.data.len() {
                return Err(PdfError::Other(
                    "unterminated inline dict: missing '>>'".into(),
                ));
            }
            if self.data[self.pos] == b'>' {
                if self.pos + 1 < self.data.len() && self.data[self.pos + 1] == b'>' {
                    self.pos += 2;
                    break;
                } else {
                    return Err(PdfError::Other(
                        "unterminated inline dict: expected '>>'".into(),
                    ));
                }
            }

            // key must be a Name
            if self.data[self.pos] != b'/' {
                return Err(PdfError::Other(format!(
                    "expected Name key in dict at position {}, got 0x{:02x}",
                    self.pos, self.data[self.pos]
                )));
            }

            let key_op = self.parse_name()?;
            let key = match key_op {
                Operand::Name(s) => s,
                _ => unreachable!(),
            };

            let value = self.parse_operand()?;
            entries.push((key, value));
        }

        Ok(Operand::Dict(entries))
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// PDF delimiter bytes (§7.2.2).
fn is_delimiter(ch: u8) -> bool {
    matches!(
        ch,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input() {
        let ops = tokenize(b"").unwrap();
        assert!(ops.is_empty());
    }

    #[test]
    fn whitespace_only() {
        let ops = tokenize(b"  \t\n\r\x0c\x00 ").unwrap();
        assert!(ops.is_empty());
    }

    #[test]
    fn comment_only() {
        let ops = tokenize(b"% this is a comment\n% another\r% more").unwrap();
        assert!(ops.is_empty());
    }

    #[test]
    fn basic_text_operators() {
        let ops = tokenize(b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET").unwrap();
        // 5 operations: BT, Tf, Td, Tj, ET — each operator flushes accumulated operands.
        assert_eq!(ops.len(), 5);

        assert_eq!(ops[0].operator, "BT");
        assert!(ops[0].operands.is_empty());

        assert_eq!(ops[1].operator, "Tf");
        assert_eq!(ops[1].operands.len(), 2);
        assert_eq!(ops[1].operands[0], Operand::Name("F1".into()));
        assert_eq!(ops[1].operands[1], Operand::Integer(12));

        assert_eq!(ops[2].operator, "Td");
        assert_eq!(ops[2].operands.len(), 2);
        assert_eq!(ops[2].operands[0], Operand::Integer(72));
        assert_eq!(ops[2].operands[1], Operand::Integer(720));

        assert_eq!(ops[3].operator, "Tj");
        assert_eq!(ops[3].operands.len(), 1);
        assert_eq!(ops[3].operands[0], Operand::String(b"Hello".to_vec()));

        assert_eq!(ops[4].operator, "ET");
        assert!(ops[4].operands.is_empty());
    }

    #[test]
    fn escaped_parens_in_string() {
        let ops = tokenize(b"(Hello \\(World\\)!) Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Tj");
        assert_eq!(
            ops[0].operands[0],
            Operand::String(b"Hello (World)!".to_vec())
        );
    }

    #[test]
    fn hex_string() {
        let ops = tokenize(b"<48656C6C6F> Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Tj");
        assert_eq!(
            ops[0].operands[0],
            Operand::String(b"Hello".to_vec())
        );
    }

    #[test]
    fn hex_string_with_whitespace() {
        let ops = tokenize(b"<4865 6C6C 6F> Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].operands[0],
            Operand::String(b"Hello".to_vec())
        );
    }

    #[test]
    fn nested_array_without_operator() {
        // No operator → operands accumulate but never flush → 0 operations.
        let ops = tokenize(b"[1 2 [3 (nested)] /Key]").unwrap();
        assert_eq!(ops.len(), 0);
    }

    #[test]
    fn nested_array_with_operator() {
        let ops = tokenize(b"[1 2 [3 (nested)] /Key] TJ").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "TJ");
        assert_eq!(ops[0].operands.len(), 1);
        match &ops[0].operands[0] {
            Operand::Array(elems) => {
                assert_eq!(elems.len(), 4);
                assert_eq!(elems[0], Operand::Integer(1));
                assert_eq!(elems[1], Operand::Integer(2));
                assert_eq!(
                    elems[2],
                    Operand::Array(vec![
                        Operand::Integer(3),
                        Operand::String(b"nested".to_vec())
                    ])
                );
                assert_eq!(elems[3], Operand::Name("Key".into()));
            }
            other => panic!("expected Array, got {:?}", other),
        }
    }

    #[test]
    fn inline_dict() {
        let ops = tokenize(b"<< /Type /XObject /Subtype /Image >> Do").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Do");
        assert_eq!(ops[0].operands.len(), 1);
        match &ops[0].operands[0] {
            Operand::Dict(entries) => {
                assert_eq!(entries.len(), 2);
                assert_eq!(entries[0].0, "Type");
                assert_eq!(entries[0].1, Operand::Name("XObject".into()));
                assert_eq!(entries[1].0, "Subtype");
                assert_eq!(entries[1].1, Operand::Name("Image".into()));
            }
            other => panic!("expected Dict, got {:?}", other),
        }
    }

    #[test]
    fn negative_numbers() {
        let ops = tokenize(b"-123 -3.14 Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Tj");
        assert_eq!(ops[0].operands[0], Operand::Integer(-123));
        assert_eq!(ops[0].operands[1], Operand::Float(-3.14));
    }

    #[test]
    fn scientific_notation() {
        let ops = tokenize(b"1.5e10 -2.0E-5 Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Tj");
        assert_eq!(ops[0].operands[0], Operand::Float(1.5e10));
        assert_eq!(ops[0].operands[1], Operand::Float(-2.0E-5));
    }

    #[test]
    fn escape_sequences() {
        let ops = tokenize(b"(\\n\\r\\t\\b\\f\\\\\\\\(\\\\)) Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].operator, "Tj");
        assert_eq!(
            ops[0].operands[0],
            Operand::String(vec![b'\n', b'\r', b'\t', 0x08, 0x0C, b'\\', b'(', b')'])
        );
    }

    #[test]
    fn octal_escape() {
        let ops = tokenize(b"(\\101\\102\\103) Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].operands[0],
            Operand::String(b"ABC".to_vec())
        );
    }

    #[test]
    fn line_continuation_in_string() {
        let ops = tokenize(b"(Hello\\\nWorld) Tj").unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].operands[0],
            Operand::String(b"HelloWorld".to_vec())
        );
    }

    #[test]
    fn unclosed_string_returns_error() {
        assert!(tokenize(b"(Hello").is_err());
    }

    #[test]
    fn unclosed_array_returns_error() {
        assert!(tokenize(b"[1 2").is_err());
    }

    #[test]
    fn unclosed_dict_returns_error() {
        assert!(tokenize(b"<< /Key /Val").is_err());
    }

    #[test]
    fn dict_key_not_name_returns_error() {
        assert!(tokenize(b"<< 123 /Val >>").is_err());
    }

    #[test]
    fn operator_no_operands() {
        let ops = tokenize(b"BT ET").unwrap();
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].operator, "BT");
        assert!(ops[0].operands.is_empty());
        assert_eq!(ops[1].operator, "ET");
        assert!(ops[1].operands.is_empty());
    }

    #[test]
    fn operands_accumulate_per_operator() {
        let ops = tokenize(b"10 20 Td 30 40 Td").unwrap();
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].operator, "Td");
        assert_eq!(ops[0].operands, vec![Operand::Integer(10), Operand::Integer(20)]);
        assert_eq!(ops[1].operator, "Td");
        assert_eq!(ops[1].operands, vec![Operand::Integer(30), Operand::Integer(40)]);
    }
}

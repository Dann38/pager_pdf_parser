use pdf_core::elements::{extract_elements, tokenize, PageElement, PathType};
use pdf_core::page::Rect;
use pdf_core::parser::{Document, XRefTable};

// ---------------------------------------------------------------------------
// Fixture helpers
// ---------------------------------------------------------------------------

fn read_fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures")
        .join(name);
    std::fs::read(path).expect("failed to read fixture")
}

fn dummy_xref() -> XRefTable {
    let pdf_data = build_minimal_pdf();
    let pdf = pdf_syntax::Pdf::new(pdf_data).unwrap();
    XRefTable::new(pdf.xref().clone())
}

fn build_minimal_pdf() -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(b"%PDF-1.4\n");
    let c = buf.len();
    buf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    buf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
    buf.extend_from_slice(b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n");
    let xref_off = buf.len();
    buf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    buf.extend_from_slice(format!("{:010} 00000 n \n", c).as_bytes());
    let c2 = c + 48;
    buf.extend_from_slice(format!("{:010} 00000 n \n", c2).as_bytes());
    let c3 = c2 + 54;
    buf.extend_from_slice(format!("{:010} 00000 n \n", c3).as_bytes());
    buf.extend_from_slice(
        format!(
            "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{}\n%%EOF",
            xref_off
        )
        .as_bytes(),
    );
    buf
}

// ---------------------------------------------------------------------------
// Document tests
// ---------------------------------------------------------------------------

#[test]
fn parse_simple_pdf() {
    let data = read_fixture("simple.pdf");
    let doc = Document::parse(data).expect("failed to parse PDF");
    assert_eq!(doc.num_pages(), 1);
    assert!(!doc.version().is_empty());
    let page = &doc.pages()[0];
    assert!(page.media_box.x1 > page.media_box.x0);
    assert!(page.media_box.y1 > page.media_box.y0);
}

#[test]
fn parse_empty_file() {
    let result = Document::parse(b"not a pdf".to_vec());
    assert!(result.is_err());
}

#[test]
fn get_object_root() {
    let data = read_fixture("simple.pdf");
    let doc = Document::parse(data).expect("failed to parse PDF");
    let root_id = doc.xref().root_id();
    let root = doc.get_object(root_id.id, root_id.generation);
    assert!(root.is_ok());
    match root.unwrap() {
        pdf_core::objects::Primitive::Dict(_) => {}
        _ => panic!("root should be a dict"),
    }
}

#[test]
fn extract_elements_from_simple_pdf() {
    let data = read_fixture("simple.pdf");
    let doc = Document::parse(data).expect("failed to parse PDF");
    assert_eq!(doc.num_pages(), 1);
    let elements = doc.extract_page_elements(0).expect("failed to extract elements");
    // simple.pdf has content — should produce some elements
    assert!(!elements.is_empty(), "expected at least one element from simple.pdf");
}

#[test]
fn extract_elements_out_of_bounds() {
    let data = read_fixture("simple.pdf");
    let doc = Document::parse(data).expect("failed to parse PDF");
    let result = doc.extract_page_elements(999);
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// Tokenizer tests
// ---------------------------------------------------------------------------

#[test]
fn tokenize_simple_text() {
    let ops = tokenize(b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET").unwrap();
    assert_eq!(ops.len(), 5);
    assert_eq!(ops[0].operator, "BT");
    assert_eq!(ops[3].operator, "Tj");
    assert_eq!(ops[4].operator, "ET");
}

#[test]
fn tokenize_hex_string() {
    let ops = tokenize(b"<48656C6C6F> Tj").unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].operator, "Tj");
    assert_eq!(
        ops[0].operands[0],
        pdf_core::elements::Operand::String(b"Hello".to_vec())
    );
}

#[test]
fn tokenize_nested_array() {
    let ops = tokenize(b"[1 2 [3 (nested)] /Key] TJ").unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].operator, "TJ");
    assert_eq!(ops[0].operands.len(), 1);
}

#[test]
fn tokenize_inline_dict() {
    let ops = tokenize(b"<< /Type /XObject /Subtype /Image >> Do").unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].operator, "Do");
    assert_eq!(ops[0].operands.len(), 1);
}

#[test]
fn tokenize_real_numbers() {
    let ops = tokenize(b"1.5 -3.14 0.001 Tj").unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].operator, "Tj");
    assert_eq!(ops[0].operands.len(), 3);
}

#[test]
fn tokenize_empty_stream() {
    let ops = tokenize(b"").unwrap();
    assert!(ops.is_empty());
}

#[test]
fn tokenize_whitespace_only() {
    let ops = tokenize(b"  \t\n\r ").unwrap();
    assert!(ops.is_empty());
}

// ---------------------------------------------------------------------------
// Extractor tests
// ---------------------------------------------------------------------------

fn extract(bytes: &[u8]) -> Vec<PageElement> {
    let ops = tokenize(bytes).unwrap();
    extract_elements(&ops, None, &dummy_xref(), &Rect::new(0.0, 0.0, 612.0, 792.0)).unwrap()
}

#[test]
fn text_from_tj() {
    let elems = extract(b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Text(t) => assert_eq!(t.text, "Hello"),
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn text_from_tj_array() {
    let elems = extract(b"BT /F1 12 Tf 100 700 Td [(Hel) -250 (lo)] TJ ET");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Text(t) => assert_eq!(t.text, "Hello"),
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn tj_array_numbers_only_skipped() {
    let elems = extract(b"BT /F1 12 Tf 100 700 Td [-250 -300] TJ ET");
    assert!(elems.is_empty());
}

#[test]
fn rectangle_path() {
    let elems = extract(b"0 0 100 100 re f");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Path(p) => {
            assert_eq!(p.path_type, PathType::Fill);
            assert_eq!(p.segments.len(), 5); // M L L L Z
        }
        other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn do_missing_image_no_panic() {
    let elems = extract(b"/MissingImage Do");
    assert!(elems.is_empty());
}

#[test]
fn curve_v_operator() {
    let elems = extract(b"10 20 m 30 40 50 60 v S");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Path(p) => {
            assert_eq!(p.segments.len(), 2); // M + C
            assert_eq!(p.segments[0].cmd, 'M');
            assert_eq!(p.segments[1].cmd, 'C');
            assert_eq!(p.segments[1].points[0], (10.0, 20.0));
            assert_eq!(p.segments[1].points[1], (30.0, 40.0));
            assert_eq!(p.segments[1].points[2], (50.0, 60.0));
        }
        other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn curve_y_operator() {
    let elems = extract(b"10 20 m 30 40 50 60 y S");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Path(p) => {
            assert_eq!(p.segments.len(), 2);
            assert_eq!(p.segments[1].cmd, 'C');
            assert_eq!(p.segments[1].points[0], (30.0, 40.0));
            assert_eq!(p.segments[1].points[1], (50.0, 60.0));
            assert_eq!(p.segments[1].points[2], (50.0, 60.0));
        }
        other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn single_quote_operator_expanded() {
    let elems = extract(b"BT /F1 12 Tf 0 14 TL 72 720 Td (Hello) Tj 0 -14 Td (Hello) Tj ET");
    assert_eq!(elems.len(), 2);
    match &elems[0] {
        PageElement::Text(t) => assert_eq!(t.text, "Hello"),
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
    match &elems[1] {
        PageElement::Text(t) => assert_eq!(t.text, "Hello"),
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn double_quote_operator_expanded() {
    let elems =
        extract(b"BT /F1 12 Tf 0 14 TL 72 720 Td 2 Tw 3 Tc 0 -14 Td (World) Tj ET");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Text(t) => assert_eq!(t.text, "World"),
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn text_element_has_fields() {
    let elems = extract(b"BT /F1 12 Tf 1 0 0 1 100 200 Tm (Hi) Tj ET");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Text(t) => {
            assert_eq!(t.text, "Hi");
            assert_eq!(t.font_name.as_deref(), Some("F1"));
            assert!((t.font_size - 12.0).abs() < 1e-10);
            assert_eq!(t.position, (100.0, 200.0));
        }
        other => panic!("expected Text, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn path_element_has_fields() {
    let elems = extract(b"0.5 G 0.2 g 10 20 m 30 40 l S");
    assert_eq!(elems.len(), 1);
    match &elems[0] {
        PageElement::Path(p) => {
            assert_eq!(p.path_type, PathType::Stroke);
            assert_eq!(p.stroke_color, (0.5, 0.5, 0.5));
            assert_eq!(p.fill_color, (0.2, 0.2, 0.2));
            assert_eq!(p.segments.len(), 2);
            assert_eq!(p.segments[0].cmd, 'M');
            assert_eq!(p.segments[1].cmd, 'L');
        }
        other => panic!("expected Path, got {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn save_restore_preserves_state() {
    let elems = extract(b"q 2 0 0 2 50 50 cm 10 20 m 30 40 l S Q 30 40 m 50 60 l S");
    assert_eq!(elems.len(), 2);
    match &elems[0] {
        PageElement::Path(p) => {
            assert_eq!(p.segments[0].points[0], (10.0, 20.0));
            assert!((p.bbox.0 - 70.0).abs() < 1.0);
        }
        _ => {}
    }
}

#[test]
fn empty_operations_returns_empty() {
    let ops: Vec<pdf_core::elements::Operation> = vec![];
    let elements =
        extract_elements(&ops, None, &dummy_xref(), &Rect::new(0.0, 0.0, 612.0, 792.0)).unwrap();
    assert!(elements.is_empty());
}

"""Tests for the PDF parser Python bindings."""
import pytest
from pager_pdf_parser import parse, Document, Page, PageElement, PDFParseError

SIMPLE_PDF = "tests/fixtures/simple.pdf"


# ── Import ────────────────────────────────────────────────────────────

def test_import():
    """All public names are importable from the package."""
    from pager_pdf_parser import (
        parse, Document, Page, PageElement,
        TextElement, PathElement, ImageElement,
        ElementType, PathType, PDFParseError,
        ContentStream, Operation,
        __version__,
    )
    assert isinstance(__version__, str)


# ── parse() ───────────────────────────────────────────────────────────

def test_parse_str():
    """parse() accepts a file path string."""
    doc = parse(SIMPLE_PDF)
    assert isinstance(doc, Document)


def test_parse_invalid_file():
    """parse() raises FileNotFoundError for missing files."""
    with pytest.raises(FileNotFoundError):
        parse("/tmp/nonexistent_pdf_file_12345.pdf")


def test_parse_invalid_bytes():
    """parse() raises PDFParseError for invalid PDF bytes."""
    with pytest.raises(PDFParseError):
        parse(b"not a valid pdf")


def test_parse_wrong_type():
    """parse() raises TypeError for unsupported argument types."""
    with pytest.raises(TypeError):
        parse(42)


# ── Document ──────────────────────────────────────────────────────────

def test_document_header():
    doc = parse(SIMPLE_PDF)
    assert doc.header.startswith("PDF-")


def test_document_pages_property():
    """doc.pages is a property, not a method."""
    doc = parse(SIMPLE_PDF)
    pages = doc.pages
    assert isinstance(pages, list)
    assert len(pages) == doc.num_pages
    assert isinstance(pages[0], Page)


def test_document_getitem():
    doc = parse(SIMPLE_PDF)
    assert isinstance(doc[0], Page)
    assert doc[0].number == 1


def test_document_getitem_out_of_range():
    doc = parse(SIMPLE_PDF)
    with pytest.raises(IndexError):
        _ = doc[10000]


def test_document_is_encrypted():
    doc = parse(SIMPLE_PDF)
    assert isinstance(doc.is_encrypted, bool)


def test_document_version_alias():
    """doc.version still works as deprecated alias for doc.header."""
    doc = parse(SIMPLE_PDF)
    assert doc.version == doc.header


# ── Page ──────────────────────────────────────────────────────────────

def test_page_crop_box():
    doc = parse(SIMPLE_PDF)
    page = doc[0]
    cb = page.crop_box
    assert len(cb) == 4
    assert all(isinstance(v, float) for v in cb)


def test_page_elements():
    doc = parse(SIMPLE_PDF)
    page = doc[0]
    elements = page.elements()
    assert isinstance(elements, list)


def test_page_elements_are_page_element():
    doc = parse(SIMPLE_PDF)
    page = doc[0]
    elements = page.elements()
    for elem in elements:
        assert isinstance(elem, PageElement)


def test_empty_page_no_panic():
    """Accessing elements on pages without content should not crash."""
    doc = parse(SIMPLE_PDF)
    for page in doc.pages:
        _ = page.elements()


# ── Class hierarchy ───────────────────────────────────────────────────

def test_text_element_is_page_element():
    doc = parse(SIMPLE_PDF)
    texts = doc[0].text()
    if texts:
        assert isinstance(texts[0], PageElement)


def test_text_elements_have_fields():
    doc = parse(SIMPLE_PDF)
    texts = doc[0].text()
    for t in texts:
        assert isinstance(t.text, str)
        assert isinstance(t.font_size, float)
        assert hasattr(t, 'matrix')
        assert hasattr(t, 'page')
        # page number should be 1-based
        assert t.page >= 1


def test_path_elements_have_fields():
    doc = parse(SIMPLE_PDF)
    paths = doc[0].paths()
    for p in paths:
        assert isinstance(p.path_type, int)
        assert isinstance(p.fill_color, tuple)
        assert isinstance(p.stroke_color, tuple)
        assert isinstance(p.line_width, float)
        assert isinstance(p.points, list)
        assert isinstance(p.commands, list)
        assert hasattr(p, 'page')


def test_image_elements_have_fields():
    doc = parse(SIMPLE_PDF)
    images = doc[0].images()
    for img in images:
        assert hasattr(img, 'matrix')    # renamed from ctm
        assert isinstance(img.matrix, tuple)
        assert len(img.matrix) == 6
        assert hasattr(img, 'width')
        assert hasattr(img, 'height')
        assert hasattr(img, 'color_space')
        assert hasattr(img, 'page')


# ── ContentStream / Operation ─────────────────────────────────────────

def test_content_stream():
    doc = parse(SIMPLE_PDF)
    cs = doc[0].content_stream()
    assert isinstance(cs.raw, bytes)
    assert isinstance(cs.length, int)
    assert isinstance(cs.operations, list)
    assert cs.length == len(cs.raw)


def test_operations():
    doc = parse(SIMPLE_PDF)
    cs = doc[0].content_stream()
    for op in cs.operations:
        assert isinstance(op.operator, str)
        assert isinstance(op.operands, list)
        assert all(isinstance(o, str) for o in op.operands)


# ── Enums ─────────────────────────────────────────────────────────────

def test_element_type_int_enum():
    from pager_pdf_parser import ElementType
    assert ElementType.TEXT == 1
    assert ElementType.PATH == 2
    assert ElementType.IMAGE == 3


def test_path_type_int_enum():
    from pager_pdf_parser import PathType
    assert PathType.FILL == 1
    assert PathType.STROKE == 2
    assert PathType.FILL_STROKE == 3
    assert PathType.CLIP == 4


def test_element_type_comparison():
    """IntEnum values compare equal to their integer equivalents."""
    from pager_pdf_parser import ElementType
    assert ElementType.TEXT == 1
    assert 1 == ElementType.TEXT
    assert ElementType.TEXT is ElementType(1)


# ── Round-trip page count ─────────────────────────────────────────────

def test_roundtrip_page_count():
    """Number of pages should be consistent."""
    doc = parse(SIMPLE_PDF)
    assert doc.num_pages > 0
    assert len(doc.pages) == doc.num_pages
    for i in range(doc.num_pages):
        page = doc[i]
        assert isinstance(page, Page)
        assert page.number == i + 1


# ── parse() with pathlib.Path ─────────────────────────────────────────

def test_parse_pathlib():
    """parse() accepts pathlib.Path."""
    from pathlib import Path
    doc = parse(Path(SIMPLE_PDF))
    assert isinstance(doc, Document)


def test_parse_bytes():
    """parse() accepts raw PDF bytes."""
    with open(SIMPLE_PDF, "rb") as f:
        data = f.read()
    doc = parse(data)
    assert isinstance(doc, Document)

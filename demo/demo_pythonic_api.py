"""Demo: Pythonic API — parse(), enums, class hierarchy, ContentStream."""
import sys
from pathlib import Path
from pager_pdf_parser import (
    parse, ElementType, PathType, PDFParseError,
    PageElement, ContentStream, Operation,
)


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"

    # ── parse() из str / Path / bytes ──────────────────────────────────
    doc = parse(path)  # str
    # doc_from_pathlib = parse(Path(path))  # Path
    # with open(path, "rb") as f:
    #     doc_from_bytes = parse(f.read())  # bytes

    print(f"Document: {doc.header}")
    print(f"Pages: {doc.num_pages}")
    print(f"Encrypted: {doc.is_encrypted}")

    # ── Document.__getitem__ и .pages ──────────────────────────────────
    page = doc[0]                          # __getitem__
    print(f"Page[0]: {page.number}")
    print(f"  crop_box: {page.crop_box}")

    pages = doc.pages                      # property, не метод!
    assert len(pages) == doc.num_pages

    # ── ContentStream ──────────────────────────────────────────────────
    cs = page.content_stream()
    print(f"\nContentStream: length={cs.length}, operations={len(cs.operations)}")
    for op in cs.operations[:5]:
        print(f"  {op.operator} {op.operands}")

    # ── Class hierarchy ────────────────────────────────────────────────
    elements = page.elements()
    print(f"\nTotal elements: {len(elements)}")

    for elem in elements:
        assert isinstance(elem, PageElement)  # базовая проверка

        if elem.element_type == ElementType.TEXT:
            print(f"  TEXT: \"{elem.text[:40]}\" font={elem.font_name} size={elem.font_size} page={elem.page}")

        elif elem.element_type == ElementType.PATH:
            pt = PathType(elem.path_type)
            print(f"  PATH: {pt.name} fill={elem.fill_color} stroke={elem.stroke_color}")

        elif elem.element_type == ElementType.IMAGE:
            print(f"  IMAGE: {elem.width}x{elem.height} {elem.color_space} matrix={elem.matrix}")

    # ── Типизированные методы ──────────────────────────────────────────
    print(f"\nText: {len(page.text())}, Paths: {len(page.paths())}, Images: {len(page.images())}")

    # Проверка иерархии
    if page.text():
        t = page.text()[0]
        assert isinstance(t, PageElement)
        print(f"text()[0] is PageElement: True")

    # ── Error handling ─────────────────────────────────────────────────
    try:
        parse(b"not a pdf")
    except PDFParseError as e:
        print(f"PDFParseError: {e}")


if __name__ == "__main__":
    main()

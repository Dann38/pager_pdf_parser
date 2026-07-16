"""
PDF fixture generator for pager_pdf_parser test suite.

Generates minimal, valid PDF files using only the Python standard library.
Each fixture exercises specific parsing paths.

Fixtures produced (in tests/fixtures/):
  paths.pdf    — 6 vector-graphic elements (Fill, Stroke, FillStroke)
  combined.pdf — 2 text blocks, 2 paths, 1 embedded 16x16 image

Usage:
    python tools/generate_fixtures.py           # generate all fixtures
    python tools/generate_fixtures.py --verify  # also run parse() verification
"""

from __future__ import annotations

import sys
import os
from typing import List, Tuple


FIXTURES_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "tests", "fixtures",
)


# =============================================================================
# PDF assembler
# =============================================================================

def assemble_pdf(
    objects: List[Tuple[int, int, bytes]],
    root_ref: str,
    version: bytes = b"%PDF-1.4\n",
) -> bytes:
    """Build a minimal valid PDF from ordered object definitions.

    Each ``(num, gen, payload)`` tuple produces a ``num gen obj`` /
    ``endobj`` pair.  Byte offsets for the cross-reference table are
    computed automatically.
    """
    buf = bytearray()
    buf.extend(version)

    offsets: List[int] = [0]                     # slot 0 = free entry
    for num, gen, payload in objects:
        offsets.append(len(buf))
        buf.extend(f"{num} {gen} obj\n".encode())
        buf.extend(payload)
        buf.extend(b"\nendobj\n")

    total = len(offsets)
    xref_start = len(buf)

    # ---- cross-reference table ------------------------------------------
    buf.extend(b"xref\n")
    buf.extend(f"0 {total}\n".encode())
    buf.extend(b"0000000000 65535 f \n")          # entry 0
    for off in offsets[1:]:
        buf.extend(f"{off:010} 00000 n \n".encode())

    # ---- trailer --------------------------------------------------------
    buf.extend(
        f"trailer\n<< /Size {total} /Root {root_ref} >>\n"
        f"startxref\n{xref_start}\n%%EOF\n".encode()
    )
    return bytes(buf)


def stream_payload(length_ref: str, data: bytes, extra: str = "") -> bytes:
    """Payload for a stream object (dict header + stream/endstream)."""
    return (
        f"<< /Length {length_ref}{extra} >>\nstream\n".encode()
        + data
        + b"\nendstream"
    )


# =============================================================================
# paths.pdf  — six vector-graphic elements
# =============================================================================

def generate_paths_pdf() -> bytes:
    """One Letter-size page with 2 Fill, 3 Stroke, and 1 FillStroke paths."""
    content = (
        b"1 0 0 rg 50 600 100 50 re f\n"
        b"0 0 1 RG 2 w 200 550 150 80 re S\n"
        b"0 1 0 RG 3 w 50 400 m 500 450 l S\n"
        b"0 0 0 RG 1 w 50 200 m 150 350 250 100 350 250 c S\n"
        b"1 1 0 rg 50 100 m 150 150 200 50 250 100 c "
        b"250 100 150 150 50 100 c f\n"
        b"1 0 1 rg 0 1 1 RG 3 w 400 600 100 100 re B"
    )
    clen = len(content)

    objects = [
        (1, 0, b"<< /Type /Catalog /Pages 2 0 R >>"),
        (2, 0, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (3, 0,
         b"<< /Type /Page /Parent 2 0 R "
         b"/MediaBox [0 0 612 792] "
         b"/Contents 4 0 R "
         b"/Resources << >> >>"),
        (4, 0, stream_payload("5 0 R", content)),
        (5, 0, str(clen).encode()),
    ]
    return assemble_pdf(objects, "1 0 R")


# =============================================================================
# combined.pdf  — text + paths + embedded image
# =============================================================================

def generate_combined_pdf() -> bytes:
    """One Letter-size page with 2 text blocks, 2 paths, 1 embedded image."""
    # 16x16 checkerboard image (red/blue, 4-px cells)
    img = _checkerboard(16, 16, 4)
    img_len = len(img)

    # Content stream
    content = (
        b"BT /F1 24 Tf 1 0 0 rg 100 700 Td (Hello World) Tj ET\n"
        b"BT /F2 18 Tf 0 0 1 rg 100 650 Td (Times-Roman Sample) Tj ET\n"
        b"0.8 0.2 0.2 rg 300 500 150 100 re f\n"
        b"0.2 0.2 0.8 RG 3 w 300 350 150 100 re S\n"
        b"q 100 0 0 100 300 100 cm /Im1 Do Q"
    )
    clen = len(content)

    # Resource dictionary
    resources = (
        b"<<"
        b"/Font <<"
        b"/F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"
        b"/F2 << /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>"
        b">>"
        b"/XObject << /Im1 6 0 R >>"
        b">>"
    )

    objects = [
        (1, 0, b"<< /Type /Catalog /Pages 2 0 R >>"),
        (2, 0, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (3, 0,
         b"<< /Type /Page /Parent 2 0 R "
         b"/MediaBox [0 0 612 792] "
         b"/Contents 4 0 R "
         b"/Resources " + resources + b" >>"),
        (4, 0, stream_payload("5 0 R", content)),
        (5, 0, str(clen).encode()),
        (6, 0, stream_payload(
            "7 0 R", img,
            extra=" /Type /XObject /Subtype /Image"
                  " /Width 16 /Height 16"
                  " /BitsPerComponent 8"
                  " /ColorSpace /DeviceRGB",
        )),
        (7, 0, str(img_len).encode()),
    ]
    return assemble_pdf(objects, "1 0 R")


def _checkerboard(w: int, h: int, cell: int) -> bytes:
    """Raw RGB bytes for a w*h checkerboard (red/blue cells)."""
    pixels = bytearray()
    for y in range(h):
        for x in range(w):
            if ((x // cell) + (y // cell)) % 2 == 0:
                pixels.extend([255, 0, 0])
            else:
                pixels.extend([0, 0, 255])
    return bytes(pixels)


# =============================================================================
# CLI
# =============================================================================

GENERATORS = {
    "paths.pdf": generate_paths_pdf,
    "combined.pdf": generate_combined_pdf,
}


def main() -> None:
    """Generate fixture PDFs.  With --verify also parse them."""
    os.makedirs(FIXTURES_DIR, exist_ok=True)

    for name, gen in GENERATORS.items():
        path = os.path.join(FIXTURES_DIR, name)
        pdf = gen()
        with open(path, "wb") as fh:
            fh.write(pdf)
        print(f"[generate] {path}  ({len(pdf)} bytes)")

    if "--verify" in sys.argv:
        _verify()


def _verify() -> None:
    """Parse each fixture with pager_pdf_parser and print element counts."""
    try:
        project_root = os.path.dirname(
            os.path.dirname(os.path.abspath(__file__))
        )
        sys.path.insert(0, os.path.join(project_root, "python"))
        from pager_pdf_parser import parse
    except ImportError as exc:
        print(f"[verify] Cannot import pager_pdf_parser: {exc}")
        return

    for name, _gen in GENERATORS.items():
        path = os.path.join(FIXTURES_DIR, name)
        try:
            doc = parse(path)
            page = doc[0]
            texts = page.text()
            paths = page.paths()
            images = page.images()
            print(
                f"[verify] {name}: "
                f"Texts={len(texts)}, Paths={len(paths)}, Images={len(images)}"
            )
            for i, p in enumerate(paths):
                print(
                    f"         path[{i}]: type={p.path_type}, "
                    f"segments={len(p.points)}/{len(p.commands)}"
                )
        except Exception as exc:
            print(f"[verify] {name}: PARSE ERROR — {exc}")


if __name__ == "__main__":
    main()

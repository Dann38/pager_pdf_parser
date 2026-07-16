"""Pager PDF Parser -- низкоуровневая библиотека для извлечения базовых элементов PDF."""

from enum import IntEnum

# ---- Re-exports from the native Rust module ---------------------------------
try:
    from pager_pdf_parser._core import (
        ContentStream,
        Document,
        ImageElement,
        Operation,
        PDFParseError,
        Page,
        PageElement,
        PathElement,
        TextElement,
        __version__,
        parse,
    )
except ImportError:
    from _core import (  # fallback for editable install where _core is top-level
        ContentStream,
        Document,
        ImageElement,
        Operation,
        PDFParseError,
        Page,
        PageElement,
        PathElement,
        TextElement,
        __version__,
        parse,
    )

# ---- IntEnum definitions (pure Python) --------------------------------------

class ElementType(IntEnum):
    """Type of a PDF page element."""
    TEXT  = 1
    PATH  = 2
    IMAGE = 3


class PathType(IntEnum):
    """Type of a path-drawing operation."""
    FILL        = 1
    STROKE      = 2
    FILL_STROKE = 3
    CLIP        = 4

# ---- Public API surface -----------------------------------------------------

__all__ = [
    # Classes (native)
    "ContentStream",
    "Document",
    "ImageElement",
    "Operation",
    "PDFParseError",
    "Page",
    "PageElement",
    "PathElement",
    "TextElement",
    # Functions
    "parse",
    # Enums (pure Python)
    "ElementType",
    "PathType",
    # Version
    "__version__",
]

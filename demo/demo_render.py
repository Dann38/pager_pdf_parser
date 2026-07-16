#!/usr/bin/env python3
"""Demo: PDF page rendering via matplotlib.

Usage:
    python demo/demo_render.py <file.pdf> [--page N] [--output out.png] [--bboxes]

Examples:
    # Show first page in a window
    python demo/demo_render.py document.pdf

    # Save page 3 to PNG
    python demo/demo_render.py document.pdf --page 3 --output page3.png

    # Show all pages with debug bounding boxes
    python demo/demo_render.py document.pdf --bboxes

    # Save all pages as individual PNGs
    python demo/demo_render.py document.pdf --output out.png
    # -> out_page_1.png, out_page_2.png, ...

Dependencies:
    pip install pager_pdf_parser[demo]
"""

import argparse
import io
import sys
from pathlib import Path

# --- Import checks -------------------------------------------------------------

try:
    import matplotlib
    import matplotlib.pyplot as plt
    from matplotlib.patches import Rectangle, Patch
except ImportError:
    sys.exit(
        "matplotlib is required for demo_render.py.\n"
        "Install it: pip install pager_pdf_parser[demo]"
    )

try:
    from PIL import Image as PILImage
except ImportError:
    sys.exit(
        "Pillow is required for demo_render.py.\n"
        "Install it: pip install pager_pdf_parser[demo]"
    )

from pager_pdf_parser import (
    ElementType,
    PDFParseError,
    PathType,
    parse,
)


# --- Element renderers ---------------------------------------------------------

def render_text(ax, elem):
    """Render a TextElement on the given Axes at its baseline position."""
    x, y = elem.position
    color = elem.color  # (r, g, b) 0..1
    ax.text(
        x, y, elem.text,
        fontsize=elem.font_size,
        fontfamily="monospace",
        color=color,
        verticalalignment="baseline",
        clip_on=True,
    )


def render_path(ax, elem):
    """Render a PathElement as a filled/stroked bounding-box rectangle."""
    x0, y0, x1, y1 = elem.bbox

    # Guard against degenerate bboxes
    if x1 <= x0 or y1 <= y0:
        return

    w = x1 - x0
    h = y1 - y0

    facecolor = elem.fill_color if elem.path_type in (PathType.FILL, PathType.FILL_STROKE) else "none"
    edgecolor = elem.stroke_color if elem.path_type in (PathType.STROKE, PathType.FILL_STROKE) else "none"

    # Skip invisible paths (e.g. CLIP with no color)
    if facecolor == "none" and edgecolor == "none":
        return

    rect = Rectangle(
        (x0, y0), w, h,
        facecolor=facecolor,
        edgecolor=edgecolor,
        linewidth=elem.line_width,
        clip_on=True,
    )
    ax.add_patch(rect)


def render_image(ax, elem):
    """Render an ImageElement by decoding its raw bytes and placing via imshow."""
    x0, y0, x1, y1 = elem.bbox

    # Guard against degenerate bboxes
    if x1 <= x0 or y1 <= y0:
        return

    pil_img = _decode_image(elem)
    if pil_img is None:
        return

    ax.imshow(
        pil_img,
        extent=[x0, x1, y0, y1],
        aspect="auto",
        origin="lower",
        clip_on=True,
    )


def _decode_image(elem):
    """Decode elem.image_data into a PIL Image.

    Returns None if decoding fails (with a warning to stderr).
    """
    # Try standard image decoding first (JPEG, PNG, etc.)
    try:
        return PILImage.open(io.BytesIO(elem.image_data))
    except Exception:
        pass

    # Fallback: raw pixel data
    width = elem.width
    height = elem.height
    data_len = len(elem.image_data)
    cs = elem.color_space

    try:
        if cs == "DeviceRGB" and data_len == width * height * 3:
            return PILImage.frombytes("RGB", (width, height), elem.image_data)
        elif cs == "DeviceGray" and data_len == width * height:
            return PILImage.frombytes("L", (width, height), elem.image_data)
        elif cs == "DeviceCMYK" and data_len == width * height * 4:
            img = PILImage.frombytes("CMYK", (width, height), elem.image_data)
            return img.convert("RGB")
    except Exception:
        pass

    print(
        f"  [warn] Cannot decode image: {cs}, {data_len} bytes, "
        f"{width}x{height}",
        file=sys.stderr,
    )
    return None


# --- Color-coded bounding boxes per element type -------------------------------

_ELEMENT_BBOX_STYLE = {
    ElementType.TEXT: {
        "label": "Text",
        "facecolor": "#BBDEFB",   # light blue
        "edgecolor": "#1976D2",   # dark blue
    },
    ElementType.PATH: {
        "label": "Path",
        "facecolor": "#C8E6C9",   # light green
        "edgecolor": "#388E3C",   # dark green
    },
    ElementType.IMAGE: {
        "label": "Image",
        "facecolor": "#FFE0B2",   # light orange
        "edgecolor": "#F57C00",   # dark orange
    },
}


def render_bbox(ax, elem):
    """Draw a color-coded bounding box based on element type."""
    x0, y0, x1, y1 = elem.bbox
    if x1 <= x0 or y1 <= y0:
        return

    et = ElementType(elem.element_type)
    style = _ELEMENT_BBOX_STYLE.get(et)
    if style is None:
        return

    rect = Rectangle(
        (x0, y0), x1 - x0, y1 - y0,
        facecolor=style["facecolor"],
        edgecolor=style["edgecolor"],
        linewidth=1.0,
        linestyle="-",
        alpha=0.35,
        zorder=100,  # on top of everything
    )
    ax.add_patch(rect)


def _add_bbox_legend(ax):
    """Add a legend for the bounding-box colour scheme."""
    handles = [
        Patch(facecolor=s["facecolor"], edgecolor=s["edgecolor"], linewidth=1.0,
              label=s["label"])
        for s in _ELEMENT_BBOX_STYLE.values()
    ]
    ax.legend(
        handles=handles,
        loc="upper right",
        fontsize=7,
        framealpha=0.9,
        title="Elements",
        title_fontsize=8,
    )


# --- Page-level orchestration -------------------------------------------------

def render_page(ax, page, draw_bboxes=False):
    """Render every element of a Page onto the given matplotlib Axes."""
    ax.set_xlim(0, page.width)
    ax.set_ylim(0, page.height)
    ax.set_aspect("equal")
    # PDF origin is bottom-left, which matches matplotlib's default.
    # No invert_yaxis() — that would mirror elements around the horizontal centerline.

    # Layer 1: paths (background)
    for path_elem in page.paths():
        render_path(ax, path_elem)

    # Layer 2: images (middle)
    for img_elem in page.images():
        render_image(ax, img_elem)

    # Layer 3: text (top)
    for text_elem in page.text():
        render_text(ax, text_elem)

    # Debug bboxes on top of everything
    if draw_bboxes:
        for elem in page.elements():
            render_bbox(ax, elem)
        _add_bbox_legend(ax)


def _output_path_for_page(output_path, page_number):
    """Generate a per-page filename from the base output path.

    Example: 'out.png' with page 3 -> 'out_page_3.png'
    """
    path = Path(output_path)
    stem = path.stem
    suffix = path.suffix
    return path.with_name(f"{stem}_page_{page_number}{suffix}")


def _show_figure():
    """Attempt to switch to an interactive backend and display the figure."""
    for backend in ("TkAgg", "Qt5Agg", "QtAgg", "MacOSX"):
        try:
            plt.switch_backend(backend)
            break
        except Exception:
            continue
    else:
        print(
            "No interactive display backend available.\n"
            "Use --output to save to a file instead.\n"
            "Example: python demo/demo_render.py <file.pdf> --output out.png",
            file=sys.stderr,
        )
        return
    try:
        plt.show(block=True)
    except Exception as e:
        print(
            f"Cannot display figure: {e}\n"
            "Use --output to save to a file instead.\n"
            "Example: python demo/demo_render.py <file.pdf> --output out.png",
            file=sys.stderr,
        )


def render_single_page(page, output=None, draw_bboxes=False):
    """Create a figure, render one page, and either show or save it."""
    fig, ax = plt.subplots(figsize=(page.width / 72, page.height / 72), dpi=72)
    render_page(ax, page, draw_bboxes)

    if output:
        matplotlib.use("Agg")
        fig.savefig(output, dpi=72, bbox_inches="tight", pad_inches=0)
        print(f"Saved: {output}")
    else:
        _show_figure()

    plt.close(fig)


def render_all_pages(doc, output=None, draw_bboxes=False):
    """Render all pages of the document.

    Without --output: show up to 4 pages in subplots; error for >4.
    With --output: save each page as a separate PNG file.
    """
    num_pages = doc.num_pages
    if num_pages == 0:
        print("Document has 0 pages — nothing to render.", file=sys.stderr)
        return

    pages = list(doc.pages)

    if output:
        # Batch save mode: render each page to its own file
        for i, page in enumerate(pages, start=1):
            out_path = _output_path_for_page(output, i)
            render_single_page(page, output=str(out_path), draw_bboxes=draw_bboxes)
        print(f"Rendered {num_pages} page(s) to {_output_path_for_page(output, 1).parent}")
        return

    # Interactive multi-page mode
    if num_pages > 4:
        print(
            f"Document has {num_pages} pages. Use --output to save all pages as images.\n"
            f"Example: python demo/demo_render.py <file.pdf> --output out.png",
            file=sys.stderr,
        )
        sys.exit(1)

    # Subplot layout for 2-4 pages
    if num_pages == 1:
        rows, cols = 1, 1
    elif num_pages == 2:
        rows, cols = 1, 2
    else:
        rows, cols = 2, 2

    fig, axes = plt.subplots(rows, cols, figsize=(cols * 8, rows * 10))
    if num_pages == 1:
        axes = [axes]
    else:
        axes = axes.flatten()

    for i, page in enumerate(pages):
        render_page(axes[i], page, draw_bboxes)
        axes[i].set_title(f"Page {page.number}")

    # Hide unused subplots
    for j in range(num_pages, len(axes)):
        axes[j].set_visible(False)

    plt.tight_layout()
    _show_figure()
    plt.close(fig)


# --- CLI entry point -----------------------------------------------------------

def main():
    parser = argparse.ArgumentParser(
        description="Render PDF pages using matplotlib.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__,
    )
    parser.add_argument(
        "file",
        type=Path,
        help="Path to the PDF file to render.",
    )
    parser.add_argument(
        "--page", "-p",
        type=int,
        default=None,
        metavar="N",
        help="Render a specific page (1-based). If omitted, renders all pages.",
    )
    parser.add_argument(
        "--output", "-o",
        type=Path,
        default=None,
        metavar="PATH",
        help="Save to PNG instead of displaying. "
             "For multi-page: each page gets a numeric suffix (e.g. out_page_1.png).",
    )
    parser.add_argument(
        "--bboxes", "-b",
        action="store_true",
        default=False,
        help="Draw debug bounding boxes around all elements.",
    )

    args = parser.parse_args()

    # Validate input file exists
    if not args.file.exists():
        print(f"File not found: {args.file}", file=sys.stderr)
        sys.exit(1)

    # Parse the PDF
    try:
        doc = parse(str(args.file))
    except PDFParseError as e:
        print(f"Failed to parse PDF: {e}", file=sys.stderr)
        sys.exit(1)

    if doc.num_pages == 0:
        print("Document has 0 pages — nothing to render.", file=sys.stderr)
        sys.exit(0)

    # Single-page mode
    if args.page is not None:
        if args.page < 1 or args.page > doc.num_pages:
            print(
                f"Invalid page number: {args.page}. "
                f"Document has {doc.num_pages} page(s).",
                file=sys.stderr,
            )
            sys.exit(1)

        page = doc[args.page - 1]
        output = str(args.output) if args.output else None
        render_single_page(page, output=output, draw_bboxes=args.bboxes)
        return

    # All-pages mode
    render_all_pages(
        doc,
        output=str(args.output) if args.output else None,
        draw_bboxes=args.bboxes,
    )


if __name__ == "__main__":
    main()

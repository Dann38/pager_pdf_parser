"""Demo: extract text, paths, and images from a PDF page."""
import sys
from pager_pdf_parser import parse, ElementType, PathType


def main() -> None:
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
    doc = parse(path)
    print(f"PDF: {path}")
    print(f"Header: {doc.header}")
    print(f"Pages: {doc.num_pages}")
    print(f"Encrypted: {doc.is_encrypted}")

    for page in doc.pages:
        print(f"\n--- Page {page.number} ---")
        print(f"  MediaBox: {page.media_box}")
        print(f"  CropBox: {page.crop_box}")
        print(f"  Rotation: {page.rotation}")
        print(f"  Size: {page.width:.1f} x {page.height:.1f}")

        elements = page.elements()
        print(f"  Total elements: {len(elements)}")

        texts = page.text()
        paths = page.paths()
        images = page.images()

        print(f"  Text elements: {len(texts)}")
        for t in texts:
            font = t.font_name or "?"
            text_preview = t.text[:60].replace("\n", "\\n") if t.text else ""
            elem_type = ElementType(t.element_type)
            print(f"    [{font}] size={t.font_size:.1f} @ ({t.position[0]:.1f}, {t.position[1]:.1f}) \"{text_preview}\" page={t.page} type={elem_type.name}")

        print(f"  Path elements: {len(paths)}")
        for p in paths:
            pt = PathType(p.path_type)
            n_commands = len(p.commands) if p.commands else 0
            print(f"    type={pt.name} fill={p.fill_color} stroke={p.stroke_color} line_width={p.line_width:.2f} commands={n_commands}")

        print(f"  Image elements: {len(images)}")
        for img in images:
            data_len = len(img.image_data) if img.image_data else 0
            print(f"    {img.color_space} {img.width}x{img.height} bbox=({img.bbox[0]:.1f}, {img.bbox[1]:.1f}, {img.bbox[2]:.1f}, {img.bbox[3]:.1f}) size={data_len} bytes matrix=({img.matrix[0]:.2f}, {img.matrix[1]:.2f}, {img.matrix[3]:.2f}, {img.matrix[4]:.2f})")


if __name__ == "__main__":
    main()

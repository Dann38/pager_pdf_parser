"""Demo: parse PDF document and print metadata."""
import sys
from pager_pdf_parser import parse


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
    doc = parse(path)

    print(f"PDF Header: {doc.header}")
    print(f"Pages: {doc.num_pages}")
    print(f"Encrypted: {doc.is_encrypted}")

    trailer = doc.trailer()
    print(f"Trailer keys: {list(trailer.keys())}")

    metadata = doc.metadata()
    if metadata is not None:
        print(f"Metadata keys: {list(metadata.keys())}")
    else:
        print("Metadata: None")

    for i, page in enumerate(doc.pages):
        mb = page.media_box
        print(f"  Page {page.number}: media_box=({mb[0]:.0f}, {mb[1]:.0f}, {mb[2]:.0f}, {mb[3]:.0f}), rotation={page.rotation}")


if __name__ == "__main__":
    main()

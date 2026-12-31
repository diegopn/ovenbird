#!/usr/bin/env python3
"""Create a deterministic PDF for the preview benchmark."""

import argparse
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pages", type=int, default=100)
    args = parser.parse_args()
    if args.pages < 1:
        parser.error("pages must be positive")
    page_ids = " ".join(f"{4 + 2 * index} 0 R" for index in range(args.pages))
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        f"<< /Type /Pages /Count {args.pages} /Kids [{page_ids}] >>".encode(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    for index in range(args.pages):
        page_id = 4 + 2 * index
        objects.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            f"/Resources << /Font << /F1 3 0 R >> >> /Contents {page_id + 1} 0 R >>".encode()
        )
        lines = ["0.95 0.95 0.95 rg 20 20 572 752 re f", "0.1 0.2 0.4 rg"]
        for line in range(45):
            lines.append(
                f"BT /F1 12 Tf 36 {750 - line * 16} Td "
                f"(Page {index + 1} - line {line + 1} - preview performance test) Tj ET"
            )
        stream = "\n".join(lines).encode()
        objects.append(f"<< /Length {len(stream)} >>\nstream\n".encode() + stream + b"\nendstream")
    output = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for index, obj in enumerate(objects, 1):
        offsets.append(len(output))
        output.extend(f"{index} 0 obj\n".encode() + obj + b"\nendobj\n")
    xref = len(output)
    output.extend(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    for offset in offsets[1:]:
        output.extend(f"{offset:010d} 00000 n \n".encode())
    output.extend(
        f"trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    )
    with args.output.open("xb") as file:
        file.write(output)


if __name__ == "__main__":
    main()

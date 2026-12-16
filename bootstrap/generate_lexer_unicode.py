"""Generate lexer_unicode_data.tk from two local Unicode Character Database files."""

import argparse
from pathlib import Path

UNICODE = "18.0.0"


def encoded_ranges(path, properties):
    lines = path.read_text(encoding="utf-8").splitlines()
    if not lines or lines[0] != f"# {path.stem}-{UNICODE}.txt":
        raise ValueError(f"expected Unicode {UNICODE} data in {path}")
    selected = []
    for line in lines:
        fields = line.partition("#")[0].split(";")
        if len(fields) < 2 or fields[1].strip() not in properties:
            continue
        bounds = fields[0].strip().split("..")
        start, end = int(bounds[0], 16), int(bounds[-1], 16)
        if end >= 128:  # ASCII is handled separately by the lexer.
            selected.append((max(start, 128), end))

    merged = []
    for start, end in sorted(selected):
        if merged and merged[-1][1] + 1 == start:
            merged[-1] = (merged[-1][0], end)
        else:
            merged.append((start, end))
    encoded = "".join(f"{start:06x}{end:06x}" for start, end in merged)
    if not encoded or len(encoded) > 16384:
        raise ValueError(f"invalid lexer table length for {path}")
    return encoded


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="directory containing both UCD files")
    directory = parser.parse_args().directory
    tables = {
        "alphabetic": encoded_ranges(directory / "DerivedCoreProperties.txt", {"Alphabetic"}),
        "numeric": encoded_ranges(directory / "DerivedGeneralCategory.txt", {"Nd", "Nl", "No"}),
    }
    print(f"// Unicode {UNICODE} Alphabetic and numeric ranges. See bootstrap/README.md.")
    print("// Each range is two inclusive six-digit hexadecimal scalars.")
    for name, encoded in tables.items():
        print(f'\npub fn {name}(): text {{\n    return "{encoded}"\n}}')


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Reject removal or mutation of documented 1.0 SDK declarations.

The baseline is a pre-publication candidate until 1.0.0 is released.
New modules and declarations are allowed. Behavioral compatibility is
checked separately by the compiler and SDK conformance fixtures.
"""
import json
from pathlib import Path
import sys

from render import MODULES, ROOT, declarations

BASELINE = Path(__file__).with_name("compatibility-1.0.json")


def current():
    return {name: sorted(declarations((ROOT / "stdlib" / (name + ".tk")).read_text()))
            for name in MODULES}


def main():
    frozen = json.loads(BASELINE.read_text())
    now = current()
    missing = [(name, declaration) for name, items in frozen.items()
               for declaration in sorted(set(items) - set(now.get(name, [])))]
    for name, declaration in missing:
        print(f"Removed or changed std.{name}: {declaration}", file=sys.stderr)
    if missing:
        return 1
    print(f"1.0 SDK API compatibility: {sum(map(len, frozen.values()))} declarations preserved")
    return 0


if __name__ == "__main__":
    sys.exit(main())

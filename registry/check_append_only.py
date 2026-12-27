#!/usr/bin/env python3
"""Reject removal or modification of previously published registry entries."""
import pathlib
import sys

def records(path):
    data = pathlib.Path(path).read_bytes()
    if not data.startswith(b"TICK-REGISTRY-1\n") or not data.endswith(b"\n"):
        raise ValueError("invalid registry header or missing final newline")
    result = {}
    for line in data.split(b"\n")[1:-1]:
        fields = line.split(b"|")
        if len(fields) != 5:
            raise ValueError("invalid registry entry")
        key = tuple(fields[:2])
        if key in result:
            raise ValueError("duplicate name and version")
        result[key] = line
    return result

if len(sys.argv) != 3:
    raise SystemExit("usage: check_append_only.py BASE_INDEX NEW_INDEX")
old, new = map(records, sys.argv[1:])
for key, line in old.items():
    if new.get(key) != line:
        raise SystemExit(f"published entry removed or changed: {key!r}")
print("append-only registry check passed")

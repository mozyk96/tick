#!/usr/bin/env python3
"""Generate the compiler's embedded Tick UTF-8 validator from its standalone source."""

import json
from pathlib import Path

root = Path(__file__).resolve().parent
source = (root / "source_utf8.tk").read_text(encoding="utf-8")
body = source[source.index("public fn valid_utf8("):]
literal = json.dumps(body.replace("{", "{{").replace("}", "}}"), ensure_ascii=False)
print("// Built-in validator for standalone native compilation. Keep the function\n"
      "// identical to source_utf8.tk, which Stage 0 embeds with include_str!.\n"
      "public fn source(): text {\n"
      f"    return {literal}\n"
      "}")

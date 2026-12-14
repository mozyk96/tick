"""Generate the SDK signature reference and offline HTML. Requires markdown-it-py."""
import argparse
from html import escape
from pathlib import Path
import re
import tomllib

from markdown_it import MarkdownIt

DOCS = Path(__file__).resolve().parent
ROOT = DOCS.parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
MODULES = {
    "sys": "Arguments, environment, working directory and child processes",
    "file": "UTF-8 files, paths, directories and owned streams",
    "files": "Compatible whole-file helpers",
    "io": "Standard input, output and error streams",
    "math": "Numeric functions and checked integer arithmetic",
    "text": "UTF-8 bytes, Unicode scalars and decimal conversion",
    "time": "Monotonic time, durations and UTC",
    "collections": "Integer sequences, sorted sets and ordered text maps",
    "sequence": "Generic operations on growable arrays",
    "sync": "Native workers, ordered batches, stream transfer and counting semaphores",
    "random": "Reproducible draws and OS randomness",
    "mem": "Byte array operations and checked layout",
    "bytes": "Byte search, comparison and append",
    "crypto": "Hashes, key derivation and authenticated encryption",
    "sha512": "SHA-512 digest representation",
    "hex": "crypto.hex",
    "base64": "crypto.base64",
    "aes_gcm": "crypto.aes_gcm",
    "entropy": "OS random source",
    "json": "Exact JSON values, iteration and serialization",
    "toml": "Typed TOML 1.0 documents",
    "toml_value": "TOML scalar types and error offsets",
    "net": "Networking namespaces and compatible IPv4 operations",
    "net_addr": "net.address",
    "net_dns": "net.dns",
    "net_tcp": "net.tcp",
    "net_udp": "net.udp",
    "net_http": "net.http",
    "net_http_server": "net.http.server",
    "hw": "CPU, RAM, storage, display adapters and sensors",
    "testing": "Assertions and elapsed time",
}
PAGES = {"API": "API reference", "SDK": "SDK guide", "SPEC": "Language"}


def declarations(source):
    """Keep record layouts and full parameter lists, including nested callbacks."""
    lines = iter(source.splitlines())
    for line in lines:
        if line.startswith("pub use "):
            yield line
        elif line.startswith("pub struct "):
            record = [line]
            while record[-1] != "}":
                record.append(next(lines))
            yield "\n".join(record)
        elif line.startswith(("pub fn ", "pub extern fn ")):
            while line.count("(") > line.count(")") and " {" not in line:
                line += " " + next(lines).strip()
            # Defaults after nested callbacks belong to the parameter list.
            depth = 0
            for i, char in enumerate(line):
                if char == "(":
                    depth += 1
                elif char == ")":
                    depth -= 1
                elif depth == 0 and char in "={":
                    line = line[:i].rstrip()
                    break
            if depth:
                raise ValueError(line)
            yield line


def reference():
    sections = [
        f"# Tick {VERSION} standard library",
        "Use the [SDK guide](SDK.md) for error codes, limits, platform support and "
        "resource lifetimes. Set `TICK_STDLIB` to the absolute path of `stdlib`. "
        "Each section names the module for `use lib(std(name))`. "
        "A public `call` also accepts the import qualifier as its function name. "
        "Qualified record types use `::`. The signatures below omit implementation bodies.",
        " · ".join(f"[{name}](#{name})" for name in MODULES),
        "## Examples",
    ]
    for example, description in (
        ("generics", "Build a typed pair and reverse a growable array."),
        ("methods", "Read examples/hello.tk from the repository root and check a document prefix."),
        ("streams", "Read a UTF-8 path supplied as the first argument and compare the stream length."),
        ("inspect", "Inspect host resources, enumerate files and convert a configuration label to JSON."),
        ("http", "Run without arguments to serve one request. Pass a URL to run the client."),
    ):
        path = f"examples/{example}.tk"
        sections += [f"### {example}", f"[{path}](../{path}) — {description}",
                     "```tick\n" + (ROOT / path).read_text().rstrip() + "\n```"]
    for name, title in MODULES.items():
        path = f"stdlib/{name}.tk"
        source = (ROOT / path).read_text()
        aliases = re.findall(r"^use module\((\w+)\) as (\w+)", source, re.M)
        names = "\n".join(declarations(source))
        for module, alias in aliases:
            names = re.sub(rf"\b{alias}::", f"{module}::", names)
        if names.count("pub ") != len(re.findall("^pub ", source, re.M)):
            raise ValueError(path)
        sections += [f"## {name}", f"{title} · [Source](../{path})", "```tick\n" + names + "\n```"]
    return "\n\n".join(sections) + "\n"


STYLE = """
*{box-sizing:border-box}body{margin:0;color:#192e38;background:#fafbf9;font:17px/1.6 system-ui,sans-serif}
header{background:#123746;color:white}nav,main{max-width:72rem;margin:auto;padding:1.2rem 5%}
nav{display:flex;gap:1.4rem;flex-wrap:wrap}nav strong{margin-right:auto}nav a{color:#cef9ed}
a{color:#00695c;text-underline-offset:.2em}h1,h2,h3{line-height:1.22;letter-spacing:-.025em}
h1{font-size:clamp(2rem,5vw,3.4rem)}h2{margin-top:2em;border-top:1px solid #afc6be;padding-top:1em}
pre,code{font: .91em/1.6 ui-monospace,monospace}code{background:#e7f0ec;padding:.12em .24em}
pre{background:#142e3a;color:#edfaf5;overflow:auto;padding:1.2rem;border-radius:.4rem}
pre code{font-size:1em;background:none;padding:0}table{display:block;overflow:auto;border-collapse:collapse}
td,th{border:1px solid #ccdcd7;vertical-align:top;text-align:left;padding:.6em}th{background:#e7f0ec}
p,li{overflow-wrap:anywhere}main{padding-bottom:6em}h2:target{color:#007361}
"""


def render(page, source):
    md = MarkdownIt("commonmark", {"html": False}).enable("table")
    tokens = md.parse(source)
    for i, token in enumerate(tokens):
        if token.type == "heading_open":
            slug = re.sub(r"[^\w -]", "", tokens[i + 1].content.lower()).replace(" ", "-")
            token.attrSet("id", slug)
        for child in token.children or []:
            if child.type == "link_open":
                url = child.attrGet("href")
                if url.split(".md")[0] in PAGES:
                    child.attrSet("href", url.replace(".md", ".html"))
    body = md.renderer.render(tokens, md.options, {})
    links = " ".join(f'<a href="{key}.html">{name}</a>' for key, name in PAGES.items())
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Tick {VERSION} · {escape(PAGES[page])}</title><style>{STYLE}</style></head>
<body><header><nav><strong>Tick {VERSION}</strong>{links}</nav></header>
<main>{body}</main></body></html>
"""


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    files = {"API.md": reference()}
    for page in PAGES:
        name = f"{page}.md"
        files[f"{page}.html"] = render(page, files.get(name) or (DOCS / name).read_text())
    for filename, value in files.items():
        target = DOCS / filename
        if args.check:
            if not target.exists() or target.read_text() != value:
                raise SystemExit(f"Regenerate {target} with python3 docs/render.py")
        else:
            target.write_text(value)

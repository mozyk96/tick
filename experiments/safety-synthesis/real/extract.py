"""Extract single-access memory fragments from real C source.

The extractor is intentionally conservative.  It keeps a fragment only when it
can name the accessed object, a finite element/byte size, the access width and
the guard conditions that dominate the access.  Unsafe labels are never
assigned here: annotation and verification do that later.
"""

from __future__ import annotations

from dataclasses import dataclass, field
import json
from pathlib import Path
import re
from typing import Iterable, Iterator

from ctok import (
    Binary, Call, Cast, Expr, Num, SizeOf, Ternary, Token, Unary, Var,
    ParseError, expr_vars, format_expr, parse_expr, size_of_type, substitute,
    tokenize,
)

MAX_SIZE = 4096
MAX_SNIPPET_LINES = 80
SKIP_DIR_PARTS = {
    ".git", "Documentation", "doc", "docs", "tests", "test", "testing",
    "samples", "sample", "tools", "scripts", "third_party", "external",
    "vendor", "vendor_", "contrib", "bindings", "cargo", "target", "node_modules",
    "po", "translations", "locale",
}
WRITE_FUNCS = {"memcpy", "memmove", "memset", "bzero", "strncpy", "strncat",
               "strcpy", "stpcpy", "sprintf", "snprintf", "vsprintf", "vsnprintf"}
READ_FUNCS = {"memcmp", "strncmp", "strcmp", "strlen", "strnlen", "bcmp"}
WRITE_CALLS = WRITE_FUNCS
SIZE_PARAM_NAMES = {"n", "len", "length", "count", "size", "sz", "num", "nr",
                    "nbytes", "bytes", "nelem", "nmemb", "maxlen", "limit"}


@dataclass
class Decl:
    name: str
    type_tokens: list[str]
    elem_size: int | None
    count: Expr | None
    is_array: bool
    is_pointer: bool
    initialized: bool
    line: int
    const_count: int | None = None
    bytes_size: int | None = None

    def total_bytes(self) -> int | None:
        if self.const_count is not None and self.elem_size is not None:
            return self.const_count * self.elem_size
        return None


@dataclass
class Cond:
    expr: Expr
    positive: bool = True


@dataclass
class Access:
    object_name: str
    access_text: str
    index: Expr | None
    offset_expr: Expr | None
    width_expr: Expr | None
    write: bool
    unit: str
    alignment: int
    category: str
    call: str | None = None


@dataclass
class Fragment:
    project: str
    file: str
    line: int
    function: str
    commit: str
    snippet: str
    access_text: str
    object_name: str
    elem_size: int
    count: int | None
    size_var: str | None
    offset: int | None
    offset_var: str | None
    offset_delta: int
    width: int | None
    width_var: str | None
    write: bool
    unit: str
    alignment: int
    conditions: list[Cond]
    facts: dict[str, bool]
    category: str
    unsupported: str | None = None

    def to_dict(self) -> dict:
        return {
            "project": self.project,
            "file": self.file,
            "line": self.line,
            "function": self.function,
            "commit": self.commit,
            "snippet": self.snippet,
            "access_text": self.access_text,
            "object_name": self.object_name,
            "elem_size": self.elem_size,
            "count": self.count,
            "size_var": self.size_var,
            "offset": self.offset,
            "offset_var": self.offset_var,
            "offset_delta": self.offset_delta,
            "width": self.width,
            "width_var": self.width_var,
            "write": self.write,
            "unit": self.unit,
            "alignment": self.alignment,
            "conditions": [
                {"expr": expr_to_dict(c.expr), "positive": c.positive}
                for c in self.conditions
            ],
            "facts": self.facts,
            "category": self.category,
            "unsupported": self.unsupported,
        }


def expr_to_dict(expr: Expr) -> dict:
    if isinstance(expr, Num):
        return {"n": expr.value}
    if isinstance(expr, Var):
        return {"v": expr.name}
    if isinstance(expr, Unary):
        return {"u": expr.op, "a": expr_to_dict(expr.value)}
    if isinstance(expr, Binary):
        return {"b": expr.op, "l": expr_to_dict(expr.left), "r": expr_to_dict(expr.right)}
    if isinstance(expr, Ternary):
        return {"t": expr_to_dict(expr.cond), "y": expr_to_dict(expr.yes),
                "n": expr_to_dict(expr.no)}
    if isinstance(expr, Call):
        return {"c": expr.name, "a": [expr_to_dict(a) for a in expr.args]}
    if isinstance(expr, Cast):
        return {"x": expr.type_name, "a": expr_to_dict(expr.value)}
    if isinstance(expr, SizeOf):
        return {"s": expr.type_name, "a": expr_to_dict(expr.value) if expr.value else None}
    raise TypeError(expr)


def expr_from_dict(data: dict) -> Expr:
    if "n" in data:
        return Num(data["n"])
    if "v" in data:
        return Var(data["v"])
    if "u" in data:
        return Unary(data["u"], expr_from_dict(data["a"]))
    if "b" in data:
        return Binary(data["b"], expr_from_dict(data["l"]), expr_from_dict(data["r"]))
    if "t" in data:
        return Ternary(expr_from_dict(data["t"]), expr_from_dict(data["y"]),
                       expr_from_dict(data["n"]))
    if "c" in data:
        return Call(data["c"], tuple(expr_from_dict(a) for a in data["a"]))
    if "x" in data:
        return Cast(data["x"], expr_from_dict(data["a"]))
    if "s" in data:
        return SizeOf(data["s"], expr_from_dict(data["a"]) if data.get("a") else None)
    raise ValueError(data)


# ---------------------------------------------------------------------------
# Token helpers

def split_top(tokens: list[Token], separator: str) -> list[list[Token]]:
    parts: list[list[Token]] = []
    current: list[Token] = []
    depth = 0
    for token in tokens:
        if token.text in ("(", "[", "{"):
            depth += 1
        elif token.text in (")", "]", "}"):
            depth -= 1
        if token.text == separator and depth == 0:
            parts.append(current)
            current = []
        else:
            current.append(token)
    parts.append(current)
    return parts


def matching_index(tokens: list[Token], start: int, open_text: str, close_text: str) -> int | None:
    depth = 0
    for i in range(start, len(tokens)):
        if tokens[i].text == open_text:
            depth += 1
        elif tokens[i].text == close_text:
            depth -= 1
            if depth == 0:
                return i
    return None


def token_text(tokens: Iterable[Token]) -> str:
    return " ".join(t.text for t in tokens)


def is_decl_start(tokens: list[Token], typedefs: set[str]) -> bool:
    if not tokens:
        return False
    first = tokens[0].text
    if first in ("const", "static", "extern", "volatile", "register", "auto",
                 "unsigned", "signed", "struct", "union", "enum", "typedef",
                 "inline", "__inline__", "__inline", "restrict", "__restrict"):
        return True
    if first in typedefs:
        return True
    # A typeless macro such as `u32 x;` where u32 was typedef'd in a header
    # not parsed here: accept a single identifier followed by another
    # identifier or `*` and then `;`/`=`/`[`.
    if len(tokens) >= 2 and tokens[0].kind == "id":
        second = tokens[1].text
        if second == "*" or (tokens[1].kind == "id" and second not in ("=", "[")):
            return True
    return False


# ---------------------------------------------------------------------------
# Declarations

def parse_declarators(tokens: list[Token], defines: dict[str, str],
                      typedefs: set[str], line: int) -> list[Decl]:
    if not tokens:
        return []
    # Strip attributes conservatively.
    cleaned: list[Token] = []
    i = 0
    while i < len(tokens):
        if tokens[i].text in ("__attribute__", "__attribute", "__declspec"):
            if i + 1 < len(tokens) and tokens[i + 1].text == "(":
                end = matching_index(tokens, i + 1, "(", ")")
                i = (end + 1) if end is not None else len(tokens)
                continue
            i += 1
            continue
        cleaned.append(tokens[i])
        i += 1
    tokens = cleaned
    if not tokens:
        return []
    zero_init = any(t.text == "static" for t in tokens)
    # Remove leading storage class and typedef.
    while tokens and tokens[0].text in ("typedef", "extern", "static", "register",
                                        "auto", "inline", "__inline__", "__inline"):
        tokens = tokens[1:]
    if not tokens:
        return []
    parts = split_top(tokens, ",")
    out: list[Decl] = []
    base_type = None
    for part_index, part in enumerate(parts):
        if not part:
            continue
        eq = next((i for i, t in enumerate(part) if t.text == "="), None)
        # A '[' after '=' belongs to an initializer expression, not to the
        # declarator.  Only inspect the prefix before the first '='.
        prefix_end = eq if eq is not None else len(part)
        bracket = next((i for i, t in enumerate(part[:prefix_end]) if t.text == "["), None)
        star = next((i for i, t in enumerate(part[:prefix_end]) if t.text == "*"), None)
        if bracket is not None:
            name_index = bracket - 1
        elif eq is not None:
            name_index = eq - 1
            while name_index >= 0 and part[name_index].text == "*":
                name_index -= 1
        else:
            name_index = len(part) - 1
        if name_index < 0 or part[name_index].kind != "id":
            continue
        name = part[name_index].text
        type_tokens = [t.text for t in part[:name_index] if t.text != "*"]
        if base_type is None:
            base_type = type_tokens
        elif not type_tokens:
            type_tokens = base_type
        is_pointer = star is not None and (bracket is None or star < bracket)
        is_array = bracket is not None
        count: Expr | None = None
        initialized = eq is not None
        if bracket is not None:
            close = matching_index(part, bracket, "[", "]")
            if close is None:
                continue
            inner = part[bracket + 1:close]
        else:
            inner = []
        if inner:
            try:
                count = parse_expr(inner, defines)
            except ParseError:
                count = None
        elif is_array and eq is not None:
            # Infer from a brace initializer or string literal.
            initializer = part[eq + 1:]
            if initializer and initializer[0].text == "{":
                depth = 0
                elements = 0
                empty = True
                for token in initializer[1:]:
                    if token.text == "{":
                        depth += 1
                    elif token.text == "}":
                        if depth == 0:
                            break
                        depth -= 1
                    elif token.text == "," and depth == 0:
                        elements += 1
                        empty = False
                if not empty:
                    elements += 1
                count = Num(elements)
                initialized = elements > 0
            elif initializer and initializer[0].kind == "string":
                text = initializer[0].text[1:-1]
                count = Num(len(text) + 1)
                initialized = True
        elem_size = size_of_type(type_tokens)
        const_count = None
        if count is not None:
            try:
                const_count = int(eval_expr_const(count, defines))
            except (ParseError, ValueError):
                const_count = None
        decl = Decl(name=name, type_tokens=type_tokens, elem_size=elem_size,
                    count=count, is_array=is_array, is_pointer=is_pointer,
                    initialized=initialized or zero_init, line=line,
                    const_count=const_count)
        if const_count is not None and elem_size is not None:
            decl.bytes_size = const_count * elem_size
        out.append(decl)
    return out


def eval_expr_const(expr: Expr, defines: dict[str, str]) -> int:
    if isinstance(expr, Num):
        return expr.value
    if isinstance(expr, Var):
        if expr.name in defines:
            return int(defines[expr.name], 0)
        raise ParseError(f"not constant: {expr.name}")
    if isinstance(expr, Unary):
        value = eval_expr_const(expr.value, defines)
        return {"+": lambda x: x, "-": lambda x: -x, "!": lambda x: int(not x),
                "~": lambda x: ~x}[expr.op](value)
    if isinstance(expr, Binary):
        left = eval_expr_const(expr.left, defines)
        right = eval_expr_const(expr.right, defines)
        return {
            "+": lambda a, b: a + b, "-": lambda a, b: a - b,
            "*": lambda a, b: a * b, "/": lambda a, b: int(a / b),
            "%": lambda a, b: a % b, "<<": lambda a, b: a << b,
            ">>": lambda a, b: a >> b, "&": lambda a, b: a & b,
            "|": lambda a, b: a | b, "^": lambda a, b: a ^ b,
        }[expr.op](left, right)
    if isinstance(expr, Cast):
        return eval_expr_const(expr.value, defines)
    raise ParseError(f"not constant: {format_expr(expr)}")


# ---------------------------------------------------------------------------
# Statement tree

@dataclass
class Node:
    kind: str
    tokens: list[Token] = field(default_factory=list)
    cond: Expr | None = None
    init: list[Token] = field(default_factory=list)
    step: list[Token] = field(default_factory=list)
    then: "Node | None" = None
    els: "Node | None" = None
    body: "Node | None" = None
    stmts: list["Node"] = field(default_factory=list)
    line: int = 0
    unsupported: str | None = None


class StatementParser:
    def __init__(self, tokens: list[Token], defines: dict[str, str], typedefs: set[str]):
        self.tokens = tokens
        self.defines = defines
        self.typedefs = typedefs
        self.i = 0

    def peek(self, offset: int = 0) -> Token | None:
        index = self.i + offset
        return self.tokens[index] if index < len(self.tokens) else None

    def parse_block(self, stop: int | None = None, brace: bool = False) -> Node:
        stop = len(self.tokens) if stop is None else stop
        stmts: list[Node] = []
        if brace:
            if self.peek() and self.peek().text == "{":
                self.i += 1
        while self.i < stop:
            token = self.peek()
            if token is None:
                break
            if token.text == "}":
                if brace:
                    self.i += 1
                break
            if token.text in (";", ","):
                self.i += 1
                continue
            node = self.parse_stmt(stop)
            if node is not None:
                stmts.append(node)
        return Node("block", stmts=stmts)

    def _balanced(self, open_text: str, close_text: str) -> list[Token] | None:
        if not self.peek() or self.peek().text != open_text:
            return None
        self.i += 1
        start = self.i
        depth = 1
        while self.i < len(self.tokens):
            text = self.tokens[self.i].text
            if text == open_text:
                depth += 1
            elif text == close_text:
                depth -= 1
                if depth == 0:
                    body = self.tokens[start:self.i]
                    self.i += 1
                    return body
            self.i += 1
        return None

    def parse_stmt(self, stop: int) -> Node | None:
        token = self.peek()
        if token is None:
            return None
        line = token.line
        if token.text == "{":
            return self.parse_block(stop, brace=True)
        if token.text == "if":
            self.i += 1
            cond_tokens = self._balanced("(", ")")
            if cond_tokens is None:
                return Node("expr", tokens=[token], line=line, unsupported="if condition")
            cond = self._parse_cond(cond_tokens)
            then = self.parse_stmt(stop)
            els = None
            if self.peek() and self.peek().text == "else":
                self.i += 1
                els = self.parse_stmt(stop)
            return Node("if", cond=cond, then=then, els=els, line=line,
                        tokens=cond_tokens)
        if token.text == "for":
            self.i += 1
            inner = self._balanced("(", ")")
            if inner is None:
                return Node("unsupported", line=line, unsupported="for header")
            parts = split_top(inner, ";")
            init = parts[0] if len(parts) > 0 else []
            cond_tokens = parts[1] if len(parts) > 1 else []
            step = parts[2] if len(parts) > 2 else []
            cond = self._parse_cond(cond_tokens) if cond_tokens else None
            body = self.parse_stmt(stop)
            return Node("for", init=init, cond=cond, step=step, body=body,
                        line=line, tokens=cond_tokens)
        if token.text == "while":
            self.i += 1
            cond_tokens = self._balanced("(", ")")
            cond = self._parse_cond(cond_tokens) if cond_tokens else None
            body = self.parse_stmt(stop)
            return Node("while", cond=cond, body=body, line=line,
                        tokens=cond_tokens or [])
        if token.text == "do":
            self.i += 1
            body = self.parse_stmt(stop)
            if self.peek() and self.peek().text == "while":
                self.i += 1
                self._balanced("(", ")")
                if self.peek() and self.peek().text == ";":
                    self.i += 1
            return Node("do", body=body, line=line, unsupported="do-while")
        if token.text == "switch":
            self.i += 1
            expr_tokens = self._balanced("(", ")")
            cond = self._parse_cond(expr_tokens) if expr_tokens else None
            body = self.parse_stmt(stop)
            return Node("switch", cond=cond, body=body, line=line,
                        tokens=expr_tokens or [], unsupported="switch")
        if token.text in ("case", "default"):
            # Skip the label and optional constant expression.
            while self.peek() and self.peek().text not in (":", ";", "}"):
                self.i += 1
            if self.peek() and self.peek().text == ":":
                self.i += 1
            return None
        if token.text in ("return", "break", "continue", "goto"):
            kind = token.text
            start = self.i
            while self.peek() and self.peek().text != ";":
                self.i += 1
            if self.peek() and self.peek().text == ";":
                self.i += 1
            return Node(kind, tokens=self.tokens[start:self.i], line=line)
        # Generic statement: collect to semicolon at depth zero.
        start = self.i
        depth = 0
        while self.i < len(self.tokens):
            text = self.tokens[self.i].text
            if text in ("(", "[", "{"):
                depth += 1
            elif text in (")", "]", "}"):
                if depth == 0:
                    break
                depth -= 1
            elif text == ";" and depth == 0:
                body = self.tokens[start:self.i]
                self.i += 1
                return self._classify(body, line)
            self.i += 1
        body = self.tokens[start:self.i]
        return self._classify(body, line)

    def _classify(self, body: list[Token], line: int) -> Node:
        if not body:
            return Node("empty", line=line)
        if body[0].text in ("typedef",):
            return Node("typedef", tokens=body, line=line)
        if is_decl_start(body, self.typedefs):
            return Node("decl", tokens=body, line=line)
        return Node("expr", tokens=body, line=line)

    def _parse_cond(self, tokens: list[Token]) -> Expr | None:
        try:
            return parse_expr(tokens, self.defines)
        except ParseError:
            return None


# ---------------------------------------------------------------------------
# Program-level scanning

def always_exits(node: Node | None) -> bool:
    if node is None:
        return False
    if node.kind in ("return", "break", "continue", "goto"):
        return True
    if node.kind == "block":
        for stmt in node.stmts:
            if always_exits(stmt):
                return True
        return False
    if node.kind == "if" and node.then is not None and node.els is not None:
        return always_exits(node.then) and always_exits(node.els)
    return False


def find_functions(tokens: list[Token], defines: dict[str, str],
                   typedefs: set[str]) -> list[tuple[str, list[Token], list[Token], int, int]]:
    """Return (name, params, body, line, body_end_line) for top-level functions."""
    out = []
    depth = 0
    i = 0
    while i < len(tokens):
        token = tokens[i]
        if token.text == "{":
            if depth == 0:
                close = matching_index(tokens, i, "{", "}")
                if close is None:
                    break
                # Look backwards for `name ( ... )`.
                j = i - 1
                if j >= 0 and tokens[j].text == ")":
                    open_paren = matching_index(tokens[:j + 1][::-1], 0, ")", "(")
                    if open_paren is not None:
                        open_index = j - open_paren
                        if open_index > 0 and tokens[open_index - 1].kind == "id":
                            name_token = tokens[open_index - 1]
                            if name_token.text not in (
                                "if", "for", "while", "switch", "sizeof",
                                "typeof", "__typeof__", "return",
                            ):
                                params = tokens[open_index + 1:j]
                                body = tokens[i + 1:close]
                                out.append((name_token.text, params, body,
                                            name_token.line, tokens[close].line))
                i = close + 1
                continue
            depth += 1
        elif token.text == "}":
            depth = max(0, depth - 1)
        i += 1
    return out


def collect_typedefs(tokens: list[Token]) -> set[str]:
    out = set()
    i = 0
    while i < len(tokens):
        if tokens[i].text == "typedef":
            start = i + 1
            while i < len(tokens) and tokens[i].text != ";":
                i += 1
            body = tokens[start:i]
            # Last identifier before an optional array suffix.
            for token in reversed(body):
                if token.kind == "id" and token.text not in ("struct", "union", "enum"):
                    out.add(token.text)
                    break
        i += 1
    return out


def read_text(path: Path) -> str | None:
    try:
        data = path.read_bytes()
    except OSError:
        return None
    if b"\x00" in data:
        return None
    try:
        return data.decode("utf-8", errors="replace")
    except Exception:
        return None


# ---------------------------------------------------------------------------
# Extraction context and walker

class ExtractContext:
    def __init__(self, project: str, relpath: str, commit: str,
                 defines: dict[str, str], decls: dict[str, Decl],
                 typedefs: set[str]):
        self.project = project
        self.relpath = relpath
        self.commit = commit
        self.defines = defines
        self.decls = decls
        self.typedefs = typedefs
        self.fragments: list[Fragment] = []
        self.unsupported = 0
        self.function = ""
        self.lines: list[str] = []
        self.function_start_line = 0


def classify_index(expr: Expr) -> tuple[str, str | None, int, int] | None:
    """Return (kind, var, delta, scale) for a scalar index expression."""
    if isinstance(expr, Num):
        return ("const", None, expr.value, 1)
    if isinstance(expr, Cast):
        return classify_index(expr.value)
    if isinstance(expr, Var):
        return ("var", expr.name, 0, 1)
    if isinstance(expr, Unary) and expr.op in ("+", "-"):
        inner = classify_index(expr.value)
        if inner and inner[0] == "var":
            return ("var", inner[1], inner[2] * (1 if expr.op == "+" else -1), inner[3])
    if isinstance(expr, Binary) and expr.op in ("+", "-"):
        left = classify_index(expr.left)
        right = classify_index(expr.right)
        if left and left[0] == "var" and right and right[0] == "const":
            sign = 1 if expr.op == "+" else -1
            return ("var", left[1], left[2] + sign * right[2], left[3])
        if right and right[0] == "var" and left and left[0] == "const" and expr.op == "+":
            return ("var", right[1], right[2] + left[2], right[3])
    if isinstance(expr, Binary) and expr.op == "*":
        left = classify_index(expr.left)
        right = classify_index(expr.right)
        if left and left[0] == "var" and right and right[0] == "const":
            return ("var", left[1], left[2], left[3] * right[2])
        if right and right[0] == "var" and left and left[0] == "const":
            return ("var", right[1], right[2], right[3] * left[2])
    return None


def split_call_args(tokens: list[Token]) -> list[list[Token]]:
    return split_top(tokens, ",")


def find_array_accesses(tokens: list[Token]) -> Iterator[tuple[str, list[Token], int, int]]:
    """Yield (name, index_tokens, open_index, close_index)."""
    i = 0
    while i < len(tokens):
        token = tokens[i]
        if token.kind == "id" and i + 1 < len(tokens) and tokens[i + 1].text == "[":
            close = matching_index(tokens, i + 1, "[", "]")
            if close is None:
                i += 1
                continue
            yield token.text, tokens[i + 2:close], i, close
            i = close + 1
            continue
        i += 1


def call_name_at(tokens: list[Token], i: int) -> tuple[str, int] | None:
    if tokens[i].kind != "id" or i + 1 >= len(tokens) or tokens[i + 1].text != "(":
        return None
    close = matching_index(tokens, i + 1, "(", ")")
    if close is None:
        return None
    return tokens[i].text, close


def is_write_site(tokens: list[Token], close: int, call: str | None = None) -> bool:
    if call in WRITE_FUNCS:
        return True
    if close + 1 < len(tokens) and tokens[close + 1].text in (
        "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=",
        "++", "--",
    ):
        return True
    if close >= 1 and tokens[close - 1].text in ("++", "--"):
        return True
    return False


def make_snippet(lines: list[str], line: int, function_start: int) -> str:
    lo = max(function_start - 1, line - 14, 0)
    hi = min(len(lines), line + 6)
    # Keep the extracted window bounded.
    if hi - lo > MAX_SNIPPET_LINES:
        hi = lo + MAX_SNIPPET_LINES
    return "\n".join(f"{n + 1}: {lines[n]}" for n in range(lo, hi))


def walk_node(node: Node | None, path: list[Cond], ctx: ExtractContext,
              loop_cond: list[Cond] | None = None) -> None:
    if node is None:
        return
    if node.kind == "block":
        current = list(path)
        for stmt in node.stmts:
            if stmt.kind in ("return", "break", "continue", "goto"):
                walk_node(stmt, current, ctx)
                break
            walk_node(stmt, current, ctx, loop_cond)
            if stmt.kind == "if" and stmt.cond is not None:
                if always_exits(stmt.then) and not always_exits(stmt.els):
                    current = current + [Cond(stmt.cond, False)]
                elif always_exits(stmt.els) and not always_exits(stmt.then):
                    current = current + [Cond(stmt.cond, True)]
            elif always_exits(stmt):
                break
        return
    if node.kind == "if":
        if node.cond is None:
            ctx.unsupported += 1
            return
        walk_node(node.then, path + [Cond(node.cond, True)], ctx, loop_cond)
        walk_node(node.els, path + [Cond(node.cond, False)], ctx, loop_cond)
        return
    if node.kind == "for":
        extra: list[Cond] = []
        # Init values are used below to derive a monotonic lower/upper bound.
        # Do not add `i == 0` to the body: that holds only for the first
        # iteration and would hide faults in later iterations.
        init_parts = split_top(node.init, ",")
        if node.cond is not None:
            extra.append(Cond(node.cond, True))
        # A monotonic step gives a lower/upper bound valid for every iteration.
        if len(node.step) >= 2 and node.step[0].kind == "id":
            var = node.step[0].text
            if node.step[1].text in ("++",) or (
                len(node.step) >= 4 and node.step[1].text == "+=" and node.step[2].text == "1"
            ):
                for part in init_parts:
                    if len(part) >= 3 and part[0].text == var and part[1].text == "=":
                        try:
                            start = parse_expr(part[2:], ctx.defines)
                            extra.append(Cond(Binary(">=", Var(var), start), True))
                        except ParseError:
                            pass
        walk_node(node.body, path + extra, ctx, extra)
        return
    if node.kind == "while":
        if node.cond is None:
            ctx.unsupported += 1
            return
        walk_node(node.body, path + [Cond(node.cond, True)], ctx, loop_cond)
        return
    if node.kind in ("do", "switch"):
        # Do-while's first iteration and switch fall-through are not modelled.
        ctx.unsupported += 1
        return
    if node.kind == "typedef":
        for decl in parse_declarators(node.tokens[1:], ctx.defines, ctx.typedefs, node.line):
            ctx.typedefs.add(decl.name)
        return
    if node.kind == "decl":
        for decl in parse_declarators(node.tokens, ctx.defines, ctx.typedefs, node.line):
            ctx.decls[decl.name] = decl
        eq = next((i for i, t in enumerate(node.tokens) if t.text == "="), None)
        if eq is not None:
            collect_statement_accesses(node.tokens[eq + 1:], path, ctx, node.line)
        return
    if node.kind == "expr":
        collect_statement_accesses(node.tokens, path, ctx, node.line)
        return


def collect_statement_accesses(tokens: list[Token], path: list[Cond],
                               ctx: ExtractContext, line: int) -> None:
    # Function-call based accesses.
    i = 0
    while i < len(tokens):
        found = call_name_at(tokens, i)
        if found and found[0] in (WRITE_FUNCS | READ_FUNCS):
            name, close = found
            args = split_call_args(tokens[i + 2:close])
            handle_call(name, args, path, ctx, line, tokens)
            i = close + 1
            continue
        i += 1
    # Subscript accesses.
    for name, index_tokens, open_index, close_index in find_array_accesses(tokens):
        decl = ctx.decls.get(name)
        if decl is None or not decl.is_array or decl.is_pointer:
            continue
        if decl.elem_size is None or decl.const_count is None:
            continue
        if len(index_tokens) == 0:
            continue
        try:
            index = parse_expr(index_tokens, ctx.defines)
        except ParseError:
            continue
        classified = classify_index(index)
        if classified is None:
            continue
        kind, var, delta, scale = classified
        if scale != 1:
            continue
        # Reject multi-dimensional arrays in this pass.
        if open_index + 1 < len(tokens) and tokens[close_index + 1:close_index + 2] and \
                tokens[close_index + 1].text == "[":
            continue
        write = is_write_site(tokens, close_index)
        fragment = build_fragment(
            ctx, line, tokens, format_expr(index), decl, kind, var, delta,
            width=1, width_var=None, write=write, unit="element",
            alignment=1, category="index", conditions=path,
        )
        if fragment is not None:
            ctx.fragments.append(fragment)


def handle_call(name: str, args: list[list[Token]], path: list[Cond],
                ctx: ExtractContext, line: int, tokens: list[Token]) -> None:
    if len(args) < 2:
        return
    if name in ("memcpy", "memmove", "memset", "strncpy", "strncat", "bzero"):
        dst = args[0]
        if name == "memset":
            length_tokens = args[2] if len(args) > 2 else []
            value_tokens = args[1]
            write = True
        elif name == "bzero":
            length_tokens = args[1]
            write = True
        else:
            length_tokens = args[2] if len(args) > 2 else []
            write = True
        offset_expr, decl = resolve_destination(dst, ctx)
        if decl is None or offset_expr is None:
            return
        if decl.elem_size is None or decl.bytes_size is None or decl.const_count is None:
            return
        if decl.elem_size != 1:
            # Pointer arithmetic on non-byte objects scales by elem_size; do
            # not risk mis-modelling those calls.
            return
        try:
            length = parse_expr(length_tokens, ctx.defines)
        except ParseError:
            return
        length = fold_sizeof(length, ctx, decl)
        kind, var, delta, scale = classify_index(offset_expr) or ("const", None, 0, 1)
        if scale != 1:
            return
        width = None
        width_var = None
        if isinstance(length, Num):
            width = length.value
        elif isinstance(length, Var):
            width_var = length.name
        else:
            return
        fragment = build_fragment(
            ctx, line, tokens, format_expr(length), decl, kind, var, delta,
            width=width, width_var=width_var, write=write, unit="byte",
            alignment=1, category="memcpy" if name != "memset" else "memset",
            conditions=path,
        )
        if fragment is not None:
            ctx.fragments.append(fragment)
    elif name in ("memcmp", "strncmp", "strcmp", "strlen", "strnlen"):
        # Model the first argument as a read.
        target = args[0]
        offset_expr, decl = resolve_destination(target, ctx)
        if decl is None or offset_expr is None or decl.elem_size != 1 or decl.bytes_size is None:
            return
        length_tokens = args[2] if len(args) > 2 else (args[1] if name in ("strlen", "strnlen") else [])
        if not length_tokens:
            return
        try:
            length = parse_expr(length_tokens, ctx.defines)
        except ParseError:
            return
        length = fold_sizeof(length, ctx, decl)
        kind, var, delta, scale = classify_index(offset_expr) or ("const", None, 0, 1)
        if scale != 1:
            return
        width = length.value if isinstance(length, Num) else None
        width_var = length.name if isinstance(length, Var) else None
        fragment = build_fragment(
            ctx, line, tokens, format_expr(length), decl, kind, var, delta,
            width=width, width_var=width_var, write=False, unit="byte",
            alignment=1, category="read", conditions=path,
        )
        if fragment is not None:
            ctx.fragments.append(fragment)


def resolve_destination(arg: list[Token], ctx: ExtractContext) -> tuple[Expr | None, Decl | None]:
    if not arg:
        return None, None
    # &arr[expr]
    if arg[0].text == "&":
        arg = arg[1:]
    if arg and arg[0].kind == "id" and len(arg) == 1:
        decl = ctx.decls.get(arg[0].text)
        if decl is not None:
            return Num(0), decl
    if arg and arg[0].kind == "id" and len(arg) >= 2 and arg[1].text == "[":
        close = matching_index(arg, 1, "[", "]")
        if close is not None and close == len(arg) - 1:
            try:
                index = parse_expr(arg[2:close], ctx.defines)
            except ParseError:
                return None, None
            return index, ctx.decls.get(arg[0].text)
    if arg and arg[0].kind == "id" and len(arg) >= 3 and arg[1].text == "+":
        decl = ctx.decls.get(arg[0].text)
        if decl is not None:
            try:
                offset = parse_expr(arg[2:], ctx.defines)
            except ParseError:
                return None, None
            return offset, decl
    return None, None


def fold_sizeof(expr: Expr, ctx: ExtractContext, decl: Decl | None) -> Expr:
    if isinstance(expr, SizeOf):
        if expr.value is not None:
            value = fold_sizeof(expr.value, ctx, decl)
            if isinstance(value, Var) and decl is not None and value.name in ctx.decls:
                target = ctx.decls[value.name]
                if target.bytes_size is not None:
                    return Num(target.bytes_size)
            if isinstance(value, Var) and decl is not None and value.name == decl.name:
                if decl.bytes_size is not None:
                    return Num(decl.bytes_size)
        if expr.type_name:
            size = size_of_type(expr.type_name.split())
            if size is not None:
                return Num(size)
        return expr
    if isinstance(expr, Call):
        args = [fold_sizeof(a, ctx, decl) for a in expr.args]
        if expr.name in ("ARRAY_SIZE", "__ARRAY_SIZE", "ARRAY_LENGTH") and args:
            target = args[0]
            if isinstance(target, Var) and target.name in ctx.decls:
                t = ctx.decls[target.name]
                if t.const_count is not None:
                    return Num(t.const_count)
        if expr.name in ("sizeof",) and args:
            target = args[0]
            if isinstance(target, Var) and target.name in ctx.decls:
                t = ctx.decls[target.name]
                if t.bytes_size is not None:
                    return Num(t.bytes_size)
        return Call(expr.name, tuple(args))
    if isinstance(expr, Unary):
        return Unary(expr.op, fold_sizeof(expr.value, ctx, decl))
    if isinstance(expr, Binary):
        return Binary(expr.op, fold_sizeof(expr.left, ctx, decl),
                      fold_sizeof(expr.right, ctx, decl))
    if isinstance(expr, Cast):
        return Cast(expr.type_name, fold_sizeof(expr.value, ctx, decl))
    return expr


def build_fragment(ctx: ExtractContext, line: int, tokens: list[Token], access_text: str,
                   decl: Decl, kind: str, var: str | None, delta: int,
                   width: int | None, width_var: str | None, write: bool,
                   unit: str, alignment: int, category: str,
                   conditions: list[Cond]) -> Fragment | None:
    if decl.const_count is None or decl.elem_size is None:
        return None
    count = decl.const_count
    if unit == "element":
        size = count
        offset = delta if kind == "const" else None
    else:
        size = count * decl.elem_size
        offset = delta if kind == "const" else None
    if not 0 < size <= MAX_SIZE:
        return None
    # Resolve constants and normalize conditions to the task's offset/size/width.
    mapped = normalize_conditions(
        conditions, index_var=var, delta=delta,
        size_var=None, width_var=width_var, consts=ctx.defines,
        decls=ctx.decls,
    )
    if mapped is None:
        return None
    normalized, unknown = mapped
    if unknown:
        return None
    initialized = write or decl.initialized
    facts = {
        "live": True,
        "provenance": True,
        "permission": True,
        "initialized": bool(initialized),
    }
    snippet = make_snippet(ctx.lines, line, ctx.function_start_line)
    return Fragment(
        project=ctx.project, file=ctx.relpath, line=line, function=ctx.function,
        commit=ctx.commit, snippet=snippet, access_text=access_text,
        object_name=decl.name, elem_size=decl.elem_size, count=count,
        size_var=None, offset=offset, offset_var=var, offset_delta=delta,
        width=width, width_var=width_var, write=write, unit=unit,
        alignment=alignment, conditions=normalized, facts=facts,
        category=category,
    )


def normalize_conditions(conditions: list[Cond], index_var: str | None, delta: int,
                         size_var: str | None, width_var: str | None,
                         consts: dict[str, str], decls: dict[str, Decl]
                         ) -> tuple[list[Cond], bool] | None:
    mapping: dict[str, Expr] = {}
    if index_var is not None:
        # offset = index_var + delta  =>  index_var = offset - delta
        mapping[index_var] = Binary("-", Var("__offset"), Num(delta)) if delta else Var("__offset")
    if size_var is not None:
        mapping[size_var] = Var("__size")
    if width_var is not None:
        mapping[width_var] = Var("__width")
    out: list[Cond] = []
    unknown = False
    relevant = {name for name in (index_var, size_var, width_var) if name is not None}
    for cond in conditions:
        original_vars = expr_vars(cond.expr)
        # A guard that does not mention the access variable, the object size or
        # the length cannot affect this access.  Ignoring it avoids dropping a
        # perfectly good fragment because an unrelated local is in scope.
        if original_vars and not (original_vars & relevant):
            continue
        expr = substitute(cond.expr, mapping)
        try:
            expr = fold_constants(expr, consts, decls)
        except (ParseError, ValueError):
            unknown = True
            continue
        allowed = {"__offset", "__size", "__width"}
        vars_left = expr_vars(expr)
        if vars_left - allowed:
            unknown = True
            continue
        if has_call_or_sizeof(expr):
            unknown = True
            continue
        out.append(Cond(expr, cond.positive))
    return out, unknown


def has_call_or_sizeof(expr: Expr) -> bool:
    if isinstance(expr, (Call, SizeOf)):
        return True
    if isinstance(expr, Unary):
        return has_call_or_sizeof(expr.value)
    if isinstance(expr, Binary):
        return has_call_or_sizeof(expr.left) or has_call_or_sizeof(expr.right)
    if isinstance(expr, Ternary):
        return any(has_call_or_sizeof(x) for x in (expr.cond, expr.yes, expr.no))
    if isinstance(expr, Cast):
        return has_call_or_sizeof(expr.value)
    return False


def fold_constants(expr: Expr, consts: dict[str, str], decls: dict[str, Decl]) -> Expr:
    if isinstance(expr, Var):
        if expr.name in consts:
            return Num(int(consts[expr.name], 0))
        return expr
    if isinstance(expr, Num):
        return expr
    if isinstance(expr, Unary):
        value = fold_constants(expr.value, consts, decls)
        if isinstance(value, Num):
            return Num(eval_expr_const(Unary(expr.op, value), {}))
        return Unary(expr.op, value)
    if isinstance(expr, Binary):
        left = fold_constants(expr.left, consts, decls)
        right = fold_constants(expr.right, consts, decls)
        if isinstance(left, Num) and isinstance(right, Num) and expr.op not in (
            "<", "<=", ">", ">=", "==", "!=", "&&", "||",
        ):
            return Num(eval_expr_const(Binary(expr.op, left, right), {}))
        if isinstance(left, Num) and isinstance(right, Num) and expr.op in (
            "<", "<=", ">", ">=", "==", "!=",
        ):
            result = {
                "<": left.value < right.value,
                "<=": left.value <= right.value,
                ">": left.value > right.value,
                ">=": left.value >= right.value,
                "==": left.value == right.value,
                "!=": left.value != right.value,
            }[expr.op]
            return Num(int(result))
        if isinstance(left, Num) and isinstance(right, Num) and expr.op in ("&&", "||"):
            result = (bool(left.value) and bool(right.value)) if expr.op == "&&" \
                else (bool(left.value) or bool(right.value))
            return Num(int(result))
        return Binary(expr.op, left, right)
    if isinstance(expr, Cast):
        return fold_constants(expr.value, consts, decls)
    if isinstance(expr, Call):
        if expr.name in ("ARRAY_SIZE", "__ARRAY_SIZE", "ARRAY_LENGTH") and expr.args:
            arg = expr.args[0]
            if isinstance(arg, Var) and arg.name in decls:
                target = decls[arg.name]
                if target.const_count is not None:
                    return Num(target.const_count)
        if expr.name in ("sizeof",) and expr.args:
            arg = expr.args[0]
            if isinstance(arg, Var) and arg.name in decls:
                target = decls[arg.name]
                if target.bytes_size is not None:
                    return Num(target.bytes_size)
        raise ParseError(f"unknown call {expr.name}")
    if isinstance(expr, SizeOf):
        raise ParseError("unresolved sizeof")
    if isinstance(expr, Ternary):
        return Ternary(
            fold_constants(expr.cond, consts, decls),
            fold_constants(expr.yes, consts, decls),
            fold_constants(expr.no, consts, decls),
        )
    return expr


# ---------------------------------------------------------------------------
# File scanning

def scan_file(path: Path, project: str, root: Path, commit: str) -> tuple[list[Fragment], int]:
    text = read_text(path)
    if text is None:
        return [], 0
    if len(text) > 2_000_000:
        return [], 0
    try:
        tokens, defines = tokenize(text)
    except Exception:
        return [], 0
    if not tokens:
        return [], 0
    typedefs = collect_typedefs(tokens)
    relpath = str(path.relative_to(root))
    # Global declarations: scan top-level semicolon statements.
    ctx = ExtractContext(project, relpath, commit, defines, {}, typedefs)
    ctx.lines = text.splitlines()
    depth = 0
    i = 0
    while i < len(tokens):
        token = tokens[i]
        if token.text == "{":
            depth += 1
        elif token.text == "}":
            depth = max(0, depth - 1)
        elif depth == 0 and token.text == ";":
            # Walk back to the previous top-level boundary.
            j = i - 1
            while j >= 0 and tokens[j].text not in (";", "}"):
                j -= 1
            body = tokens[j + 1:i]
            if body and is_decl_start(body, typedefs):
                for decl in parse_declarators(body, defines, typedefs, body[0].line):
                    # File-scope objects have static storage duration.
                    decl.initialized = True
                    ctx.decls[decl.name] = decl
        i += 1
    functions = find_functions(tokens, defines, typedefs)
    for name, params, body, line, end_line in functions:
        ctx.function = name
        ctx.function_start_line = line
        # Parameters.
        for part in split_top(params, ","):
            if not part:
                continue
            # Parameter arrays and pointers.
            if part[-1].text == "]":
                decls = parse_declarators(part, defines, typedefs, line)
                for decl in decls:
                    ctx.decls[decl.name] = decl
            elif len(part) >= 2:
                # Last identifier is the parameter name.
                idx = max((k for k, t in enumerate(part) if t.kind == "id"),
                          default=None)
                if idx is not None and idx > 0:
                    pname = part[idx].text
                    if pname not in ("void",) and not any(t.text in ("struct", "union", "enum") for t in part[:idx]):
                        type_tokens = [t.text for t in part[:idx] if t.text != "*"]
                        elem = size_of_type(type_tokens)
                        if elem is not None:
                            ctx.decls[pname] = Decl(
                                name=pname, type_tokens=type_tokens, elem_size=elem,
                                count=None, is_array=False,
                                is_pointer=any(t.text == "*" for t in part[:idx]) or
                                any(t.text == "*" for t in part[idx + 1:]),
                                initialized=False, line=line,
                            )
        # Local declarations first, so accesses can be resolved regardless of
        # statement order; scoping is adequate for single-function fragments.
        local_parser = StatementParser(body, defines, typedefs)
        tree = local_parser.parse_block()
        collect_decls(tree, ctx)
        walk_node(tree, [], ctx)
    return ctx.fragments, ctx.unsupported


def collect_decls(node: Node | None, ctx: ExtractContext) -> None:
    if node is None:
        return
    if node.kind == "decl":
        for decl in parse_declarators(node.tokens, ctx.defines, ctx.typedefs, node.line):
            ctx.decls[decl.name] = decl
        return
    for child in (node.then, node.els, node.body):
        collect_decls(child, ctx)
    for stmt in node.stmts:
        collect_decls(stmt, ctx)


def source_files(root: Path) -> Iterator[Path]:
    for path in sorted(root.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in (".c", ".h"):
            continue
        if any(part in SKIP_DIR_PARTS for part in path.relative_to(root).parts):
            continue
        # Rust and assembly live in separate extensions.
        yield path


def main() -> None:
    import argparse
    import sys
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--project", default="unknown")
    parser.add_argument("--commit", default="unknown")
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--max-per-file", type=int, default=20)
    args = parser.parse_args()
    root = args.source_root.resolve()
    out = args.output
    out.parent.mkdir(parents=True, exist_ok=True)
    total = 0
    files = 0
    unsupported = 0
    errors = 0
    with out.open("w", encoding="utf-8") as handle:
        for path in source_files(root):
            try:
                fragments, bad = scan_file(path, args.project, root, args.commit)
            except Exception:
                errors += 1
                continue
            unsupported += bad
            if args.max_per_file and len(fragments) > args.max_per_file:
                # Deterministic sample across the file.
                step = max(1, len(fragments) // args.max_per_file)
                fragments = fragments[::step][:args.max_per_file]
            for fragment in fragments:
                handle.write(json.dumps(fragment.to_dict(), sort_keys=True) + "\n")
                total += 1
            files += 1
            if args.limit and total >= args.limit:
                break
            if files % 1000 == 0:
                print(f"files={files} fragments={total} unsupported={unsupported}",
                      file=sys.stderr, flush=True)
    print(f"done files={files} fragments={total} unsupported_context={unsupported}",
          file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()

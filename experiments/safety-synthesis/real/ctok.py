"""Tolerant C tokenizer and integer-expression parser.

The research corpus contains GNU C, kernel macros and preprocessor-heavy code.
A full compiler front end would need the project's build configuration, so this
module deliberately implements a small, tolerant subset:

* comments, strings and preprocessor lines are removed;
* simple ``#define NAME <integer>`` constants are recorded;
* function bodies are brace-matched;
* integer expressions used in guards and indices are parsed with C precedence.

Anything outside that subset is reported as unsupported instead of guessed.
"""

from __future__ import annotations

from dataclasses import dataclass
import re
from typing import Iterable, Iterator

TOKEN_RE = re.compile(
    r"""
      (?P<ws>\s+)
    | (?P<comment>//[^\n]*|/\*.*?\*/)
    | (?P<string>"(?:\\.|[^"\\])*")
    | (?P<char>'(?:\\.|[^'\\])*')
    | (?P<num>0[xX][0-9a-fA-F]+(?:[uUlL]*)|(?:\d+\.\d*|\.\d+|\d+)(?:[eE][+-]?\d+)?(?:[fFuUlL]*))
    | (?P<id>[A-Za-z_]\w*)
    | (?P<op>\+\+|--|->|<<=|>>=|<<|>>|<=|>=|==|!=|&&|\|\||\+=|-=|\*=|/=|%=|&=|\|=|\^=|\.\.\.)
    | (?P<punc>[{}()\[\];,.:?~!+\-*/%&|^<>=])
    """,
    re.S | re.X,
)

TYPE_WORDS = {
    "void", "char", "short", "int", "long", "float", "double", "signed",
    "unsigned", "const", "volatile", "static", "extern", "register", "auto",
    "inline", "restrict", "_Bool", "bool", "struct", "union", "enum",
    "typedef", "size_t", "ssize_t", "uint8_t", "uint16_t", "uint32_t",
    "uint64_t", "int8_t", "int16_t", "int32_t", "int64_t", "u8", "u16",
    "u32", "u64", "s8", "s16", "s32", "s64", "uintptr_t", "intptr_t",
    "ptrdiff_t", "off_t", "loff_t", "phys_addr_t", "dma_addr_t",
    "__u8", "__u16", "__u32", "__u64", "__s8", "__s16", "__s32", "__s64",
    "u_char", "u_short", "u_int", "u_long", "uint", "ulong", "ushort",
    "uchar", "vm_offset_t", "vm_size_t", "paddr_t", "vaddr_t",
}

CONTROL_WORDS = {
    "if", "else", "for", "while", "do", "switch", "case", "default",
    "return", "break", "continue", "goto", "sizeof", "typeof", "__typeof__",
    "__attribute__", "__asm__", "asm", "asm volatile",
}


@dataclass(frozen=True)
class Token:
    kind: str
    text: str
    line: int
    col: int

    def __str__(self) -> str:
        return self.text


def tokenize(text: str) -> tuple[list[Token], dict[str, str]]:
    """Return tokens and simple preprocessor constants."""
    tokens: list[Token] = []
    defines: dict[str, str] = {}
    line = 1
    col = 1
    pos = 0
    length = len(text)
    while pos < length:
        if text.startswith("\\\n", pos):
            pos += 2
            line += 1
            col = 1
            continue
        # Preprocessor directive at the beginning of a line (after spaces).
        if text[pos] == "#" and (pos == 0 or text[pos - 1] == "\n"):
            end = text.find("\n", pos)
            while end > pos and text[end - 1] == "\\":
                end = text.find("\n", end + 1)
            if end < 0:
                end = length
            directive = text[pos + 1:end].strip()
            match = re.match(r"define\s+([A-Za-z_]\w*)\s+\(?\s*(0[xX][0-9a-fA-F]+|\d+)[uUlL]*\s*\)?\s*$", directive)
            if match:
                defines[match.group(1)] = match.group(2)
            consumed = text[pos:end]
            line += consumed.count("\n")
            col = 1
            pos = end
            continue
        match = TOKEN_RE.match(text, pos)
        if not match:
            # Unknown byte: keep it as punctuation so brace matching survives.
            tokens.append(Token("punc", text[pos], line, col))
            pos += 1
            col += 1
            continue
        kind = match.lastgroup or "punc"
        value = match.group()
        if kind not in ("ws", "comment"):
            if kind == "num":
                # Drop suffixes for parsing.
                value = re.sub(r"[uUlL]+$", "", value)
            tokens.append(Token(kind, value, line, col))
        newlines = value.count("\n")
        if newlines:
            line += newlines
            col = len(value.rsplit("\n", 1)[-1]) + 1
        else:
            col += len(value)
        pos = match.end()
    return tokens, defines


# ---------------------------------------------------------------------------
# Expression AST

@dataclass(frozen=True)
class Num:
    value: int


@dataclass(frozen=True)
class Var:
    name: str


@dataclass(frozen=True)
class Unary:
    op: str
    value: "Expr"


@dataclass(frozen=True)
class Binary:
    op: str
    left: "Expr"
    right: "Expr"


@dataclass(frozen=True)
class Ternary:
    cond: "Expr"
    yes: "Expr"
    no: "Expr"


@dataclass(frozen=True)
class Call:
    name: str
    args: tuple["Expr", ...]


@dataclass(frozen=True)
class Cast:
    type_name: str
    value: "Expr"


@dataclass(frozen=True)
class SizeOf:
    type_name: str | None
    value: "Expr | None"


Expr = Num | Var | Unary | Binary | Ternary | Call | Cast | SizeOf


class ParseError(ValueError):
    pass


PRECEDENCE = {
    "||": 1,
    "&&": 2,
    "|": 3,
    "^": 4,
    "&": 5,
    "==": 6,
    "!=": 6,
    "<": 7,
    "<=": 7,
    ">": 7,
    ">=": 7,
    "<<": 8,
    ">>": 8,
    "+": 9,
    "-": 9,
    "*": 10,
    "/": 10,
    "%": 10,
}

UNARY_OPS = {"+", "-", "!", "~", "*", "&"}


class ExprParser:
    def __init__(self, tokens: list[Token], defines: dict[str, str] | None = None):
        self.tokens = tokens
        self.i = 0
        self.defines = defines or {}

    def peek(self, offset: int = 0) -> Token | None:
        index = self.i + offset
        return self.tokens[index] if index < len(self.tokens) else None

    def take(self) -> Token:
        token = self.peek()
        if token is None:
            raise ParseError("unexpected end of expression")
        self.i += 1
        return token

    def accept(self, text: str) -> bool:
        token = self.peek()
        if token is not None and token.text == text:
            self.i += 1
            return True
        return False

    def parse(self) -> Expr:
        expr = self.ternary()
        if self.peek() is not None:
            raise ParseError(f"trailing token {self.peek().text!r}")
        return expr

    def ternary(self) -> Expr:
        cond = self.binary(1)
        if self.accept("?"):
            yes = self.ternary()
            if not self.accept(":"):
                raise ParseError("missing ':' in ternary")
            no = self.ternary()
            return Ternary(cond, yes, no)
        return cond

    def binary(self, min_prec: int) -> Expr:
        left = self.unary()
        while True:
            token = self.peek()
            if token is None or token.text not in PRECEDENCE:
                break
            prec = PRECEDENCE[token.text]
            if prec < min_prec:
                break
            op = self.take().text
            right = self.binary(prec + 1)
            left = Binary(op, left, right)
        return left

    def unary(self) -> Expr:
        token = self.peek()
        if token is None:
            raise ParseError("unexpected end")
        if token.text in ("++", "--"):
            self.take()
            return Unary(token.text, self.unary())
        if token.text in UNARY_OPS:
            self.take()
            return Unary(token.text, self.unary())
        if token.text == "sizeof":
            self.take()
            if self.accept("("):
                # Could be a type or an expression.  Collect the balanced body
                # and decide using a conservative heuristic.
                start = self.i
                depth = 1
                while self.i < len(self.tokens) and depth:
                    text = self.take().text
                    if text == "(":
                        depth += 1
                    elif text == ")":
                        depth -= 1
                body = self.tokens[start:self.i - 1]
                if body and all(t.text in TYPE_WORDS for t in body):
                    return SizeOf(" ".join(t.text for t in body), None)
                if body:
                    inner = ExprParser(body, self.defines)
                    try:
                        return SizeOf(None, inner.parse())
                    except ParseError:
                        pass
                return SizeOf(None, None)
            return SizeOf(None, self.unary())
        if token.text == "(":
            # Cast or parenthesized expression.
            cast = self._try_cast()
            if cast is not None:
                return Cast(cast, self.unary())
            self.take()
            expr = self.ternary()
            if not self.accept(")"):
                raise ParseError("missing ')'")
            return self.postfix(expr)
        return self.postfix(self.primary())

    def _try_cast(self) -> str | None:
        # Look ahead for "(type...)" followed by a unary expression.
        start = self.i
        if not self.accept("("):
            return None
        body = []
        depth = 1
        j = self.i
        while j < len(self.tokens):
            text = self.tokens[j].text
            if text == "(":
                depth += 1
            elif text == ")":
                depth -= 1
                if depth == 0:
                    break
            body.append(text)
            j += 1
        if not body or not all(t in TYPE_WORDS or t == "*" for t in body):
            self.i = start
            return None
        if j >= len(self.tokens):
            self.i = start
            return None
        after = self.tokens[j + 1].text if j + 1 < len(self.tokens) else None
        if after is None or after in (";", ",", ")", "]", "}"):
            self.i = start
            return None
        self.i = j + 1
        return " ".join(body)

    def primary(self) -> Expr:
        token = self.take()
        if token.kind == "num":
            try:
                return Num(int(token.text, 0))
            except ValueError as exc:
                raise ParseError(f"bad number {token.text!r}") from exc
        if token.kind == "char":
            value = token.text[1:-1]
            if len(value) == 1:
                return Num(ord(value))
            return Num(0)
        if token.kind == "id":
            if token.text in self.defines:
                return Num(int(self.defines[token.text], 0))
            if self.accept("("):
                args: list[Expr] = []
                if not self.accept(")"):
                    while True:
                        args.append(self.ternary())
                        if self.accept(")"):
                            break
                        if not self.accept(","):
                            raise ParseError("missing ',' in call")
                return Call(token.text, tuple(args))
            if token.text == "NULL":
                return Num(0)
            if token.text == "true":
                return Num(1)
            if token.text == "false":
                return Num(0)
            return Var(token.text)
        if token.text == "(":
            expr = self.ternary()
            if not self.accept(")"):
                raise ParseError("missing ')'")
            return expr
        raise ParseError(f"unexpected token {token.text!r}")

    def postfix(self, expr: Expr) -> Expr:
        while True:
            if self.accept("["):
                index = self.ternary()
                if not self.accept("]"):
                    raise ParseError("missing ']'")
                expr = Binary("[]", expr, index)
            elif self.accept("."):
                token = self.take()
                expr = Binary(".", expr, Var(token.text))
            elif self.accept("->"):
                token = self.take()
                expr = Binary("->", expr, Var(token.text))
            elif self.peek() is not None and self.peek().text in ("++", "--"):
                expr = Unary(self.take().text, expr)
            else:
                break
        return expr


def parse_expr(tokens: Iterable[Token], defines: dict[str, str] | None = None) -> Expr:
    tokens = list(tokens)
    if not tokens:
        raise ParseError("empty expression")
    return ExprParser(tokens, defines).parse()


# ---------------------------------------------------------------------------
# Expression utilities

def expr_vars(expr: Expr) -> set[str]:
    if isinstance(expr, Var):
        return {expr.name}
    if isinstance(expr, Num):
        return set()
    if isinstance(expr, Unary):
        return expr_vars(expr.value)
    if isinstance(expr, Binary):
        return expr_vars(expr.left) | expr_vars(expr.right)
    if isinstance(expr, Ternary):
        return expr_vars(expr.cond) | expr_vars(expr.yes) | expr_vars(expr.no)
    if isinstance(expr, Call):
        out = set()
        for arg in expr.args:
            out |= expr_vars(arg)
        return out
    if isinstance(expr, Cast):
        return expr_vars(expr.value)
    if isinstance(expr, SizeOf):
        return expr_vars(expr.value) if expr.value is not None else set()
    return set()


def substitute(expr: Expr, mapping: dict[str, Expr]) -> Expr:
    if isinstance(expr, Var):
        return mapping.get(expr.name, expr)
    if isinstance(expr, Num):
        return expr
    if isinstance(expr, Unary):
        return Unary(expr.op, substitute(expr.value, mapping))
    if isinstance(expr, Binary):
        return Binary(expr.op, substitute(expr.left, mapping),
                      substitute(expr.right, mapping))
    if isinstance(expr, Ternary):
        return Ternary(substitute(expr.cond, mapping),
                       substitute(expr.yes, mapping),
                       substitute(expr.no, mapping))
    if isinstance(expr, Call):
        return Call(expr.name, tuple(substitute(arg, mapping) for arg in expr.args))
    if isinstance(expr, Cast):
        return Cast(expr.type_name, substitute(expr.value, mapping))
    if isinstance(expr, SizeOf):
        return SizeOf(expr.type_name,
                      substitute(expr.value, mapping) if expr.value is not None else None)
    return expr


def format_expr(expr: Expr) -> str:
    if isinstance(expr, Num):
        return str(expr.value)
    if isinstance(expr, Var):
        return expr.name
    if isinstance(expr, Unary):
        return f"({expr.op}{format_expr(expr.value)})"
    if isinstance(expr, Binary):
        if expr.op == "[]":
            return f"{format_expr(expr.left)}[{format_expr(expr.right)}]"
        return f"({format_expr(expr.left)} {expr.op} {format_expr(expr.right)})"
    if isinstance(expr, Ternary):
        return f"({format_expr(expr.cond)} ? {format_expr(expr.yes)} : {format_expr(expr.no)})"
    if isinstance(expr, Call):
        return f"{expr.name}({', '.join(format_expr(a) for a in expr.args)})"
    if isinstance(expr, Cast):
        return f"(({expr.type_name}){format_expr(expr.value)})"
    if isinstance(expr, SizeOf):
        if expr.type_name:
            return f"sizeof({expr.type_name})"
        if expr.value is not None:
            return f"sizeof({format_expr(expr.value)})"
        return "sizeof(?)"
    return repr(expr)


def to_python(expr: Expr) -> str:
    """Compile an expression to a Python expression over integer names."""
    if isinstance(expr, Num):
        return repr(expr.value)
    if isinstance(expr, Var):
        return expr.name
    if isinstance(expr, Unary):
        if expr.op in ("++", "--"):
            # Side-effecting forms are not valid in a guard.
            raise ParseError(f"side-effecting unary {expr.op}")
        op = "not " if expr.op == "!" else expr.op
        return f"({op}{to_python(expr.value)})"
    if isinstance(expr, Binary):
        op = expr.op
        if op == "[]":
            raise ParseError("subscript in numeric expression")
        if op in (".", "->"):
            raise ParseError("member access in numeric expression")
        op = {"&&": "and", "||": "or"}.get(op, op)
        return f"({to_python(expr.left)} {op} {to_python(expr.right)})"
    if isinstance(expr, Ternary):
        return f"({to_python(expr.yes)} if {to_python(expr.cond)} else {to_python(expr.no)})"
    if isinstance(expr, Call):
        raise ParseError(f"call {expr.name} in numeric expression")
    if isinstance(expr, Cast):
        return to_python(expr.value)
    if isinstance(expr, SizeOf):
        raise ParseError("sizeof in numeric expression")
    raise ParseError("unsupported expression")


def eval_expr(expr: Expr, bindings: dict[str, int]) -> int:
    code = compile(to_python(expr), "<expr>", "eval")
    return int(eval(code, {"__builtins__": {}}, dict(bindings)))


def truth(expr: Expr, bindings: dict[str, int]) -> bool:
    return bool(eval_expr(expr, bindings))


def negate(expr: Expr) -> Expr:
    if isinstance(expr, Unary) and expr.op == "!":
        return expr.value
    return Unary("!", expr)


def conjuncts(expr: Expr | None) -> list[Expr]:
    if expr is None:
        return []
    if isinstance(expr, Binary) and expr.op == "&&":
        return conjuncts(expr.left) + conjuncts(expr.right)
    return [expr]


def size_of_type(tokens: list[str]) -> int | None:
    """Best-effort byte size for a C type token sequence."""
    cleaned = [t for t in tokens if t not in ("const", "volatile", "static",
                                               "extern", "register", "inline",
                                               "restrict", "signed")]
    text = " ".join(cleaned)
    if "*" in cleaned:
        return 8
    if "char" in cleaned or text in ("u8", "s8", "__u8", "__s8", "uint8_t", "int8_t", "u_char"):
        return 1
    if ("short" in cleaned or text in ("u16", "s16", "__u16", "__s16",
                                       "uint16_t", "int16_t", "u_short", "ushort")):
        return 2
    if ("long" in cleaned and "double" not in cleaned and "long long" not in text
            and text not in ("u64", "s64", "__u64", "__s64", "uint64_t", "int64_t", "u_long", "ulong")):
        # LP64 long is 8 on the mined kernels; the corpus also contains i686
        # files, but those are filtered by project layout later.
        return 8
    if ("long long" in text or text in ("u64", "s64", "__u64", "__s64",
                                        "uint64_t", "int64_t", "u_long", "ulong")):
        return 8
    if ("double" in cleaned):
        return 8
    if ("float" in cleaned):
        return 4
    if ("int" in cleaned or text in ("u32", "s32", "__u32", "__s32",
                                     "uint32_t", "int32_t", "u_int", "uint")):
        return 4
    if text in ("size_t", "ssize_t", "uintptr_t", "intptr_t", "ptrdiff_t",
                "off_t", "loff_t", "paddr_t", "vaddr_t", "vm_offset_t",
                "vm_size_t"):
        return 8
    return None

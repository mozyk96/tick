"""Formal single-access memory model, SMT encoding and exhaustive oracle.

Two independent engines label every task:

* a Z3 encoding over mathematical integers;
* a concrete byte/element-level reference interpreter over a bounded,
  boundary-complete state universe.

The final safety theorem is proved by Z3.  The concrete engine is used to
confirm witnesses and to cross-check finite domains, never to execute the
original C program.
"""

from __future__ import annotations

from dataclasses import dataclass, replace
from itertools import product
import json
from pathlib import Path
import sys
from typing import Iterable, Iterator

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
Z3_WHEEL = ROOT / "build" / "tss-research" / "tools" / "z3pkg"
if Z3_WHEEL.exists():
    sys.path.insert(0, str(Z3_WHEEL))

try:
    import z3
except Exception as exc:  # pragma: no cover - reported by callers
    z3 = None
    Z3_IMPORT_ERROR = exc
else:
    Z3_IMPORT_ERROR = None

from ctok import Binary, Call, Cast, Expr, Num, SizeOf, Ternary, Unary, Var, expr_vars
from extract import expr_from_dict

ATOM_NAMES = (
    "nonnegative",
    "first_inside",
    "span_inside",
    "offset_aligned",
    "live",
    "provenance",
    "permission",
    "initialized",
    "size_ge_width",
    "offset_lt_size",
    "width_nonnegative",
)
ATOM_SET = frozenset(ATOM_NAMES)


@dataclass(frozen=True)
class State:
    size: int
    offset: int
    width: int
    alignment: int
    live: bool
    provenance: bool
    permission: bool
    init: bool

    def as_dict(self) -> dict:
        return {
            "size": self.size,
            "offset": self.offset,
            "width": self.width,
            "alignment": self.alignment,
            "live": self.live,
            "provenance": self.provenance,
            "permission": self.permission,
            "init": self.init,
        }


@dataclass(frozen=True)
class Task:
    id: str
    project: str
    file: str
    line: int
    function: str
    commit: str
    snippet: str
    access_text: str
    category: str
    write: bool
    unit: str
    size_lo: int
    size_hi: int
    size_const: int | None
    offset_lo: int
    offset_hi: int
    offset_const: int | None
    width_lo: int
    width_hi: int
    width_const: int | None
    alignment: int
    conditions: tuple[tuple[dict, bool], ...]
    facts: dict[str, bool]
    source_group: str
    split: str
    label: str = "unknown"
    label_witness: dict | None = None
    label_proof: str | None = None
    provenance: dict | None = None

    @property
    def expr_conditions(self) -> list[tuple[Expr, bool]]:
        return [(expr_from_dict(expr), positive)
                for expr, positive in self.conditions]

    def to_dict(self) -> dict:
        return {
            "id": self.id,
            "project": self.project,
            "file": self.file,
            "line": self.line,
            "function": self.function,
            "commit": self.commit,
            "snippet": self.snippet,
            "access_text": self.access_text,
            "category": self.category,
            "write": self.write,
            "unit": self.unit,
            "size_lo": self.size_lo,
            "size_hi": self.size_hi,
            "size_const": self.size_const,
            "offset_lo": self.offset_lo,
            "offset_hi": self.offset_hi,
            "offset_const": self.offset_const,
            "width_lo": self.width_lo,
            "width_hi": self.width_hi,
            "width_const": self.width_const,
            "alignment": self.alignment,
            "conditions": [{"expr": e, "positive": p} for e, p in self.conditions],
            "facts": self.facts,
            "source_group": self.source_group,
            "split": self.split,
            "label": self.label,
            "label_witness": self.label_witness,
            "label_proof": self.label_proof,
            "provenance": self.provenance,
        }

    @classmethod
    def from_dict(cls, data: dict) -> "Task":
        return cls(
            id=data["id"], project=data["project"], file=data["file"],
            line=data["line"], function=data.get("function", ""),
            commit=data.get("commit", ""), snippet=data.get("snippet", ""),
            access_text=data.get("access_text", ""),
            category=data.get("category", "index"), write=bool(data["write"]),
            unit=data.get("unit", "element"),
            size_lo=int(data["size_lo"]), size_hi=int(data["size_hi"]),
            size_const=data.get("size_const"),
            offset_lo=int(data["offset_lo"]), offset_hi=int(data["offset_hi"]),
            offset_const=data.get("offset_const"),
            width_lo=int(data["width_lo"]), width_hi=int(data["width_hi"]),
            width_const=data.get("width_const"),
            alignment=int(data.get("alignment", 1)),
            conditions=tuple((c["expr"], bool(c["positive"]))
                             for c in data.get("conditions", [])),
            facts=dict(data.get("facts", {})),
            source_group=data["source_group"], split=data["split"],
            label=data.get("label", "unknown"),
            label_witness=data.get("label_witness"),
            label_proof=data.get("label_proof"),
            provenance=data.get("provenance"),
        )


def fault(state: State, write: bool) -> str | None:
    """Reference transition precondition, in diagnostic order.

    The model is deliberately small: one object, one access, mathematical
    integers.  ``size`` and ``offset`` are in the task's unit (elements for
    typed array indices, bytes for memory calls).
    """
    if not state.live:
        return "dead"
    if not state.provenance:
        return "provenance"
    if not state.permission:
        return "permission"
    if state.alignment > 1 and state.offset % state.alignment != 0:
        return "alignment"
    if state.offset < 0 or state.offset + state.width > state.size:
        return "bounds"
    if not write and not state.init:
        return "uninitialized"
    return None


def safe(state: State, write: bool) -> bool:
    return fault(state, write) is None


def atoms(state: State, write: bool) -> dict[str, bool]:
    o, s, w = state.offset, state.size, state.width
    return {
        "nonnegative": o >= 0,
        "first_inside": 0 <= o < s,
        "span_inside": 0 <= o and o + w <= s,
        "offset_aligned": state.alignment <= 1 or o % state.alignment == 0,
        "live": state.live,
        "provenance": state.provenance,
        "permission": state.permission,
        "initialized": write or state.init,
        "size_ge_width": s >= w,
        "offset_lt_size": o < s,
        "width_nonnegative": w >= 0,
    }


def atom_mask(states: Iterable[State], write: bool, name: str) -> int:
    mask = 0
    for index, state in enumerate(states):
        if atoms(state, write)[name]:
            mask |= 1 << index
    return mask


# ---------------------------------------------------------------------------
# Bounded state universe

def _values(lo: int, hi: int, limit: int, fixed: int | None) -> list[int]:
    if fixed is not None:
        return [fixed]
    if hi < lo:
        return []
    if hi - lo + 1 <= limit:
        return list(range(lo, hi + 1))
    # Boundary-complete abstraction for large ranges.  Search runs on these
    # examples; Z3 verifies the resulting rule over the full integer range.
    points = {lo, lo + 1, lo + 2, hi - 2, hi - 1, hi, (lo + hi) // 2}
    points.update({0, 1, -1, 2, -2})
    return sorted(v for v in points if lo <= v <= hi)


def universe(task: Task, limit: int = 256) -> tuple[list[State], int, dict[str, int]]:
    sizes = _values(task.size_lo, task.size_hi, limit, task.size_const)
    widths = _values(task.width_lo, task.width_hi, limit, task.width_const)
    states: list[State] = []
    seen = set()
    for size in sizes:
        if size < 0:
            continue
        if task.offset_const is not None:
            offsets = [task.offset_const]
        else:
            # Include every offset near both boundaries; this is complete for
            # the small domains and boundary-complete for large ones.
            span = task.offset_hi - task.offset_lo + 1
            if span <= limit:
                offsets = list(range(task.offset_lo, task.offset_hi + 1))
            else:
                points = {task.offset_lo, task.offset_lo + 1, -2, -1, 0, 1, 2,
                          size - 2, size - 1, size, size + 1, size + 2,
                          (task.offset_lo + task.offset_hi) // 2}
                offsets = sorted(v for v in points
                                 if task.offset_lo <= v <= task.offset_hi)
        for width in widths:
            if width < 0:
                continue
            inits = (False, True) if not task.write else (True,)
            for offset in offsets:
                for live, prov, perm in product((False, True), repeat=3):
                    for init in inits:
                        state = State(size, offset, width, task.alignment,
                                      live, prov, perm, init)
                        key = (size, offset, width, live, prov, perm, init)
                        if key in seen:
                            continue
                        seen.add(key)
                        states.append(state)
    positives = 0
    for index, state in enumerate(states):
        if safe(state, task.write):
            positives |= 1 << index
    masks = {name: atom_mask(states, task.write, name) for name in ATOM_NAMES}
    return states, positives, masks


# ---------------------------------------------------------------------------
# Z3 encoding

class Z3Unavailable(RuntimeError):
    pass


def require_z3():
    if z3 is None:
        raise Z3Unavailable(f"z3 import failed: {Z3_IMPORT_ERROR}")
    return z3


def z3_expr(expr: Expr, var: dict[str, object]):
    z = require_z3()
    if isinstance(expr, Num):
        return z.IntVal(expr.value)
    if isinstance(expr, Var):
        if expr.name not in var:
            raise ValueError(f"unbound expression variable {expr.name}")
        return var[expr.name]
    if isinstance(expr, Unary):
        value = z3_expr(expr.value, var)
        if expr.op == "-":
            return -value
        if expr.op == "+":
            return value
        if expr.op == "!":
            return z.Not(value)
        if expr.op == "~":
            return ~value
        raise ValueError(f"unsupported unary {expr.op}")
    if isinstance(expr, Binary):
        left = z3_expr(expr.left, var)
        right = z3_expr(expr.right, var)
        op = expr.op
        if op == "+":
            return left + right
        if op == "-":
            return left - right
        if op == "*":
            return left * right
        if op == "/":
            return left / right
        if op == "%":
            return left % right
        if op == "<<":
            return left << right
        if op == ">>":
            return left >> right
        if op == "&":
            return left & right
        if op == "|":
            return left | right
        if op == "^":
            return left ^ right
        if op == "==":
            return left == right
        if op == "!=":
            return left != right
        if op == "<":
            return left < right
        if op == "<=":
            return left <= right
        if op == ">":
            return left > right
        if op == ">=":
            return left >= right
        if op == "&&":
            return z.And(left, right)
        if op == "||":
            return z.Or(left, right)
        raise ValueError(f"unsupported binary {op}")
    if isinstance(expr, Ternary):
        return z.If(z3_expr(expr.cond, var), z3_expr(expr.yes, var),
                    z3_expr(expr.no, var))
    if isinstance(expr, Cast):
        return z3_expr(expr.value, var)
    raise ValueError(f"unsupported expression {expr!r}")


def z3_domain(task: Task, var: dict[str, object]):
    z = require_z3()
    size, offset, width = var["__size"], var["__offset"], var["__width"]
    constraints = [size >= 0, width >= 0,
                   size >= task.size_lo, size <= task.size_hi,
                   offset >= task.offset_lo, offset <= task.offset_hi,
                   width >= task.width_lo, width <= task.width_hi]
    if task.size_const is not None:
        constraints.append(size == task.size_const)
    if task.offset_const is not None:
        constraints.append(offset == task.offset_const)
    if task.width_const is not None:
        constraints.append(width == task.width_const)
    return constraints


def z3_context(task: Task, var: dict[str, object]):
    z = require_z3()
    terms = []
    for expr, positive in task.expr_conditions:
        value = z3_expr(expr, var)
        terms.append(value if positive else z.Not(value))
    for name, value in task.facts.items():
        key = {"live": "live", "provenance": "provenance",
               "permission": "permission", "initialized": "init"}.get(name)
        if key is not None:
            terms.append(var[key] == bool(value))
    return terms


def z3_fault(task: Task, var: dict[str, object]):
    z = require_z3()
    size, offset, width = var["__size"], var["__offset"], var["__width"]
    live, prov, perm, init = var["live"], var["provenance"], var["permission"], var["init"]
    terms = [
        z.Not(live),
        z.And(live, z.Not(prov)),
        z.And(live, prov, z.Not(perm)),
    ]
    if task.alignment > 1:
        terms.append(z.And(live, prov, perm, offset % task.alignment != 0))
    terms.append(z.And(live, prov, perm, z.Or(offset < 0, offset + width > size)))
    if not task.write:
        terms.append(z.And(live, prov, perm, z.Not(init)))
    return z.Or(*terms)


def z3_state(task: Task, var: dict[str, object], model=None):
    z = require_z3()
    if model is None:
        raise ValueError("z3_state requires a model")
    def integer(name):
        return int(model.eval(var[name], model_completion=True).as_long())
    def boolean(name):
        return z.is_true(model.eval(var[name], model_completion=True))
    return State(
        size=integer("__size"),
        offset=integer("__offset"),
        width=integer("__width"),
        alignment=task.alignment,
        live=boolean("live"),
        provenance=boolean("provenance"),
        permission=boolean("permission"),
        init=boolean("init"),
    )


def z3_vars():
    z = require_z3()
    return {
        "__size": z.Int("__size"),
        "__offset": z.Int("__offset"),
        "__width": z.Int("__width"),
        "live": z.Bool("live"),
        "provenance": z.Bool("provenance"),
        "permission": z.Bool("permission"),
        "init": z.Bool("init"),
    }


def solve_context_fault(task: Task, timeout_ms: int = 10_000) -> dict:
    z = require_z3()
    var = z3_vars()
    solver = z.Solver()
    solver.set(timeout=timeout_ms)
    solver.add(z3_domain(task, var))
    solver.add(z3_context(task, var))
    solver.add(z3_fault(task, var))
    result = solver.check()
    if result == z.unsat:
        return {"status": "safe", "solver": "z3", "result": "unsat"}
    if result == z.sat:
        state = z3_state(task, var, solver.model())
        # Confirm the witness with the independent concrete interpreter.
        concrete = fault(state, task.write)
        if concrete is None:
            return {"status": "error", "detail": "z3 witness is safe under concrete model",
                    "state": state.as_dict()}
        return {"status": "unsafe", "solver": "z3", "result": "sat",
                "state": state.as_dict(), "fault": concrete}
    return {"status": "unknown", "solver": "z3", "result": "timeout"}


def solve_context_sat(task: Task, timeout_ms: int = 10_000) -> dict:
    z = require_z3()
    var = z3_vars()
    solver = z.Solver()
    solver.set(timeout=timeout_ms)
    solver.add(z3_domain(task, var))
    solver.add(z3_context(task, var))
    result = solver.check()
    if result == z.unsat:
        return {"status": "empty"}
    if result == z.sat:
        return {"status": "nonempty", "state": z3_state(task, var, solver.model()).as_dict()}
    return {"status": "unknown"}


def z3_guard(guard: Iterable[str], var: dict[str, object],
             write: bool = False):
    z = require_z3()
    terms = []
    size, offset, width = var["__size"], var["__offset"], var["__width"]
    for name in guard:
        if name == "nonnegative":
            terms.append(offset >= 0)
        elif name == "first_inside":
            terms.append(z.And(offset >= 0, offset < size))
        elif name == "span_inside":
            terms.append(z.And(offset >= 0, offset + width <= size))
        elif name == "offset_aligned":
            terms.append(True if var["alignment"] <= 1 else offset % var["alignment"] == 0)
        elif name == "live":
            terms.append(var["live"])
        elif name == "provenance":
            terms.append(var["provenance"])
        elif name == "permission":
            terms.append(var["permission"])
        elif name == "initialized":
            terms.append(z.BoolVal(True) if write else var["init"])
        elif name == "size_ge_width":
            terms.append(size >= width)
        elif name == "offset_lt_size":
            terms.append(offset < size)
        elif name == "width_nonnegative":
            terms.append(width >= 0)
        else:
            raise ValueError(f"unknown atom {name}")
    return z.And(*terms) if terms else z.BoolVal(True)


def verify_guard(task: Task, guard: Iterable[str], timeout_ms: int = 10_000) -> dict:
    """Check a candidate over the full integer domain.

    Returns false-accept and false-reject counterexamples when they exist.
    Both checks must be UNSAT for an exact rule.
    """
    z = require_z3()
    guard = tuple(guard)
    var = z3_vars()
    # The alignment atom needs the task constant; inject it into the var map
    # only for the guard builder.
    var["alignment"] = task.alignment
    base = z3_domain(task, var)
    g = z3_guard(guard, var, task.write)
    f = z3_fault(task, var)
    out = {"guard": list(guard), "checks": {}}

    solver = z.Solver()
    solver.set(timeout=timeout_ms)
    solver.add(*base)
    solver.add(g)
    solver.add(f)
    result = solver.check()
    out["checks"]["false_accept"] = str(result)
    if result == z.sat:
        out["false_accept_witness"] = z3_state(task, var, solver.model()).as_dict()
        out["false_accept_witness"]["fault"] = fault(z3_state(task, var, solver.model()), task.write)
    elif result == z.unknown:
        out["status"] = "unknown"
        return out

    solver = z.Solver()
    solver.set(timeout=timeout_ms)
    solver.add(*base)
    solver.add(z.Not(g))
    solver.add(z.Not(f))
    result2 = solver.check()
    out["checks"]["false_reject"] = str(result2)
    if result2 == z.sat:
        out["false_reject_witness"] = z3_state(task, var, solver.model()).as_dict()
    elif result2 == z.unknown:
        out["status"] = "unknown"
        return out

    if out["checks"]["false_accept"] == "unsat" and out["checks"]["false_reject"] == "unsat":
        out["status"] = "exact"
    elif out["checks"]["false_accept"] == "unsat":
        out["status"] = "sound-incomplete"
    else:
        out["status"] = "unsound"
    return out


def guard_loss(states: list[State], positives: int, masks: dict[str, int],
               guard: Iterable[str], write: bool) -> tuple[int, int]:
    accepted = (1 << len(states)) - 1
    for name in guard:
        accepted &= masks[name]
    false_accept = (accepted & ~positives).bit_count()
    false_reject = (positives & ~accepted).bit_count()
    return false_accept, false_reject


def concrete_context(task: Task, state: State) -> bool:
    bindings = {
        "__size": state.size,
        "__offset": state.offset,
        "__width": state.width,
    }
    for expr, positive in task.expr_conditions:
        value = bool(_eval_expr(expr, bindings))
        if value != positive:
            return False
    for name, expected in task.facts.items():
        actual = {
            "live": state.live,
            "provenance": state.provenance,
            "permission": state.permission,
            "initialized": state.init,
        }[name]
        if actual != expected:
            return False
    return True


def _eval_expr(expr: Expr, bindings: dict[str, int]) -> int:
    from ctok import eval_expr
    return eval_expr(expr, bindings)


def concrete_check(task: Task, states: list[State]) -> dict:
    """Independent finite-domain check of the label."""
    bad = []
    for state in states:
        if concrete_context(task, state) and fault(state, task.write) is not None:
            bad.append({"state": state.as_dict(), "fault": fault(state, task.write)})
            if len(bad) >= 8:
                break
    return {"violations": bad, "checked": len(states)}


def smt2_task(task: Task, guard: Iterable[str] | None = None,
              mode: str = "guard") -> str:
    """Emit a self-contained SMT-LIB2 certificate."""
    z = require_z3()
    var = z3_vars()
    var["alignment"] = task.alignment
    lines = [
        "; Tick safety-synthesis certificate",
        f"; task={task.id} project={task.project} file={task.file}:{task.line}",
        f"; kind={mode} write={task.write} label={task.label}",
        "(set-logic QF_LIA)",
        "(set-option :produce-models true)",
        "(declare-const __size Int)",
        "(declare-const __offset Int)",
        "(declare-const __width Int)",
        "(declare-const live Bool)",
        "(declare-const provenance Bool)",
        "(declare-const permission Bool)",
        "(declare-const init Bool)",
    ]
    for term in z3_domain(task, var) + z3_context(task, var):
        lines.append(f"(assert {term.sexpr()})")
    f = z3_fault(task, var)
    if mode == "label":
        lines.append(f"(assert {f.sexpr()})")
    elif mode == "context":
        lines.append(f"(assert {z3_context(task, var)[0].sexpr() if z3_context(task, var) else 'true'})")
    else:
        g = z3_guard(guard or (), var, task.write)
        lines.append(f"(assert {g.sexpr()})")
        lines.append(f"(assert {f.sexpr()})")
    lines.append("(check-sat)")
    lines.append("(get-model)" if mode != "label" else "")
    return "\n".join(line for line in lines if line) + "\n"


def run_smt2(text: str, timeout_ms: int = 10_000) -> tuple[str, str]:
    """Run the certificate through the Z3 binary and return (result, output)."""
    import subprocess
    import tempfile
    binary = ROOT / "build" / "tss-research" / "tools" / "z3pkg" / \
        "z3_solver-5.5.0.0.data" / "data" / "bin" / "z3"
    if not binary.exists():
        return "missing", "z3 binary not found"
    with tempfile.NamedTemporaryFile("w", suffix=".smt2", delete=False) as handle:
        handle.write(text)
        path = handle.name
    try:
        proc = subprocess.run([str(binary), "-T:%d" % max(1, timeout_ms // 1000), path],
                              capture_output=True, text=True, timeout=timeout_ms / 1000 + 5)
        output = (proc.stdout + proc.stderr).strip()
        first = output.splitlines()[0].strip() if output else ""
        return first, output
    except subprocess.TimeoutExpired:
        return "timeout", ""
    finally:
        try:
            Path(path).unlink()
        except OSError:
            pass


GENERIC_RULE = (
    "span_inside", "offset_aligned", "live", "provenance", "permission",
    "initialized",
)


def generic_theorem_smt2() -> str:
    return r"""
; Generic single-access safety theorem for the Tick synthesis model.
; Assumptions: one object; integer size/offset/width; alignment > 0;
; live/provenance/permission/init are abstract facts; write accesses do not
; require initialization.  The two queries below are both UNSAT, which proves
;   G <=> not Fault,
; with G = span_inside /\ offset_aligned /\ live /\ provenance /\
;         permission /\ initialized.
(set-logic QF_NIA)
(declare-const __size Int)
(declare-const __offset Int)
(declare-const __width Int)
(declare-const alignment Int)
(declare-const live Bool)
(declare-const provenance Bool)
(declare-const permission Bool)
(declare-const init Bool)
(declare-const write Bool)
(define-fun fault () Bool
  (or (not live)
      (and live (not provenance))
      (and live provenance (not permission))
      (and live provenance permission (> alignment 1) (not (= (mod __offset alignment) 0)))
      (and live provenance permission (or (< __offset 0) (> (+ __offset __width) __size)))
      (and live provenance permission (not write) (not init))))
(define-fun guard () Bool
  (and (>= __offset 0)
       (<= (+ __offset __width) __size)
       (or (<= alignment 1) (= (mod __offset alignment) 0))
       live provenance permission
       (or write init)))
(assert (and (> alignment 0) (>= __size 0) (>= __width 0)))
(push)
(assert (and guard fault))
(check-sat)
(pop)
; second query: not guard and not fault
(push)
(assert (and (> alignment 0) (>= __size 0) (>= __width 0)))
(assert (and (not guard) (not fault)))
(check-sat)
(pop)
""".strip() + "\n"

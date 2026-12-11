"""Finite, single-access model. No imported program is executed."""

from dataclasses import dataclass
from itertools import product


@dataclass(frozen=True)
class State:
    base: int
    size: int
    offset: int
    width: int
    alignment: int
    initialized: int
    live: bool
    provenance: bool
    permission: bool


@dataclass(frozen=True)
class Task:
    name: str
    write: bool
    base: int
    size: int
    width: int
    alignment: int
    limit: int = 16  # exclusive end of a 4-bit address space


def tasks():
    """Synthetic workload matrix, NOT real fragments or a holdout."""
    shapes = product((False, True), (0, 1, 4, 10, 11), range(1, 6), (1, 2))
    for index, (write, base, size, width) in enumerate(shapes):
        # Width 2 tasks in this family have natural alignment.
        yield Task(f"matrix-{index:03}", write, base, size, width, width)


def states(task):
    # Offset is a mathematical integer. This finite task includes all offsets
    # from one byte before the region to one byte beyond its one-past end.
    for offset, bits, live, provenance, permission in product(
        range(-1, task.size + 2), range(1 << task.size), (False, True),
        (False, True), (False, True),
    ):
        yield State(task.base, task.size, offset, task.width, task.alignment,
                    bits, live, provenance, permission)


def fault(state, write, limit):
    """Reference transition's precondition, using a byte-addressed store.

    Failure order is part of diagnostics only. The engine's guard grammar
    below uses arithmetic range checks rather than this byte-store lookup.
    """
    if not state.live:
        return "dead"
    if not state.provenance:
        return "provenance"
    if not state.permission:
        return "permission"
    start = state.base + state.offset
    if start % state.alignment:
        return "alignment"
    store = {
        address: bool(state.initialized & (1 << i))
        for i, address in enumerate(range(state.base, state.base + state.size))
    }
    for address in range(start, start + state.width):
        if address not in range(limit):
            return "address"
        if address not in store:
            return "bounds"
        if not write and not store[address]:
            return "uninitialized"
    return None


def atoms(s, write, limit):
    """Reusable candidate guard fragments; deliberately redundant and weak."""
    start = s.base + s.offset
    return {
        "nonnull": start != 0,
        "nonnegative": s.offset >= 0,
        "first_inside": 0 <= s.offset < s.size,
        "addressable": 0 <= start and start + s.width <= limit,
        "span_inside": 0 <= s.offset <= s.size - s.width,
        "offset_aligned": s.offset % s.alignment == 0,
        "address_aligned": start % s.alignment == 0,
        "live": s.live,
        "provenance": s.provenance,
        "permission": s.permission,
        "initialized": write or (
            s.offset >= 0
            and ((s.initialized >> s.offset) & ((1 << s.width) - 1))
            == (1 << s.width) - 1
        ),
    }

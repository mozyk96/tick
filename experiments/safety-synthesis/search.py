"""Search conjunctions; only exhaustive comparison can certify a candidate."""

from collections import Counter
from itertools import combinations
from random import Random
from time import perf_counter

from model import atoms, fault, states


METHODS = ("enumerate", "cegis", "heuristic", "learned", "auto")


def examine(guard, write, limit, universe):
    """Independent of search scores, examples, and compressed truth tables."""
    errors = Counter()
    first = None
    for index, state in enumerate(universe):
        safe = fault(state, write, limit) is None
        row = atoms(state, write, limit)
        accepted = all(row[key] for key in guard)
        if safe != accepted:
            errors["false_reject" if safe else "false_accept"] += 1
            if first is None:
                first = index
    return first, dict(errors)


def solve(task, method, budget, seed):
    started = perf_counter()
    universe = tuple(states(task))
    names = tuple(atoms(universe[0], task.write, task.limit))
    rng = Random(seed)
    tie_order = list(names)
    rng.shuffle(tie_order)
    tie = {name: index for index, name in enumerate(tie_order)}

    positives = 0
    masks = dict.fromkeys(names, 0)
    rows = []
    for i, state in enumerate(universe):
        row = atoms(state, task.write, task.limit)
        rows.append(row)
        if fault(state, task.write, task.limit) is None:
            positives |= 1 << i
        for key, value in row.items():
            if value:
                masks[key] |= 1 << i
    all_rows = (1 << len(universe)) - 1
    if method == "auto":
        method = "cegis" if len(universe) < 256 else "heuristic"

    # Pilot measures exact classification, not just rejection of unsafe
    # states. An all-reject rule can't count as a useful solution.
    if not positives:
        return {"status": "no-safe-states", "strategy": method, "states": len(universe),
                "candidates": 0, "seconds": perf_counter() - started}

    log = []
    observed = []
    scores = Counter()
    evaluated = 0
    learning_seconds = 0.0
    best = (len(universe) + 1, (), {})
    seen = set()

    def candidates(keys):
        for length in range(len(keys) + 1):
            yield from combinations(keys, length)

    ordered = list(names)
    if method == "heuristic":
        ordered = sorted(names, key=lambda key: (
            (positives & ~masks[key]).bit_count(),
            -(all_rows & ~positives & ~masks[key]).bit_count(), tie[key],
        ))
        ordered = [key for key in ordered if not positives & ~masks[key]]
        # Greedy set cover supplies a cheap proposal; enumeration is fallback.
        uncovered = all_rows & ~positives
        greedy = []
        while uncovered:
            key = max(ordered, key=lambda k: (uncovered & ~masks[k]).bit_count(),
                      default=None)
            if key is None or uncovered & ~masks[key] == 0:
                break
            greedy.append(key)
            uncovered &= masks[key]
    else:
        greedy = []

    fixed = candidates(ordered)
    while evaluated < budget:
        if method in ("cegis", "learned"):
            tick = perf_counter()
            keys = sorted(names, key=lambda k: (-scores[k], tie[k]))
            if method == "learned":
                learning_seconds += perf_counter() - tick
            # A positive counterexample forbids each false atom; a negative
            # one requires at least one false atom (a finite hitting-set CSP).
            keys = [k for k in keys if all(not safe or row[k] for row, safe in observed)]
            guard = next((c for c in candidates(keys)
                          if all(safe or any(not row[k] for k in c)
                                 for row, safe in observed)), None)
        elif method == "heuristic" and not evaluated:
            guard = tuple(greedy)
        else:
            guard = next(fixed, None)
        if guard is None:
            break
        canonical = tuple(sorted(guard))
        if canonical in seen:
            continue
        seen.add(canonical)
        evaluated += 1
        accepted = all_rows
        for key in guard:
            accepted &= masks[key]
        false_pos = accepted & ~positives
        false_neg = positives & ~accepted
        errors = {"false_accept": false_pos.bit_count(), "false_reject": false_neg.bit_count()}
        loss = sum(errors.values())
        if loss < best[0]:
            best = (loss, canonical, errors)
        if not loss:
            first, independently_counted = examine(canonical, task.write, task.limit, universe)
            if first is not None or independently_counted:
                raise RuntimeError(f"search/verifier disagreement: {independently_counted}")
            return {"status": "bounded-exact", "strategy": method, "guard": canonical,
                    "states": len(universe), "candidates": evaluated, **errors,
                    "counterexamples": log, "learning_seconds": learning_seconds,
                    "seconds": perf_counter() - started}
        if method in ("cegis", "learned"):
            diff = false_pos | false_neg
            index = (diff & -diff).bit_length() - 1
            state = universe[index]
            reason = fault(state, task.write, task.limit)
            safe = reason is None
            observed.append((rows[index], safe))
            log.append({"state": state.__dict__, "fault": reason, "guard": canonical})
            if method == "learned":
                tick = perf_counter()
                # Online additive production weights from partial success.
                for key in names:
                    scores[key] += int(rows[index][key] == safe)
                learning_seconds += perf_counter() - tick

    return {"status": "no-rule-within-search", "strategy": method, "guard": None,
            "best_tested": {"guard": best[1], **best[2]}, "states": len(universe),
            "candidates": evaluated, "counterexamples": log,
            "learning_seconds": learning_seconds, "seconds": perf_counter() - started}

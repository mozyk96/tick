"""Resume the TSS pilot on bounded, source-derived single-access contracts."""
from collections import Counter
from dataclasses import replace
import fcntl
from hashlib import sha256
from itertools import combinations, product
import json
from pathlib import Path
import re
import resource
import sys
from time import perf_counter

from ctok import tokenize
from semantics import (
    ATOM_NAMES, GENERIC_RULE, State, Task, atoms, concrete_context,
    generic_theorem_smt2, require_z3, run_smt2, solve_context_fault,
    solve_context_sat, verify_guard,
)

QUOTAS = {
    "coreboot": 14, "freebsd": 14, "linux": 14, "musl": 12, "uboot": 14,
    "openbsd": 15, "zephyr": 15,
}
HOLDOUT = {"openbsd", "zephyr"}
TIMEOUT_MS = 500
FACTS = ("live", "provenance", "permission", "initialized")
HERE = Path(__file__).resolve().parent


def write_json(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    tmp.replace(path)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def anchors(corpus):
    """Manually scoped accesses that the C-only heuristic does not model."""
    cases = [
        ("sel4", "src/arch/x86/machine/cpu_identification.c",
         "x86_cpuid_fill_vendor_string",
         "ci->vendor_string[X86_CPUID_VENDOR_STRING_MAXLENGTH] = '\\0';",
         "include/arch/x86/arch/machine.h",
         ("#define X86_CPUID_VENDOR_STRING_MAXLENGTH   (12)",
          "char vendor_string[X86_CPUID_VENDOR_STRING_MAXLENGTH + 1];"), 13, 12, True),
        ("tock", "chips/sam4l/src/flashcalw.rs", "write_to_page_buffer",
         "let clr_ptr: *const u8 = &cleared_double_word[0] as *const u8;",
         "chips/sam4l/src/flashcalw.rs",
         ("let cleared_double_word: [u8; 8] = [255; 8];",), 8, 0, False),
    ]
    for project, file, function, access, decl_file, declarations, size, offset, write in cases:
        root = Path(corpus[project]["path"])
        lines = (root / file).read_text().splitlines()
        sites = [i for i, line in enumerate(lines) if line.strip() == access]
        declaration = (root / decl_file).read_text()
        if len(sites) != 1 or not all(item in declaration for item in declarations):
            raise ValueError(f"source anchor changed in {project}: {file}")
        i, = sites
        yield {
            "project": project, "file": file, "function": function, "line": i + 1,
            "access_text": access, "offset": offset, "width": 1, "count": size,
            "write": write, "facts": dict.fromkeys(FACTS, True), "alignment": 1,
            "category": "index", "unit": "element", "conditions": [],
            "snippet": "\n".join(f"{n+1}: {lines[n]}" for n in range(i-3, i+3)),
            "declaration": {"file": decl_file, "sha256": digest(root / decl_file)},
        }


def source_rows(path, manifest, holdout):
    seen = set()
    if not holdout:
        yield from anchors(manifest)
    for project, limit in QUOTAS.items():
        if (project in HOLDOUT) != holdout:
            continue
        count = Counter()
        eligible = []
        for line in (path / f"{project}.jsonl").read_text().splitlines():
            row = json.loads(line)
            o, s = row["offset"], row["count"]
            # No inference from C control flow, wrapping, or sanitizers here.
            if (row["category"] != "index" or row["width"] != 1 or o is None
                    or row["conditions"] or not 0 <= o < s or not row["write"]):
                continue
            if not re.search(rf"\b{re.escape(row['object_name'])}\s*\[\s*"
                             rf"{re.escape(row['access_text'])}\s*\]\s*=(?!=)",
                             next((text for text in row["snippet"].splitlines()
                                   if text.startswith(f"{row['line']}: ")), "")):
                continue
            text = re.sub(r"(?m)^\d+: ", "", row["snippet"])
            code = " ".join(t.text for t in tokenize(text)[0])
            eligible.append((sha256(code.encode()).hexdigest(), row))
        selected = 0
        for fingerprint, row in sorted(eligible, key=lambda pair: pair[0]):
            if fingerprint in seen or count[row["file"]] >= 2:
                continue
            seen.add(fingerprint)
            count[row["file"]] += 1
            row["fingerprint"] = fingerprint
            yield row
            selected += 1
            if selected == limit:
                break
        print(f"{project}: {selected}/{limit} admissible base sites", flush=True)


def contract(row, source):
    project, file = row["project"], row["file"]
    group = f"{project}/{file}"
    ident = sha256(f"{group}:{row['line']}:{row['access_text']}".encode()).hexdigest()[:24]
    size, offset, width = row["count"], row["offset"], row["width"]
    data = row | {
        "id": ident, "commit": source["revision"], "source_group": group,
        "split": "holdout" if project in HOLDOUT else "discovery",
        "provenance": {
            "source_sha256": digest(Path(source["path"]) / file),
            "archive_sha256": source["archive_sha256"],
            "source_url": source["url"], "declaration": row.get("declaration"),
            "fingerprint": row.get("fingerprint"),
            "scope": "single-access contract, conditional on extracted object facts",
        },
    }
    for name, value in (("size", size), ("offset", offset), ("width", width)):
        data.update({f"{name}_{field}": value for field in ("lo", "hi", "const")})
    return Task.from_dict(data)


def variants(base, index):
    yield base
    mutation = ("index", "length", "permission", "combined")[index % 4]
    size = base.size_const
    edits = {
        "index": {"offset_const": size, "offset_lo": size, "offset_hi": size},
        "length": {"width_const": size + 1, "width_lo": size + 1, "width_hi": size + 1},
        "permission": {"facts": base.facts | {"permission": False}},
    }
    edits["combined"] = edits["index"] | edits["permission"] | {
        "facts": base.facts | {"permission": False, "live": False},
    }
    edits["missing"] = {"facts": {k: v for k, v in base.facts.items() if k != "live"}}
    names = [mutation]
    if index % 8 == 0:
        names += ["length", "combined", "missing"]
    for name in names:
        yield replace(base, id=f"{base.id}-{name}", **edits[name], provenance={
            **base.provenance, "parent": base.id, "abstract_mutation": name,
            "changed_fields": sorted(edits[name]),
        })


def states(task):
    """Exhaustively enumerate this corpus' fixed geometry and all missing facts."""
    geometry = (task.size_const, task.offset_const, task.width_const)
    assert all(value is not None for value in geometry)
    for facts in product(*((task.facts[k],) if k in task.facts else (False, True)
                           for k in FACTS)):
        state = State(*geometry, task.alignment, *facts)
        if concrete_context(task, state):
            yield state


def violations(state, write):
    """Order-independent second encoding; count errors even when masked by another."""
    checks = {
        "bounds": state.offset >= 0 and state.width <= state.size - state.offset,
        "alignment": divmod(state.offset, state.alignment)[1] == 0,
        "dead": state.live, "provenance": state.provenance,
        "permission": state.permission, "uninitialized": write or state.init,
    }
    return sorted(name for name, valid in checks.items() if not valid)


def check(task, guard):
    start = perf_counter()
    domain = list(states(task))
    smt_context = solve_context_sat(task, TIMEOUT_MS)
    smt = solve_context_fault(task, TIMEOUT_MS) if smt_context["status"] == "nonempty" else {}
    details = [violations(state, task.write) for state in domain]
    concrete = ("unknown" if not domain else "safe" if not any(details) else
                "unsafe" if all(details) else "unknown")
    label = "unknown"
    if concrete == "safe" and smt.get("status") == "safe":
        label = "safe"
    if concrete == "unsafe" and smt.get("status") == "unsafe":
        witness = State(**smt["state"])
        if witness in domain and smt["fault"] in violations(witness, task.write):
            label = "unsafe"
    verified_ms = (perf_counter() - start) * 1000
    start = perf_counter()
    verdicts = [all(atoms(state, task.write)[name] for name in guard) for state in domain]
    prediction = ("unknown" if not domain else "safe" if all(verdicts) else
                  "unsafe" if not any(verdicts) else "unknown")
    return {
        "task": replace(task, label=label).to_dict(), "label": label,
        "concrete": concrete, "smt_context": smt_context, "smt": smt,
        "all_violations": sorted({name for names in details for name in names}),
        "prediction": prediction, "verified_ms": verified_ms,
        "analysis_ms": (perf_counter() - start) * 1000, "states": len(domain),
    }


def synthesize(template):
    # Search the finite conjunction grammar in increasing cost. Only the
    # counterexample frontier affects the next choice; no holdout access.
    tasks = [replace(template, write=write, size_lo=0, size_hi=128, size_const=None,
                     width_lo=0, width_hi=129, width_const=None, offset_lo=-8,
                     offset_hi=136, offset_const=None, alignment=4)
             for write in (False, True)]
    examples = []
    log = []
    for length in range(len(ATOM_NAMES) + 1):
        for guard in combinations(ATOM_NAMES, length):
            if any(all(bits[name] for name in guard) != expected
                   for bits, expected in examples):
                continue
            for task in tasks:
                result = verify_guard(task, guard, TIMEOUT_MS)
                log.append({"write": task.write, **result})
                if result["status"] == "unknown":
                    raise RuntimeError("candidate verification exceeded the solver budget")
                for key in ("false_accept_witness", "false_reject_witness"):
                    if key in result:
                        state = State(**{k: v for k, v in result[key].items() if k != "fault"})
                        expected = not violations(state, task.write)
                        if expected != (key == "false_reject_witness"):
                            raise RuntimeError("SMT counterexample disagrees with concrete oracle")
                        examples.append((atoms(state, task.write), expected))
                if result["status"] != "exact":
                    break
            else:
                return guard, log
    raise RuntimeError("no equivalent rule in the conjunction grammar")


def main(scan, output):
    resource.setrlimit(resource.RLIMIT_AS, (1024**3, 1024**3))
    output.mkdir(parents=True, exist_ok=True)
    with (output / "lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        run(scan, output)


def run(scan, output):
    manifest = json.loads((scan / "sources.json").read_text())
    config = {
        "scan": str(scan), "solver": require_z3().get_version_string(),
        "timeout_ms": TIMEOUT_MS, "quotas": QUOTAS, "holdout": sorted(HOLDOUT),
        "memory_ceiling_mib": 1024,
        "implementation": {p.name: digest(p) for p in sorted(HERE.glob("*.py"))},
        "inputs": {name: digest(scan / name)
                   for name in ["sources.json", "scanner.sha256",
                                *(f"{k}.jsonl" for k in QUOTAS)]},
    }
    cfg = output / "config.json"
    if cfg.exists() and json.loads(cfg.read_text()) != config:
        raise RuntimeError("checkpoint inputs changed; use a new output directory")
    write_json(cfg, config)
    discovery = [contract(row, manifest[row["project"]])
                 for row in source_rows(scan, manifest, False)]
    guard, log = synthesize(discovery[0])
    proof = generic_theorem_smt2()
    (output / "generic.smt2").write_text(proof)
    _, replay = run_smt2(proof)
    if set(guard) != set(GENERIC_RULE) or replay.splitlines() != ["unsat", "unsat"]:
        raise RuntimeError("candidate does not have a verified generic certificate")
    write_json(output / "frozen-rule.json", {"guard": guard, "cegis": log, "proof": replay})
    held = [contract(row, manifest[row["project"]])
            for row in source_rows(scan, manifest, True)]
    known = {t.provenance["fingerprint"] for t in discovery}
    held = [t for t in held if t.provenance["fingerprint"] not in known]
    checkpoints = output / "checkpoints"
    checkpoints.mkdir(exist_ok=True)
    summary = {"rule": guard, "cegis_checks": len(log), "proof": replay, "splits": {}}
    for base in (discovery, held):
        if not base:
            continue
        matrix = Counter()
        projects = Counter()
        causes = Counter()
        cost = Counter()
        for i, original in enumerate(base):
            projects[original.project] += 1
            for task in variants(original, i):
                path = checkpoints / f"{task.id}.json"
                if path.exists():
                    result = json.loads(path.read_text())
                else:
                    result = check(task, guard)
                    write_json(path, result)
                matrix[f"{result['label']} -> {result['prediction']}"] += 1
                causes.update(result["all_violations"])
                for key in ("analysis_ms", "verified_ms", "states"):
                    cost[key] += result[key]
        summary["splits"][base[0].split] = {
            "projects": projects, "confusion": matrix, "violations": causes, "cost": cost,
            "total": sum(matrix.values()),
            "verified_labels": sum(n for pair, n in matrix.items() if not pair.startswith("unknown")),
            "false_safe": matrix["unsafe -> safe"],
            "false_unsafe": matrix["safe -> unsafe"],
            "unknown_predictions": sum(n for pair, n in matrix.items() if pair.endswith("unknown")),
            "unjustified_safe": matrix["unknown -> safe"],
        }
    write_json(output / "summary.json", summary)
    print("verification complete", flush=True)


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))

"""Replay the frozen fixed contracts against the native Tick checker from repo root."""
import itertools
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

cases = sorted(pathlib.Path("build/tss-beta4-real/evaluation/checkpoints").glob("*.json"))
if len(cases) != 239:
    if cases or "--require-frozen" in sys.argv:
        raise RuntimeError(f"Expected 239 frozen checkpoints, found {len(cases)}")
    print("SKIP: frozen 239-case corpus not included; running independent controls", flush=True)
lines = ["use project.tss", "fn main() {"]
expected = []
for path in cases:
    data = json.loads(path.read_text())
    task = data["task"]
    args = []
    for name in ("live", "provenance", "permission", "initialized"):
        args.append({True: "1", False: "2", None: "0"}[task["facts"].get(name)])
    for field in ("size", "offset", "width"):
        assert task[field+"_lo"] == task[field+"_hi"] == task[field+"_const"]
    facts = ", ".join(args)
    geo = ", ".join(str(task[k]) for k in ("size_const", "offset_const", "width_const", "alignment"))
    lines.append(f'    print(tss.guard(tss.Facts({facts}, 1), {geo}, {str(task["write"]).lower()}))')
    expected.append({"safe": "1", "unsafe": "2", "unknown": "3"}[data["label"]])
for geom, result in [
    ("18446744073709551615, 18446744073709551615, 1, 1", "2"),
    ("8, 8, 0, 4", "1"), ("8, 3, 1, 2", "2"), ("8, 0, 1, 0", "3"),
]:
    lines.append(f"    print(tss.guard(tss.Facts(1, 1, 1, 1, 1), {geom}, false))")
    expected.append(result)
# Independently enumerate every completion of four partial ownership facts
# for both ordinary read and write, keeping alignment and geometry fixed.
for direction in (False, True):
    for facts in itertools.product(range(3), repeat=4):
        domain = [(True, False) if x == 0 else (x == 1,) for x in facts]
        safe = {live and provenance and permission and (direction or initialized)
                for live, provenance, permission, initialized in itertools.product(*domain)}
        expected.append({frozenset({True}): "1", frozenset({False}): "2"}.get(frozenset(safe), "3"))
        params = ", ".join(map(str, facts))
        lines.append(f"    print(tss.guard(tss.Facts({params}, 1), 8, 4, 4, 4, {str(direction).lower()}))")
lines.append("    print(tss.guard(tss.Facts(1, 1, 1, 1, 0), 8, 4, 4, 4, false))")
expected.append("3")
with tempfile.TemporaryDirectory(dir="build") as name:
    root = pathlib.Path(name)
    for module in ("ir.tk", "tss.tk"):
        shutil.copy(pathlib.Path("bootstrap") / module, root)
    (root / "main.tk").write_text("\n".join(lines + ["}"]) + "\n")
    subprocess.run([sys.argv[1], "build", root / "main.tk", "-o", root / "probe"], check=True)
    actual = subprocess.check_output([root / "probe"], text=True).splitlines()
    assert actual == expected, [(i, a, b) for i, (a, b) in enumerate(zip(actual, expected)) if a != b]
    print(f"{len(cases)} frozen contracts and {len(expected)-len(cases)} controls matched")

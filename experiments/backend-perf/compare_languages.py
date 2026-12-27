#!/usr/bin/env python3
"""Compare the same scalar loop in Tick, C and Rust on Linux.
Run from anywhere: python3 experiments/backend-perf/compare_languages.py
Requires installed tick; cc and rustc are optional comparators.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
EXPECTED = "52993"
C_SOURCE = """#include <stdint.h>
#include <stdio.h>
int main(void) {
    uint32_t state = 1;
    for (int i = 0; i < 20000000; ++i)
        state = ((state & 65535u) * 25173u + 13849u) & 65535u;
    printf("%u\\n", (unsigned)state);
    return 0;
}
"""
RUST_SOURCE = """fn main() {
    let mut state: u32 = 1;
    for _ in 0..20_000_000 {
        state = ((state & 65535) * 25173 + 13849) & 65535;
    }
    println!("{}", state);
}
"""


def run(command):
    start = time.perf_counter_ns()
    result = subprocess.run(command, check=True, capture_output=True, text=True, timeout=120)
    return (time.perf_counter_ns() - start) / 1e6, result.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", type=int, default=9)
    args = parser.parse_args()
    if not 3 <= args.samples <= 100:
        parser.error("--samples must be between 3 and 100")
    tick = shutil.which("tick")
    if not tick:
        parser.error("Tick is not installed or not on PATH; no comparison was run")
    result = {"platform": platform.platform(), "machine": platform.machine(),
              "samples": args.samples, "workload": "20M scalar recurrence iterations",
              "note": "Build includes linking and process startup; runtime includes startup and output capture. Compilers can optimize this fixed-input workload. Not a general speed ranking.",
              "expected_stdout": EXPECTED, "results": {}, "skipped": []}
    with tempfile.TemporaryDirectory(prefix="tick-language-bench-") as directory:
        root = Path(directory)
        (root / "loop.c").write_text(C_SOURCE)
        (root / "loop.rs").write_text(RUST_SOURCE)
        configs = [
            ("Tick", tick, [tick, "build", str(HERE / "loop.tk"), "--release", "--cpu", "generic", "-o"]),
            ("C", shutil.which("cc"), ["cc", "-O3", "-std=c11", str(root / "loop.c"), "-o"]),
            ("Rust", shutil.which("rustc"), ["rustc", "-C", "opt-level=3", "-C", "overflow-checks=on", str(root / "loop.rs"), "-o"]),
        ]
        active = [cfg for cfg in configs if cfg[1]]
        result["skipped"] = [cfg[0] for cfg in configs if not cfg[1]]
        for name, compiler, command in active:
            result["results"][name] = {"version": run([compiler, "--version"])[1],
                "build_command": command, "build_ms": [], "run_ms": [], "executable_bytes": None}
        for trial in range(args.samples + 1):
            for name, _, command in (active if trial % 2 == 0 else reversed(active)):
                out = root / (name + "-" + str(trial))
                build_ms, _ = run(command + [str(out)])
                run_ms, stdout = run([str(out)])
                if stdout != EXPECTED:
                    raise SystemExit(f"{name}: output mismatch: {stdout!r}")
                if trial:
                    record = result["results"][name]
                    record["build_ms"].append(round(build_ms, 3))
                    record["run_ms"].append(round(run_ms, 3))
                    record["executable_bytes"] = out.stat().st_size
        for record in result["results"].values():
            record["median_build_ms"] = statistics.median(record["build_ms"])
            record["median_run_ms"] = statistics.median(record["run_ms"])
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()

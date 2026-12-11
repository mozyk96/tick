"""Compare two already-built Tick compilers; benchmark only when invoked."""
import argparse
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def run(args):
    start = time.perf_counter_ns()
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)
    return (time.perf_counter_ns() - start) / 1_000_000, result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("beta2", type=Path)
    parser.add_argument("beta3", type=Path)
    parser.add_argument("--samples", type=int, default=9)
    opts = parser.parse_args()
    base = Path(__file__).resolve().parent
    old, new = opts.beta2.resolve(), opts.beta3.resolve()
    generic = ["--release", "--cpu", "generic"]
    native = ["--release", "--cpu", "native"]
    common = [("beta.2 generic", old, generic), ("beta.3 generic", new, generic)]
    cases = [
        ("loop", base / "loop.tk", common),
        ("modules", base / "beta3/main.tk", common + [
            ("beta.2 native", old, native), ("beta.3 native", new, native),
            *((f"beta.3 {flag}", new, native + [flag]) for flag in
              ["--fast-div", "--sccp", "--tail-call", "--simd"]),
            ("beta.3 combined", new, native + ["--fast-div", "--sccp", "--tail-call", "--simd"]),
        ]),
    ]
    print("| Workload | Compiler/options | Build (ms) | Run (ms) | Bytes | Peak build RSS (KiB) |")
    print("|---|---|---:|---:|---:|---:|")
    with tempfile.TemporaryDirectory(prefix="tick-beta3-bench-") as tmp:
        tmp = Path(tmp)
        for case, source, variants in cases:
            samples = {label: [] for label, _, _ in variants}
            expected = None
            for i in range(opts.samples + 1):
                for label, tick, flags in (variants if i % 2 == 0 else reversed(variants)):
                    output = tmp / "program"
                    rss = tmp / "rss"
                    build, _ = run(["/usr/bin/time", "-f", "%M", "-o", rss,
                                    tick, "build", source, "-o", output, *flags])
                    runtime, result = run([output])
                    if expected is None:
                        expected = result.stdout
                    if result.stdout != expected:
                        raise RuntimeError(f"{case}, {label}: differing program output")
                    if i:
                        samples[label].append((build, runtime, output.stat().st_size, int(rss.read_text())))
                    output.unlink()
            for label, _, _ in variants:
                build, runtime, size, rss = map(statistics.median, zip(*samples[label]))
                print(f"| {case} | {label} | {build:.2f} | {runtime:.2f} | {size:,} | {rss:,} |")


if __name__ == "__main__":
    main()

"""Alternate two self-hosted Linux AMD64 compilers over identical Tick sources."""
import argparse
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
from time import perf_counter_ns


def timed(cmd, **kwargs):
    start = perf_counter_ns()
    run = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **kwargs)
    elapsed = (perf_counter_ns() - start) / 1e6
    if run.returncode:
        raise RuntimeError((cmd, run.returncode, run.stdout, run.stderr))
    return elapsed, run.stdout


def counts(obj):
    asm = subprocess.check_output(
        ["objdump", "-d", "--no-show-raw-insn", "-Mintel", obj], text=True)
    return sum("mov" in line and "[rbp" in line for line in asm.splitlines()), asm.count("\tjbe ")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--same-flags", action="store_true",
                        help="compare two beta.6 compilers with identical optimizations")
    args = parser.parse_args()
    base = Path(__file__).resolve().parent
    compiler = base.parents[1] / "bootstrap"
    common = "--release --memory-opt --tail-call --fast-div --cpu generic".split()
    extra = "--bounds-opt --copy-prop --lto --whole-program".split()
    variants = [("beta.5", args.before.resolve(), common), ("beta.6", args.after.resolve(), common + extra)]
    if args.same_flags:
        variants = [("before", args.before.resolve(), common + extra),
                    ("after", args.after.resolve(), common + extra)]
    print("| Case | Build | Compile ms | Run ms | Peak KiB | Object bytes | Frame MOV | JBE |")
    print("|---|---|---:|---:|---:|---:|---:|---:|")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        driver, obj, exe, rss = [root / n for n in ("cc-wrapper", "input.o", "probe", "rss")]
        driver.write_text('#!/bin/sh\nset -e\ncp "$1" "$TICK_CAPTURE"\nexec cc "$@"\n')
        driver.chmod(0o700)
        env = dict(os.environ, TICK_LINKER=str(driver), TICK_CAPTURE=str(obj))
        env.pop("TICK_SYSROOT", None)
        for name, src, argv in [
            ("loop", base / "loop.tk", []),
            ("modules", base / "beta3/main.tk", []),
            ("aggregate", base / "aggregate.tk", []),
            ("owned text", compiler / "memory_conformance.tk", ["owned"]),
            ("compiler", compiler / "compiler.tk", ["check", base / "beta3/main.tk"]),
        ]:
            samples = {label: [] for label, *_ in variants}
            expected = None
            trials = min(args.samples, 3) if name == "compiler" else args.samples
            for iteration in range(1 + trials):
                for label, tick, flags in (variants if iteration % 2 == 0 else reversed(variants)):
                    build, _ = timed(["/usr/bin/time", "-f", "%M", "-o", rss, tick,
                                      "build", src, *flags, "-o", exe], env=env)
                    run, stdout = timed([exe, *argv])
                    if expected is None:
                        expected = stdout
                    if stdout != expected:
                        raise RuntimeError((name, label, expected, stdout))
                    if iteration:
                        samples[label].append((build, run, int(rss.read_text()), obj.stat().st_size))
                    if iteration == trials:
                        samples[label][-1] += counts(obj)
                    obj.unlink()
                    exe.unlink()
            for label, rows in samples.items():
                build, run, peak, size = map(statistics.median, zip(*(r[:4] for r in rows)))
                mov, jbe = rows[-1][4:]
                print(f"| {name} | {label} | {build:.2f} | {run:.2f} | {peak:,} | {size:,} | {mov:,} | {jbe:,} |", flush=True)


if __name__ == "__main__":
    main()

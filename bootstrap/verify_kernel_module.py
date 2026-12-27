#!/usr/bin/env python3
"""Build and inspect the external Tick Kbuild probe; never load a module."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent


def output(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT,
                                   env={**os.environ, "LC_ALL": "C"})


def validate_linked_module(module: Path, release: str):
    header = output("readelf", "-h", str(module))
    if (not re.search(r"Type:\s+REL\b", header)
            or not re.search(r"Class:\s+ELF64\b", header)
            or "little endian" not in header
            or "Advanced Micro Devices X86-64" not in header):
        raise ValueError("expected an AMD64 relocatable kernel module")
    modinfo = output("readelf", "-p", ".modinfo", str(module))
    records = [match.group(1) for match in re.finditer(
        r"^\s*\[\s*[0-9a-fA-F]+\]\s+([^\r\n]+)$", modinfo, re.MULTILINE)]
    if not any(re.fullmatch(r"vermagic=" + re.escape(release) + r"(?:\s+.*)?", record)
               for record in records):
        raise ValueError("module vermagic does not match the configured kernel")
    if "license=GPL" not in records:
        raise ValueError("missing expected module license metadata")
    symbols = {line.split()[-1] for line in output("nm", "--defined-only", str(module)).splitlines()
               if len(line.split()) >= 3 and line.split()[-2] in ("T", "t")}
    required = {"tick_packet_init", "tick_checksum", "init_module", "cleanup_module"}
    if not required <= symbols:
        raise ValueError("missing linked module symbols: " + ", ".join(sorted(required - symbols)))


def digest(path: Path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--kdir", type=Path,
                        default=Path(os.environ.get("KDIR", f"/lib/modules/{os.uname().release}/build")))
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    kdir = args.kdir.resolve()
    if not compiler.is_file() or not os.access(compiler, os.X_OK):
        parser.error("compiler must be an executable Tick binary")
    if not all((kdir / name).is_file() for name in ("Makefile", "include/config/auto.conf", "Module.symvers")):
        parser.error("KDIR must point to a matching configured Linux kernel build tree with Module.symvers")
    try:
        release = output("make", "-s", "-C", str(kdir), "kernelrelease").strip()
    except (subprocess.CalledProcessError, OSError) as exc:
        print(f"FAIL: could not determine kernel release: {exc}", file=sys.stderr)
        return 1
    if not release or any(char.isspace() for char in release):
        print("FAIL: unexpected kernelrelease output", file=sys.stderr)
        return 1

    (ROOT / "build").mkdir(exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="kernel-module.", dir=ROOT / "build"))
    source = work / "examples" / "kernel-module"
    source.mkdir(parents=True)
    for item in ("Makefile", "bridge.c"):
        shutil.copy2(ROOT / "examples/kernel-module" / item, source / item)
    shutil.copy2(ROOT / "examples/freestanding.tk", source.parent / "freestanding.tk")
    log = work / "kbuild.log"
    print(f"Kbuild evidence directory: {work}", flush=True)
    try:
        with log.open("w") as out:
            result = subprocess.run(
                ["make", "-C", str(kdir), f"M={source}", f"TICK={compiler}",
                 f"TICK_ROOT={ROOT}", "W=1", "KBUILD_MODPOST_WARN=", "KBUILD_MODPOST_NOFINAL=",
                 "modules"], stdout=out, stderr=subprocess.STDOUT, check=False,
                env={**os.environ, "LC_ALL": "C"})
        diagnostics = log.read_text(errors="replace")
        if result.returncode:
            raise ValueError(f"Kbuild failed ({result.returncode}); inspect {log}")
        if re.search(r"\bwarning:", diagnostics, re.IGNORECASE):
            raise ValueError(f"Kbuild emitted a warning; inspect {log}")
        core = source / "tick_core.o"
        module = source / "tick_probe.ko"
        if not core.is_file() or not module.is_file():
            raise ValueError("Kbuild did not produce the expected Tick object and kernel module")
        subprocess.run([sys.executable, str(ROOT / "bootstrap/verify_kernel_object.py"), str(core)],
                       check=True)
        validate_linked_module(module, release)
        evidence = work / "build-evidence.txt"
        evidence.write_text(
            f"kernelrelease={release}\ncompiler_sha256={digest(compiler)}\n"
            f"tick_core_sha256={digest(core)}\nmodule_sha256={digest(module)}\n"
            "kbuild=passed\nruntime=NOT_TESTED\n")
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"Kbuild module build/metadata passed: {module}")
    print("Kernel runtime NOT TESTED. Review diagnostics and only load in a disposable VM.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Report missing inputs to the strict Linux-hosted release gate.

Passing preflight does not establish a working GPU, Wine, or native Windows
runtime. Those checks must still pass during release verification.
"""
import argparse
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent



def pinned_checkout(path: Path, revision: str) -> bool:
    """Require a clean checkout of the actual pinned corpus, not just file counts."""
    if not path.is_dir():
        return False
    try:
        def git(*args):
            return subprocess.check_output(
                ["git", "-C", str(path), *args], stderr=subprocess.DEVNULL, text=True,
                env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"}).strip()
        return (Path(git("rev-parse", "--show-toplevel")).resolve() == path.resolve()
                and git("rev-parse", "HEAD") == revision
                and not git("status", "--porcelain", "--untracked-files=all"))
    except (subprocess.CalledProcessError, OSError):
        return False


def missing_inputs(corpora: Path) -> list[str]:
    missing = []
    if sys.version_info < (3, 11):
        missing.append("Python 3.11 or newer")
    commands = (
        ("C compiler", "CC", "cc"),
        ("cross GNU Win64 driver", "WIN_CC", "x86_64-w64-mingw32-gcc"),
        ("cross Win64 C++ driver", "CXX_WIN64", "x86_64-w64-mingw32-g++"),
        ("Windows compatibility runner", "WINE", "wine"),
        ("TLS service example", "STUNNEL", "stunnel"),
    )
    for label, variable, default in commands:
        executable = os.environ.get(variable, default)
        if not shutil.which(executable):
            missing.append(f"{label}: {variable}={executable}")
    for command in ("make", "git", "zstd", "ar", "readelf", "objdump", "nm", "openssl", "curl", "z3", "qemu-system-x86_64", "xorriso", "limine", "timeout"):
        if not shutil.which(command):
            missing.append(f"required executable: {command}")
    limine_dir = Path(os.environ.get("TICK_LIMINE_DIR", "/usr/share/limine"))
    for asset in ("limine-bios.sys", "limine-bios-cd.bin"):
        if not (limine_dir / asset).is_file():
            missing.append(f"Limine boot asset: {limine_dir / asset}")
    for module in ("z3", "markdown_it"):
        if importlib.util.find_spec(module) is None:
            missing.append(f"Python module: {module}")
    if not os.environ.get("WIN_TICK_LINKER"):
        missing.append("WIN_TICK_LINKER: path to Windows-hosted GNU-compatible linker")
    windows_curl = os.environ.get("WIN_CURL")
    if not windows_curl or not Path(windows_curl).is_file():
        missing.append("WIN_CURL: local Windows curl executable")
    for name, revision in (
        ("JSONTestSuite", "1ef36fa01286573e846ac449e8683f8833c5b26a"),
        ("toml-test", "96fd088448ec0f4d9f061c730ed7854399c46faf"),
    ):
        if not pinned_checkout(corpora / name, revision):
            missing.append(f"{name}: expected clean Git checkout at {revision}")
    json_cases = list((corpora / "JSONTestSuite" / "test_parsing").glob("*.json"))
    if len(json_cases) != 318:
        missing.append(f"pinned JSONTestSuite: expected 318 files, found {len(json_cases)}")
    toml_manifest = corpora / "toml-test" / "tests" / "files-toml-1.0.0"
    if not toml_manifest.is_file():
        missing.append("pinned toml-test: missing tests/files-toml-1.0.0")
    else:
        entries = [name for name in toml_manifest.read_text().splitlines() if name.endswith(".toml")]
        if len(entries) != 717 or any(not (toml_manifest.parent / name).is_file() for name in entries):
            missing.append("pinned toml-test: incomplete 717-case corpus")
    checkpoints = ROOT / "build/tss-beta4-real/evaluation/checkpoints"
    count = len(list(checkpoints.glob("*.json")))
    if count != 239:
        missing.append(f"original frozen TSS checkpoints: expected 239, found {count}")
    if not os.environ.get("WAYLAND_DISPLAY") and not os.environ.get("WAYLAND_SOCKET"):
        missing.append("live Wayland session for required Vulkan window test")
    kdir = Path(os.environ.get("KDIR", f"/lib/modules/{os.uname().release}/build"))
    if not all((kdir / name).is_file() for name in ("Makefile", "include/config/auto.conf", "Module.symvers")):
        missing.append(f"configured x86-64 Kbuild tree with Module.symvers: KDIR={kdir}")
    return missing


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpora", type=Path)
    args = parser.parse_args()
    missing = missing_inputs(args.corpora)
    if missing:
        print("Release prerequisites are missing:", file=sys.stderr)
        for item in missing:
            print(f"  - {item}", file=sys.stderr)
        print("No release verification was performed. Local gates may still run independently.", file=sys.stderr)
        return 1
    print("Release input preflight passed; run all strict runtime gates before publication.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

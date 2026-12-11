"""Fetch pinned, real low-level C/Rust sources for fragment mining.

This never compiles or executes the fetched code.  It only downloads and
unpacks source trees, records content hashes, and writes a manifest so a
later run can prove exactly which revisions were mined.

Examples:
    python3 -B fetch_sources.py --only linux musl sel4
    python3 -B fetch_sources.py --list
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent  # repository root
WORK = ROOT / "build" / "tss-research"
DOWNLOADS = WORK / "downloads"
SOURCES = WORK / "sources"
MANIFEST = WORK / "sources.json"

# Pinned revisions.  `url` must be a stable archive URL.  `subdirs` is
# documentation only: the extractor scans the whole tree but skips generated
# and vendored directories.
PROJECTS = {
    "linux": {
        "url": "https://codeload.github.com/torvalds/linux/tar.gz/refs/tags/v6.12",
        "revision": "v6.12",
        "lang": "C",
        "role": "kernel, drivers, filesystems, network stack",
    },
    "musl": {
        "url": "https://musl.libc.org/releases/musl-1.2.5.tar.gz",
        "revision": "1.2.5",
        "lang": "C",
        "role": "C standard library",
    },
    "sel4": {
        "url": "https://codeload.github.com/seL4/seL4/tar.gz/refs/tags/15.0.0",
        "revision": "15.0.0",
        "lang": "C",
        "role": "microkernel",
    },
    "tock": {
        "url": "https://codeload.github.com/tock/tock/tar.gz/refs/tags/release-2.2",
        "revision": "release-2.2",
        "lang": "C/Rust",
        "role": "embedded operating system",
    },
    "zephyr": {
        "url": "https://codeload.github.com/zephyrproject-rtos/zephyr/tar.gz/refs/tags/v4.0.0",
        "revision": "v4.0.0",
        "lang": "C",
        "role": "RTOS kernel, drivers, subsystems",
    },
    "freebsd": {
        "url": "https://codeload.github.com/freebsd/freebsd-src/tar.gz/refs/heads/releng/14.2",
        "revision": "releng/14.2",
        "lang": "C",
        "role": "BSD kernel and libc",
    },
    "openbsd": {
        "url": "https://codeload.github.com/openbsd/src/tar.gz/refs/heads/master",
        "revision": "master",
        "lang": "C",
        "role": "BSD kernel and userland",
    },
    "coreboot": {
        "url": "https://codeload.github.com/coreboot/coreboot/tar.gz/refs/tags/24.12",
        "revision": "24.12",
        "lang": "C",
        "role": "firmware/boot",
    },
    "uboot": {
        "url": "https://codeload.github.com/u-boot/u-boot/tar.gz/refs/tags/v2025.01",
        "revision": "v2025.01",
        "lang": "C",
        "role": "bootloader",
    },
    "busybox": {
        "url": "https://codeload.github.com/mirror/busybox/tar.gz/refs/tags/1_36_1",
        "revision": "1_36_1",
        "lang": "C",
        "role": "userland utilities",
    },
    "openssl": {
        "url": "https://codeload.github.com/openssl/openssl/tar.gz/refs/tags/openssl-3.4.0",
        "revision": "openssl-3.4.0",
        "lang": "C",
        "role": "cryptographic library",
    },
    "lwip": {
        "url": "https://codeload.github.com/lwip-tcpip/lwip/tar.gz/refs/tags/STABLE-2_2_0_RELEASE",
        "revision": "STABLE-2_2_0_RELEASE",
        "lang": "C",
        "role": "embedded TCP/IP stack",
    },
    "zlib": {
        "url": "https://codeload.github.com/madler/zlib/tar.gz/refs/tags/v1.3.1",
        "revision": "v1.3.1",
        "lang": "C",
        "role": "compression library",
    },
    "libpng": {
        "url": "https://codeload.github.com/pnggroup/libpng/tar.gz/refs/tags/v1.6.44",
        "revision": "v1.6.44",
        "lang": "C",
        "role": "image codec",
    },
    "nuttx": {
        "url": "https://codeload.github.com/apache/nuttx/tar.gz/refs/tags/nuttx-12.7.0",
        "revision": "nuttx-12.7.0",
        "lang": "C",
        "role": "RTOS",
    },
    "rtthread": {
        "url": "https://codeload.github.com/RT-Thread/rt-thread/tar.gz/refs/tags/v5.1.0",
        "revision": "v5.1.0",
        "lang": "C",
        "role": "RTOS",
    },
}

# Directories that are generated, vendored, or irrelevant to hand-written
# low-level access patterns.
SKIP_PARTS = {
    ".git", "Documentation", "doc", "docs", "tests", "test", "testing",
    "samples", "sample", "tools", "scripts", "third_party", "external",
    "vendor", "vendor_", "contrib", "bindings", "cargo", "target",
}


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def download(name: str, spec: dict) -> Path:
    DOWNLOADS.mkdir(parents=True, exist_ok=True)
    target = DOWNLOADS / f"{name}-{spec['revision'].replace('/', '_')}.tar.gz"
    if target.exists() and target.stat().st_size > 0:
        print(f"[{name}] cached {target.name} ({target.stat().st_size} bytes)", flush=True)
        return target
    tmp = target.with_suffix(".part")
    for attempt in range(1, 6):
        print(f"[{name}] download attempt {attempt}: {spec['url']}", flush=True)
        cmd = [
            "curl", "-L", "--fail", "--retry", "3", "--retry-delay", "2",
            "-C", "-", "-o", str(tmp), spec["url"],
        ]
        result = subprocess.run(cmd)
        if result.returncode == 0 and tmp.exists() and tmp.stat().st_size > 0:
            tmp.replace(target)
            return target
        time.sleep(2 * attempt)
    raise SystemExit(f"download failed: {spec['url']}")


def extract(name: str, archive: Path) -> Path:
    SOURCES.mkdir(parents=True, exist_ok=True)
    dest = SOURCES / name
    if (dest / ".tss-extracted").exists():
        print(f"[{name}] already extracted at {dest}", flush=True)
        return dest
    if dest.exists():
        shutil.rmtree(dest)
    staging = SOURCES / f".{name}.staging"
    if staging.exists():
        shutil.rmtree(staging)
    staging.mkdir(parents=True)
    print(f"[{name}] extracting", flush=True)
    subprocess.run(["tar", "-xzf", str(archive), "-C", str(staging)], check=True)
    entries = [p for p in staging.iterdir()]
    if len(entries) != 1 or not entries[0].is_dir():
        raise SystemExit(f"unexpected archive layout for {name}")
    entries[0].replace(dest)
    staging.rmdir()
    (dest / ".tss-extracted").write_text("fetched by fetch_sources.py\n", encoding="utf-8")
    return dest


def count_source(dest: Path) -> dict:
    files = 0
    lines = 0
    c_files = 0
    for path in dest.rglob("*"):
        if not path.is_file():
            continue
        if any(part in SKIP_PARTS for part in path.parts):
            continue
        suffix = path.suffix.lower()
        if suffix not in (".c", ".h", ".cc", ".cpp", ".rs"):
            continue
        if suffix in (".c", ".h", ".cc", ".cpp"):
            c_files += 1
        files += 1
        try:
            with path.open("rb") as handle:
                lines += sum(1 for _ in handle)
        except OSError:
            pass
    return {"source_files": files, "c_family_files": c_files, "lines": lines}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", nargs="*", choices=sorted(PROJECTS), default=None)
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--keep-archives", action="store_true")
    args = parser.parse_args()
    if args.list:
        for name, spec in PROJECTS.items():
            print(f"{name:10} {spec['revision']:24} {spec['lang']:6} {spec['role']}")
        return
    selected = args.only or list(PROJECTS)
    old = {}
    if MANIFEST.exists():
        old = json.loads(MANIFEST.read_text(encoding="utf-8"))
    manifest = old
    for name in selected:
        spec = PROJECTS[name]
        archive = download(name, spec)
        digest = sha256(archive)
        dest = extract(name, archive)
        stats = count_source(dest)
        manifest[name] = {
            "url": spec["url"],
            "revision": spec["revision"],
            "language": spec["lang"],
            "role": spec["role"],
            "archive_bytes": archive.stat().st_size,
            "archive_sha256": digest,
            "path": str(dest.relative_to(ROOT)),
            **stats,
        }
        MANIFEST.write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(f"[{name}] {stats} sha256={digest[:16]}", flush=True)
        if not args.keep_archives:
            archive.unlink(missing_ok=True)
    print(f"manifest: {MANIFEST} ({len(manifest)} projects)", flush=True)


if __name__ == "__main__":
    main()

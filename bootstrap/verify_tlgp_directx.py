#!/usr/bin/env python3
"""Compile the Win64 DirectX adapter and run DX11 and DX12 conformance."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--require-hardware", action="store_true")
parser.add_argument("--window", action="store_true")
parser.add_argument("--require-runtime", action="store_true")
parser.add_argument("--require-native-windows", action="store_true")
args = parser.parse_args()
strict = args.require_runtime or args.require_hardware or args.window or args.require_native_windows
if args.require_native_windows and os.name != "nt":
    raise SystemExit("FAIL: native Windows verification requires a Windows host")
env = {**os.environ, "TICK_STDLIB": str(root / "stdlib")}
tick = Path(env.get("TICK", root / "bin" / ("tick.exe" if os.name == "nt" else "tick"))).resolve()
cxx = env.get("CXX_WIN64", "x86_64-w64-mingw32-g++")
runner = env.get("TICK_TEST_WIN64_RUNNER")
if not shutil.which(cxx):
    if strict:
        raise SystemExit("FAIL: MinGW-w64 C++ compiler not available")
    print("SKIP: MinGW-w64 C++ compiler not available")
    raise SystemExit(77)
if not tick.is_file():
    raise SystemExit("Set TICK to a current compiler executable")
with tempfile.TemporaryDirectory(prefix="tick-directx-") as temp:
    adapter = root / "native/tlgp/windows_dx.o"
    subprocess.run([cxx, "-std=c++17", "-O2", "-Wall", "-Wextra",
                    "-fno-exceptions", "-fno-rtti", "-c",
                    str(root / "native/tlgp/windows_dx.cpp"), "-o", str(adapter)],
                   check=True, timeout=120)
    exe = Path(temp) / "directx-test.exe"
    subprocess.run([str(tick), "build", str(root / "examples/directx-test"),
                    "--target", "x86_64-pc-windows-gnu", "--release", "-o", str(exe)],
                   env=env, cwd=root, check=True, timeout=120)
    if os.name != "nt" and not runner:
        if strict:
            raise SystemExit("FAIL: no Windows runtime; set TICK_TEST_WIN64_RUNNER")
        print("SKIP: adapter and PE linked, no Windows runtime")
        raise SystemExit(77)
    else:
        for api in ("dx11", "dx12"):
            cmd = ([runner] if runner else []) + [str(exe), api,
                   "hardware" if args.require_hardware else "software",
                   "window" if args.window else "headless"]
            subprocess.run(cmd, check=True, timeout=60)
            print(api, "conformance passed")

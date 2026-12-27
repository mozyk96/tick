#!/usr/bin/env python3
"""Manifest target lists, override, portable API and graphics backend validation."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parent.parent
tick = Path(os.environ.get("TICK", root / "bin/tick")).resolve()
env = {**os.environ, "TICK_STDLIB": str(root / "stdlib")}

def call(*args, expected=0, **kwargs):
    p = subprocess.run([str(tick), *map(str, args)], env=env, capture_output=True, text=True, timeout=60, **kwargs)
    assert (p.returncode == 0) == (expected == 0), (args, p.stdout, p.stderr)
    return p.stdout + p.stderr

with tempfile.TemporaryDirectory() as temp:
    d = Path(temp)
    shutil.copytree(root / "examples/multi-target",d / "portable",ignore=shutil.ignore_patterns("build"))
    project = d / "portable"
    manifest = project / "project.tkc"
    original = manifest.read_text()
    assert call("check",project).count("checked ") == 2
    assert call("check",project,"--target","x86_64-pc-windows-gnu").count("checked ") == 1
    call("build",project,"--linux","-o",d/"native")
    assert (d/"native").read_bytes()[:4] == b"\x7fELF"
    call("emit-object",project/"src/main.tk",d/"win.o","--target","x86_64-pc-windows-gnu")
    assert (d/"win.o").read_bytes()[:2] == b"\x64\x86"
    if shutil.which("x86_64-w64-mingw32-gcc"):
        call("build",project)
        products = list((project/"build").glob("tick-build-*/program*"))
        assert any(p.read_bytes()[:2] == b"MZ" for p in products)
    else:
        manifest.write_text(original.replace("x86_64-pc-windows-gnu","x86_64-unknown-linux-gnu"))
        call("build",project)
        assert len(list((project/"build").glob("tick-build-*/program"))) == 2
        print("Win64 PE linking skipped: MinGW unavailable; Win64 COFF and dual Linux manifest builds passed")
    manifest.write_text(original.replace("x86_64-pc-windows-gnu","x86_64-linux-gnu"))
    assert "duplicate build target" in call("build",project,expected=1)
    manifest.write_text(original.replace("x86_64-pc-windows-gnu","unknown-target"))
    assert "unsupported native target" in call("build",project,expected=1)
    manifest.write_text(original.replace("targets:",'graphics-backend: "dx12", targets:'))
    assert "requires Windows" in call("build",project,"--linux",expected=1)
    manifest.write_text(original.replace("targets:",'graphics-backend: "vulkan", targets:'))
    assert "checked " in call("check",project,"--target","x86_64-linux-gnu")
    shutil.copytree(root / "examples/glide-project",d / "graphics",ignore=shutil.ignore_patterns("build"))
    call("build",d/"graphics","-o",d/"glide")
    assert (d/"glide").read_bytes()[:4] == b"\x7fELF"
    print("Multi-target manifest, OS override, portable API, incompatible backend and automatic native Glide linking passed")

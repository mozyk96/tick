#!/usr/bin/env python3
"""Compile actual SPIR-V and exercise the Vulkan renderer if an ICD is installed."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile
root = Path(__file__).resolve().parent.parent
os.chdir(root)
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--require-hardware", action="store_true",
                    help="fail if Vulkan cannot render on a hardware device")
parser.add_argument("--window", action="store_true",
                    help="exercise a real Wayland swapchain; requires a desktop session")
options = parser.parse_args()
with tempfile.TemporaryDirectory(prefix="tick-vulkan-") as tmp:
    d = Path(tmp)
    probe = d / "probe"
    subprocess.run([os.environ.get("CC","cc"),"-std=gnu11","-Wall","-Wextra","-Werror","-O2",
        "native/tlgp/vulkan_shader_test.c","-Wl,-l:libvulkan.so.1","-ldl","-o",str(probe)],check=True)
    status = subprocess.run([str(probe)],check=False).returncode
    assert status in (0,77),status
    exe = d / "vulkan"
    subprocess.run(["sh","bootstrap/build_tlgp_wayland.sh","bootstrap/stdlib_tlgp_vulkan_conformance.tk",str(exe)],check=True)
    result = subprocess.run([str(exe), "window" if options.window else "headless",
                             "hardware" if options.require_hardware else "software"],capture_output=True,text=True,timeout=60)
    print(result.stdout,end="")
    print(result.stderr,end="")
    if status == 77:
        assert result.returncode == 2, result
        if options.require_hardware or options.window:
            raise SystemExit("FAIL: requested Vulkan runtime verification unavailable")
        print("SKIP Vulkan pixel rendering: no compatible ICD; explicit Vulkan correctly rejected without fallback")
    else:
        assert result.returncode == 0,result
        print("Vulkan GPU pixel, gradient, custom effect and Unicode readback passed")

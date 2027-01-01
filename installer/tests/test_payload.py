#!/usr/bin/env python3
"""Install the real SDK into an isolated home, use it, then uninstall it."""
import os
import pathlib
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parents[2]
compiler = pathlib.Path(os.environ.get("TICK", root / "build/tick")).resolve()
assert compiler.is_file(), f"Build the candidate compiler first: {compiler}"
with tempfile.TemporaryDirectory(prefix="tick-sdk-install-") as tmp:
    work = pathlib.Path(tmp)
    home = work / "home"
    home.mkdir()
    prefix = work / "Tick SDK"
    payload = work / "payload"
    env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": str(home / ".config"),
           "XDG_DATA_HOME": str(home / ".local/share"), "SHELL": "/bin/bash"}
    env.pop("TICK", None)
    env.pop("TICK_STDLIB", None)
    def run(*args):
        return subprocess.run(args, cwd=work, env=env, check=True, text=True, timeout=180)
    run(sys.executable, root / "packaging/make_payload.py", "--output", payload, "--compiler", compiler)
    run(root / "build/tick-setup", "install", "--source", payload, "--prefix", prefix, "--path")
    launch = home / ".local/bin"
    sdk = prefix / "current"
    assert (sdk / "bin/tick").read_bytes() == compiler.read_bytes(), "Installed compiler differs from candidate"
    run(launch / "tick", "--version")
    run(launch / "tick", "build", root / "bootstrap/stdlib_phys_rigid3_conformance.tk", "--release", "-o", work / "rigid3")
    run(work / "rigid3")
    run(launch / "tick", "build", root / "bootstrap/stdlib_math_formula_conformance.tk", "--release", "-o", work / "formula")
    run(work / "formula")
    run(launch / "glide", "check", sdk / "examples/window.gld")
    run(launch / "glide", "--version")
    run(launch / "glide", "check", sdk / "examples/glide2.gld", "--bind", "count", "0")
    run(launch / "glide", "demo", work / "dock.ppm")
    assert (work / "dock.ppm").read_bytes().startswith(b"P6")
    run(launch / "glide", "build", work / "glide-app")
    app = work / "app.tk"
    app.write_text('''use std.glide.app as glide
fn action(id: usize,name: text,data: ref mut glide.Binding[],requests: ref mut glide.WindowRequest[]): bool {
    return glide.set_title(requests,id,name) and glide.maximize(requests,id) and glide.minimize(requests,id) and glide.close(requests,id)
}
fn main() {
    let mut windows: glide.Window[] = array_new()
    let mut data: glide.Binding[] = array_new()
    if not windows.push(glide.window("Installed SDK")) { return 1 }
    return glide.run_session(windows,data,action)
}
''')
    run(launch / "tick", "build", app, "--release", "-o", work / "installed-app")
    assert (work / "installed-app").read_bytes().startswith(b"\x7fELF")
    assert not (sdk / "build").exists()
    run(launch / "tick-setup", "verify", "--prefix", prefix)
    run(root / "build/tick-setup", "uninstall", "--prefix", prefix, "--path")
    assert not prefix.exists()
    assert not (launch / "tick").exists()
    assert not (launch / "glide").exists()
    assert not (launch / "tick-setup").exists()
print("Full SDK install, native builds, Glide, verification and uninstall passed")

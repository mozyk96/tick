#!/usr/bin/env python3
"""Exercise the automatic Glide lifecycle on a Wayland protocol fixture."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
TICK = Path(os.environ.get("TICK", ROOT / "build/tick")).resolve()
env = {**os.environ, "TICK_STDLIB": str(ROOT / "stdlib"), "LIBGL_ALWAYS_SOFTWARE": "1", "TLGP_FIXTURE_CLOSE_FRAME": "8"}

with tempfile.TemporaryDirectory(prefix="tick-glide-app-") as tmp:
    work = Path(tmp)
    server = work / "fixture"
    subprocess.run(["cc", "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror",
                    str(ROOT / "native/tlgp/wayland_test_server.c"),
                    "-Wl,-l:libwayland-server.so.0", "-o", str(server)], check=True)
    (work / "src").mkdir()
    (work / "project.tkc").write_text('{project: {name: "glide-app", entry: "src/main.tk"}}')
    (work / "interface.gld").write_text('Column { Button { text: $caption; on-click: "clicked" } }')
    (work / "src/main.tk").write_text('''use std.glide.app as glide
fn action(name: text, bindings: ref mut glide.Binding[]): bool {
    print(name)
    print(glide.get(bindings,"caption") else "missing")
    return glide.set(bindings,"caption","Updated")
}
fn main() {
    let mut bindings: glide.Binding[] = array_new()
    if not glide.set(bindings,"caption","Action") { return 1 }
    let status = glide.run_stateful("Side test", "interface.gld", bindings, action, width: 96, height: 64, backend: "opengl", hardware: false)
    print(glide.get(bindings,"caption") else "missing")
    return status
}
''')
    exe = work / "app"
    subprocess.run([str(TICK), "build", "--release", "-o", str(exe)], cwd=work, env=env, check=True)
    a, b = socket.socketpair()
    fixture = subprocess.Popen([str(server), str(a.fileno())], env=env, pass_fds=[a.fileno()], stderr=subprocess.PIPE)
    a.close()
    try:
        result = subprocess.run([str(exe)], cwd=work, env={**env, "WAYLAND_SOCKET": str(b.fileno())},
                                pass_fds=[b.fileno()], capture_output=True, text=True, timeout=30)
    finally:
        b.close()
        fixture.terminate()
        _, trace = fixture.communicate(timeout=5)
    assert result.returncode == 0, (result, trace)
    assert result.stdout.splitlines() == ["clicked", "Action", "Updated"], (result, trace)
    for marker in (b"metadata Side test", b"configure", b"ack", b"frame 1", b"frame 2"):
        assert marker in trace, trace
    assert b"ERROR" not in trace, trace
    print("Glide: automatic link, title, frames, custom action, mutable state and close verified")

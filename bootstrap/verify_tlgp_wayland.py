#!/usr/bin/env python3
"""Real EGL shader/readback tests and Wayland protocol integration over socketpair."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
os.chdir(ROOT)

def run(args, **kw):
    subprocess.run([str(x) for x in args], check=True, timeout=60, **kw)

def compile_tick(source, output):
    run(["sh", "bootstrap/build_tlgp_wayland.sh", source, output])

def fixture_run(server, executable, args, width, height, keyboard=False, tab=False, scroll=False, clipboard=False):
    a, b = socket.socketpair()
    env = {**os.environ, "TLGP_FIXTURE_WIDTH": str(width), "TLGP_FIXTURE_HEIGHT": str(height)}
    if "override" in args: env["TLGP_FIXTURE_DECORATION"] = "2"
    if keyboard: env["TLGP_FIXTURE_KEYBOARD"] = "1"
    if tab: env["TLGP_FIXTURE_TAB"] = "1"
    if scroll: env["TLGP_FIXTURE_SCROLL"] = "1"
    if clipboard: env.update(TLGP_FIXTURE_CLIPBOARD="1", TLGP_FIXTURE_CLOSE_FRAME="5")
    process = subprocess.Popen([server, str(a.fileno())], env=env, pass_fds=[a.fileno()], stderr=subprocess.PIPE)
    a.close()
    try:
        result = subprocess.run([str(executable), *map(str,args)], env={**os.environ, "WAYLAND_SOCKET": str(b.fileno()),
                                     "LIBGL_ALWAYS_SOFTWARE": "1"}, pass_fds=[b.fileno()], check=True, timeout=60, capture_output=True, text=True)
        print(result.stdout,end="")
        if tab: assert result.stdout.splitlines().count("name-changed") == 2, result.stdout
        if scroll: assert "second-row" in result.stdout.splitlines(), result.stdout
    finally:
        b.close()
        process.terminate()
        _, trace = process.communicate(timeout=5)
        print(trace.decode(), end="")
    for expected in (b"configure", b"ack", b"frame 1", b"frame 2", b"decoration mode 1" if "chrome" in args or "override" in args else b"decoration mode 2"):
        assert expected in trace, trace
    assert b"ERROR" not in trace, trace
    if clipboard: assert b"clipboard sent" in trace, trace
    if "chrome" in args:
        for marker in (b"maximized 1", b"maximized 0", b"minimize"):
            assert marker in trace, trace

with tempfile.TemporaryDirectory(prefix="tick-tlgp-") as tmp:
    work = Path(tmp)
    for name in ("tlgp_gpu", "glide2", "glide_gpu", "glide_controls", "glide_kit", "glide_editor_gpu", "tlgp_mesh"):
        executable = work / name
        compile_tick(f"bootstrap/stdlib_{name}_conformance.tk", executable)
        run([executable], env={**os.environ, "LIBGL_ALWAYS_SOFTWARE": "1"})
    clip = work / "mesh-clip"
    run([os.environ.get("CC","cc"),"-std=c11","-Wall","-Wextra","-Werror",
         "-O2","native/tlgp/mesh_clip_test.c","-lm","-o",clip])
    run([clip])
    server = work / "fixture"
    run([os.environ.get("CC", "cc"), "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror",
         "native/tlgp/wayland_test_server.c", "-Wl,-l:libwayland-server.so.0", "-o", server])
    window = work / "window"
    compile_tick("bootstrap/stdlib_tlgp_wayland_conformance.tk", window)
    fixture_run(server, window, [], 96, 64)
    fixture_run(server, window, ["chrome"], 96, 64)
    fixture_run(server, window, ["override"], 96, 64)
    fixture_run(server, window, ["text"], 96, 64, keyboard=True)
    fixture_run(server, window, ["clipboard"], 96, 64, keyboard=True, clipboard=True)
    demo = work / "demo"
    compile_tick("examples/glide_wayland.tk", demo)
    fixture_run(server, demo, ["examples/window.gld", "examples/aurora.glsl", "--software"], 800, 520)
    fixture_run(server, demo, ["examples/glide2.gld", "", "--software", "aurora", "0", "count", "0"], 800, 520)
    dock = work / "dock"
    compile_tick("examples/glide2.tk", dock)
    fixture_run(server, dock, [], 480, 462)
    field = work / "input.gld"
    field.write_text('Column { Input { bind: "name"; on-change: "name-changed" } }')
    fixture_run(server, demo, [field, "", "--software", "aurora", "0", "name", ""], 800, 520, keyboard=True, tab=True)
    scroll = work / "scroll.gld"
    scroll.write_text('ScrollList { bind: "offset"; row-height: 40; Button { text: "First"; on-click: "first-row" } Button { text: "Second"; on-click: "second-row" } Button { text: "Third"; on-click: "third-row" } }')
    fixture_run(server,demo,[scroll,"","--software","aurora","0","offset","0"],800,80,scroll=True)
print("TLGP GPU, meshes, shaders, Unicode text, Glide editor/scroll, Wayland protocol and native demo: passed")

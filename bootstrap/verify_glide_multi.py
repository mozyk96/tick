#!/usr/bin/env python3
"""Exercise multiple real Wayland client windows in one Tick process."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
TICK = Path(os.environ.get("TICK", ROOT / "build/tick")).resolve()

with tempfile.TemporaryDirectory(prefix="tick-glide-multi-") as tmp:
    work = Path(tmp)
    runtime = work / "runtime"
    runtime.mkdir(mode=0o700)
    env = {**os.environ, "TICK_STDLIB": str(ROOT / "stdlib"),
           "LIBGL_ALWAYS_SOFTWARE": "1", "TLGP_FIXTURE_CLOSE_FRAME": "5",
           "TLGP_FIXTURE_STAGGER": "1", "XDG_RUNTIME_DIR": str(runtime)}
    env.pop("WAYLAND_SOCKET", None)
    fixture = work / "fixture"
    subprocess.run(["cc", "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror",
                    str(ROOT / "native/tlgp/wayland_test_server.c"),
                    "-Wl,-l:libwayland-server.so.0", "-o", str(fixture)], check=True)
    (work / "one.gld").write_text('Column { Button { text: $caption; on-click: "first" } }')
    (work / "two.gld").write_text('Column { Button { text: $caption; on-click: "second" } }')
    (work / "main.tk").write_text('''use std.glide.app as glide
fn action(name: text, data: ref mut glide.Binding[]): bool {
    let value = glide.get(data,"caption") else "missing"
    print("{name}:{value}")
    return glide.set(data,"caption","Changed")
}
fn main() {
    let mut windows: glide.Window[] = array_new()
    let mut data: glide.Binding[] = array_new()
    if not glide.set(data,"caption","Initial") { return 1 }
    if not windows.push(glide.window("First",96,64,"one.gld")) { return 2 }
    if not windows.push(glide.window("Second",96,64,"two.gld")) { return 3 }
    let status = glide.run_windows(windows,data,action,backend:"opengl",hardware:false)
    print(glide.get(data,"caption") else "missing")
    return status
}
''')
    exe = work / "app"
    subprocess.run([str(TICK), "build", "main.tk", "--release", "-o", str(exe)],
                   cwd=work, env=env, check=True)
    # The sandbox permits inherited socketpairs, not filesystem UNIX listeners.
    # Each real wl_display_connect is directed into its own protocol connection
    # by a fixture-only preload shim; production window code is unchanged.
    shim = work / "connect.c"
    shim.write_text(r"""
#include <stdlib.h>
#include <limits.h>
struct wl_display;
extern struct wl_display *wl_display_connect_to_fd(int);
struct wl_display *wl_display_connect(const char *name) {
    (void)name;
    static const char *next;
    if (!next) next = getenv("TICK_FIXTURE_SOCKET_FDS");
    if (!next || !*next) return NULL;
    char *end;
    long fd = strtol(next, &end, 10);
    if (end == next || fd < 3 || fd > INT_MAX || (*end && *end != ',')) return NULL;
    next = *end == ',' ? end + 1 : end;
    return wl_display_connect_to_fd((int)fd);
}
""")
    shim_so = work / "connect.so"
    subprocess.run(["cc", "-shared", "-fPIC", "-Wall", "-Wextra", "-Werror",
                    str(shim), "-Wl,-l:libwayland-client.so.0", "-o", str(shim_so)], check=True)
    def run_session(exe, count):
        pairs = [socket.socketpair() for _ in range(count)]
        server_fds = [a.fileno() for a, b in pairs]
        app_fds = [b.fileno() for a, b in pairs]
        server = subprocess.Popen([str(fixture), *map(str,server_fds)], env=env,
                                  pass_fds=server_fds, stderr=subprocess.PIPE, text=True)
        for a, b in pairs:
            a.close()
        try:
            result = subprocess.run([str(exe)], cwd=work,
                                    env={**env, "LD_PRELOAD":str(shim_so),
                                         "TICK_FIXTURE_SOCKET_FDS":",".join(map(str,app_fds))},
                                    pass_fds=app_fds, capture_output=True, text=True, timeout=30)
        finally:
            for a,b in pairs:
                b.close()
            server.terminate()
            _, trace = server.communicate(timeout=5)
        return result, trace
    result, trace = run_session(exe, 2)
    assert result.returncode == 0, (result, trace)
    assert result.stdout.splitlines() == ["first:Initial", "second:Changed", "Changed"], (result, trace)
    for marker in ("metadata First", "metadata Second", "surface 0 frame 5", "surface 1 frame 8"):
        assert marker in trace, trace
    assert "ERROR" not in trace, trace
    assert trace.index("surface 0 frame 5") < trace.index("surface 1 frame 8"), trace
    print("Glide: two windows, independent event dispatch, shared binding updates, staggered close verified")

    # Close the source window and open a replacement from the actual click
    # handler. The freed native slot is reused but the public ID is not.
    (work / "three.gld").write_text('Column { Button { text: $caption; on-click: "third" } }')
    (work / "dynamic.tk").write_text('''use std.glide.app as glide
fn action(id: usize,name: text,data: ref mut glide.Binding[],requests: ref mut glide.WindowRequest[]): bool {
    let value = glide.get(data,"caption") else "missing"
    print("{id}:{name}:{value}")
    if id == 0 {
        return glide.set(data,"caption","Second") and glide.close(requests,id) and glide.open(requests,glide.window("Replacement",96,64,"two.gld"))
    }
    if id == 1 {
        return glide.set(data,"caption","Third") and glide.close(requests,0) and glide.set_title(requests,id,"Renamed") and glide.maximize(requests,id) and glide.maximize(requests,id,false) and glide.minimize(requests,id) and glide.open(requests,glide.window("Final",96,64,"three.gld"))
    }
    return glide.close(requests,1) and glide.close(requests,id)
}
fn main() {
    let mut windows: glide.Window[] = array_new()
    let mut data: glide.Binding[] = array_new()
    if not glide.set(data,"caption","Initial") { return 1 }
    if not windows.push(glide.window("Original",96,64,"one.gld")) { return 2 }
    return glide.run_session(windows,data,action,backend:"opengl",hardware:false)
}
''')
    dynamic = work / "dynamic"
    subprocess.run([str(TICK), "build", "dynamic.tk", "--release", "-o", str(dynamic)],
                   cwd=work, env=env, check=True)
    result, trace = run_session(dynamic, 3)
    assert result.returncode == 0, (result, trace)
    assert result.stdout.splitlines() == ["0:first:Initial", "1:second:Second", "2:third:Third"], (result, trace)
    for marker in ("metadata Original", "metadata Replacement", "metadata Final", "metadata Renamed", "maximized 1", "maximized 0", "minimize"):
        assert marker in trace, trace
    assert "ERROR" not in trace, trace
    print("Glide: dynamic open and close, native slot reuse, stable window IDs and shared state verified")

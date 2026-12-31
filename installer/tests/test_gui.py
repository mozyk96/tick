#!/usr/bin/env python3
"""Exercise the live GUI Install action through the isolated Wayland fixture."""
import hashlib, os, pathlib, socket, subprocess, tempfile

root = pathlib.Path(__file__).resolve().parents[2]
for width, height, upgrade in [(720, 560, 0), (640, 560, 0), (720, 560, 1), (720, 560, 2)]:
    with tempfile.TemporaryDirectory(prefix="tick-setup-gui-test-") as tmp:
        d = pathlib.Path(tmp)
        home = d / "home"
        home.mkdir()
        payload = d / "payload"
        payload.mkdir()
        prefix = d / "installed"
        files = {"bin/tick": b"compiler fixture", "stdlib/sys.tk": b"SDK fixture"}
        if upgrade == 2:
            files["bin/tick"] = b"#!/bin/sh\n[ \"$1\" = --update ] && echo GUI-ONLINE-UPDATE\n"
        records = ["TICK-SETUP-1", "linux-x86_64", "1.3.0"]
        for name, data in files.items():
            dest = payload / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            records.append(f"core|{hashlib.sha256(data).hexdigest()}|{name}")
        (payload / "setup.manifest").write_text("\n".join(records) + "\n")
        if upgrade:
            subprocess.run([root / "build/tick-setup", "install", "--source", payload, "--prefix", prefix], check=True)
            if upgrade == 1:
                manifest = prefix / "current/setup.manifest"
                manifest.write_text(manifest.read_text().replace("1.3.0","1.2.0",1))
        server = d / "fixture"
        subprocess.run(["cc", "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror",
                        str(root / "native/tlgp/wayland_test_server.c"),
                        "-Wl,-l:libwayland-server.so.0", "-o", str(server)], check=True)
        a, b = socket.socketpair()
        fixture = subprocess.Popen([server, str(a.fileno())],
            env={**os.environ, "TLGP_FIXTURE_WIDTH": str(width), "TLGP_FIXTURE_HEIGHT": str(height),
                 "TLGP_FIXTURE_CLICK_X": str(width // 2 + 199), "TLGP_FIXTURE_CLICK_Y": str(height - 55),
                 "TLGP_FIXTURE_CLOSE_FRAME": "30"}, pass_fds=[a.fileno()], stderr=subprocess.DEVNULL)
        a.close()
        try:
            env = {**os.environ, "HOME": str(home), "XDG_DATA_HOME": str(home / ".local/share"),
                   "XDG_CONFIG_HOME": str(home / ".config"), "WAYLAND_SOCKET": str(b.fileno()),
                   "LIBGL_ALWAYS_SOFTWARE": "1"}
            result = subprocess.run([root / "build/tick-setup-gui", payload, root / "installer/ui/setup.gld",
                                     prefix, "--worker", root / "build/tick-setup"],
                                    env=env, pass_fds=[b.fileno()], timeout=30, capture_output=True, text=True)
            print(result.stdout, result.stderr)
            assert result.returncode == 0, result
            assert (prefix / "current/bin/tick").read_bytes() == files["bin/tick"]
            subprocess.run([root / "build/tick-setup", "verify", "--prefix", prefix], check=True)
            if upgrade == 1:
                assert "installed 1.3.0" in subprocess.check_output([root / "build/tick-setup","status","--prefix",prefix],text=True)
                assert (prefix / "previous/setup.manifest").read_text().splitlines()[2] == "1.2.0"
            if upgrade == 2:
                assert "GUI-ONLINE-UPDATE" in result.stdout
                assert not (prefix / "previous").exists()
        finally:
            b.close()
            fixture.terminate()
            fixture.wait(timeout=5)
print("Native setup GUI install, local upgrade and online update dispatch passed")

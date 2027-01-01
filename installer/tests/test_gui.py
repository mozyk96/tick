#!/usr/bin/env python3
"""Exercise the live GUI Install action through the isolated Wayland fixture."""
import hashlib, os, pathlib, socket, subprocess, tempfile

root = pathlib.Path(__file__).resolve().parents[2]
for width, height, upgrade, decoration in [(720, 560, 0, 1), (640, 560, 0, 1), (720, 560, 1, 2), (720, 560, 2, 1)]:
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
        records = ["TICK-SETUP-1", "linux-x86_64", "1.0.0-beta.1"]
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
                manifest.write_text(manifest.read_text().replace("1.0.0-beta.1","2.0.0",1))
        server = d / "fixture"
        subprocess.run(["cc", "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror",
                        str(root / "native/tlgp/wayland_test_server.c"),
                        "-Wl,-l:libwayland-server.so.0", "-o", str(server)], check=True)
        a, b = socket.socketpair()
        fixture = subprocess.Popen([server, str(a.fileno())],
            env={**os.environ, "TLGP_FIXTURE_WIDTH": str(width), "TLGP_FIXTURE_HEIGHT": str(height),
                 "TLGP_FIXTURE_CLICK_X": str(width // 2 + 199), "TLGP_FIXTURE_CLICK_Y": str(height - 55),
                 "TLGP_FIXTURE_CLOSE_FRAME": "30", "TLGP_FIXTURE_DECORATION": str(decoration)}, pass_fds=[a.fileno()], stderr=subprocess.DEVNULL)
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
                assert "installed 1.0.0-beta.1" in subprocess.check_output([root / "build/tick-setup","status","--prefix",prefix],text=True)
                assert (prefix / "previous/setup.manifest").read_text().splitlines()[2] == "2.0.0"
            if upgrade == 2:
                assert "GUI-ONLINE-UPDATE" in result.stdout
                assert not (prefix / "previous").exists()
        finally:
            b.close()
            fixture.terminate()
            fixture.wait(timeout=5)
print("Native setup GUI install, local upgrade and online update dispatch passed")

# Check real protocol requests for the custom controls, rather than just rendering icons.
for label, x, y, expected in [("minimize",554,41,"minimize"), ("maximize",596,41,"maximize"), ("drag",330,41,"move"), ("close",638,41,None)]:
    with tempfile.TemporaryDirectory(prefix="tick-setup-chrome-") as tmp:
        d = pathlib.Path(tmp)
        server = d/"fixture"
        subprocess.run(["cc","-std=gnu11","-O2","-Wall","-Wextra","-Werror",str(root/"native/tlgp/wayland_test_server.c"),"-Wl,-l:libwayland-server.so.0","-o",str(server)],check=True)
        a,b = socket.socketpair()
        log = d/"fixture.log"
        with log.open("w") as output:
            fixture = subprocess.Popen([server,str(a.fileno())],env={**os.environ,
                "TLGP_FIXTURE_WIDTH":"720","TLGP_FIXTURE_HEIGHT":"560","TLGP_FIXTURE_CLICK_X":str(x),
                "TLGP_FIXTURE_CLICK_Y":str(y),"TLGP_FIXTURE_CLOSE_FRAME":"8","TLGP_FIXTURE_DECORATION":"1"},
                pass_fds=[a.fileno()],stderr=output)
            a.close()
            try:
                result = subprocess.run([root/"build/tick-setup-gui",d,root/"installer/ui/setup.gld",d/"prefix","--worker",root/"build/tick-setup"],
                    env={**os.environ,"WAYLAND_SOCKET":str(b.fileno()),"LIBGL_ALWAYS_SOFTWARE":"1"},
                    pass_fds=[b.fileno()],timeout=30,capture_output=True,text=True)
                assert result.returncode==0, result
                assert not (d/"prefix/current").exists()
            finally:
                b.close()
                fixture.terminate()
                fixture.wait(timeout=5)
        data = log.read_text()
        assert "decoration mode 1" in data, data
        if expected:
            assert expected+"\n" in data, (label,data)
        else:
            assert "frame 8" not in data, data
print("Client-side minimize, maximize, drag and close verified")

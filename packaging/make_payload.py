#!/usr/bin/env python3
import argparse, hashlib, os, pathlib, shutil, subprocess, tempfile
root = pathlib.Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument("--output",type=pathlib.Path,required=True)
p.add_argument("--platform",choices=["linux","windows"],default="linux")
p.add_argument("--compiler",type=pathlib.Path,required=True,help="verified native candidate executable")
a = p.parse_args()
version = (root/"VERSION").read_text().strip()
if not a.compiler.is_file() or a.compiler.is_symlink():
    p.error("compiler must be a native executable, not a symlink")
if a.platform == "linux":
    with a.compiler.open("rb") as image:
        if image.read(4) != b"\x7fELF":
            p.error("Linux payload requires a native ELF executable")
    reported = subprocess.check_output([str(a.compiler.resolve()),"--version"],text=True).strip()
    if reported != f"tick {version}":
        p.error(f"compiler reports {reported!r}, expected tick {version}")
else:
    with a.compiler.open("rb") as image:
        if image.read(2) != b"MZ":
            p.error("Windows payload requires a native PE executable")
out = a.output.resolve()
out.mkdir(parents=True,exist_ok=False)
records = {}
def put(source,name,component):
    source = pathlib.Path(source)
    if source.is_symlink() or not source.is_file(): raise ValueError(source)
    dest = out / name
    dest.parent.mkdir(parents=True,exist_ok=True)
    shutil.copy2(source,dest)
    records[name] = (component,hashlib.sha256(dest.read_bytes()).hexdigest())
def tree(name,component,exclude=()):
    for f in sorted((root/name).rglob("*")):
        if f.is_file() and not any(part in exclude for part in f.relative_to(root/name).parts):
            put(f,f.relative_to(root).as_posix(),component)
put(a.compiler,"bin/tick.exe" if a.platform=="windows" else "bin/tick","core")
if a.platform == "linux":
    put(root/"build/tick-setup","bin/tick-setup","core")
    put(root/"packaging/tick-update","bin/tick-update","core")
    put(root/"packaging/tick-libraries","bin/tick-libraries","core")
    put(root/"packaging/sdk-libraries.json","registry/sdk-libraries.json","core")
else:
    put(root/"build/windows/tick-setup.exe","bin/tick-setup.exe","core")
tree("stdlib","core")
tree("native/system","core")
tree("native/kernel","core")
tree("native/android","core",("__pycache__",))
tree("docs","docs",("__pycache__","index.html"))
for name in ("README.md","VERSION","RELEASE_1.1.0.md","RELEASE_1.1.2.md","RELEASE_1.1.3.md","RELEASE_1.1.4.md","RELEASE_1.2.0.md","RELEASE_1.3.0.md","RELEASE_2.0.0.md","CHANGELOG.md","RELEASE_1.0.0-beta.1.md","RELEASE_1.0.0-beta.2.md","KNOWN_ISSUES.md","INSTALL.md","PROJECT_LAYOUT.md"):
    put(root/name,"docs/"+name,"docs")
required_examples = {"glide2.tk","glide2.gld","window.gld","aurora.glsl","aurora.hlsl","glide_check.tk","glide_wayland.tk","glide.tk"}
for f in sorted((root/"examples").rglob("*")):
    if f.is_file():
        name = f.relative_to(root).as_posix()
        put(f,name,"graphics" if f.relative_to(root/"examples").as_posix() in required_examples else "examples")
tree("native/tlgp","graphics", ("__pycache__", "wayland_gpu.o", "windows_dx.o"))
if a.platform == "linux":
    # Never pair updated Tick SDK sources with an old checked-in adapter.
    with tempfile.TemporaryDirectory(prefix="tick-payload-adapter-") as tmp:
        adapter = pathlib.Path(tmp)/"wayland_gpu.o"
        subprocess.run([os.environ.get("CC","cc"),"-std=gnu11","-O2","-Wall","-Wextra","-Werror",
                        "-c",str(root/"native/tlgp/wayland_gpu.c"),"-o",str(adapter)],check=True)
        put(adapter,"native/tlgp/wayland_gpu.o","graphics")
else:
    put(root/"build/windows/windows_dx.o","native/tlgp/windows_dx.o","graphics")
tree("registry","docs", ("__pycache__",))
if a.platform == "linux":
    for name in ("glide","glide-check","glide-native","glide-demo"):
        put(root/"bin"/name,"bin/"+name,"graphics")
    put(root/"bootstrap/build_tlgp_wayland.sh","bootstrap/build_tlgp_wayland.sh","graphics")
else:
    for name in ("glide-native.exe", "glide-check.exe"):
        put(root/"build/windows"/name,"bin/"+name,"graphics")
    put(root/"bootstrap/build_tlgp_windows.sh","bootstrap/build_tlgp_windows.sh","graphics")
rows = ["TICK-SETUP-1",a.platform+"-x86_64",version]
rows += [f"{component}|{digest}|{name}" for name,(component,digest) in sorted(records.items())]
(out/"setup.manifest").write_text("\n".join(rows)+"\n")

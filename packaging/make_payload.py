#!/usr/bin/env python3
import argparse, hashlib, pathlib, shutil, subprocess, tempfile
root = pathlib.Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument("--output",type=pathlib.Path,required=True)
p.add_argument("--platform",choices=["linux","windows"],default="linux")
p.add_argument("--compiler",type=pathlib.Path)
a = p.parse_args()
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
if a.platform == "windows" and not a.compiler:
    p.error("Windows requires an explicitly supplied native Tick 1.0 compiler")
if a.compiler:
    put(a.compiler,"bin/tick.exe" if a.platform=="windows" else "bin/tick","core")
else:
    # The Git checkout keeps a compact verified seed rather than a duplicate
    # 15 MiB ELF. Install the real native executable, never the checkout wrapper.
    name = "tick-1.3.0-x86_64-linux-gnu"
    with tempfile.TemporaryDirectory(prefix="tick-payload-seed-") as tmp:
        subprocess.run(["sh", root/"bootstrap/unpack_seed.sh", name], cwd=tmp, check=True)
        put(pathlib.Path(tmp)/name,"bin/tick","core")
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
for name in ("README.md","VERSION","RELEASE_1.1.0.md","RELEASE_1.1.2.md","RELEASE_1.1.3.md","RELEASE_1.1.4.md","RELEASE_1.2.0.md","RELEASE_1.3.0.md","KNOWN_ISSUES.md","INSTALL.md","PROJECT_LAYOUT.md"):
    put(root/name,"docs/"+name,"docs")
required_examples = {"glide2.tk","glide2.gld","window.gld","aurora.glsl","aurora.hlsl","glide_check.tk","glide_wayland.tk","glide.tk"}
for f in sorted((root/"examples").rglob("*")):
    if f.is_file():
        name = f.relative_to(root).as_posix()
        put(f,name,"graphics" if f.relative_to(root/"examples").as_posix() in required_examples else "examples")
tree("native/tlgp","graphics", ("__pycache__", "wayland_gpu.o", "windows_dx.o"))
if a.platform == "linux":
    put(root/"native/tlgp/wayland_gpu.o","native/tlgp/wayland_gpu.o","graphics")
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
rows = ["TICK-SETUP-1",a.platform+"-x86_64","1.3.0"]
rows += [f"{component}|{digest}|{name}" for name,(component,digest) in sorted(records.items())]
(out/"setup.manifest").write_text("\n".join(rows)+"\n")

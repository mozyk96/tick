#!/usr/bin/env python3
import hashlib, json, pathlib, runpy, sys
manager = runpy.run_path(str(pathlib.Path(__file__).with_name("tick-libraries")))
payload,out = map(pathlib.Path,sys.argv[1:])
out.mkdir(parents=True,exist_ok=True)
infos = json.loads((payload/manager["META"]).read_text())
manager["check_deps"](infos)
rows = [line.split("|") for line in (payload/"setup.manifest").read_text().splitlines()[3:]]
sdk = (payload/"setup.manifest").read_text().splitlines()[2]
assert sdk == manager["SDK_VERSION"], "SDK/library manager generation mismatch"
index = {"sdk":sdk,"libraries":{}}
for name,info in infos.items():
    files = {p:(g,(payload/p).read_bytes()) for g,h,p in rows if manager["owned"](name,p)}
    data = manager["encode_package"](name,info,files)
    manager["decode_package"](data,name,info)
    (out/f"{name}-{info['version']}-sdk-{sdk}.tar.gz").write_bytes(data)
    index["libraries"][name] = {"info":info,"sha256":hashlib.sha256(data).hexdigest()}
(out/f"libraries-{sdk}.json").write_text(json.dumps(index,sort_keys=True,indent=2)+"\n")

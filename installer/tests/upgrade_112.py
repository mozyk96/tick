#!/usr/bin/env python3
import hashlib,json,os,pathlib,runpy,shutil,subprocess,sys,tempfile,tarfile
P=pathlib.Path
old,new,channel = map(lambda p:P(p).resolve(),sys.argv[1:])
manager=runpy.run_path(str(P(__file__).resolve().parents[2]/"packaging/tick-libraries"))
with tempfile.TemporaryDirectory(prefix="tick-112-test-") as t:
    t=P(t)
    home=t/"home"; home.mkdir()
    archive=t/"old"; archive.mkdir()
    with tarfile.open(old) as tar: tar.extractall(archive)
    prefix=t/"Tick SDK"
    mock=t/"mock"; mock.mkdir()
    repo=t/"channel"; shutil.copytree(channel,repo)
    shutil.copy(new,repo/"Tick-1.1.2-Linux-x86_64.tar.gz")
    (repo/"channel.txt").write_text("1.1.2 "+hashlib.sha256(new.read_bytes()).hexdigest()+"\n")
    curl=mock/"curl"
    curl.write_text('#!/bin/bash\nset -eu\nwhile [[ $1 != https://* ]]; do shift; done\nfile=${1##*/}\nshift\n[[ $1 == -o ]]\ncp -- "$MOCK_CHANNEL/$file" "$2"\n')
    curl.chmod(0o755)
    env={**os.environ,"HOME":str(home),"XDG_CONFIG_HOME":str(home/".config"),"XDG_DATA_HOME":str(home/".local/share"),"PATH":str(mock)+":"+os.environ["PATH"],"MOCK_CHANNEL":str(repo)}
    for k in ("TICK","TICK_STDLIB"):env.pop(k,None)
    def run(*args,ok=True):
        r=subprocess.run(list(map(str,args)),env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
        print(r.stdout,end="")
        assert (r.returncode==0)==ok,(args,r.returncode)
        return r.stdout
    run(archive/"Tick-Setup/tick-setup","install","--prefix",prefix,"--source",archive/"Tick-Setup/payload","--no-path","--no-examples","--no-docs")
    cur=prefix/"current"; tick=cur/"bin/tick"; setup=cur/"bin/tick-setup"
    assert run(tick,"--version")=="tick 1.1.1\n"
    run(tick,"--update")
    assert run(tick,"--version")=="tick 1.1.2\n"
    assert run(cur/"bin/glide","--version")=="Glide 2.0.0\n"
    assert "glide 2.0.0" in run(tick,"libraries")
    run(tick,"outdated")
    run(tick,"update","glide")
    run(tick,"update","--all")
    run(tick,"rollback","glide",ok=False)
    base=(cur/"setup.manifest").read_bytes()
    compiler=hashlib.sha256(tick.read_bytes()).hexdigest()
    index=json.loads((repo/"libraries-1.1.2.json").read_text())
    info,files=manager["decode_package"]((repo/"glide-2.0.0-sdk-1.1.2.tar.gz").read_bytes(),"glide")
    info["version"]="2.0.1"
    # Synthetic fixture only: never published as a release.
    g,data=files["stdlib/glide.tk"]; files["stdlib/glide.tk"]=(g,data+b"\n// updater test\n")
    g,data=files["bin/glide"]; files["bin/glide"]=(g,data.replace(b"Glide 2.0.0",b"Glide 2.0.1"))
    data=manager["encode_package"]("glide",info,files)
    file=repo/"glide-2.0.1-sdk-1.1.2.tar.gz"
    file.write_bytes(data+b"corrupt")
    index["libraries"]["glide"]={"info":info,"sha256":hashlib.sha256(data).hexdigest()}
    (repo/"libraries-1.1.2.json").write_text(json.dumps(index))
    run(tick,"update","glide",ok=False)
    assert (cur/"setup.manifest").read_bytes()==base
    file.write_bytes(data)
    run(tick,"update","glide")
    assert "glide 2.0.1" in run(tick,"libraries")
    assert run(cur/"bin/glide","--version")=="Glide 2.0.1\n"
    run(setup,"verify","--prefix",prefix)
    assert hashlib.sha256(tick.read_bytes()).hexdigest()==compiler
    assert not (cur/"docs/README.md").exists()
    run(tick,"rollback","glide")
    assert "glide 2.0.0" in run(tick,"libraries")
    assert run(cur/"bin/glide","--version")=="Glide 2.0.0\n"
    run(setup,"verify","--prefix",prefix)
    run(tick,"--update","--rollback")
    assert run(tick,"--version")=="tick 1.1.1\n"
    run(tick,"--update")
    assert run(tick,"--version")=="tick 1.1.2\n"
print("Tick 1.1.2 upgrade and independent library roundtrip passed")

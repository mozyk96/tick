import hashlib, os, pathlib, subprocess, tempfile, unittest
ROOT = pathlib.Path(__file__).resolve().parents[2]
EXE = ROOT / "build/tick-setup"
class Setup(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.temp.name)
        self.prefix = self.root / "installation"
        self.payload = self.root / "payload"
    def tearDown(self): self.temp.cleanup()
    def package(self, data=b"tick-v1", bad=False):
        files = {"bin/tick": ("core", data), "docs/manual.md": ("docs", b"manual"),"stdlib/sys.tk":("core",b"stdlib")}
        rows = ["TICK-SETUP-1", "linux-x86_64", "1.0.0-beta.1"]
        for name,(group,content) in files.items():
            p = self.payload / name
            p.parent.mkdir(parents=True,exist_ok=True)
            p.write_bytes(content)
            rows.append(f"{group}|{hashlib.sha256(content).hexdigest()}|{name}")
        if bad: rows.append("core|"+"0"*64+"|../escape")
        (self.payload/"setup.manifest").write_text("\n".join(rows)+"\n")
    def run_setup(self, *args, ok=True):
        p = subprocess.run([EXE,*args,"--prefix",self.prefix],capture_output=True,text=True)
        self.assertEqual(p.returncode == 0,ok,(p.returncode,p.stdout,p.stderr))
        return p
    def install(self, *args, ok=True):
        return self.run_setup("install","--source",self.payload,*args,ok=ok)
    def test_lifecycle(self):
        self.package(); self.install("--no-docs")
        self.assertFalse((self.prefix/"current/docs/manual.md").exists())
        self.run_setup("verify")
        self.package(b"tick-v2"); self.install()
        self.assertEqual((self.prefix/"current/bin/tick").read_bytes(),b"tick-v2")
        self.run_setup("rollback")
        self.assertEqual((self.prefix/"current/bin/tick").read_bytes(),b"tick-v1")
        self.run_setup("uninstall")
        self.assertFalse(self.prefix.exists())
    def test_detect_update(self):
        self.package()
        self.assertIn("missing",self.run_setup("status").stdout)
        self.run_setup("update","--source",self.payload,ok=False)
        self.install()
        self.assertIn("installed 1.0.0-beta.1",self.run_setup("status").stdout)
        self.assertIn("already current",self.run_setup("update","--source",self.payload).stdout)
        manifest=self.prefix/"current/setup.manifest"
        manifest.write_text(manifest.read_text().replace("1.0.0-beta.1","2.0.0",1))
        self.assertIn("installed 2.0.0",self.run_setup("status").stdout)
        self.package(b"tick-updated")
        self.run_setup("update","--source",self.payload)
        self.assertIn("installed 1.0.0-beta.1",self.run_setup("status").stdout)
        self.run_setup("rollback")
        self.assertIn("installed 2.0.0",self.run_setup("status").stdout)
        (self.prefix/"current/bin/tick").write_bytes(b"broken")
        self.assertIn("damaged",self.run_setup("status").stdout)
    def test_prerelease_manifest_compatibility(self):
        self.package(); self.install()
        manifest = self.prefix/"current/setup.manifest"
        for version, valid in [("1.0.0-beta.10",True),("1.0.0-rc.1",True),("1.0.0-beta.0",False),("1.0.0-rc.x",False)]:
            rows = manifest.read_text().splitlines()
            rows[2] = version
            manifest.write_text("\n".join(rows)+"\n")
            self.run_setup("verify",ok=valid)
    def test_online_update_dispatch(self):
        self.package(b"#!/bin/sh\n[ \"$1\" = --update ] && echo online-update\n")
        self.install()
        self.assertIn("online-update",self.run_setup("update").stdout)
    def test_hash(self):
        self.package(); (self.payload/"bin/tick").write_bytes(b"corrupt")
        self.install(ok=False); self.assertFalse(self.prefix.exists())
    def test_traversal(self):
        self.package(bad=True); self.install(ok=False)
    def test_unmanaged(self):
        self.package(); self.prefix.mkdir()
        (self.prefix/"user-file").write_text("keep")
        self.install(ok=False)
        self.assertEqual((self.prefix/"user-file").read_text(),"keep")
    def test_symlink(self):
        self.package(); p=self.payload/"bin/tick"; p.unlink(); p.symlink_to("/etc/passwd")
        self.install(ok=False)
    def test_repair(self):
        self.package(); self.install()
        (self.prefix/"current/bin/tick").write_bytes(b"broken")
        self.run_setup("verify",ok=False)
        self.run_setup("repair","--source",self.payload)
        self.run_setup("verify")
if __name__ == "__main__": unittest.main()

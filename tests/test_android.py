"""Android generator and native callback ABI, without requiring an Android SDK."""
import ctypes
import json
import shutil
import subprocess
from harness import Scratch, Suite, Skip, diagnostics

suite = Suite()
test = suite.test

def checked(result):
    assert result.returncode == 0, diagnostics(result)

@test
def android_generation_and_native_callbacks():
    p = Scratch()
    checked(p.run_tick(["new", "demo", "--android"]))
    root = p.path / "demo"
    config = json.loads((root / "android.json").read_text())
    config["permissions"] = ["camera"]
    (root / "android.json").write_text(json.dumps(config))
    (root / "app.gld").write_text('''Column {
        full: true
        Text { text: $count }
        PrimaryButton { text: "Camera $"; permission: "camera"; on-click: "increment" }
    }''')
    (root / "app.tk").write_text('''public fn increment(value: i32): i32 {
        if target.os == android { return checked_add(value, 1) else value } else { return 0 }
    }''')
    checked(p.run_tick(["android", "generate"], cwd=root))
    g = root / "build/android"
    kotlin = (g / "app/src/main/java/org/tick/generated/MainActivity.kt").read_text()
    assert "MaterialTheme" in kotlin and "PermissionButton" in kotlin and "fillMaxWidth()" in kotlin
    assert r"Camera \$" in kotlin
    assert "android.permission.CAMERA" in (g / "app/src/main/AndroidManifest.xml").read_text()
    entry = root / ".tick-android-test.tk"
    entry.write_text((g / "entry.tk").read_text())
    for target, machine in [("aarch64-linux-android", 183), ("x86_64-linux-android", 62)]:
        obj = root / (target + ".o")
        checked(p.run_tick(["emit-library-object", str(entry), str(obj), "--target", target], cwd=root))
        data = obj.read_bytes()
        assert data[:4] == b"\x7fELF" and int.from_bytes(data[18:20], "little") == machine
    if not shutil.which("cc"):
        raise Skip("host C compiler unavailable")
    (root / "jni.h").write_text("""#include <stdint.h>
typedef int32_t jint;
typedef unsigned char jboolean;
typedef void *jobject, *jclass, *jmethodID;
typedef const struct JNINativeInterface_ *JNIEnv;
struct JNINativeInterface_ {
    jclass (*GetObjectClass)(JNIEnv *, jobject);
    jmethodID (*GetMethodID)(JNIEnv *, jclass, const char *, const char *);
    jint (*CallIntMethod)(JNIEnv *, jobject, jmethodID, ...);
    jboolean (*CallBooleanMethod)(JNIEnv *, jobject, jmethodID, ...);
    void (*DeleteLocalRef)(JNIEnv *, jobject);
};
#define JNIEXPORT __attribute__((visibility("default")))
#define JNICALL
#define JNI_FALSE 0
#define JNI_TRUE 1
""")
    lib = root / "libcallback.so"
    subprocess.run(["cc", "-std=c11", "-fPIC", "-shared", "-I", str(root), str(g/"bridge.c"),
                    str(root/"x86_64-linux-android.o"), "-Wl,--no-undefined",
                    "-Wl,--version-script="+str(g/"exports.map"), "-o", str(lib)], check=True, capture_output=True)
    callback = ctypes.CDLL(str(lib)).Java_org_tick_generated_MainActivity_nativeAction
    callback.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int32, ctypes.c_int32]
    callback.restype = ctypes.c_int32
    assert callback(None, None, 1, 41) == 42
    assert callback(None, None, 99, 10) == 10

@test
def android_generation_rejects_invalid_inputs():
    p = Scratch()
    checked(p.run_tick(["new", "demo", "--android"]))
    root = p.path / "demo"
    assert p.run_tick(["new", "demo", "--android"]).returncode != 0
    for source in ['Unknown {}', 'Column { ignored: true }', 'Button { permission: "camera" }']:
        (root/"app.gld").write_text(source)
        r = p.run_tick(["android", "generate"],cwd=root)
        assert r.returncode != 0 and "E_ANDROID" in diagnostics(r)
    p.write("bad.tk", 'export "C" fn tick_on_bad(value: i64): i32 { return 0 }')
    r = p.run_tick(["emit-library-object", "bad.tk", "bad.o", "--target", "aarch64-linux-android"])
    assert r.returncode != 0 and "E_ANDROID_ABI" in diagnostics(r)

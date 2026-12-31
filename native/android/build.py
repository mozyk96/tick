#!/usr/bin/env python3
"""Host-side Glide -> native Compose project generator and Android SDK driver."""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.etree import ElementTree as ET

SDK_API = 35
NDK = "27.2.12479018"
GRADLE = "8.9"
APP_NS = "org.tick.generated"
MARK = ".tick-android-generated"
PERMISSIONS = {
    "internet": ("android.permission.INTERNET", 0),
    "camera": ("android.permission.CAMERA", 1),
    "microphone": ("android.permission.RECORD_AUDIO", 2),
    "location": ("android.permission.ACCESS_COARSE_LOCATION", 3),
    "notifications": ("android.permission.POST_NOTIFICATIONS", 4),
}
IDENT = re.compile(r"[A-Za-z][A-Za-z0-9_]{0,63}\Z")
PACKAGE = re.compile(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+\Z")
ABIS = {"arm64-v8a": ("aarch64-linux-android", "aarch64-linux-android"),
        "x86_64": ("x86_64-linux-android", "x86_64-linux-android")}
COMMON = {"width", "height", "padding", "id", "full"}
LAYOUT = {"Column", "Row", "Panel", "Card"}
BUTTONS = {"Button", "PrimaryButton", "SecondaryButton", "DangerButton"}
TOK = re.compile(r'\s+|//[^\n]*|"(?:[^"\\\x00-\x1f]|\\.)*"|[{}:;]|\$[A-Za-z][A-Za-z0-9_]*|[#A-Za-z0-9_.-]+')

class Error(Exception):
    pass

def require(ok, message):
    if not ok:
        raise Error(message)

def q(value):
    return json.dumps(value, ensure_ascii=False).replace("$", "\\$")

def read_source(path):
    require(path.is_file() and not path.is_symlink(), f"missing regular file: {path}")
    require(path.stat().st_size <= 1024 * 1024, f"input too large: {path}")
    return path.read_text(encoding="utf-8")

def put(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(value, encoding="utf-8")

class Parser:
    def __init__(self, source):
        self.tokens = []
        pos = 0
        while pos < len(source):
            m = TOK.match(source, pos)
            require(m, f"GLD: invalid token at offset {pos}")
            value = m.group()
            if not value.isspace() and not value.startswith("//"):
                self.tokens.append((value, pos))
            pos = m.end()
        self.tokens.append(("", pos))
        self.i = 0
    def peek(self):
        return self.tokens[self.i][0]
    def pop(self):
        value, pos = self.tokens[self.i]
        require(value, f"GLD: unexpected end at {pos}")
        self.i += 1
        return value
    def expect(self, value):
        got = self.pop()
        require(got == value, f"GLD: expected {value!r}, got {got!r}")
    def node(self, depth=0):
        require(depth <= 40, "GLD: nesting limit exceeded")
        kind = self.pop()
        self.expect("{")
        props, children = {}, []
        while self.peek() != "}":
            name = self.peek()
            require(name, "GLD: unclosed widget")
            if self.i+1 < len(self.tokens) and self.tokens[self.i+1][0] == "{":
                children.append(self.node(depth+1))
                continue
            name = self.pop()
            self.expect(":")
            raw = self.pop()
            require(name not in props, f"{kind}: duplicate property {name}")
            if raw.startswith('"'):
                value = json.loads(raw)
            elif raw.startswith("$"):
                value = ("bind", raw[1:])
            elif raw in ("true", "false"):
                value = raw == "true"
            elif re.fullmatch(r"[0-9]+",raw):
                value = int(raw)
            else:
                value = raw
            props[name] = value
            if self.peek() == ";":
                self.pop()
        self.expect("}")
        return kind, props, children
    def parse(self):
        root = self.node()
        require(not self.peek(), "GLD: trailing input")
        return root

def metadata(root):
    try:
        data = json.loads(read_source(root/"android.json"))
    except ValueError as e:
        raise Error(f"invalid android.json: {e}") from e
    require(isinstance(data,dict) and set(data) <= {"package","name","permissions","bindings","abis"}, "unknown Android configuration field")
    package, name = data.get("package"), data.get("name")
    require(isinstance(package,str) and PACKAGE.fullmatch(package) and len(package)<=160,"invalid Android package (lowercase reverse domain)")
    require(isinstance(name,str) and 0<len(name)<=100,"invalid app name")
    permissions = data.get("permissions",[])
    require(isinstance(permissions,list) and all(isinstance(x,str) and x in PERMISSIONS for x in permissions) and len(set(permissions))==len(permissions), "unsupported or duplicated permission")
    bindings = data.get("bindings",{})
    require(isinstance(bindings,dict) and len(bindings)<=128,"invalid bindings")
    for key,val in bindings.items():
        require(IDENT.fullmatch(key) and (type(val) is int and -(2**31)<=val<2**31 or isinstance(val,str) and len(val)<=4096),"bindings must be signed i32 or text")
    abis = data.get("abis",list(ABIS))
    require(isinstance(abis,list) and abis and all(isinstance(x,str) and x in ABIS for x in abis) and len(set(abis))==len(abis),"unsupported Android ABI")
    return dict(package=package,name=name,permissions=permissions,bindings=bindings,abis=abis)

def integer(value, label, lo=0, hi=4096):
    require(type(value) is int and lo<=value<=hi, f"{label}: expected integer {lo}..{hi}")
    return value

class Compose:
    def __init__(self, meta):
        self.meta = meta
        self.actions = {}
    def binding(self, key, typ=None):
        require(isinstance(key,str) and key in self.meta["bindings"], f"unknown binding: {key}")
        val = self.meta["bindings"][key]
        require(typ is None or type(val) is typ, f"incompatible binding: {key}")
        return ("numbers" if type(val) is int else "strings")+"["+q(key)+"]!!"
    def text(self, value):
        if isinstance(value,tuple):
            return self.binding(value[1])+".toString()"
        require(isinstance(value,str), "text must be a string or binding")
        return q(value)
    def action(self, name):
        require(isinstance(name,str) and IDENT.fullmatch(name), "action must be a C-safe identifier")
        if name not in self.actions:
            self.actions[name] = len(self.actions)+1
        return self.actions[name]
    def modifier(self, p):
        result = "Modifier"
        if "full" in p:
            require(type(p["full"]) is bool, "full: expected boolean")
            if p["full"]: result += ".fillMaxWidth()"
        for dim in ("width","height","padding"):
            if dim in p:
                n = integer(p[dim],dim)
                result += f".{dim}({n}.dp)"
        return result
    def number_binding(self, p):
        key = p.get("bind")
        if key is None:
            nums = [k for k,v in self.meta["bindings"].items() if type(v) is int]
            require(len(nums)==1,"action needs an explicit bind or exactly one numeric binding")
            key=nums[0]
        self.binding(key,int)
        return key
    def invoke(self, p, value=None):
        action = p.get("on-click",p.get("on-change"))
        if value is None and action is not None and "bind" not in p and not any(type(v) is int for v in self.meta["bindings"].values()):
            return f"nativeAction({self.action(action)}, 0)"
        key = self.number_binding(p)
        target = f"numbers[{q(key)}]"
        val = value if value is not None else target+"!!"
        if action is not None:
            val = f"nativeAction({self.action(action)}, {val})"
        return f"{target} = {val}"
    def emit(self, node, level=0):
        kind,p,children=node
        indent="    "*level
        modifier=self.modifier(p)
        if kind in LAYOUT:
            allowed=COMMON|{"gap","align"}
            require(set(p)<=allowed,f"{kind}: unsupported properties {sorted(set(p)-allowed)}")
            gap=integer(p.get("gap",0),"gap")
            alignment=p.get("align","start")
            require(alignment in ("start","center","end"),f"{kind}: invalid alignment")
            if kind == "Row":
                heading=f"Row(modifier = {modifier}, horizontalArrangement = Arrangement.spacedBy({gap}.dp), verticalAlignment = Alignment.{dict(start='Top',center='CenterVertically',end='Bottom')[alignment]})"
            else:
                heading=f"Column(modifier = {modifier if kind=='Column' else 'Modifier'}, verticalArrangement = Arrangement.spacedBy({gap}.dp), horizontalAlignment = Alignment.{dict(start='Start',center='CenterHorizontally',end='End')[alignment]})"
            inner="\n".join(self.emit(c,level+1+(kind in ("Card","Panel"))) for c in children)
            if kind in ("Card","Panel"):
                return f"{indent}Card(modifier = {modifier}) {{\n{indent}    {heading} {{\n{inner}\n{indent}    }}\n{indent}}}"
            return f"{indent}{heading} {{\n{inner}\n{indent}}}"
        require(not children,f"{kind}: widget cannot have children")
        if kind in ("Text","Heading","Caption"):
            allowed=COMMON|{"text","font-size"}
            require(set(p)<=allowed,f"{kind}: unsupported properties {sorted(set(p)-allowed)}")
            style={"Text":"bodyLarge","Heading":"headlineMedium","Caption":"bodySmall"}[kind]
            size=f", fontSize = {integer(p['font-size'],'font-size',1,200)}.sp" if "font-size" in p else ""
            return f"{indent}Text(text = {self.text(p.get('text',''))}, modifier = {modifier}, style = MaterialTheme.typography.{style}{size})"
        if kind in BUTTONS:
            allowed=COMMON|{"text","on-click","bind","permission"}
            require(set(p)<=allowed,f"{kind}: unsupported properties {sorted(set(p)-allowed)}")
            component="OutlinedButton" if kind=="SecondaryButton" else "Button"
            color=", colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error)" if kind=="DangerButton" else ""
            permission=p.get("permission")
            require("on-click" in p or permission is not None,f"{kind}: action or permission required")
            call=self.invoke(p) if "on-click" in p else ""
            if permission is not None:
                require(permission in self.meta["permissions"] and PERMISSIONS[permission][1]!=0,"runtime permission must be declared in android.json")
                output=f"{indent}PermissionButton(permission = {q(PERMISSIONS[permission][0])}, modifier = {modifier}, label = {self.text(p.get('text',''))}) {{ {call} }}"
                require(kind in ("Button","PrimaryButton"),"permission buttons use primary style")
                return output
            return f"{indent}{component}(onClick = {{ {call} }}, modifier = {modifier}{color}) {{ Text({self.text(p.get('text',''))}) }}"
        if kind in ("Checkbox","Switch","Slider"):
            allowed=COMMON|{"bind","on-change","text"}
            require(set(p)<=allowed,f"{kind}: unsupported properties {sorted(set(p)-allowed)}")
            key=self.number_binding(p)
            state=self.binding(key,int)
            if kind=="Slider":
                require("text" not in p,"Slider: text property unsupported")
                call=self.invoke(p,"it.toInt()")
                return f"{indent}Slider(value = {state}.coerceIn(0, 100).toFloat(), onValueChange = {{ {call} }}, valueRange = 0f..100f, modifier = {modifier})"
            call=self.invoke(p,"if (it) 1 else 0")
            return f"{indent}Row(modifier = {modifier}, verticalAlignment = Alignment.CenterVertically) {{ {kind}(checked = {state} != 0, onCheckedChange = {{ {call} }}); Text({self.text(p.get('text',''))}) }}"
        if kind=="TextField":
            allowed=COMMON|{"bind","text"}
            require(set(p)<=allowed,f"TextField: unsupported properties {sorted(set(p)-allowed)}")
            key=p.get("bind")
            state=self.binding(key,str)
            return f"{indent}OutlinedTextField(value = {state}, onValueChange = {{ strings[{q(key)}] = it.take(4096) }}, label = {{ Text({self.text(p.get('text',''))}) }}, modifier = {modifier})"
        if kind=="Progress":
            require(set(p)<=COMMON|{"value"},"Progress: unsupported property")
            value=p.get("value",0)
            val=self.binding(value[1],int)+".coerceIn(0, 100)" if isinstance(value,tuple) else str(integer(value,"progress",0,100))
            return f"{indent}LinearProgressIndicator(progress = {{ ({val}).toFloat() / 100f }}, modifier = {modifier})"
        if kind=="Spacer":
            require(set(p)<=COMMON,"Spacer: unsupported property")
            return f"{indent}Spacer(modifier = {modifier})"
        raise Error(f"unsupported Android Glide widget: {kind}")

def kotlin_source(meta, body):
    numbers=", ".join(q(k)+" to "+str(v) for k,v in meta["bindings"].items() if type(v) is int)
    strings=", ".join(q(k)+" to "+q(v) for k,v in meta["bindings"].items() if type(v) is str)
    return f'''package {APP_NS}

import android.os.Bundle
import android.os.Build
import android.content.pm.PackageManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.isSystemInDarkTheme

class MainActivity : ComponentActivity() {{
    companion object {{ init {{ System.loadLibrary("tickapp") }} }}
    private external fun nativeAction(action: Int, value: Int): Int
    fun tickApiLevel(): Int = Build.VERSION.SDK_INT
    fun tickPermission(kind: Int): Boolean {{
        val permission = when (kind) {{
            1 -> "android.permission.CAMERA"
            2 -> "android.permission.RECORD_AUDIO"
            3 -> "android.permission.ACCESS_COARSE_LOCATION"
            4 -> "android.permission.POST_NOTIFICATIONS"
            else -> return false
        }}
        if (kind == 4 && Build.VERSION.SDK_INT < 33) return true
        return checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
    }}
    override fun onCreate(savedInstanceState: Bundle?) {{
        super.onCreate(savedInstanceState)
        setContent {{
            val numbers = remember {{ mutableStateMapOf<String,Int>({numbers}) }}
            val strings = remember {{ mutableStateMapOf<String,String>({strings}) }}
            MaterialTheme(colorScheme = if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()) {{
                Surface(modifier = Modifier.fillMaxSize().safeDrawingPadding()) {{
{body}
                }}
            }}
        }}
    }}
}}

@Composable
private fun PermissionButton(permission: String, modifier: Modifier, label: String, granted: () -> Unit) {{
    val context = LocalContext.current
    val current by rememberUpdatedState(granted)
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {{ allowed ->
        if (allowed) current()
    }}
    Button(modifier = modifier, onClick = {{
        if ((permission == "android.permission.POST_NOTIFICATIONS" && Build.VERSION.SDK_INT < 33)
            || context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) current()
        else launcher.launch(permission)
    }}) {{ Text(label) }}
}}
'''

def tick_entry(actions):
    source = 'use project.app as app\n'
    for name in actions:
        source += f'\nexport "C" fn tick_on_{name}(value: i32): i32 {{ return app.{name}(value) }}\n'
    if not actions:
        source += '\nexport "C" fn tick_on_noop(value: i32): i32 { return value }\n'
    return source

def bridge_source(actions):
    declarations="\n".join(f"extern int32_t tick_on_{name}(int32_t);" for name in actions)
    cases="\n".join(f"    case {number}: result = tick_on_{name}(value); break;" for name,number in actions.items())
    return f'''#include <jni.h>
#include <stdint.h>
{declarations}
static _Thread_local JNIEnv *active_env;
static _Thread_local jobject active_activity;
int32_t tick_android_api_level(void) {{
    if (!active_env || !active_activity) return 0;
    JNIEnv *env = active_env;
    jclass c = (*env)->GetObjectClass(env, active_activity);
    if (!c) return 0;
    jmethodID m = (*env)->GetMethodID(env, c, "tickApiLevel", "()I");
    jint result = m ? (*env)->CallIntMethod(env, active_activity, m) : 0;
    (*env)->DeleteLocalRef(env, c);
    return result;
}}
int32_t tick_android_permission(int32_t kind) {{
    if (!active_env || !active_activity) return 0;
    JNIEnv *env = active_env;
    jclass c = (*env)->GetObjectClass(env, active_activity);
    if (!c) return 0;
    jmethodID m = (*env)->GetMethodID(env, c, "tickPermission", "(I)Z");
    jboolean result = m ? (*env)->CallBooleanMethod(env, active_activity, m, kind) : JNI_FALSE;
    (*env)->DeleteLocalRef(env, c);
    return result == JNI_TRUE;
}}
JNIEXPORT jint JNICALL Java_org_tick_generated_MainActivity_nativeAction(JNIEnv *env, jobject self, jint action, jint value) {{
    JNIEnv *old_env = active_env;
    jobject old_activity = active_activity;
    active_env = env;
    active_activity = self;
    int32_t result = value;
    switch (action) {{
{cases}
    default: break;
    }}
    active_activity = old_activity;
    active_env = old_env;
    return result;
}}
'''

def generate(root):
    meta=metadata(root)
    read_source(root/"app.tk")
    compose=Compose(meta)
    body=compose.emit(Parser(read_source(root/"app.gld")).parse(),5)
    build=root/"build"
    require(not build.is_symlink(),"build directory may not be a symlink")
    build.mkdir(exist_ok=True)
    target=build/"android"
    require(not target.is_symlink() and (not target.exists() or (target/MARK).is_file() and not (target/MARK).is_symlink()),"refusing to overwrite unmanaged build/android")
    with tempfile.TemporaryDirectory(prefix=".android-",dir=build) as tmp:
        output=Path(tmp)/"project"
        put(output/MARK,"Tick Android generated project\n")
        put(output/"settings.gradle.kts",'''pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS); repositories { google(); mavenCentral() } }
rootProject.name = "TickAndroid"
include(":app")
''')
        put(output/"gradle.properties","android.useAndroidX=true\norg.gradle.jvmargs=-Xmx2048m -Dfile.encoding=UTF-8\n")
        put(output/"app/build.gradle.kts",f'''plugins {{
    id("com.android.application") version "8.7.3"
    id("org.jetbrains.kotlin.android") version "2.0.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21"
}}
android {{
    namespace = "{APP_NS}"
    compileSdk = {SDK_API}
    defaultConfig {{
        applicationId = "{meta['package']}"
        minSdk = 26
        targetSdk = {SDK_API}
        versionCode = 1
        versionName = "1.0"
        ndk {{ abiFilters += setOf({", ".join(q(abi) for abi in meta["abis"])}) }}
    }}
    buildFeatures {{ compose = true }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }}
    kotlinOptions {{ jvmTarget = "17" }}
}}
dependencies {{
    implementation("androidx.activity:activity-compose:1.10.0")
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.foundation:foundation")
}}
''')
        uri="http://schemas.android.com/apk/res/android"
        ET.register_namespace("android",uri)
        a=lambda key: "{"+uri+"}"+key
        manifest=ET.Element("manifest")
        for permission in meta["permissions"]:
            ET.SubElement(manifest,"uses-permission",{a("name"):PERMISSIONS[permission][0]})
        application=ET.SubElement(manifest,"application",{a("label"):"@string/app_name",a("theme"):"@android:style/Theme.Material.Light.NoActionBar",a("allowBackup"):"false"})
        activity=ET.SubElement(application,"activity",{a("name"):APP_NS+".MainActivity",a("exported"):"true"})
        intent=ET.SubElement(activity,"intent-filter")
        ET.SubElement(intent,"action",{a("name"):"android.intent.action.MAIN"})
        ET.SubElement(intent,"category",{a("name"):"android.intent.category.LAUNCHER"})
        put(output/"app/src/main/AndroidManifest.xml",ET.tostring(manifest,encoding="unicode"))
        resources=ET.Element("resources")
        label=ET.SubElement(resources,"string",{"name":"app_name"})
        # Android resource syntax requires escaping independently of XML.
        label.text='"'+meta["name"].replace("\\","\\\\").replace('"','\\"').replace("\n","\\n")+'"'
        put(output/"app/src/main/res/values/strings.xml",ET.tostring(resources,encoding="unicode"))
        put(output/"app/src/main/java/org/tick/generated/MainActivity.kt",kotlin_source(meta,body))
        put(output/"bridge.c",bridge_source(compose.actions))
        put(output/"entry.tk",tick_entry(compose.actions))
        put(output/"exports.map","{ global: Java_org_tick_generated_MainActivity_nativeAction; local: *; };\n")
        put(output/"actions.json",json.dumps(compose.actions,indent=2)+"\n")
        if target.exists():
            backup=Path(tmp)/"previous"
            target.rename(backup)
            try:
                output.rename(target)
            except BaseException:
                backup.rename(target)
                raise
        else:
            output.rename(target)
    print(f"Generated {target} (Material 3; no handwritten Kotlin required)")
    return meta,target

def sdk_dir():
    return Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or Path.home()/"Android/Sdk").expanduser().resolve()

def toolchain():
    sdk=sdk_dir()
    gradle=os.environ.get("TICK_GRADLE") or shutil.which("gradle")
    java=os.environ.get("JAVA_HOME")
    javac=Path(java)/"bin/javac" if java else shutil.which("javac")
    ndk=sdk/"ndk"/NDK/"toolchains/llvm/prebuilt/linux-x86_64/bin"
    missing=[]
    if not javac or not Path(javac).is_file(): missing.append("JDK 17 (or compatible; javac)")
    if not gradle or not Path(gradle).is_file(): missing.append(f"Gradle {GRADLE} (set TICK_GRADLE)")
    if not (sdk/f"platforms/android-{SDK_API}/android.jar").is_file(): missing.append(f"platforms;android-{SDK_API}")
    if not (sdk/"build-tools/35.0.0/aapt2").is_file(): missing.append("build-tools;35.0.0")
    if not (sdk/"platform-tools/adb").is_file(): missing.append("platform-tools")
    if not all((ndk/f"{prefix}26-clang").is_file() for _,prefix in ABIS.values()): missing.append("ndk;"+NDK)
    return sdk,gradle,ndk,missing

def doctor():
    sdk,gradle,ndk,missing=toolchain()
    print(f"Android SDK: {sdk}")
    print(f"Gradle: {gradle or 'not found'}")
    for item in missing: print(f"Missing: {item}")
    if missing:
        print("Run tick android setup to install SDK packages after confirmation. Install JDK and Gradle if absent.")
    else: print("Required tool files found; actual build remains the final check.")
    return bool(missing)

def setup():
    sdk,_,_,missing=toolchain()
    if not missing:
        print("Android tooling is already present")
        return 0
    sdkmanager=sdk/"cmdline-tools/latest/bin/sdkmanager"
    if not sdkmanager.is_file():
        print("Install Android SDK command-line tools from https://developer.android.com/studio#command-line-tools-only")
        print(f"Extract to {sdk}/cmdline-tools/latest; install JDK 17 and Gradle {GRADLE} separately.")
        return 1
    packages=[p for p in missing if p.startswith(("platforms;","build-tools;","ndk;")) or p=="platform-tools"]
    if packages:
        print("SDK packages to download: "+", ".join(packages))
        if not sys.stdin.isatty() or input("Install these SDK packages? [y/N] ").lower()!="y":
            print("Not installed; approval required."); return 1
        subprocess.run([str(sdkmanager),"--sdk_root="+str(sdk),*packages],check=True)
    return int(doctor())

def run(args,cwd=None,env=None):
    subprocess.run([str(a) for a in args],cwd=cwd,env=env,check=True)

def build(root,bundle=False,deploy=False):
    sdk,gradle,ndk,missing=toolchain()
    if missing:
        doctor()
        raise Error("Android build prerequisites missing; run tick android setup")
    ver=subprocess.run([gradle,"--version"],check=True,capture_output=True,text=True).stdout
    require(re.search(r"(?m)^Gradle 8\.9(?:\s|$)",ver),f"Gradle {GRADLE} is required; set TICK_GRADLE")
    meta,target=generate(root)
    compiler=os.environ.get("TICK_ANDROID_COMPILER")
    require(compiler and Path(compiler).is_file(),"run through the Tick compiler")
    # Relative project imports resolve next to app.tk; keep the generated
    # source in a private temporary file and remove it on success or failure.
    with tempfile.NamedTemporaryFile(mode="w",encoding="utf-8",suffix=".tk",prefix=".tick-android-",dir=root) as entry:
        entry.write((target/"entry.tk").read_text()); entry.flush()
        for abi in meta["abis"]:
            triple,prefix=ABIS[abi]
            obj=target/f"{abi}.o"
            out=target/"app/src/main/jniLibs"/abi/"libtickapp.so"
            out.parent.mkdir(parents=True)
            run([compiler,"emit-library-object",entry.name,obj,"--target",triple],cwd=root)
            run([ndk/f"{prefix}26-clang","-std=c11","-fPIC","-shared","-Wl,--no-undefined","-Wl,-z,max-page-size=16384",
                 "-Wl,--version-script="+str(target/"exports.map"),target/"bridge.c",obj,"-o",out])
    env={**os.environ,"ANDROID_HOME":str(sdk),"ANDROID_SDK_ROOT":str(sdk)}
    run([gradle,"--no-daemon",":app:bundleDebug" if bundle else ":app:assembleDebug"],cwd=target,env=env)
    artifact=target/("app/build/outputs/bundle/debug/app-debug.aab" if bundle else "app/build/outputs/apk/debug/app-debug.apk")
    require(artifact.is_file(),"Gradle did not produce the requested artifact")
    print(f"Built {artifact}")
    if deploy:
        adb=sdk/"platform-tools/adb"
        run([adb,"install","-r",artifact])
        run([adb,"shell","am","start","-n",meta["package"]+"/"+APP_NS+".MainActivity"])
    return 0

def scaffold(path):
    require(IDENT.fullmatch(path.name.replace("-","_")),"choose a simple app directory name")
    require(not path.exists() and not path.is_symlink(),"choose a new app directory")
    path.mkdir()
    package="com.example."+path.name.lower().replace("-","_")
    put(path/"android.json",json.dumps({"package":package,"name":path.name,"permissions":[],"bindings":{"count":0}},indent=2)+"\n")
    put(path/"app.gld",'''Column {
    padding: 24
    gap: 16
    Heading { text: "Hello, Tick!" }
    Text { text: $count }
    PrimaryButton { text: "Add"; on-click: "increment" }
}
''')
    put(path/"app.tk",'''use std.android

public fn increment(value: i32): i32 {
    return checked_add(value,1) else value
}
''')
    put(path/".gitignore","build/\n.gradle/\n")
    print(f"Created {path}; cd into it and run tick build --android")

def main(argv=None):
    args=list(sys.argv[1:] if argv is None else argv)
    require(args,"missing Android command")
    command=args.pop(0)
    if command=="android":
        require(args,"usage: tick android doctor|setup|generate")
        command=args.pop(0)
        require(command in ("doctor","setup","generate"),"unknown Android command")
    else:
        require(args.count("--android")==1,"expected --android")
        args.remove("--android")
    if command=="doctor":
        require(not args,"doctor takes no arguments")
        return int(doctor())
    if command=="setup":
        require(not args,"setup takes no arguments")
        return setup()
    if command=="new":
        require(len(args)==1,"usage: tick new NAME --android")
        scaffold(Path(args[0]).resolve()); return 0
    bundle="--bundle" in args
    if bundle: args.remove("--bundle")
    require(len(args)<=1 and (not args or not args[0].startswith("-")),"expected optional project directory")
    root=Path(args[0] if args else ".").resolve()
    if command=="generate":
        require(not bundle,"--bundle is for build")
        generate(root); return 0
    require(command in ("build","run") and not (bundle and command=="run"),"invalid Android command")
    return build(root,bundle,command=="run")

if __name__=="__main__":
    try:
        sys.exit(main())
    except (Error,OSError,ValueError,subprocess.CalledProcessError) as exc:
        print(f"error[E_ANDROID]: {exc}",file=sys.stderr)
        sys.exit(1)

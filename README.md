# Tick — 1.0.0-beta.2 development

**A native, self-hosted systems programming language.**

[Website](https://mozyk96.github.io/tick/) · [Discussions](https://github.com/mozyk96/tick/discussions) · [Get the Linux SDK](https://github.com/mozyk96/tick/tree/linux-x86_64) · [Installation](INSTALL.md) · [Language guide](docs/SPEC.md) · [SDK](docs/SDK.md) · [Examples](examples) · [Contributing](CONTRIBUTING.md)

```text
fn main() {
    print("Hello, Tick!")
}
```

## Build Tick from source

This branch contains buildable development [checkpoints](CHECKPOINTS.md) for beta.2. The latest packaged SDK is beta.1. The [agent handoff](AGENT_HANDOFF.md) defines the active development plan.

The historical 1.0.0–2.0.0 series remains available as **Legacy / Experimental**. The restarted 1.0.0-beta series focuses on language consistency and toolchain quality. See [the release plan](docs/ROADMAP.md) and [changelog](CHANGELOG.md).
Experimental target and language limitations are documented in [the release notes](RELEASE_2.0.0.md).

```sh
sh bootstrap/bootstrap.sh --dev
export TICK_STDLIB="$PWD/stdlib"
build/tick --help
```

For the current language, Glide window API, async, REPL, WebAssembly,
and release verification status, see [Tick 2.0](docs/TICK_2_0.md).

```tick
use std.glide.app as glide

fn main() {
    return glide.run("Side", width: 1000, height: 700, backend: "vulkan")
}
```

The local development-candidate gate is
`bash bootstrap/verify_2x_candidate.sh --package`. It does not publish
a release or replace the verified seed.

## Install the Linux SDK

Download the [Linux x86-64 1.0.0-beta.1 archive](https://raw.githubusercontent.com/mozyk96/tick/linux-x86_64/Tick-1.0.0-beta.1-Linux-x86_64.tar.gz) and verify its [SHA-256](https://github.com/mozyk96/tick/blob/linux-x86_64/sdk-v1-channel.txt).

```sh
tar -xzf Tick-1.0.0-beta.1-Linux-x86_64.tar.gz
sh Tick-Setup/install.sh
```

The first beta requires explicit installation through Setup. The legacy updater stays on the historical channel; the new SDK uses separate release metadata.

Open a new shell and create your first project:

```sh
tick --version
tick new hello
cd hello
tick run --release
```

Linux x86-64 with glibc 2.34+ is the verified reference host. A system C linker is required for native application builds. See [platform requirements and limitations](INSTALL.md).

## What makes Tick different?

Tick is a native, self-hosted systems programming language built around
checked arithmetic, explicit resource ownership, UTF-8 text and direct
native object generation. The compiler and SDK are written in Tick;
small platform adapters bridge operating-system and graphics APIs.

- **Language:** generics, methods, lexical memory checks, checked conversions,
  native C interoperability, scoped files, sockets and mappings, atomics and
  low-level primitives.
- **SDK:** file and network I/O, cryptography, JSON/TOML/TKC, collections,
  binary streams, Math (including exact polynomial identities), 2D/3D rigid-body Phys, DEFLATE and ZIP32 archives.
- **TLGP:** portable raster graphics and native GPU-backed 2D windows,
  Unicode text, shader effects, liquid glass, indexed 3D meshes with CPU or
  native OpenGL depth testing; Vulkan/DirectX mesh paths await runtime validation.
- **Glide 2.0:** native Tick UI on TLGP: GLD layouts, buttons, controls, bindings,
  hot reload, physical interaction motion, keyframes, keyboard navigation, editable Unicode fields, system clipboard and virtual scroll lists.
- **Packages:** versioned .tkl sources/native objects, reproducible pins and
  digests, GitHub installation, and an append-only community index format.
- **Setup:** native Glide installation UI and a shared verified CLI backend.

**The future stable Tick 1.0.0 will establish the 1.x API baseline.**
See [2.0.0 changes](RELEASE_2.0.0.md), [1.3.0 changes](RELEASE_1.3.0.md), [1.2.0 changes](RELEASE_1.2.0.md), [1.1.4 changes](RELEASE_1.1.4.md), [1.1.3 changes](RELEASE_1.1.3.md), [1.1.2 changes](RELEASE_1.1.2.md), [1.1.1 changes](RELEASE_1.1.1.md) and [1.1.0 changes](RELEASE_1.1.0.md) and [Linux downloads](https://github.com/mozyk96/tick/tree/linux-x86_64).
Linux x86-64 is the verified reference host. Physical Vulkan, native
Windows DirectX and additional hosted architectures require separate runtime
verification. Read [known limits](KNOWN_ISSUES.md) and the
[compatibility policy](docs/COMPATIBILITY.md).

Start with the [SDK guide](docs/SDK.md), [API reference](docs/API.md),
[language specification](docs/SPEC.md), [installation guide](INSTALL.md),
and [registry guide](registry/README.md). Offline HTML is generated from the
current Markdown references.

Run `bin/glide demo` to try the [Glide 2.0 dock controls](docs/SDK.md#glide-20-for-tick-11-on-linux-x86-64). The demo uses Linux OpenGL and librsvg.

## Experimental Android development

Write Glide UI and Tick logic; the Android build driver generates Material 3 Compose and JNI. See the [Android preview guide](docs/ANDROID.md). Real APK/device testing is pending.

## Experimental kernel development

The development checkout includes a restricted AMD64 bare-metal object mode and a Limine ELF build command. See the [kernel guide in English and Ukrainian](docs/KERNEL.md). The 1.2.0 SDK ships this feature as experimental; real VM boot and privileged runtime verification remain pending.

## Implementation and verification

Tick is not a C transpiler or an LLVM wrapper. The compiler sources in
`bootstrap/*.tk` implement the frontend, IR, optimizations and native
x86-64/i686/AArch64 object emission. The SDK is in `stdlib/*.tk`.
C/C++ adapters supply platform and graphics interfaces; Python and shell
scripts support testing, package management, Android tooling and distribution.
The repository's language bar is not a reliable measurement of .tk source.

Count tracked source lines directly (including blanks and comments):

```sh
git ls-files -z '*.tk' | xargs -0 wc -l | tail -1
git ls-files -z 'bootstrap/*.tk' | xargs -0 wc -l | tail -1
git ls-files -z 'stdlib/*.tk' | xargs -0 wc -l | tail -1
```

At the 1.3.0 release the Linux AMD64 compiler was bootstrapped from a
verified seed, with seed == stage1 == stage2. The reference linker is Debian
13 GCC 14.2 with GNU ld and matching startup objects, not Zig. The release
passed 142 native integration tests (4 skipped); setup installation, upgrade
and rollback were tested separately. Current AArch64/Windows hosted fixed
points and Android device execution are not established by those tests.
Version numbers track the project's compatibility baseline, not maturity
equivalent to a long-established production compiler.

## Build and use

The source checkout launcher `bin/tick` verifies and unpacks the native seed
on first use (requires zstd). The installed SDK contains the native ELF directly.

On x86-64 GNU/Linux, follow the [bootstrap setup](bootstrap/README.md).
The fixed point requires zstd, GNU utilities and the same linker used
for the seed (the system `cc` with the deterministic seed-linker wrapper). Ordinary builds need a linker driver
for the selected target.

```sh
sh bootstrap/bootstrap.sh
export TICK_STDLIB="$PWD/stdlib"
build/tick doctor
build/tick new hello
cd hello
../build/tick run --release
```

Or compile a single file:

```sh
./build/tick check example.tk
./build/tick build example.tk -o example
./example
```

```tick
fn increment(value: u8): u8 {
    if value < 255 {
        return value + 1
    }
    return value
}

fn main() {
    print(increment(41))
}
```

Tick verifies integer arithmetic before native code generation. It emits
x86 and AArch64 instruction bytes into ELF or COFF objects. A system linker
links the executable. Linux x86-64 runs natively. Linux AArch64 and i686
were tested under QEMU, and Windows x86-64 and i686 under Wine. The i686
backends support a narrower type set. See the [target matrix](docs/TARGETS.md)
for exact limits and cross-linker setup.

```sh
./build/tick build example.tk --target x86_64-pc-windows-gnu -o example.exe
./build/tick build example.tk --cpu znver3 --sccp --tail-call --fast-div --explain-opt
```

For development, use Python 3.11 or later and GNU binutils to run the
[native tests](bootstrap/README.md#native-tests). The compiler writes
native objects directly.

```sh
python3 -B tests/run_tests.py
bootstrap/verify_compiler_phase.sh build/tick
python3 docs/render.py --check
```

See the [language specification](docs/SPEC.md), [compiler design](docs/COMPILER.md),
[optimizations](docs/OPTIMIZATIONS.md),
[safety rules](docs/SAFETY.md), [memory model](docs/MEMORY.md),
[TKC format](docs/TKC.md), [SDK](docs/SDK.md), [roadmap](docs/ROADMAP.md), and
[development status](DEVELOPMENT_STATUS.md).


## Native Glide on Linux Wayland

Install the system Vulkan loader, GPU Vulkan ICD, EGL/OpenGL ES, Wayland client/egl, Pango and Cairo
runtime libraries and a C compiler. The optional platform adapter is linked
only into graphical programs; Tick's native compiler and portable SDK
continue to work without these graphics libraries.

```sh
bin/glide check examples/window.gld
bin/glide run examples/window.gld
bin/glide run examples/window.gld --fps 120
bin/glide run examples/window.gld --effect aurora examples/aurora.glsl
```

The native app prefers Vulkan in auto mode, falling back to EGL if Vulkan initialization fails or only a software Vulkan device is found while hardware is required. Hardware rendering is required by default; `--software` permits software rendering. Custom Vulkan effects require libshaderc; built-in effects use bundled SPIR-V.
Run `python3 bootstrap/verify_tlgp_wayland.py` for graphics/shader and Wayland
protocol integration tests (requires libwayland-server for the isolated test
compositor). See [native graphics](docs/SDK.md#native-wayland-and-gpu).

### Component kit and project targets

`bin/glide gpus` lists PCI render adapters; `bin/glide run examples/kit.gld
--backend opengl --gpu low --quality low --theme light` uses the UI kit.
See SDK.md for GPU policy limitations and custom palettes. `build.targets`
in project.tkc builds multiple native targets with the appropriate linkers.
For automatic graphics linking see examples/glide-project. Explicit Vulkan:
```sh
bin/glide run examples/kit.gld --backend vulkan --gpu high
python3 bootstrap/verify_tlgp_vulkan.py
```
The experimental Win64 DirectX adapter provides DX11 and DX12 (D3D11On12).
Build with a recent MinGW-w64 C++ toolchain:
```sh
sh bootstrap/build_tlgp_windows.sh examples/directx-project build/directx.exe
```
The portable Glide runner can also be built for Win64:
```sh
sh bootstrap/build_tlgp_windows.sh examples/glide-windows build/glide.exe
```
Run `glide.exe examples/kit.gld` or supply `examples/aurora.hlsl` as the
second argument for a custom effect. Set TLGP_BACKEND=dx11 or dx12 before
launch to select the API. DX10 is not supported. No Vulkan ICD or Windows toolchain was available on
the current development host: Vulkan shader compilation and Windows COFF output
were checked, but actual Vulkan rendering and Windows adapter compilation
and execution remain unverified.

### Tick 1.1.1 / Glide 2.0

```sh
tick --update
tick libraries
tick update glide
tick update --all
tick outdated
glide --version
```

See [release notes](RELEASE_1.1.1.md) for independent SDK library updates and rollback.

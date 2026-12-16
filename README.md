# Tick 1.0.0-rc.1

Tick is a native systems language with a self-hosted compiler and the TKC
configuration format. The [RC.2 development checkpoint](RC2_PROGRESS.md)
uses verified native seeds and retains the RC.1 language and version.

RC.1 adds [generic functions and structures](docs/SPEC.md#generics),
[methods](docs/SPEC.md#methods), [native worker batches](docs/SDK.md#workers-and-stream-transfer),
[source packages](docs/SDK.md#source-packages) and [Smart Build](docs/SDK.md#smart-build).
See the [release checklist](RC1_CHECKLIST.md) for local verification.

The [SDK guide](docs/SDK.md), [standard-library reference](docs/API.md)
and [offline HTML](docs/API.html) include runnable file, hardware and
HTTP examples. See [release verification](DEVELOPMENT_STATUS.md) and
[platform limits](KNOWN_ISSUES.md).

## Build and use

On x86-64 GNU/Linux, follow the [bootstrap setup](bootstrap/README.md).
The fixed point requires zstd, GNU utilities and the same linker used
for the seed (Zig 0.17.1 as `cc`). Ordinary builds need a linker driver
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

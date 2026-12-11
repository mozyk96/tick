# Tick 1.0.0-beta.4

Tick is a native systems-language project. This repository contains the Rust
bootstrap compiler and a standalone implementation of the TKC configuration
format. The beta milestone implements a subset of the language: unsupported
constructs are errors, not instructions to fall back to another language or
execution engine.

## Build and use

On x86-64 GNU/Linux, use stable Rust 1.97 or later and a `cc` linker driver
with the system glibc development files:

```sh
cargo build --locked
cargo install --path . --locked
tick doctor
tick new hello
cd hello
tick run --release
```

Or compile a single file:

```sh
tick check example.tk
tick build example.tk -o example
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
x86 and AArch64 instruction bytes into ELF or COFF objects; a system linker
links the executable. Linux x86-64 runs natively; Linux AArch64 and i686
were tested under QEMU, and Windows x86-64 and i686 under Wine. The i686
backends support a narrower type set. See the [target matrix](docs/TARGETS.md)
for exact limits and cross-linker setup.

```sh
tick build example.tk --target x86_64-pc-windows-gnu -o example.exe
tick build example.tk --cpu znver3 --sccp --tail-call --fast-div --explain-opt
```

The default build has no Cargo dependencies. To compare with
the beta.1 backend, build with `--features cranelift-reference` and select
`tick build --backend cranelift`.
There is no source transpilation, interpreter, VM, or garbage collector.

For development:

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

See the [language specification](docs/SPEC.md), [compiler design](docs/COMPILER.md),
[optimizations](docs/OPTIMIZATIONS.md),
[safety rules](docs/SAFETY.md), [memory model](docs/MEMORY.md),
[TKC format](docs/TKC.md), [SDK](docs/SDK.md), [roadmap](docs/ROADMAP.md), and
[development status](DEVELOPMENT_STATUS.md).

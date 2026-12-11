# Tick 1.0.0-beta.2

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

Tick verifies integer arithmetic before native code generation. The backend
emits x86-64 bytes and a relocatable ELF object directly; `cc` links it into
an executable. The default build has no Cargo dependencies. To compare with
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
[safety rules](docs/SAFETY.md), [memory model](docs/MEMORY.md),
[TKC format](docs/TKC.md), [SDK](docs/SDK.md), [roadmap](docs/ROADMAP.md), and
[development status](DEVELOPMENT_STATUS.md).

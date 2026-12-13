# Known issues

Maintain this list across releases. Linux x86-64 and Windows x86-64
are the beta.4 release priorities. Secondary backends remain available
with the limitations below.

## i686 managed text is rejected

Affected targets are `i686-unknown-linux-gnu` and
`i686-pc-windows-gnu` in the Tick-written compiler. Programs that
require owned text, including those that call `arg_at` or
`text_from_utf8`, fail during object emission. Managed text fields in
records and arrays depend on that same runtime. Static text views are
supported.

Save this as `managed-args.tk`.

```tick
fn main(): i32 {
    let value = arg_at(0) else { return 1 }
    print(value)
    return 0
}
```

Use a native Tick bootstrap compiler to reproduce the diagnostic.
Object emission requires no target linker or emulator.

```sh
tick emit-object managed-args.tk managed-linux.o --target i686-unknown-linux-gnu
tick emit-object managed-args.tk managed-windows.o --target i686-pc-windows-gnu
```

Both commands report `E_BACKEND: managed text is not implemented on
i686`. The guard is in [the i686 object emitter](bootstrap/i686_native.tk).
[Program lowering](bootstrap/lower_program.tk) propagates the managed-text
requirement through `ir::Program.heap_text`. The x86-64 ownership and
runtime implementation is in [x86_text.tk](bootstrap/x86_text.tk) and
[x86_runtime.tk](bootstrap/x86_runtime.tk).

## i686 scalar and self-hosting limits

The same i686 targets reject explicit `i64`, `u64`, and `f64` and
their optional forms. To reproduce, emit an i686 object for this program.

```tick
fn main(): i32 {
    let value: u64 = 1
    return i32(value)
}
```

This limit also prevents compiling
`bootstrap/compiler.tk` for an i686 host because the compiler uses
`u64`. The compiler's target-specific diagnostics and backend selection
are in [compiler.tk](bootstrap/compiler.tk).

## Other secondary targets

Linux AArch64 has an ELF backend and QEMU-verified self-compilation.
Target-specific optimization coverage is partial. Linux ARM32 and
Windows ARM64 have no backends. An explicit ARM32 Linux or ARM64 Windows
target passed to `tick build` is rejected by the target selector in
[compiler.tk](bootstrap/compiler.tk).

See [target support](docs/TARGETS.md) for target names, CPU requirements,
and the execution environments used for verification.

## Native sharing and resource ownership

The semaphore API requires the caller to keep the handle alive until
all waits have completed. Tick does not yet expose safe native thread
creation or mutable sharing across threads. Array loans and the
existing frame-owned resource slots do not establish data-race
freedom across native callbacks.

Filesystem streams use explicit close and a non-escaping frame slot.
Keep the slot opaque to application code and close it on every exit
path. The language does not automatically close it at scope exit.

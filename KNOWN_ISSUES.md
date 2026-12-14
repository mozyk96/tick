# Known issues

## RC.1 verification boundary

Linux x86-64 ran natively. Windows x86-64 ran under Wine with both
cross-linking and Windows-hosted linking. Before stable 1.0.0, repeat the Win64
bootstrap and object comparisons on native Windows. Check Unicode
console and path handling, filesystem permissions and sharing, inherited
temporary-directory ACLs, process termination, worker and socket cleanup,
IPv6, system trust and hostname rejection with the installed curl provider.
Compare hardware results against native processor groups, physical
memory, disk quotas, multi-adapter displays and battery readings.
The Windows-hosted Linux link probe used an external Windows linker
with access to Linux startup objects and libc. It covers one executable.
RC.1 checked hello object emission for Linux AArch64 and both i686 targets.
Their execution and self-hosting results below are historical.

## Language and tools

- Generic functions and structures require one or two explicit simple
  arguments. Direct imports accept scalar arguments including text. Use
  concrete local records within their defining module. Type inference for
  generic calls, constraints, arbitrary nested arguments and generic C ABI
  exports remain outside [this subset](docs/SPEC.md#generics). Bodies
  receive semantic checks when instantiated. Exercise public templates
  with representative types in the library's tests.
- Method calls accept local record bindings and the short file-open form.
  Use ordinary calls for computed receivers. A matching module qualifier
  takes precedence. Use the native compiler for RC.1 language additions.
- Source packages contain a single module. Install dependencies explicitly,
  including transitive packages. One exact pin per name is supported.
  There is no registry solver. Packing and adding compressed source requires
  a trusted zstd executable. Existing three-field native pins lack a digest
  until the dependency is added again.
- Smart Build schedules independent compiler processes in batches. A
  changed source invalidates the entire affected program. The opt-in cache
  skips package builds and has no automatic eviction. Use private cache
  paths and remove outdated entries when appropriate. Concurrent jobs
  sharing a build directory may log a directory reservation collision
  before selecting another output slot.

## HTTP and hardware limits

The HTTP client requires a trusted curl executable at runtime. A client
batch can reuse connections. Separate invocations have separate caches.
The server accepts HTTP/1.1 origin-form requests with UTF-8 header lines,
plus the OPTIONS asterisk form. Request bodies are bounded in memory.
Streaming uploads and downloads on the client use files. HTTPS service
requires a separate maintained TLS endpoint on a trusted local hop.
See the [transport setup](docs/SDK.md#http-and-https) for the tested
stunnel configuration. No TLS dependency is required to compile Tick.

Hardware snapshots reflect information exposed by the host. Wine
may expose virtual devices. Windows physical core count and dedicated
GPU memory, and unavailable Linux sensors, are optional. CPU counts
and physical RAM can exceed process or container limits.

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
all waits have completed. Worker entry points take a scalar and return
a 32-bit status. The SDK supports [stream transfer](docs/SDK.md#workers-and-stream-transfer)
by invalidating the sender slot and restoring it on a failed start.
The worker must close the handle even when an operation fails. General
transfers of ownership and mutable sharing
across threads remain deferred. Array loans and the
existing frame-owned resource slots do not establish data-race
freedom across native callbacks.

Filesystem streams use explicit close and a non-escaping frame slot.
Keep the slot opaque to application code and close it on every exit
path. The language does not automatically close it at scope exit.

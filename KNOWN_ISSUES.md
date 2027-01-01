# Known issues

## Restarted 1.0 beta line

- Beta.2 development checkpoints provide bounded diagnostics for independent, balanced top-level declarations and independent native function bodies. Lexical recovery is limited to unterminated quoted literals. Unbalanced delimiters, semantic declaration errors, and range checks still stop the affected phase. No partial program is emitted.
- The 2.0.0 hardware report verified Vulkan on one NVIDIA GTX 1650 under Wayland, not all GPU configurations.
- The historical release channel is separate. Initial migration must be explicit using the new Setup installer.

## Tick 2.0.0 release boundaries

- The Linux AMD64 compiler self-hosts to a stage1/stage2 fixed point.
- Linux AMD64, software EGL, installed SDK and dynamic Glide window sessions
  have local regression coverage. Physical Vulkan, native Windows,
  cross-host bootstraps and strict release prerequisites remain unverified.
- Async functions use native scalar coroutine frames; nested suspension,
  managed frames and cancellation-aware resource cleanup are not implemented.
- Freestanding WebAssembly supports scalar host imports/exports but not
  linear-memory values, WASI or native system operations.
- Literal-default parameter inference is not unannotated polymorphism;
  recursive/generic result inference still has limitations.
- See [the 2.0 checkpoint](docs/TICK_2_0.md) for the feature scope.

## SDK development boundaries (historical 1.x and ongoing)

- Linux Wayland and software EGL are tested. Physical Vulkan and native Windows DirectX/Setup still require runtime verification.
- Phys provides translational and angular 2D/3D bodies (circles/spheres and oriented boxes) with distance joints. General mesh collision, multi-point manifolds, continuous collision detection and other joint varieties are not implemented.
- TLGP supports indexed opaque meshes, transforms, flat lighting, and native OpenGL depth testing. Vulkan/DirectX compute mesh paths are implemented but await runtime verification; textures and advanced materials are not implemented.
- Glide has layout, physical motion, keyframes and keyboard focus; bound Unicode text input, pointer selection, caret, system text clipboard and whole-row virtual scroll lists are available. IME, grapheme-aware editing, pixel-level scrolling and platform accessibility are pending.
- ZIP32 supports stored/deflated entries, directories, comments and streaming data descriptors; ZIP64, encryption and split archives are not supported. The fixed-Huffman compressor favors bounded time rather than optimal compression.
- The package index is local, append-only and not published; no dependency solver.

The following sections preserve earlier RC context.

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

- Generic functions and structures now support inferred parameters, explicit
  tuples, nested shapes, and scalar and qualified aggregate result evidence
  across direct and transitive return types. More complex signatures may
  require explicit arguments. Generic C ABI exports and constraints are not supported.
  Bodies receive semantic checks when instantiated; public templates should
  be exercised with representative concrete types.
- Method calls accept local record bindings and the short file-open form.
  Use ordinary calls for computed receivers. A matching module qualifier
  takes precedence. Use the native compiler for RC.2 language additions.
- Source packages contain a single module. Install dependencies explicitly,
  including transitive packages. One exact pin per name is supported.
  The explicit registry index does not include a dependency solver. Packing and adding compressed source requires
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

## i686 and AArch64 runtime verification pending

The current RC.3 compiler emits objects with owned UTF-8 text, interpolation,
`arg_at`, `text_from_utf8`, reference-counted records and array elements,
and managed typed variadics on these targets. Both i686 targets emit scalar
C imports, exports and function pointers with integer and f32 values; AArch64
also supports scalar f64. C aggregate imports, exports and indirect calls
emit on those targets for representable layouts. Unrepresentable C scalar
and variadic arguments are rejected explicitly.
Hosted execution and allocation-failure verification remain necessary:
object emission alone is not runtime conformance.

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
Keep the slot opaque to application code. The SDK provides explicit
`defer` cleanup guards for streams, scoped semaphores, workers, child
processes, sockets, anonymous virtual-memory mappings and graphics resources.
Whole-slot copying is rejected for fixed frame arrays. Short-form file streams are implicitly closed and reject direct array
operations. Explicit resource slots still need registered cleanup; the
compiler cannot prevent forging or copying their individual implementation
words or prove arbitrary cross-thread resource ownership.


## RC.3 graphics and SDK limitations

- The optional native backend implements Linux x86-64 Wayland xdg-shell v1,
  Vulkan compute and EGL/OpenGL ES 2 rendering, pointer and raw keyboard events, system Unicode
  shaping, GPU-composited text masks, rounded rectangles, gradients, shadows,
  simple blur/glass and custom GLSL fragment effects. The experimental Win64
  adapter provides DX11/DX12 via D3D11On12; no WGPU, X11 or DX10. Vulkan
  shader compilation was tested, but no Vulkan ICD was available for
  execution. Windows adapter compilation and execution need MinGW/Windows.
  The render and event APIs
  are confined to the first thread that uses the native backend.
- The isolated Wayland protocol compositor, EGL framebuffer readback, GLD
  controls, and full demo were executed. Mesa llvmpipe was used in the test
  environment; actual GPU hardware and a production KDE/GNOME compositor
  require separate execution. Hardware detection checks the EGL renderer
  string and rejects recognized software renderers by default.
- Native text uses Pango/Cairo for shaping and raster coverage and a bounded
  GPU texture cache. The core scene/effects use GPU API draws. Platform IME,
  grapheme-aware editing, accessibility, fractional DPI, drag/drop,
  complete original Glide components/imports/styles/themes/loops/conditions,
  full Liquid Glass optics and WGSL compatibility are not implemented.
  Custom shader fragments use GLSL ES (Linux, restricted subset for Vulkan)
  or HLSL (Windows), not the original WGSL.
- The Linux platform bridge is C linked against Linux system libraries because the
  current Tick C ABI offers fixed byte references, not general typed C
  pointers, OS callback types or opaque native handles. Layout, .gld parsing, UI rendering policy, state and
  event dispatch remain Tick; portable TLGP remains pure Tick.
- SDK-private runtime intrinsics are restricted for ordinary project
  modules. Bounded compiler host operations remain exceptions; the SDK
  directory must be trusted. General resource ownership and cross-thread proof remain incomplete.
- Bundled RC.1 cross seeds are historical, not reproducibility evidence for
  RC.3. Native Linux x86-64 is the current RC.4 seed.


## RC.4 verification boundaries

AMD64 C byte references are bounded by their declared static extent and
checked at Tick call sites; C export entry guards trap null, wrapping,
and overlapping exclusive ranges. The compiler cannot establish arbitrary
foreign address mapping or initialization; C remains trusted.
The freestanding sample links without CRT/libc or unresolved symbols,
but Linux process execution of an isolated module is not a booted kernel.
The optional x86-64 assembly bridge and `std.mem.raw` support trusted
mapped-memory access (including MMIO), fences, atomics and Linux user-mode
syscalls. Optional separate bridges provide scoped anonymous mappings and
privileged x86-64 kernel operations. Language-level pointer syntax, arbitrary
mapping/lifetime proofs, actual kernel module/privileged runtime validation
and complete low-level ownership remain open.
The Win64 adapter source and generated COFF are not equivalent to a
verified Windows executable. Physical Vulkan and DirectX execution and
native Windows compiler reproduction remain verification gates for declaring
those platforms fully supported. They are experimental in the 1.0.0 package.

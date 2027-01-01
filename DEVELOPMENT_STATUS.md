# Tick development history

For current work see the [beta.2 development checkpoints](CHECKPOINTS.md),
[restarted roadmap](docs/ROADMAP.md) and [native bootstrap](bootstrap/README.md).
The historical release records below describe their respective tags.

## Tick 1.0.0 development (not published)

The development tree contains native Tick Math vectors, numerical formula
checks, exact polynomial identities and quaternion math; angular 2D/3D rigid bodies and analytic springs;
Glide keyframes, elastic interaction, layout, focus, Unicode Input, native
clipboard and virtual lists; TLGP glass and depth-tested 3D meshes; raw
DEFLATE and ZIP32. Native Setup supports folder picking, component selection,
asynchronous installation, integrity checks, repair, rollback and uninstall.
The community registry validates immutable commit and SHA-256 pins. Its
index has not been published.

Verified in the Linux x86-64 development environment:

- The seed and two independent native compiler rebuilds match byte for byte.
- Native compiler suite: 120 passed, 0 failed, 4 cross-host skips.
- Memory checks: 46 diagnostics, 54 guarded allocation runs and randomized
  differential traces passed.
- SDK gate: 38 library conformance fixtures, Python DEFLATE/ZIP
  interoperability, immutable registry pins, OpenGL ES mesh/depth and
  liquid-glass readback, isolated Wayland keyboard/clipboard, Glide editor,
  focus and virtual scrolling, six CLI Setup tests and GUI click-to-install.
- Full installation of the actual SDK into an isolated home, compilation
  and execution of a spatial Phys/TLGP program, Glide check and build,
  integrity verification and clean uninstall all passed.
- The offline reference is current and 846 documented public declarations
  are pinned as the pre-publication 1.0 compatibility baseline.
- Win64 COFF objects were emitted for Setup CLI, Setup GUI, Glide, exact
  formulas, spatial Phys, ZIP and Glide animation/editing. This
  does not establish successful linking or native Windows execution.
- Vulkan SPIR-V was generated and checked; no usable Vulkan ICD was
  available. Physical GPU runtime, Windows runtime and full compatibility
  across future releases remain separate validation requirements.

Reproduce the available local gate with
`bootstrap/verify_1x_sdk.sh bin/tick`. The strict verification script still
requires hardware, a real desktop, Windows tooling and external format
corpora. See [Known issues](KNOWN_ISSUES.md) for unimplemented capabilities;
the current state is not a published or fully cross-platform validated release.

## Tick 1.0.0-rc.1

The local checkpoint `v1.0.0-rc.1` follows beta.6 (`d56ce8b`) on
2026-12-14. See the [release checklist](RC1_CHECKLIST.md),
[language specification](docs/SPEC.md), [SDK guide](docs/SDK.md) and
[offline API](docs/API.html).

## What changed

- The Tick-written compiler specializes functions and structures with
  one or two explicit type parameters. [Generic sequences](examples/generics.tk)
  use the ordinary array and ownership rules. [Methods](examples/methods.tk)
  call existing functions through a record binding or a checked file slot.
- Native workers support ordered batches and explicit stream transfer.
  A failed worker start restores the sender's slot. Close transferred
  streams in the worker. Text search uses prefix matching on long patterns,
  and heap operations avoid redundant element writes.
- The compiler narrows declaration scans by module, releases per-function
  bindings, avoids duplicate import probes and reduces redundant state
  copying in mandatory range analysis. AMD64 uses shorter immediate
  instructions and paired transfers for larger staged values.
- [Smart Build](docs/SDK.md#smart-build) adds an opt-in object cache and an
  optional native TKC job runner. It schedules independent programs in
  dependency order. Each program retains whole-program verification.
- [Source packages](docs/SDK.md#source-packages) ship one Zstd-compressed
  module. The loader follows installed package imports and checks exact
  dependency pins and SHA-256 digests. Existing native and portable
  packages and three-field locks remain readable. The TKC cursor now
  advances through long documents.
- Separate Linux and Win64 linker and sysroot overrides allow both
  x86-64 targets in one environment. Native object emission is independent
  of Rust, LLVM and Wine. The release used a recovery compiler for its initial build.

## RC.1 verification

The integrated suite passed all seven groups. Object SHA-256 values
for the final compiler sources are recorded below.

| Target | Reproduction | SHA-256 |
|---|---|---|
| Linux x86-64 | Stage 2 and Stage 3 | `912daa64ca308ed298e3019219b1bf48163a8784fae8885939fc8789ec1a7c70` |
| Windows x86-64 | Linux cross-build and two Wine-hosted rebuilds | `07bc7bfa4866960c937756bcd47dab8885ab793ea137ea4d04727d671fa04b93` |

The Windows driver also linked a compiler under Wine, emitted an identical
Linux hello object and cross-linked a Linux program that ran natively.
Both drivers passed `doctor`. Secondary coverage was limited to i686 Linux,
i686 Windows and AArch64 Linux hello objects.

- Rust formatting, checking, Clippy and 72 tests passed. The optional
  Cranelift reference build passed the same test suite.
- Native checks covered the 13 optimization flags individually and
  together, mixed LTO and opaque packages, C callbacks, variadics,
  aggregate ABI, Win64 unwind sections, allocation failures and diagnostics.
- TSS matched 239 frozen contracts and 167 controls. Eight model tests,
  46 diagnostic checks, 54 guarded allocation runs and randomized native
  memory traces passed.
- SDK tests exercised examples, formatting, HTTP and HTTPS on both
  primary targets. JSON passed 95 valid round trips and 188 rejections,
  with 10 optional inputs accepted and 25 rejected. TOML passed 208
  valid round trips and 509 rejections.
- RC.1 tests covered generics, method visibility, stream transfer, worker
  order, package integrity, build graphs and cache invalidation. A project
  created by beta.6 with native and portable packages ran with and without
  LTO on RC.1, preserving its lockfile byte for byte.

## Performance and stable release boundary

On frozen beta.6 compiler sources the median build time fell from
12.37 s to 5.71 s. Peak RSS fell from 110,784 to 106,364 KiB and object
size from 10,352,320 to 8,935,872 bytes. Small programs had mixed results.
The aggregate fixture ran 8.1% slower. The JSON fixture built in 797 ms
without caching and 579 ms with a warm cache. See the [full comparison](experiments/backend-perf/README.md#rc1-comparison)
for the measured revision, inputs and timing limits.

Native Windows verification remains the primary open release gate.
[Known issues](KNOWN_ISSUES.md) describe the supported generic forms,
manual resource cleanup, explicit dependency installation and cache scope.
General shared ownership, inferred or constrained generics, a registry
solver and parallel lowering within one verified program are deferred.
Advanced drivers, freestanding, async, TLGP, phys, Glide, expanded
platform support and Tick Lite remain outside this release.

---

# Tick 1.0.0-beta.6

The primary release gates passed on 2026-12-13. The local checkpoint
is `v1.0.0-beta.6`. That tag retained a recovery compiler.
The Tick-written driver provides the SDK host operations.

Start with the [SDK guide](docs/SDK.md), [API reference](docs/API.md)
or [offline HTML](docs/API.html). The new examples read an owned
stream, inspect hardware and serve and fetch a local HTTP response.

- Callable SDK imports resolve through public `call`. Public nested
  namespaces, aliases, named and default arguments, fields and `::`
  remain available. The short `file.open` initializer uses a checked
  caller frame slot. Directory listing, bounded exact reads and standard
  streams use native transfers.
- The SDK includes integer sets and text maps, process control,
  scalar workers and semaphores, UTC and deterministic random APIs,
  bounded JSON and TOML, cryptographic primitives, IP sockets and
  hardware snapshots. See [known limitations](KNOWN_ISSUES.md).
- The HTTP client uses curl with its TLS provider. Tick implements
  the HTTP/1.1 server on TCP, including persistent reads and chunked
  responses. HTTPS serving uses an optional TLS terminator. The suite
  exercised stunnel with OpenSSL on the Linux host for both targets.

## Final release verification

The [release harness](bootstrap/verify_release.sh) passed both before
and after the version change. The final object SHA-256 values were

| Target | Reproduced by | SHA-256 |
|---|---|---|
| Linux x86-64 | Stage 2 and Stage 3 | `3e5fec86c216f2b7ce5915177ac910059950d3eea2177e28f814adaf7f08baf8` |
| Windows x86-64 | Cross emission and two Wine-hosted rebuilds | `d7ebe9566737eb5d601fdff2464b51cd9f0390dfe444b2fb0895cc0cd3d2bf1d` |

Independent object emission matched both digests. Both linked compilers
reported beta.6 and passed `doctor`. Wine also ran the Windows linker.
These comparisons cover objects, with no claim about linked PE timestamps.

- Rust formatting, locked all-target checks, Clippy with denied warnings
  and 72 default-feature tests passed. An additional locked run with
  `cranelift-reference` passed 72 tests. Tick lexer, syntax, lowering,
  frontend, TKC, TKS, CLI and bootstrap fixtures passed.
- All 13 optimization switches were exercised alone and together.
  Mixed native and LTO packages, whole-program reachability, C callbacks,
  variadics, aggregate ABI and Win64 unwind data passed.
- TSS matched 239 frozen contracts and 167 controls. Eight model tests
  passed. Native memory checks covered 46 diagnostics, 54 allocation
  runs and seeded execution traces on both targets.
- JSONTestSuite passed 95 mandatory valid round trips and 188 required
  rejections. Ten implementation-defined inputs were accepted and 25
  rejected. TOML 1.0 passed 208 typed values and encoder round trips
  and 509 rejections. The external corpora ran on Linux. Both targets
  ran the focused format fixtures and crypto known-answer tests.
- Socket and HTTP probes covered loopback IPv4 and IPv6, DNS, TCP, UDP,
  truncation, pipelining, chunk framing, file upload and download,
  timeout, redirects, connection reuse, invalid framing, test CA trust,
  certificate and hostname failures, downgrade rejection and scratch cleanup.
  All files in `examples/` with a `.tk` suffix ran on both targets.
- Source formatting checks covered the bootstrap, SDK and examples.
  The [reproduction instructions](bootstrap/README.md) list tool and
  corpus requirements. No release was pushed or published.

## Earlier compiler and safety phase

The following notes describe the pre-integration checkpoints from
`2b2f86a` onward. The final hashes and gate results above supersede
the earlier compiler measurements.

- Strict replay now validates all region consumers and rechecks the
  transformed CFG after pruning. A lost range proof triggers a fresh
  lowering from the same syntax without IR rewrites. The focused Linux
  suite, a copy-refinement reproducer and eight independent solver checks
  with positive and negative controls passed.
- Replay checks outstanding ownership at joins and returns. AMD64 now
  probes large Linux frames including outgoing arguments, bounds text
  slot traversal and separates Win64 search handles from writable bytes.
  Staged growth, shrinkage and stale search controls passed. Both bootstrap
  suites passed before a legacy-compatible retry adjustment. The Rust
  checker, 239 frozen contracts, 167 controls and eight model tests passed
  after that adjustment.
- The native memory harness passed 46 rejection checks, 54 allocation
  runs with forced relocation and allocation failure, and two seeded
  traces in four compiler configurations on Linux and Win64 under Wine.
- TSS representation conformance rejected all thirteen corrupted low-level
  facts as `E302`, including an index, an argument vector, an initializer
  value and a misaligned native field.

The [optimization registry](docs/OPTIMIZATIONS.md) now includes
`--bounds-opt`, `--copy-prop`, `--lto` and `--whole-program`. Existing
profiles retain their original meaning. See [the proof boundary](docs/SAFETY.md)
and [package compatibility](docs/SDK.md#native-library-packages) before
enabling these passes. Portable packages include implementation source.

## Local checkpoints

1. Beta.5 generic loop baseline on this host printed 52993 (893 bytes reported by size under text, one 30 ms run). Isolated both TSS solver queries. A satisfiable second control failed before the fix and passed afterwards along with all five real-model tests. Historical certificates remain unchanged.

2. Strict CFG replay records TSS v1 results with the original expression span and local identity. Only initialized direct fixed AMD64 regions qualify. Dynamic storage and indirect borrows retain checks. Native replay matched 239 frozen cases plus four boundaries. The collections probe passed.

3. Dependency masks order selected passes before lowering. Copy propagation and fixed bounds elimination each transformed two sites on the primary fixture, independently and together with SCCP and the legacy release passes. Checked failures and the dynamic access remained protected. Explanations include up to sixteen TSS spans.

4. AMD64 now constructs eligible unmanaged results in place, transfers the first fixed-array initializer reference, and guards frame reuse against owned locals. A self-build with release, memory, bounds and copy passes ran four optimized probes under 16 MiB each, including 20,000 managed fills and aliased record reassignment.

5. Opt-in TICKTKL2 packages carry both AMD64 objects plus source-backed, versioned syntax IR. Closed units require ordered matching export signatures. The loader validates every encoded node against reparsing and reconstructs typed IR in the combined arenas. A mixed TICKTKL1/TICKTKL2 probe reported three inlines, retained an unused export and evaluated an effectful argument once. A corrupt node and mismatched interface were rejected. AMD64 Windows LTO and managed-memory probes ran under Wine.

6. Whole-program mode propagates unanimous literal arguments into private entry blocks and shares root-based pruning. Mixed archive builds with and without WPO retained the unused export. Linux and Wine Win64 callback, variadic and aggregate ABI probes passed with all thirteen technologies, and Win64 retained unwind data.

7. Final integration matched each live region to its typed slot and loan mode, invalidated destroyed locals, bounded copy analysis, reused scalar call slots, and decoded validated syntax nodes into the shared module arenas. The final optimization fixture includes uncertain joins and indirect reads. Three fixed accesses qualified for elimination.

8. TSS v1 now validates the representation of low-level address operands before replay. Array and byte indices, text byte indices and lengths, file descriptors, offsets and counts, argument vectors and local initializer extents must have the required integer, optional or fixed-region form. Native field alignment and text slots remain part of the same layout check. `bootstrap/tss_conformance.tk` corrupts thirteen single facts and expects `E302` each time; `verify_compiler_phase.sh` builds and runs it.

## Verification and measurements

- [Focused checks](bootstrap/README.md#focused-compiler-phase-checks)
  passed for all thirteen switches separately and together, manifest
  selection, allocation failure, managed cleanup, conflicting loans,
  arithmetic overflow, mandatory budget rejection and mixed packages.
  Both primary targets ran FFI, callback and C aggregate probes. The
  Win64 native and merged package paths returned the expected result.
- The Tick guard matched all 239 frozen cases and 167 controls. The five
  source-derived model tests and three pilot tests passed. Only direct,
  fixed local regions can lose a bounds check. Dynamic storage and
  indirect loans retain runtime protection.
- The legacy compiler checked the Tick source. Starting with the preserved
  beta.5 compiler, Linux Stage 2 and Stage 3 emitted matching objects.
  Win64 cross-emission and both Wine-hosted rebuilds also matched.
  SHA-256 for Linux was
  `61fa024845d24bba829712d053fda63ca61d89d6eb7ba5ffbfae9808121e83ea`
  and for Win64 was
  `ba49fc17e32f9e89f273b5f6669d4528a9c56d94bb72318e12e89e1487b27143`.
- In [alternating Linux benchmarks](experiments/backend-perf/README.md#beta6-compiler-phase)
  the generated compiler object shrank 8.9% and its build took 2.5%
  longer. Aggregate and module runtimes were lower in this sample.
  The loop was essentially unchanged. No general speed or memory claim
  follows from these fixtures.

# Development status — 1.0.0-beta.5

The local `v1.0.0-beta.4` tag records the primary-target release checkpoint.
The beta.5 Linux and Win64 bootstrap suites passed, including native
Win64 linking under Wine, package workflows, C ABI probes, and SDK
services. Independent rebuilds of the final source produced identical
objects on each primary target. The locked Rust suite passed 71 tests.

Beta.5 adds contextual `use module(name) as alias` in both compilers.
The Linux and Win64 bootstrap verifiers exercised qualified function and
public type access through two aliases to the same file. Stage 0 and
Stage 1 both rejected duplicate qualifiers and malformed aliases.

Both compilers decode the approved `@line@`, `@tab@`, and `@@` escapes
in literals and print templates. The Tick Win64 runtime now converts
the CRT's wide argument vector to owned UTF-8 on demand. The bootstrap
verifiers compared output bytes for Unicode text, quotes and an empty
argument. Win64 also ran the fixture from a Unicode source path through
the native project driver under Wine.

Both compilers resolve explicit SDK source imports through
`TICK_STDLIB`. Project modules take precedence, and SDK siblings resolve
within the SDK. The first `math`, `text` and `sys` modules passed the
primary-target bootstrap verifiers, including integer boundary values,
UTF-8 byte slicing and bounded file I/O through Unicode paths.

The Linux x86-64 file operations and standard-input reads now use raw
kernel syscalls. The native driver links programs whose objects have
no external runtime references as position-independent executables with
no dynamic interpreter, library dependencies or runtime relocations.
The focused fixture round-tripped binary data and exercised argument
count and bounds checks. Managed text, heap arrays, buffered output and
process services still use CRT facilities.

The native AMD64 compiler now exposes monotonic milliseconds and OS
entropy. Linux uses `clock_gettime` and `getrandom` syscalls. Win64 uses
`GetTickCount64` and `BCryptGenRandom`, and the Tick driver links bcrypt
when its generated object references the provider. Native build and run
status goes to stderr, with elapsed time when available. The Rust
bootstrap supplies unavailable results for the new host operations.
The text SDK now counts and decodes Unicode scalars at UTF-8 byte
boundaries. Parser diagnostics describe the expected syntax at the
source span.

Both bootstrap verifiers passed, with byte-identical independent compiler
objects on each primary target. The SDK fixture ran without a dynamic
interpreter on Linux. It also ran under Wine through the Win64 Tick
driver with automatic bcrypt linking. The locked Rust test suite passed.

The Tick compiler accepts named arguments and validates closed constant
defaults at the declaration. The focused fixture exercises an imported
function, reordered names, mixed arguments and positional calls. The SDK
now exposes bounded binary files and growable byte-array operations, with
cross-target fixtures for exact-size, oversized and empty files and
invalid byte-array ranges.

The Tick AMD64 compiler implements scalar `extern fn` and `export fn`
with native argument and result placement and global ELF/COFF symbols.
The CLI accepts ordered `--link` inputs for native objects and libraries.
The combined Linux and Win64 bootstrap runs reproduced the compiler
objects and passed the C round-trip fixture. It covered scalar register
and stack arguments, a narrow signed result, and a C call into a Tick
export retained by release pruning.
Target conditions now select a branch before type checking or runtime
feature discovery. The focused program passed on Linux x86-64 and
Win64 under Wine, covering `elif`, `else if`, `target.os`, `target.arch`,
and inactive branches containing unresolved names and host operations.
Typed results now use `Result<T, E>`, ordinary successful returns,
`return error(value)`, and `let ... else error cause`. Focused Linux
and Win64 runs covered nested results, optional payloads, managed text
in both arms, and loop exits from error handlers.

Explicit `use lib(std(name))` resolves through the SDK root and supports
aliases. The crypto module exposes SHA-256 and the operating system's
entropy source. SHA-256 fixtures passed on Linux and Win64 under Wine.

C variadic calls now apply default promotions, retain fixed-parameter
range checking, and pass the target-specific register metadata. The C
fixture passed on both primary targets with floating-point and integer
arguments in registers and on the stack.
C function pointers now use `extern fn(T): R`. The fixture passed Tick
exports to C, invoked them through a Tick pointer, and invoked a pointer
returned by C on both primary targets. C-compatible structures now pass
through imports, exports, callbacks, and variadics. The C fixture passed
on both primary targets with packed narrow fields, mixed SSE and integer
fields, nested structures, and register and stack arguments.

The Tick CLI emits library objects and packs ELF and COFF variants into
one `.tkl`. An installed package supplies its public interface and one
native object to the selected target. Linux and Win64 project workflows
passed local installation and linking. A Linux Git fixture resolved a
GitHub-format tag URL to a commit and recorded it in TKC and `tick.lock`.
The bootstrap module limit is 80. The source-size and import-depth
limits remain in force.

The primary targets support growable-array capacity and pop, including
ownership transfer for managed elements. Numeric casts include explicit
floating-point conversions and checked integer destinations. The SDK
adds blocking IPv4 TCP sockets, counting semaphores, sleep, process
IDs, square root, and test assertions. Linux uses direct socket, event,
sleep, and process-ID syscalls. Module and package reads validate the
opened file with `openat` and `fstat` without following the final symlink.

The Tick-written compiler independently rebuilds on Linux x86-64 and Windows x86-64 under Wine. That release used a separate Stage 0 for bootstrapping and recovery.

| Area | Implemented and validated |
|---|---|
| x86-64 | Feature-aware v1–v4 ceilings, OS-aware native selection, modest Zen 3 register tuning. Linux native on Ryzen 5 5600H; Windows PE32+ under Wine. The v4 EVEX path was inspected but not executed on this CPU. |
| i686 | ELF32 on Linux/QEMU and PE32 on Windows/Wine WoW64. 32-bit layouts, cdecl, SSE2 `f32`, and optional BMI forms. `i64`, `u64`, their optional forms and `f64` are rejected. |
| AArch64 | Linux AAPCS64, Armv8-A scalar FP and integer operations, Advanced SIMD product pairs, ELF64 and QEMU execution. No Linux ARM32 or Windows ARM64 backend. |
| Windows | CRT linkage for both x86 widths, NX/dynamic base, probing, x64 shadow space and unwind metadata. Windows x86-64 self-compilation, host linking and the project workflow passed under Wine. |
| Smart Compiler | Nine independent technologies, including conditional propagation, constant division, self-tail calls, hidden-result forwarding and limited SLP. See [optimizations](docs/OPTIMIZATIONS.md) for exact scope. |
| SDK | Existing commands and formats retained, with target-aware compilation, linker/sysroot overrides and per-technology TKC settings. |

See [target support](docs/TARGETS.md) for the matrix, ABI and CPU limitations.
See [known issues](KNOWN_ISSUES.md) for deferred secondary-target limitations.
No LTO, PGO, general loop vectorization, Cortex-specific profiles, or general
ownership features are claimed. Unsupported targets and options are errors.

## Beta.4 release checkpoint

Stage 0 builds the complete Tick compiler into Stage 1 on Linux x86-64. Stage 1 emits the Stage 2 compiler object and system cc links it. Stage 2 independently emits a byte-identical Stage 3 object with an empty PATH. The Windows verifier separately compares the cross-emitted COFF object with independent Win64 rebuilds and a Win64-linked compiler under Wine.

| Component | Tick implementation and verification |
|---|---|
| Source, lexer, parser | Bounded source loading, owned UTF-8 text, Unicode lexer and spanned AST arena. The earlier lexer and parser probes passed. |
| Module loader and diagnostics | Tick ports are present and Stage 0 checks them. Filesystem identity and complete diagnostic parity remain open. |
| Declarations and IR types | Module-local and qualified symbol lookup, public visibility, by-value record layouts and text slots, function signatures, entry rules, integer and array contracts. The flattened IR type definitions build with Stage 0. |
| Expression lowering | Stage 0 checks `bootstrap/lower_expr.tk`. It contains binding lookup, contextual typing, literal and operator lowering, record construction and field access, calls and region borrows, print templates, optional expressions, intrinsics, and array initializers. It emits typed nodes and argument indices into caller-owned arenas. The integrated frontend accepts the complete Tick bootstrap and the native backend emits that source. |
| Function-body lowering | `bootstrap/lower_body.tk` lowers parameters, hidden argument locals, bindings, assignments, expression statements, returns, conditionals, all loop forms and optional destructuring into caller-owned IR arenas. It emits reverse-order ownership cleanup on lexical and control-transfer exits, and preserves return values across cleanup. The native Stage 0 body probe validates control-flow structure and diagnostics. The program driver now assembles decoded modules and validates the resulting IR. The verified Linux x86-64 subset is connected to object emission. |
| Mandatory range verification | The Tick frontend uses a bounded CFG worklist with widening, edge refinement and strict replay. Native Stage 0 probes cover reachable missing returns, guarded arithmetic, contract violations, checked optionals, and full-width integer boundaries. Safety diagnostic messages and broad differential coverage remain open. |
| Float literals | Tick decimal-to-IEEE conversion emits binary32 and binary64 bit patterns. A native Stage 0 probe passed cases for normal values, subnormal values, midpoint rounding, overflow, and underflow. |
| Native host interfaces | The Tick Linux backend implements argv, UTF-8 validation and ownership, growable and fixed arrays, buffer and file I/O, and process execution. Stage 2 uses these paths to build its own source. |
| Encoding and object formats | The Tick compiler emits Linux x86-64 ELF relocatables with text, data, symbols, and relocations. Baseline code generation covers integer and SSE2 operations, mixed-class calls and returns, control flow, optional values, arrays, text and records. The Tick ELF writer now includes i386 REL and AArch64 RELA serialization. The COFF writer includes AMD64 and i386 serialization, with AMD64 unwind records. Windows x86-64 lowering and CLI target routing are wired. i686 and AArch64 have scalar instruction selection checkpoints described below. |

The Linux x86-64 Stage 0 declaration probe loaded an imported Tick file and
verified public and private record references, optional nested text offsets,
recursive record rejection, full-width unsigned contracts, invalid ranges,
duplicate parameters, and entry-point diagnostics.

### i686 scalar checkpoint

Stage 1 emitted ELF32 for a seven-argument cdecl fixture, which executed
natively with exit status 42. A CRT-linked i686 Linux build of
`examples/hello.tk` printed the expected output under QEMU. Stage 1 and
Stage 2 emitted identical objects for that program. Win32 COFF emission
and relocation inspection passed for the same program. Wine 10 ran both
Windows hello executables. A scalar i686 SSE2 fixture covering f32 calls,
arithmetic, negation and unordered comparisons produced identical output
under QEMU and Wine. A scalar optional fixture passed on both i686
platforms, covering by-value parameters and returns, checked arithmetic
successes, overflow and division by zero. i686 records, aggregate
arrays, packed byte fills and growable arrays now pass; managed/owned
text and target-specific optimization parity remain open.
Both compilers use an eight-million-step fail-closed aggregate range budget
to accommodate the added backend source.

### AArch64 scalar checkpoint

Stage 1 emitted and linked Linux AArch64 code for `examples/hello.tk`
and a ten-argument AAPCS64 fixture. QEMU verified the expected output
and exit status 42, respectively. The fixture exercises eight register
arguments and two stack arguments. QEMU also verified f32 arithmetic
and NaN comparison output and a mixed f64 and integer call exhausting
both argument banks. The same mixed fixture passed on Win64 under Wine.
AArch64 scalar optionals and checked arithmetic passed under QEMU. The
fixture matched Linux AMD64 on signed and unsigned 64-bit boundary
cases, division by zero and by-value optional parameters and returns.
Record, managed text, aggregate array, packed byte fill and process
parity now pass; target-specific optimization parity remains partial.

### Win64 process and bootstrap checkpoint

The Tick Win64 backend uses the wide CRT process API with quoted arguments.
Wine ran the frontend conformance suite and a process fixture that passed
empty, whitespace-containing and escaped arguments to a child whose path
contains spaces. The fixture distinguished the child's exit code 127 from
a missing executable. Stage 2 cross-built the full compiler. Under Wine it
printed the version and emitted an ELF object with the current default target.
Windows host target selection, project filesystem operations and native
Windows execution remain open.

The current Linux Stage 2 and Stage 3 compiler objects match, with SHA-256
`8f5c3d032ea221bfa157c234f8ba03040cdb685c37a0445aa77c6012ec36bb73`.

The Stage 0 reciprocal-division algorithm is shared by the Tick selectors
for AMD64, i686 and AArch64. The quotient and remainder fixture at the
full unsigned widths passed on Linux AMD64, Linux i686 and AArch64 under
QEMU, and Win32 under Wine. Reports counted two selected transformations.
Disassembly confirmed multiply-high instructions.
A million-iteration self-tail call fixture passed under i686 and AArch64
QEMU. It swapped live arguments on each iteration and reported one
selected transformation on each target.

The i686 and AArch64 backends also pass static text by value and expose
argument counts. A fixture checked UTF-8 byte reads, an embedded NUL,
out-of-bounds reads and two process arguments. Output matched Linux
AMD64 byte-for-byte under i686 and AArch64 QEMU and Win32 Wine.

A fixed-byte-region fixture passed on both QEMU targets and under
Win32 Wine. It exercised borrowed mutable buffers, initialized packed
arrays, last-byte access, out-of-bounds results and a frame that
crosses a stack page.

File and standard-stream I/O passed byte-for-byte comparison with
Linux AMD64 under both QEMU targets and Win32 Wine. The fixture exercised
open, close, short reads, offset writes, rejected out-of-bounds transfers,
embedded NUL bytes and binary stdin/stdout.

Growable arrays of single-word scalar elements now work on i686 and
AArch64. The fixture exercised borrowed growable arrays, packed bytes,
capacity growth across 512 pushes, replacement, bounds checks and
scope cleanup. Both QEMU targets and Win32 Wine matched Linux AMD64.

One- and two-word records now pass by value on i686 and AArch64.
Fixtures covered nested field selection, an optional one-word record,
a floating-point field and a record containing a static text view.
Both QEMU targets and Win32 Wine matched Linux AMD64.

The Tick CLI accepts the reference's inline build option spellings.
A Linux fixture checked inline backend, profile, optimization, target,
CPU and output values, duplicate and invalid values, subcommand help
and verbatim arguments following `run --`.

AArch64 now uses the same independent-product legality check as AMD64.
The two-product fixture reported one transformation on each platform.
QEMU and the native host produced identical signed results. Disassembly
showed Advanced SIMD `mul v16.2s` and AMD64 `pmulld`.

The i686 native CPU selection uses BMI1 and BMI2 when available.
QEMU executed the native and baseline profiles with identical output.
The native object contained ANDN, SHRX and SARX, and the baseline
object used the legacy instructions.

The i686 backends pass larger records and optionals by value and return
them through the reference's hidden cdecl result pointer. A nested-record
fixture with aliased assignment, text fields and optional results passed
under QEMU and Wine. The Linux run with `--memory-opt` forwarded the
caller's hidden result pointer and reported one transformation. The
AArch64 backend passed the same fixture with a stack-spilled argument
and AAPCS64's x8 hidden result. Its `--memory-opt` report counted one
forwarded result. The current independently rebuilt Stage 2 and Stage 3
objects match at SHA-256
`19ade885c4c1c4a211b9e49b16c7649af512ab1a808261d483b88b69b57660bc`.

Fixed and growable arrays can also hold aggregate elements. A fixture
with record constructors, borrowed growable arrays, indexed
replacement, fixed-array fill, absent reads and static text elements
matched Linux AMD64 under both QEMU targets and Win32 Wine.

AArch64 now executes Linux subprocesses through the same close-on-exec
pipe protocol used on AMD64. The QEMU fixture matched native AMD64 on
success, failure, a missing program, an embedded NUL, literal spaces in
arguments and exit 127. AArch64 uses the reference's buffered stdout
writes, which preserve the same parent and child output order.

The AArch64 backend now owns UTF-8 text, including argv, nullable
results, record fields and array elements. QEMU matched native AMD64
on replacement, reference retention, scope cleanup, invalid UTF-8
and embedded NUL bytes. A quarantined-heap regression confirmed that
a dropped local clears its text pointer before storage is reused.

The full AArch64 Tick compiler cross-built and executed under QEMU.
It emitted exactly the same hello object as the Linux AMD64-hosted
compiler. The QEMU-hosted compiler and its independent rebuild emitted
byte-identical compiler objects with an empty PATH. SHA-256 is
`52873133efe54ed60c87eff25a08a3e54b75ba30eacce7772b4403654c4fedc5`.

### Cross-target completion checkpoint

Stage 1 rebuilt the complete compiler from the current Tick source. The
cross-target matrix ran 20 fixtures on x86-64 ELF, i686 ELF under QEMU,
AArch64 ELF under QEMU, Win64 COFF under Wine and Win32 COFF under Wine,
comparing exit status and bytes with the Rust Stage 0 native run. Every
fixture passed on every target except the i686 managed-text programs.
The matrix covered scalar integer and f32 arithmetic, checked optionals,
records and wide records, aggregate and growable arrays, packed byte
regions, static and managed text, SLP, fast division, calls and file
I/O. Packed `u8[N]` `array_fill` now lowers on i686 and AArch64; the
fixed-region and file-I/O fixtures pass under both QEMU targets and
Win32 Wine and match Linux AMD64.

`emit-object` confirmed ELF64, ELF32, AArch64 ELF64, PE32+ and PE32
output. The Win64/Wine-hosted compiler defaults to x86-64 COFF, and the
AArch64/QEMU-hosted compiler defaults to AArch64 ELF64 when the host
`cc` is the native AArch64 driver. Both linked and ran `hello.tk`. An
i686-hosted compiler cannot be built from the current compiler source
because that source uses `u64`; this is the documented i686 language
ceiling, not a backend regression.

Managed/owned text (`arg_at`, `text_from_utf8`, records or arrays holding
text) remains unimplemented on i686 and is rejected with
`E_BACKEND: managed text is not implemented on i686`. The i686 cli-args
and managed-* fixtures therefore stop at that diagnostic; all other
i686 fixtures pass.

### Revised beta.4 release gate

Linux x86-64 and Windows x86-64 are the primary targets. The i686
managed-text port and secondary-target optimization parity are deferred.

- Linux x86-64 passed `bootstrap/verify_linux_bootstrap.sh`, including
  independent Stage 2 and 3 objects with empty PATH, byte-identical
  optimized executables, frontend and TKC/TKS conformance, and the
  project scaffold, check, run, build, test and clean workflow.
- Win64 module reads open the final path component without following
  reparse points, check the opened handle for a regular disk file, and
  read through that same handle. The host choice for this path is fixed
  when the compiler is built. Linux still rejects symlink imports.
- `bootstrap/verify_windows_bootstrap.sh` reproduced the compiler under
  Wine. The cross-emitted object and two Win64-hosted rebuild objects
  match at SHA-256
  `24030cc42fbfc253cd5fb6bbf76a10dc2d526739ae02d4f62c6534dec2badb29`.
  The same verifier drove a Windows LLVM-MinGW linker from Win64 Tick
  under Wine. The resulting compiler reproduced the same object.
- Win64 scaffold, manifest discovery, `fmt --check`, standalone and
  project `check`, explicit-output `build`, and `run` passed under
  Wine. Windows manifest entry validation keeps entries inside the
  project and rejects reparse components. Two-path hard-link
  publication accepts up to 2047 UTF-8 bytes per path. Win64 `test`
  enumerated a Unicode filename, default-output `build` marked its
  executable, and `clean` preserved changed artifacts and directories
  with unrelated entries.
- Win64 `file_open` now converts UTF-8 paths with
  `MultiByteToWideChar` and calls `_wopen`. The bounds and NUL checks
  still run before opening a file. The Linux and Windows hosts emitted
  identical COFF for `bootstrap/windows_file_conformance.tk`. Wine
  verified UTF-8 filename creation, binary readback and rejection of an
  invalid UTF-8 path.
- The Linux-hosted driver linked a Windows x86-64 executable using
  `TICK_LINKER` with a Zig MinGW adapter. Wine ran the executable
  successfully. Missing drivers and nonzero linker exits now report the
  configured driver and, when available, its exit status.
- The Linux and Win64 optimized programs matched an unoptimized Linux
  baseline for unsigned quotient and remainder at `u64::MAX`, forwarded
  record results, and a tail call that swaps two live arguments. Each
  optimized build reported two fast divisions, one forwarded result and
  one tail-call transformation.

## Experimental Tick Safety Synthesis

The [isolated pilot](experiments/safety-synthesis/README.md) ran to completion
as detached PID 45175. It verified exact ordinary-memory access guards in
86 of 100 synthetic finite domains; 14 domains contained no safe state.
The run recorded 425 oracle-validated mutations. The
[source-derived follow-up](experiments/safety-synthesis/real/README.md)
completed with 100 safe base contracts, 126 unsafe abstract mutations and
13 unknown controls. The isolated OpenBSD/Zephyr holdout had 30 safe, 38
unsafe and 4 unknown; there were no false-safe or false-unsafe predictions
on the verified labels. The six-atom guard was synthesized with SMT CEGIS
and checked in both directions over the single-access integer model.
It is not a general C/Rust safety proof. Artifacts, provenance, logs and
checkpoints are preserved at `build/tss-beta4-real/`. No experimental rule
or solver was integrated into Tick. The proposed
[beta.5 interface](docs/BETA5_SAFETY_INTERFACE.md) requires Stage 2 and
approval of the unresolved-case policy before integration.

## Validation

A fresh Stage 1 emitted Windows x86-64 COFF for `examples/hello.tk`.
MinGW GCC linked it and `objdump -p` decoded the PE unwind records and
reported NX and dynamic base. Wine 10 ran both that executable and the
executable linked by Stage 1's `build --target x86_64-pc-windows-gnu`
command. Both printed `Hello, Tick!` and `42` and exited successfully.

A Stage 0 build of `bootstrap/compiler.tk --release` produced the Tick
object compiler. It emitted `examples/hello.tk`, and `readelf` validated
the AMD64 ELF header and CRT relocations. System `cc` linked the object and
the executable printed `Hello, Tick!` and `42`. A second fixture covered
a seven-argument call, hidden record return, a range loop with continue,
and absent checked arithmetic. Its object was byte-identical across two
runs and its executable output matched Stage 0. A potentially zero divisor
was diagnosed as E303 before any object was written. `bootstrap/verify_linux_bootstrap.sh` reproduced the complete Stage 2 and
Stage 3 object (SHA-256 `534975335658838e1ffd63d4ac155093df16dcc8473a2c1af15345c9986c212b`).
Stage 2 and Stage 3 emitted identical objects for `examples/hello.tk`, and
their linked executables passed. Stage 2 also built the frontend conformance
program, which passed. A Stage 2 host fixture matched Stage 0 output for
managed text and array replacement, UTF-8 and missing and successful process
execution.

The native `build --release` command produced byte-identical Stage 2 and
Stage 3 executables with constant folding, integer simplification, DCE, and
function pruning selected. Stage 2 also ran an SCCP probe. A mixed SSE/GP
argument fixture that exhausted both register classes matched Stage 0 on
floating-point output, NaN comparisons, and signed negation.

All nine Tick optimization passes are callable on Linux x86-64. A native
selection fixture matched Stage 0 with a million-iteration self-tail call,
two forwarded record results, quotient and remainder by 10 at u64::MAX, and
two packed u32 products. Disassembly confirmed PMULLD, ANDN, and SHRX.
The v3 SSE/AVX float path ran on this host. Native CPU detection intersects
the kernel's per-CPU feature flags read from Linux procfs. The v4 EVEX path
has not been executed on this host.

TKC parsing, interpolation and formatting and TKS shape and inclusive
i128 range validation are ported. Formatter output for forward
interpolation, literal dollars, a surrogate pair and an escaped NUL
matched Stage 0 byte-for-byte. The bootstrap script exercised project
scaffolding, format checks, builds, tests and marked artifact cleanup using
Stage 2. Import reads now reject symlinks and non-regular files, check
opened-file identity, and enforce one project-wide source byte budget.
Project filesystem operations currently use Linux procfs and system
utilities via the native process ABI. Project entry symlinks and some CLI
spellings still differ from Stage 0.

A Stage 0 native build of `bootstrap/frontend_conformance.tk --release`
passed its integrated frontend and range cases. The resulting probe also
accepted `examples/hello.tk` and its own `bootstrap/frontend_conformance.tk`
module graph. The conformance probe checks that the embedded native frontend
UTF-8 validator matches the Stage 0 source file.

The body and owned cleanup probe was built and run on Linux x86-64 with
a release build of `bootstrap/lower_body_conformance.tk`.
It checks successful lowering, immutable and unknown assignments, duplicate
bindings, unreachable statements, aggregate storage limits, and array/text cleanup. It checks range-loop and conditional block targets, widening headers, cleanup on fallthrough, break and continue, and diagnoses invalid loop control, out-of-scope references and invalid optional destructuring. The Stage 0 aggregate range-analysis work limit was raised from one to four million for the growing bootstrap; the focused fail-closed budget test passed.

Recorded before the pause:

- Before the argument changes, the documented Rust checks passed (70
  tests), including format, all-target check and Clippy. Clippy with
  `cranelift-reference` and the focused constructed-text ownership test
  also passed. Native and reference source/text probes passed; the text
  cleanup loop passed under an 8 MiB address-space limit on both.
- At the parser checkpoint, the expression and program suites passed,
  the source probe parsed 25 tracked/bootstrap files, and 372 acceptance
  comparisons agreed with the Rust parser. This does not prove AST or
  diagnostic parity across all inputs.
- For the latest argument changes, the build below and the two input paths
  passed on Linux x86-64 with both backends. The full Rust checks and
  cross-target validation were not rerun for the argument changes.
- Before argument support, relocatable objects for the source probe were
  emitted for i686 Linux, AArch64 Linux, and Win32/Win64. No cross link or
  execution was performed for these changes.

See [bootstrap instructions](bootstrap/README.md) for the parser and earlier
probe commands, and [README](README.md) for the full check commands.

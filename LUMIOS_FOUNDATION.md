# Tick 1.0.0: LumiOS foundation gates

Work resumes the local 1.0.0 source at 19b071b, not the older public RC.2
checkout. The version already says 1.0.0; previous packages are not
verification of subsequent changes.

LumiOS starts on Linux x86-64. Keep Tick's no-public-unsafe policy:
checked regions and explicit trusted hardware/foreign entry points,
not unchecked arbitrary pointer conversions.

| Area | Existing implementation | Remaining work |
| --- | --- | --- |
| Native compiler | Self-hosted Linux seed, ELF/COFF, typed generics, units, target predicates | Reproduce seed after changes; run integration and compatibility gates |
| Binary layouts | C ABI records, packed/aligned attributes, native size/alignment | Compile-time field offsets with C ABI interoperability regression (first increment) |
| Memory | Scoped slices/mappings, raw region bridge, defer | Harden resource lifetime/alias boundaries; distinguish trusted external memory from verified Tick memory |
| CPU and concurrency | x86-64 atomics, fences, workers/semaphores | Atomic bit operations and checked mapped-memory access; concurrent and negative tests |
| Kernel integration | Freestanding ELF library, trusted kernel primitives, Kbuild example | Verify freestanding symbol/link constraints and actual module operation on suitable isolated kernel |
| Platform I/O | Files, network, processes, clocks, hardware info | Exercise Linux system-service integration and failure paths |
| Desktop | Native TLGP, Glide, Phys, Math | Real Wayland/Vulkan hardware validation; native Windows/DirectX runtime verification |
| Packaging | Native Linux installer and provisional 1.x API baseline | Rebuild after release gates, verify installed SDK and checksums |

## Syntax direction

Use compile-time typed operations, bounded `ref`/`ref mut` loans, explicit
target predicates and existing layout attributes. Avoid duplicate syntax.

```tick
@packed
struct Header {
    kind: u8
    length: u32
}
const HEADER_BYTES = native_size<Header>()
const LENGTH_OFFSET = native_offset<Header>(length)
```

C-layout offsets are distinct from Tick's internal word representation;
they do not grant memory access. External memory, devices and privileged
instructions retain explicit trust contracts.

## Release discipline

- Test each change with focused positive and negative regressions, then
  relevant backends and native integration.
- Refresh the seed only after independent self-compilation matches;
  verify the strict bootstrap script.
- Preserve the public baseline and run SDK and installed package checks.
- Do not tag or publish until required gates pass. Physical GPU, privileged
  kernel, Windows and cross-host execution are not verified by mere object
  emission or Linux host execution.

## Increment 1: native field offsets

- `native_offset<T>(field)` implemented in semantic layout and constant
  lowering, including generic specialization, named aliases and privacy.
- C fixture matches offsets from `offsetof`; debug/release, invalid record,
  field, argument, and private field cases pass. Win64 COFF and AArch64 ELF
  emission pass, not hosted execution.
- Native suite: 121 passed, 0 failed, 4 cross-target checks skipped.
- Memory regression: 46 diagnostics, 54 guarded allocation runs and
  randomized traces passed. All 846 SDK declarations retained.
- Strict Linux seed == stage1 == stage2. SHA-256:
  `8d10bdee3234fbced5da9e4d0bae938faed5b260ba9080b22b6ac91b8abeafa3`.
- No new archive, release tag or publication. Graphics and hosted target
  execution gates have not been rerun in this environment.

## Increment 2: bounded atomic operations

- Added raw 32/64-bit atomic fetch-and/or/xor using the existing x86-64
  locked CAS bridge. Updates retry on contention, return the observed old
  word, and do not expose a new unchecked memory access path.
- Added all fourteen 32/64-bit atomic load/RMW entry points to scoped
  `std.mem.mapping`. Mutations require exclusive slot loans; invalid or
  closed mappings, misalignment and out-of-bounds accesses fail.
- Debug/release raw and mapping probes passed, including three concurrent
  workers and high-bit masks, immutable-slot rejection, freestanding
  execution without unresolved symbols, and Win64 object emission.
- Native tests: 121 passed, 0 failed, 4 cross-host skips. All 846 previous
  public SDK declarations preserved; 20 additions pin 866 declarations
  in the provisional stable baseline. Offline docs regenerated and checked.
- Compiler sources and seed unchanged. No new distribution or release.

## Increment 3: kernel object preflight

- Added a conservative GNU-binutils preflight for compiler-generated,
  integer-only, closed-world AMD64 ELF objects. It checks section types,
  undefined symbols, instructions, direct control flow, modeled prologue/
  stack accesses, non-recursive call graph and frame/combined stack budgets.
- The Kbuild example invokes this check and removes failed objects.
  Standalone build-rule fixture passed (not a real Kbuild invocation).
- Freestanding example passed: five functions, 224 bytes of modeled Tick
  stack. Negative controls cover FP, undefined symbols, recursion,
  syscall, indirect call, red-zone, per-frame and aggregate stack limits,
  and non-ELF output. Native suite: 122 passed, 0 failed, 4 skipped.
- This is not objtool or a kernel ABI/runtime proof; matching headers,
  kernel configuration requirements and a disposable VM remain required.
- SDK compatibility (866 declarations) and offline docs checks passed.
  Compiler seed unchanged. No publication.

## Increment 4: nested native layout syntax

- `native_offset<T>(field.path)` now resolves nested C-compatible records,
  sums the checked native offsets, validates each component's visibility,
  and rejects scalar descent or evaluated expressions. Layout queries also
  work as parameter defaults, retaining ordinary lazy default evaluation.
- C `offsetof` comparison, packed/nested generic records, private fields,
  debug/release and Win64/AArch64 object-emission controls passed.
- Native tests: 122 passed, 0 failed, 4 cross-host skips. Memory diagnostics,
  guarded allocation and randomized native traces passed. 866 SDK declarations
  preserved and offline docs checked.
- Strict Linux bootstrap passed; seed SHA-256:
  `4971171c51b026ae94ce1002e3cd29b06df9b8a24ff3ddc0b239f8ab6fbeb7b0`.
- The full local SDK gate passed for increment 3, including software EGL,
  Wayland, setup GUI, installed compiler/SDK and uninstall. Vulkan SPIR-V
  compilation passed; no compatible ICD, so actual Vulkan rendering skipped.
  Increment 4 SDK rerun in progress. No release archive or tag produced.

## Increment 5: native processor queries

- Added opt-in `std.cpu.native` and dependency-free AMD64 assembly bridge,
  returning typed CPUID registers, checking advertised leaf limits and
  XSAVE/OSXSAVE before XCR0, and exposing a fenced TSC sample when supported.
  Instruction permission remains a context trust requirement; subleaf
  semantics and TSC calibration are not inferred from hardware flags.
- Linux debug/release execution agrees with an independent C CPUID/XCR0
  probe. The Microsoft x64 register ABI (including RBX preservation) is
  exercised on Linux; Win64 COFF emission passes, not native execution.
- Native suite: 123 passed, 0 failed, 4 skips. Five additive declarations
  pin 871 public SDK declarations; existing signatures and docs verified.
- Increment 4 full SDK regression gate passed (Vulkan runtime still
  skipped for absent ICD). New CPU fixture is integrated into that gate.
  Latest SDK rerun is active. No compiler or seed changes, no release.

## Increment 6: lexically owned virtual memory

- Added the short form `let mut area = mapping.open(size) else error cause
  { ... }`, with a hidden two-word slot, receiver calls and best-effort
  scope-exit cleanup. Immutable bindings permit read-only loans. Explicit
  slots remain available for manual lifetimes. Existing file ownership
  uses the same checked lowering; arbitrary helpers cannot borrow opaque
  slots. The existing trusted `sync.spawn_stream` file move remains valid.
- Tests cover success/failure, explicit close, return, break, continue,
  native allocation, invalid offsets, exact close counts, privacy,
  immutable borrows, worker moves, and Win64 object output.
- Native suite: 125 passed, 0 failed, 4 cross-host skips. Memory diagnostics,
  guarded allocation and randomized traces passed. All 871 declarations
  retained. Strict seed == stage1 == stage2, SHA-256:
  `4159f19a0991f65b135eaacd452d2f712860454b614753da3d1f7ddf473e3e15`.
- Increments 5 and 6 full local SDK gates passed, including real mapping
  and worker move fixtures, isolated Wayland/software EGL, installed SDK
  and setup. Vulkan lacks a compatible ICD; the runtime check was skipped.
- Broader compiler-phase verification uncovered a stale standalone UTF-8
  validator mirror (frontend fixture returns 4). This preexisting gate
  failure is separate from the resource ownership regressions; follow-up
  required before publication. No tag or release archive produced.

## Increment 7: restore broader release verification

- Synchronized the standalone UTF-8 validator with the existing embedded
  source and added a deterministic generator/check. No compiler behavior
  or seed changes were needed.
- Migrated stale frontend, TSS mutation, LTO, source-package and smart-build
  regression inputs to the current Tick grammar. Kept their assertions;
  all 19 deliberately corrupted IR arenas are now rejected by the verifier
  rather than failing to parse the baseline.
- Full local compiler-phase script passed, including independent and
  combined optimization passes, frontend, TSS, allocation failure,
  diagnostic categories, LTO, native C ABI and aggregate interop.
- Source package checks passed (reproducibility, dependency and content
  hash enforcement, explicit resource limits, Win64 object output).
  Smart-build graph/cache invalidation, corrupt-cache fallback and cycle
  refusal passed. Concurrent directory reservations can emit a harmless
  mkdir collision diagnostic before retrying; builds still succeeded.
- No release published. Remaining full release checks include additional
  hosted targets, external corpus replay, physical GPU and actual kernel
  integration. Local compiler and SDK tests are not substitutes for them.

## Increment 8: Linux bootstrap and strict release preflight

- Restored the broad Linux bootstrap suite using explicit file slots where
  a user helper must borrow them, and updated legacy lexer/parser/body/
  generic fixtures to the stable grammar. The generator for the frozen
  SHA-256 module reproduces it byte-for-byte; compiler source and seed
  behavior remain unchanged.
- Full Linux bootstrap passed: independent stage2/stage3 ELF object SHA-256
  `b9d74ed0a4a0e2e9061ef50128dac62a3f50a4c4984c62d7f73051293f8df859`
  matched. Hosted release-stage binaries matched too. Frontend, TKC,
  native file/worker/network/process tests, freestanding PIE without
  interpreter/dependencies/relocations, package and CLI tests passed.
- All four standalone frontend/lowering fixtures passed; local RC.1
  generic/worker diagnostics and i686/AArch64/Windows object emission
  passed. Multi-target manifest and Glide link checks passed; PE linking
  explicitly skipped because MinGW is missing. All formatting checks
  passed. Local HTTP/TLS checks passed (not stunnel).
- Full local SDK gate, including the new file-lifetime fixture, passed.
  Vulkan pixel rendering still skipped for missing ICD. Native memory
  checker independent replay matched 167 controls; original frozen 239
  checkpoints absent. The independent Python model had 3 passing unit tests;
  the Z3-dependent suite could not run successfully without z3.
- Added strict preflight for required release inputs, which reports missing
  prerequisites before expensive rebuilds but cannot certify a runtime.
  The full gate correctly exits nonzero here. Missing: MinGW C/C++,
  Wine, Windows linker and curl, stunnel, Z3 binary/Python module,
  JSON/TOML pinned corpora, original frozen TSS checkpoints, live Wayland
  session. Native Windows and actual privileged kernel-module checks
  additionally need an appropriate external host/VM.
- Release notes are marked as a draft and reflect actual local results.
  No tag, distribution archive, or publication has been attempted.

## Increment 9: release fail-closed and kernel module build checks

- Added a separate Kbuild-only gate with strict diagnostics, ELF64 AMD64
  module metadata, matching kernel release, GPL license, linked function
  symbols and evidence hashes. It never loads a module. Synthetic positive
  and negative controls passed; real Kbuild remains blocked by missing
  configured headers and Module.symvers, and runtime testing requires a VM.
- Preflight now checks the pinned Git revisions and clean worktrees for
  the JSON and TOML corpora rather than relying on counts alone. Synthetic
  controls cover valid, wrong-revision, modified, extra-file and nested
  paths. The missing external corpora still block the strict release.
- The GitHub workflow is now Linux candidate validation with read-only
  permissions; it cannot create a release or tag based on local checks.
  Native Windows and kernel runtime proof remain separate requirements.
- Redesigned native Tick Setup and exercised GUI installation at 800x640
  and 640x600, verifying the installed payload on both runs.
- Full native regression suite: 127 passed, 0 failed, 4 cross-host skips.
  The strict release preflight correctly refuses to proceed on this host.

## Increment 10: installer typography and Glide alignment

- Native text boxes now vertically center shaped lines without changing the existing top-aligned functions. Linux readback checks separate top-aligned and centered glyph cache entries.
- Unified installer geometry and DM Sans private fonts, with SIL OFL and system fallback. Four checkboxes share one grid and the same baseline.
- Linux GUI click-to-install at 720×560 and 640×560, EGL/Wayland regressions, SDK install/build/uninstall and Win64 COFF emission passed. Native Windows and Vulkan hardware execution remain unverified.
- Added one public SDK declaration to the 1.0 baseline; 872 declarations now preserved.

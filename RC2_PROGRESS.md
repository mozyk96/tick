# Tick 1.0.0-rc.2 — progress

Read `RC2_DESIGN.md` first. This file is the short, always-current checkpoint.

## Current milestone

M1–M3 are complete (M3: `1c20486`). **M4–M6 are in progress, not complete.**
M7 and M8 can advance on independent work packages while the remaining
language and ownership dependencies are implemented. See the execution
plan below for the order and completion gates. Passing an increment's tests
is not equivalent to completing a milestone.

## Completed changes

### M1 (commit: see git log "rc2: establish baseline, design and progress")
- Verified baseline at `82dcc09` (`1.0.0-rc.1`).
- Wrote `RC2_DESIGN.md` (normative) and this file.

### M2 — Linux seed
- Verified the existing rc.1 x86-64 Linux seed with a tool-only PATH
  excluding Cargo and rustc. With Zig 0.17.1 cc, seed == stage1 == stage2
  (SHA-256 `6e7218b0fafcd025d4717044b68108fe0e47314e377c185d82a610d484f28f61`).
- Checked rejection of a modified checksum and of a different executable
  linked by /usr/bin/cc, with no installation in either case.

### M2 — cross seeds
- `bootstrap/verify_cross_seed.sh win64` (Wine 10) and `aarch64`
  (QEMU 11.0.3) passed. Each cross-build, seed and both rebuilds
  matched byte for byte with Zig 0.17.1 cross linking. Rechecked Linux
  after sharing the unpack and checksum step.

### M2 — integration suite and target diagnostics
- Finished the Python CLI port. Combined stdout/stderr for diagnostics,
  tested the documented scalar SIMD fallback, isolated file I/O, fixed
  runner arguments and separated unconfigured targets from passes.
- The port exposed an i686 regression. Reject unsupported scalar widths
  before wrapping them in optional, array, record or Result types. Both
  i686 targets now report E_TARGET_TYPE before invoking any linker.
- Refreshed the three seeds after the compiler fix, stripping host-specific
  startup debug paths. All three fixed points reverified. Current checksums
  are in `bootstrap/seed/SHA256SUMS`. The version string remains rc.1.
- All 31 integration groups passed, including Win32/Win64 via Wine and
  i686/AArch64 via QEMU. Six additional compiler groups passed for
  imports, diagnostics, syntax, range semantics, limits and DCE.

### M2 — native release gate
- Switched all bootstrap and release scripts to the verified driver. All
  eight release groups passed with 37 native groups and no skips
  (`build/release.4gBdLM`). All four additional probe groups passed
  separately. Test coverage is grouped by behavior, not by the original
  function count. Frontend and lowering fixtures also run in the release gate.
- The native suite compares x86 instruction bytes, frame and branch encoding,
  valid/invalid ELF relocations, deterministic objects, 32/64-bit division
  rules, TKC/TKS schema, round trips, malformed input and resource budgets.
  Retired implementation-specific IR checks use native diagnostics, pass
  reports and runtime results. No alternate backend is required.
- Switched the doc generator and CLI version test to `VERSION`. Verified
  the replacement Unicode generator against both Unicode 18.0.0 input
  files. Its output matched `lexer_unicode_data.tk` byte for byte.

### M2 — recovery toolchain retirement
- Removed the Rust compiler, Cargo manifests, recovery tests and Rust Unicode
  generator. The README, SDK and compiler docs use the verified native seed.
- Disabled the object cache during bootstrap. Reverified Linux with Zig
  0.17.1 on a tool-only PATH without Cargo or rustc and with `TICK_CACHE_DIR`
  set. Both rebuilds matched the seed, and the cache path was never created.
- Verified the full release gate in the retirement tree. All eight release
  suites passed and the native suite reported 41 passed, zero failed and zero
  skipped, with all five targets exercised. The Linux and Win64 compiler
  objects reproduced byte for byte. Local logs are in `build/release.QKf7NZ/`.
- The object-header comparison now uses `emit-object` directly, and the
  allocation probe selects its wrapping linker at the Linux x86-64 target
  level. The final gate passed with `TICK_LINUX64_LINKER` set to the Zig wrapper.
- `python3 docs/render.py --check` and the staged diff whitespace check passed.

### M3 — module and source limits

- `project.tkc` accepts `limits.modules`, `limits.source-bytes`, and
  `limits.file-bytes`. Defaults are 4096 modules, 256 MiB across the project,
  and 16 MiB per source file. Standalone files use the same defaults.
- The loader counts each entry, local, SDK or packaged module once. It
  checks each file against both the per-file and remaining project budget
  and reports the configured limit with the observed count. Import depth is
  capped at 256 edges. The lexer accepts byte offsets beyond 1 MiB.
- Tests compile 81 modules, a project above 4 MiB, and individual files
  above 1 MiB. They also cover exact configured limits, overflows, repeated
  imports, transitive package accounting and both sides of the depth cap.
- Linux x86-64, Windows x86-64 and Linux AArch64 seeds each reproduced
  byte for byte. The full release gate passed all eight suites, including
  41 native groups with zero failures and zero skips. Logs are in
  `build/release.GUFNzp/` and `build/rc2/m3/loader-release.log`.

### M3 — syntax and generic storage

- The lexer and parser use checked growable token and node arrays without
  the 100,000-token or cursor ceiling. Stored lexemes use at most 16 bytes
  each plus a single EOF entry per source. The 32-bit token end offset is
  checked. Syntax and nested comments now allow 256 levels.
- Generic declarations, cloned nodes and interned names grow with allocation
  checks. `limits.generic-instances` defaults to 65,536 specializations,
  reports the configured and observed counts, and counts reused jobs once.
- Fixtures compile more than 100,000 tokens and 513 distinct specializations,
  including a specialized name beyond the old 4096-byte limit.
- All three native seeds reproduced. The release gate passed all eight
  suites, with 42 native groups and no failures or skips. Logs are in
  `build/release.mrOrlF/` and `build/rc2/m3/frontend-release-final.log`.

### M3 — TKC limits

- TKC data and schemas accept up to 8 MiB and 1,048,576 value nodes with
  checked growth and named limit diagnostics. Project manifests, formatter
  input and Smart Build graphs use the same byte budget. Interpolation is
  limited to 8 MiB of resolved strings and 32 MiB examined.
- Fixtures cover large data and schemas, manifest and formatter entry
  points, node and byte limits, and bounded interpolation and validation.
- All three seeds reproduced. The release gate passed all eight suites,
  with 42 native groups and no failures or skips. Logs are in
  `build/release.esfqzj/` and `build/rc2/m3/tkc-release.log`.

### M3 — fixed-array frame budget

- `limits.frame-bytes` defaults to 65,536 bytes per function and is
  configurable in `project.tkc` up to the native frame offset range. Storage
  accounting is checked `usize`, reports `limits.frame-bytes permits N,
  observed at least M` as `E223`, and rejects overflow and local region size
  overflow.
- Individual arrays and buffers may use up to the backend's 524,280-byte
  region limit instead of 4096 bytes. `zero_bytes` and `array_fill` enforce
  the limit; `file_open` still accepts buffers of at most 4096 bytes. The
  Win64 directory search owner is capped at 4096 bytes, and AMD64/AArch64/i686
  fill loops use checked offsets and the raised region limit.
- `fixed_array_frame_budget` exercises a 4097-element array and a 32760-byte
  buffer in debug and release, a passing 73,728-byte project limit, and a
  rejected 73,727-byte limit that leaves no output artifact. Cross runners
  also execute the large-frame probe. `checked_byte_buffers` and
  `verify_native_memory.py` cover the new limits. `docs/SPEC.md` and
  `docs/SDK.md` and their rendered HTML were updated;
  `python3 docs/render.py --check` passed.
- All three seeds reproduced byte for byte and were refreshed (checksums in
  `bootstrap/seed/SHA256SUMS`). The full release gate passed all eight suites,
  with 43 native groups and zero failures or skips. Logs are in
  `build/release.JPPz5w/`, `build/rc2/m3/final-release.log` and
  `build/rc2/m3/final-cross-seeds.log`.

### M3 performance baseline (§4.2)

Use the source tree from `7d0a9c0` as the fixed corpus. From its root on
x86-64 Linux (Ryzen 5 5600H), unset `TICK_CACHE_DIR` and `TICK_STDLIB` and
set `LC_ALL=C`. Run `/usr/bin/time -f '%e %M' "$compiler" emit-object "$source" "$object"`
three times for each source, using absolute compiler and output paths.
Report the median wall time and median of the per-process peak RSS values.
The baseline compiler was the verified M2 seed. Local raw measurements are
in `build/rc2/m3/`.

| Corpus source under `bootstrap/` | M2 wall / peak RSS | M3 loader | M3 frontend | M3 TKC |
| --- | ---: | ---: | ---: | ---: |
| `compiler.tk` | 3.64 s / 109908 KiB | 2.82 s / 109520 KiB | 2.81 s / 109608 KiB | 2.79 s / 109248 KiB |
| `optimization_conformance.tk` | 0.09 s / 10384 KiB | 0.10 s / 10464 KiB | 0.10 s / 10432 KiB | 0.10 s / 10344 KiB |
| `tkc_conformance.tk` | 0.65 s / 29180 KiB | 0.54 s / 28860 KiB | 0.53 s / 28856 KiB | 0.53 s / 28800 KiB |

### M4 — canonical spellings and import paths (first increment)

- `public`, declaration-level standalone `mut`, `and`, `or`, `not` and
  `elif` use the same tokens or AST nodes as their rc.1 equivalents.
  The lexer owns the temporary `legacy_syntax()` gate; legacy visibility,
  logical operators, loop spelling, qualified names, imports, short functions,
  and declaration-level `let mut` remain usable during migration.
  Canonical colon-separated named arguments already worked in the M3 compiler.
- `use project.name` and nested project paths resolve from the entry source
  directory, without SDK fallback; directory and file symlinks are rejected
  under the stable-tree assumption. `use std.net.http` resolves to the
  existing SDK's flat `net_http.tk` filename during migration.
  Bare package imports resolve through the existing dependency lockfile.
  Aliases and re-exports share the existing import resolution.
- Dotted qualified structure names and constructors work. Simple one/two
  parameter generic calls no longer require adjacency around the opening
  angle bracket; nested/inferred generic calls remain pending.
- Added `rc2_canonical_binding_visibility_and_logic` and
  `rc2_canonical_import_paths_and_qualified_types` integration groups and
  lexer conformance cases. Extended the source package suite for canonical
  bare imports and rejection of explicit project imports in packages.
- The Linux x86-64 seed was rebuilt with the checksum-verified official Zig
  0.17.1 toolchain and refreshed. Strict `bootstrap/bootstrap.sh` passed:
  seed == stage1 == stage2. The Linux bootstrap suite passed, including
  deterministic compiler objects, SDK probes and local package checks.
- The Win64 and AArch64 seeds were refreshed from two independently rebuilt
  Linux compilers. For each target, cross-emitted objects and Zig-linked
  binaries matched byte for byte (PE timestamp pinned with
  `SOURCE_DATE_EPOCH=1`). **Target-hosted execution is still unverified**:
  Wine and QEMU are unavailable in the cloud environment. Run both
  `verify_cross_seed.sh` target checks on a configured host.
- Native suite: 41 passed, 0 failed, 4 skipped (cross runners unavailable).
  Source package suite and Linux bootstrap suite passed separately. The eight
  suite all-target release gate has not been rerun for M4. Raw local logs
  are under `build/rc2/m4/`; they are intentionally not tracked.
- No release tag was created and the compiler version remains rc.1.

### M4/M5/M6 — transparent aliases, scoped array loans, ownership IR

- Added declaration tag 45 for `type Name = T` and `public type`. Aliases
  resolve forward and across imports, preserve the underlying scalar/record/
  optional/Result representation and numeric range contracts, detect cycles,
  and share the declaration namespace with functions and structures.
- Added explicit inclusive range spelling `T[lo..=hi]`. Legacy
  `T[lo..hi]` is still inclusive until migration; exclusive type ranges
  must not silently change the meaning of legacy compiler/SDK source.
- Range aliases retain their contract at bindings, parameters and results.
  Reject constrained aliases at fields, Result payloads, FFI trust boundaries
  and wrappers that cannot retain the contract. Array aliases, alias
  constructor calls and source-package/interface aliases are not implemented
  in this increment. No claim of complete M5 or full generic inference.
- Added `ref T[N]`, `ref mut T[N]`, `ref T[]`, `ref mut T[]` in
  parameter position. These use the existing call-scoped shared/exclusive
  region loans; scalar/record reference values, escaping loans and general
  ownership/move analysis remain unsupported. Legacy array parameters
  keep their behavior during migration.
- TSS strict replay now verifies that standalone cleanup and terminal
  ownership transfer refer to genuinely owned locals. Lowering emits an
  ordinary local read for a copyable return temporary after cleanup, rather
  than classifying the temporary as a move. Added a corrupted-IR regression
  for scalar terminal move. Existing ownership merge and cleanup checks stay
  active. This is a foundation increment, not the complete TSS v2.
- Native suite: 43 passed, 0 failed, 4 skipped (Wine/QEMU unavailable).
  Lexer, lowering and TSS corruption probes passed. Source package suite
  passed, as did the Linux bootstrap suite. Linux strict seed == stage1 == stage2 passed with Zig 0.17.1;
  both Linux compilers emitted equal cross objects and equal stripped
  Linux/AArch64 and Windows/x86-64 seed binaries (SOURCE_DATE_EPOCH=1).
  Target-hosted cross execution and all-target release gate remain pending.
- Fixed corpus, cloud x86-64 Linux, same compiler source revision:
  compiler 3.84 s / 110960 KiB, optimization fixture 0.03 s / 7676 KiB,
  TKC fixture 0.69 s / 30540 KiB (single uncached emit-object run,
  measured using wait4). Do not compare timings across different hosts
  as a performance claim.
- No release tag; compiler version remains rc.1.

### M4/M5/M6 — array literals and package aliases

- Parse canonical array literals with trailing commas. Infer a homogeneous
  fixed array or check its declared element type and length. Empty literals
  initialize explicitly typed dynamic arrays. Nonempty dynamic literals,
  nested literals and non-local-initializer literals diagnose E223 until
  ownership and fallible allocation contracts support those forms.
- Lower literal values in source order exactly once, including effectful
  calls. Added typed IR list verification and scratch storage layout; all
  native backends emit fixed literals, including managed record elements.
- Strict TSS replay rejects a malformed element count and reinitialization
  of an already-owned fixed managed region, as well as the existing
  dynamic-region check. Analysis fuel is now reset per function rather
  than per module; individual CFGs retain the same analysis fuel/state caps.
- Public transparent aliases are carried through source-package and native
  interface validation (including unit declaration matching).
- Final native integration: 44 passed, 0 failed, 4 skipped. TSS corruption
  and source-package probes passed. Linux bootstrap suite and strict
  seed == stage1 == stage2 passed using Zig 0.17.1. Two Linux compiler
  stages emitted identical cross objects and stripped seeds for AArch64
  and Win64. Cross-target hosted execution and the full release gate
  remain pending because Wine/QEMU and release dependencies are absent.

### M4/M5/M6 — array type aliases

- Transparent aliases can name fixed byte buffers, fixed general arrays and
  dynamic arrays, including chained and imported aliases. Parameter context
  converts the underlying owner to a shared or exclusive call-scoped region
  loan (ref Alias / ref mut Alias). Local context retains owner storage.
- Region aliases still cannot wrap other array types, escape through results,
  become record fields or cross the native ABI. Explicit loans of non-region
  aliases diagnose E_BORROW. Existing mutability and conflicting-loan checks
  apply to alias uses without special exemptions.
- Native integration: 45 passed, 0 failed, 4 skipped; source-package suite
  passed. Linux strict bootstrap seed == stage1 == stage2; two Linux stages
  reproduced AArch64 and Win64 objects and binaries. The full hosted
  cross-target release gate remains pending.

### M4/M5/M6 — named constructors and argument evaluation

- Named structure constructors map fields by name, reject duplicates, unknown
  fields, and mixed positional/named forms. Explicit call arguments and
  constructor values evaluate once in source order rather than ABI order,
  including nested calls, omitted defaults, and wide aggregate parameters.
- Call/record IR retains physical argument storage and an optional separate
  evaluation permutation. TSS validates a complete, in-bounds bijection
  and replays in source order while preserving type and loan checks.
  Corrupted duplicate and out-of-range permutations are rejected.
- AMD64, AArch64 and i686 backends stage in source order then marshal to ABI
  or field positions. Reordered tail calls currently use the normal call
  path; restoring tail-call optimization for them is a follow-up.
- Native integration: 48 passed, 0 failed, 4 skipped. Named-call/constructor
  tests passed in debug and release, native record ABI and all four cross
  object targets covered. TSS mutation probe, source package suite, Linux
  bootstrap suite and strict seed == stage1 == stage2 passed. Two Linux
  stages reproduced AArch64 and Win64 cross objects and linked binaries.
  The i686 static linker succeeded, but this host cannot run i686 executables
  (Exec format error); no hosted cross execution or full release gate claimed.

### M4/M5 — reordered tail calls and explicit C ABI syntax

- Tail-recursive calls with reordered named arguments now stage values in
  source order and update the callee parameters in physical order before
  reusing the frame. Applies to AMD64, AArch64 and i686, with the existing
  eligibility/lifetime restrictions retained.
- Canonical extern "C" fn and export "C" fn use the same semantic ABI checks
  as the legacy forms (still gated by legacy_syntax). Unsupported ABI
  strings report E_FFI, generic FFI remains invalid. C function pointer
  spelling is unchanged; safe Tick function values are still pending.
- Native integration: 50 passed, 0 failed, 4 skipped. Reordered tail
  recursion verified by output and optimization report; all four cross
  targets emitted and linked the optimized tail-call fixture, each
  reporting one transformation. No cross runtime claimed. Source package
  and Linux bootstrap suites passed. Linux strict seed == stage1 == stage2; both Linux
  stages reproduced AArch64 and Win64 cross objects and seed binaries.
- A Zig Windows linker with debug output left program.pdb in the temporary
  link directory, causing rmdir to fail after a successful link. The
  pinned stripped linker (-g0 -s) avoids the sidecar. Handling arbitrary
  linker sidecars remains a separate toolchain issue.

### M4/M5 — dotted field interpolation

- Print templates accept local names and nested dotted field paths, using
  existing field lookup and typed IR instead of a separate evaluator.
  Malformed paths and unknown fields are rejected. Doubled literal braces
  remain supported. This is the print-specific prerequisite; arbitrary
  text-valued interpolation remains pending.
- Native integration: 51 passed, 0 failed, 4 skipped. Debug/release
  outputs and all four cross object targets covered. Source package
  suite and strict Linux seed == stage1 == stage2 passed. AArch64 and
  Win64 cross objects and linked seed binaries reproduced exactly.

### M4/M5 — canonical brace and Unicode scalar escapes

- Text literal validation and lowering share one escape decoder. Escaped
  braces are literal; braced Unicode escapes accept one to six hex digits
  and reject surrogates, values above U+10FFFF and malformed escapes.
  The UTF-8 scalar encoder is shared with TKC. Legacy @ spellings remain
  during migration.
- Native integration: 52 passed, 0 failed, 4 skipped (unconfigured hosted
  cross runners). Debug/release output, invalid escapes, and all four
  cross object targets covered. Source package suite and Linux bootstrap
  suite passed; Linux seed == stage1 == stage2. Both Linux compiler stages
  reproduced AArch64 and Win64 objects and linked binaries identically.
  No hosted cross execution or full release gate claimed.

### M4 — inclusive range spelling migration

- Converted 130 integer constraint spellings in 38 tracked Tick files
  under bootstrap and stdlib to explicit inclusive `..=`. Loop ranges
  were untouched. The rebuilt Linux compiler is byte-identical to the
  previous strict seed, so no seed refresh is needed.
- Native integration: 52 passed, 0 failed, 4 skipped. Linux bootstrap
  suite passed after migration. Legacy inclusive `..` type constraints
  still work until M9/M10; fully switching them to exclusive semantics
  requires migrating the remaining tests/docs and external source
  compatibility policy.

### M6 — ownership join regression

- Added a mutation to the TSS conformance fixture which first verifies
  valid IR, then removes the destructor of a branch-local owned dynamic
  array on exactly one predecessor. The verifier must reject the join
  with the specific E302 inconsistent-ownership diagnostic. This tests
  the existing must-release rule, not general source-level moves.
- All 19 IR mutations passed in debug and release; the compiler-phase
  verification suite passed. No compiler binary changes.

### M5 — first generic argument inference increment

- Infer a generic type parameter from an unambiguous scalar literal passed
  to a simple parameter or structure field of that type. Positional and
  named calls, two type parameters and direct imported generic declarations
  share the existing specialization cache. Default integer/float types are
  i32/f64. Conflicting evidence or insufficient evidence produces E_GENERIC;
  explicit type arguments remain available. Conservative shadow detection
  preserves ordinary function-pointer resolution. Nested type inference,
  identifier/expression inference and full typed resolution remain open.
- 53 native test groups passed, 0 failed, 4 skipped (hosted cross runners
  unavailable). New fixture passes debug/release and emits all four cross
  objects; source package suite, Linux bootstrap suite and strict Linux seed
  fixed point passed. Both Linux stages reproduced AArch64 and Win64 cross
  objects and linked binaries. No full cross-host release gate claimed.

### M7 — AArch64 fixed-region bounds elimination

- AArch64 now consumes the same verified fixed-region certificate as AMD64.
  Scalar, packed byte and wide aggregate reads/writes omit the conditional
  bounds branch only for direct, nonempty fixed regions marked proven.
  Wide writes still release the replaced managed element and stack staging.
- The regression inspects emitted AArch64 ELF instructions: six actual
  conditional branches disappear with six reported transformations.
  Unknown indices, dynamic and borrowed regions, and out-of-bounds accesses
  retain identical code and report zero transformations.
- Native integration: 54 passed, 0 failed, 4 skipped (hosted cross runners
  unavailable). Linux seed == stage1 == stage2; Linux stages reproduce
  AArch64 and Win64 objects and stripped linked seed binaries. This does
  not establish hosted execution of the optimized AArch64 paths.
- M7 remains open for further proof-backed placement and ownership optimizations.

### M5/M8 — canonical checked integer conversions

- `checked_cast<T>(value)` lowers to the existing checked conversion IR and
  returns an optional integer. Concrete built-in integer destinations and
  substituted generic type parameters work; invalid type/argument arity,
  named arguments and nonnumeric sources are rejected. Legacy spelling
  remains during migration. Float destinations and type aliases are not
  added by this increment; the existing AMD64 backend restriction remains.
- Reserved the intrinsic name and renamed a private backend helper to keep
  self-hosting compatible. The focused regression demonstrates debug/release
  results, a failed narrowing, generic substitution and target diagnostics.
- Native integration: 55 passed, 0 failed, 4 skipped. Numeric conversions
  conformance and source package suite passed. Linux strict bootstrap
  seed == stage1 == stage2; both Linux stages reproduce AArch64 and Win64
  objects and linked seeds. No hosted cross execution claimed.
- M8 is now in progress; target CPU predicates, typed variadics, function
  values, attributes and other system-facing mechanisms are still open.

### M8 — compile-time CPU predicates

- Compare `target.cpu` to the selected CPU profile by string literal, e.g.
  `target.cpu == "x86-64-v3"`. Equality/inequality and boolean combinations
  use the existing target evaluator; invalid names and ordering reject with
  E_TARGET. The selected profile name (default "generic", "native" means
  the native profile, not an inferred vendor name) flows through generic
  expansion, runtime feature selection, default arguments and lowering.
- Cache format v4 includes the exact profile name as well as ISA feature
  mask; profiles with equal masks cannot incorrectly share an object when
  target.cpu differs. Regression verifies a real cache hit only when the
  same profile is repeated, different executable output, inactive generic
  branch skipping and compile-time defaults.
- Native integration: 56 passed, 0 failed, 4 skipped. Frontend, TSS, generic
  and target conformance probes passed. Linux seed == stage1 == stage2;
  AArch64 and Win64 cross-emitted objects and linked seeds reproduced.
  Hosted cross runtime and whole release gate remain pending.

### M4 — compile-time constant dependencies

- Constants are now resolved before executable statements within their
  lexical scope, with a dependency DFS, cycle checks and a bounded nesting
  diagnostic. The compiler folds verified literal IR and does not reserve a
  runtime local for a constant. Integer/boolean operators, scalar literals,
  constant conditionals and references to later constants work; runtime
  dependencies, calls that cannot be evaluated, overflow and range violations
  report E_CONST.
- Module-private constants can be used inside module functions and constant
  parameter defaults; imported modules can have private constants. An
  explicit main can coexist with module constants. Local shadowing and
  immutability are preserved. Public/qualified constant references and
  general floating-point constant evaluation remain separate work.
- Native integration: 57 passed, 0 failed, 4 skipped. Native strict seed ==
  stage1 == stage2; AArch64 and Win64 cross objects and linked seeds reproduce
  exactly. Hosted cross execution is not claimed. The source package,
  frontend, syntax and TSS probes were exercised during this increment.
- M4 remains active; finish remaining canonical syntax work before moving
  to M5. No milestone completion is claimed for this increment.

### M4 — public module constants

- Public constants are evaluated in dependency order across imports and
  reexports. Both constant initializers and ordinary expressions can use
  qualified constants, including closed parameter defaults; private access
  reports E_MODULE_PRIVATE. No runtime storage is added.
- Native integration: 58 passed, 0 failed, 4 skipped. Strict Linux seed
  reproduces both bootstrap stages; AArch64 and Win64 object and linked
  output pairs match exactly. Cross-host execution remains unavailable.
- Next: defaults referencing earlier parameters and lazy optional expression
  fallback. General floating arithmetic in constants remains unsupported.

### M4 — optional binding expression fallback

- `let value = optional else expression` lowers to a single optional
  evaluation, a presence branch, and initialization on both edges. The
  fallback is lazy; payload and fallback types and numeric ranges are checked.
  Existing control-transfer block fallback is unchanged.
- Focused regression covers debug/release, evaluation order, invalid types,
  and dynamically allocated text. Native groups: 59 passed, 0 failed, 4 skipped.
  Linux seed == stage1 == stage2; both cross object and executable pairs match.
- Next: default expressions referencing earlier parameters in the callee.

## Historical RC.1 baseline (verified 2026-12-16, x86-64 Linux, rustc 1.100.1)

- `cargo test --locked --offline`: 72 passed (5 suites).
- `target/debug/tick build bootstrap/compiler.tk --release -o s1`: exit 0 (~1 s).
- `s1 build bootstrap/compiler.tk --release -o s2`: exit 0 (~5 s).
- `s2 build bootstrap/compiler.tk --release -o s3`: exit 0 (~6 s).
- `sha256(s2) == sha256(s3)` (byte-identical fixed point). `s1 != s2` because
  s1 is emitted by the Rust compiler's backend.
- `s2 version` and `s3 version`: `tick 1.0.0-rc.1`.
- At this baseline, the initial compiler came from the Rust recovery build.

## Repository map

- Native compiler and seeds in `bootstrap/*.tk` and `bootstrap/seed/`.
- Native integration suite in `tests/`, run by `tests/run_tests.py`.
- Conformance fixtures: `bootstrap/*_conformance.tk` and related scripts.
- Docs: `docs/*.md` (rendered to `.html` by `docs/render.py`).
- Untracked user files to preserve: `experiments/build/`, `RC2_AUDIT.md`,
  `RC2_SYNTAX_AUDIT.md`.

## Known bugs, limitations and blockers

- Full RC.2 language redesign (design §3) is not implemented yet. The first
  canonical spellings work alongside rc.1 syntax; the compiler itself has
  not been migrated. Cross-host seed execution and the full release gate are
  pending for this increment.
- Array parameter loans and basic transparent aliases are implemented; no general
  ownership/borrow value tracking, no full move analysis, no closures,
  no `async`, no enums/`match`, no attributes, no general text
  interpolation.

## Execution plan and milestone gates

The design remains normative; this is an implementation schedule, not a
reduction in scope. Keep the active work package end-to-end (parser, lowering,
semantics, verifier, backend, fixture), rather than adding syntax stubs.

| Milestone | Status | Completion gate (in addition to the design) |
| --- | --- | --- |
| M1–M3 | Complete | Recorded baseline, native bootstrap, resource limits. |
| M4 | In progress | Canonical grammar and legacy compatibility fixtures for §3, including the parser pieces of M5/M6/M8. A syntax-only stub is not a finished feature. |
| M5 | In progress | Typed generic inference incl. nested types, canonical arrays/indexing and methods, field visibility, enums/exhaustive match, general interpolation, closures per §3.11. |
| M6 | In progress | Owned moves/reinitialization, loans and lifetime/escape checking, partial initialization, defer and exactly-once reverse-order cleanup on all exits. Negative tests for each. |
| M7 | In progress | Proof-backed placement, copy/allocation elision, storage reuse, cleanup and check elimination; preserve checks without proofs and report real transformations. Broader lifetime optimizations depend on M6. |
| M8 | In progress | Target predicates, typed variadics/callable and ABI validation, attributes/layout controls, typed try/else, async per §3.11; remaining compiler boundary mechanisms and diagnostics. |
| M9 | Pending | Migrate compiler, SDK, examples and tests; resolve old inclusive range syntax and stream/intrinsic migration. |
| M10 | Pending | Remove legacy grammar, update seed/docs, assert old spellings rejected. |
| M11 | Pending | All §12 acceptance criteria, performance comparison, configured target runners and release gate; no unverified feature claims. |

### Ordered work packages

1. Complete the current M5 literal-inference checkpoint.
2. Advance M7 independently: extend existing fixed-region bounds proof to
   AArch64 instruction selection; retain checked paths for dynamic, borrowed
   and uncertain accesses. Then return to the semantic dependency chain.
3. M5: typed inference and nested specialization; use resolved types rather
   than growing the literal heuristic. Finish canonical sequence/indexing
   operations and checked conversions.
4. M5/M6: record receivers, visibility, enum representation and exhaustive
   match; general text interpolation; then ownership IR with explicit moves,
   reinitialization, scoped borrows, escape and cleanup/defer. Implement and
   test each vertical slice before starting the next.
5. M7: finish placement, move elision, storage reuse and redundant cleanup
   once ownership facts are available. M8 independent target/ABI/attribute
   work may proceed while M6-dependent async/closures wait for lifetime facts.
6. M9, M10, M11 in order. Do not mark a milestone complete until its gate
   holds; do not restart already passing work merely to create more reports.

### Verification cadence

- For a behavior change, first a focused regression demonstrating the missing
  behavior, then implement and run that regression. If green, move on to the
  next related change. Run relevant debug/release or negative tests when the
  feature affects semantics or safety. Do not repeat unchanged scenarios.
- Group related changes into coherent checkpoints. Run native integration and
  the affected subsystem suites once against the checkpoint. Refresh seeds
  and verify reproducibility once for each published compiler-changing
  checkpoint; tests/docs-only changes need no seed rebuild. Never publish a
  tree that cannot bootstrap. Run cross object emission for changed backends,
  not every individual code edit; no hosted-execution claim without a runner.
- At milestone boundaries run the relevant broader acceptance gate. Full
  release suites, cross-host execution and performance comparisons are
  required at M11 and earlier when a change crosses their safety boundary.
  A failure blocks the affected checkpoint: fix or record a precise blocker.
- Keep local incremental changes and update this checkpoint after meaningful
  progress; publish verified batches to GitHub. No progress percentages
  inferred from test counts.

## Exact next actionable step

M4: finish default expressions referencing earlier parameters and remaining
canonical declaration/expression grammar (including general optional fallback). Then close M5, M6, M7 and M8 in milestone order, using the
completion gates. Do not restart completed increments or mark partial
features complete.
Keep legacy_syntax until M9/M10. Hosted cross execution is still unavailable
in this environment; distinguish cross object verification from execution.

## Resuming

1. `git log --oneline -5`, `git status --short`, read this file and
   `RC2_DESIGN.md`.
2. Recreate the compiler with `sh bootstrap/bootstrap.sh` (see `bootstrap/README.md`).
3. Never commit `experiments/build/`, `target/`, `build/` or untracked audit
   files.

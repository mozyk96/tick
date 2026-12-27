# Tick 1.0.0-rc.2 — progress

Read `RC2_DESIGN.md` first. This file is the short, always-current checkpoint.

## Current milestone

Owner schedule updated 2026-12-20: RC.2 syntax/system mechanisms, RC.3
libraries including TLGP and Glide, RC.4 final TSS and all-target build,
then 1.0.0. Phys and AI are deferred to 1.1. The original milestone table
below remains technical tracking, not the release allocation. See revised
schedule in RC2_DESIGN.md.

M1–M3 are complete (M3: `1c20486`). **M4–M6 are in progress, not complete.**
M7 and M8 can advance on independent work packages while the remaining
language and ownership dependencies are implemented. See the execution
plan below for the order and completion gates. Passing an increment's tests
is not equivalent to completing a milestone.

## Checkpoint 02 — compiler language implementation

- Migrated the 80 transitively reachable native compiler modules to the
  canonical public declaration, mutable binding, boolean, conditional, loop,
  import and dotted qualification syntax. Array parameters use explicit
  `ref` / `ref mut`. Compatibility is retained for the RC.3 libraries.
- Implemented mutable record field paths and compound assignment, including
  nested records with managed fields.
- Implemented typed Result propagation in `let value = try call()` and
  void-success discard. Incompatible error types are rejected.
- Extended generic inference to visible scalar-typed local bindings and
  parameters (including contextual literals and specialized generic bodies).
  Implemented explicit nested local record specialization in annotations and
  calls. Full expression-based inference remains open.
- Implemented enum declarations, public/imported variants, positional/named
  payload initialization, exhaustive statement matches, scoped payload
  binding, duplicate and missing case rejection, and layout verification.
  Enums use a tag and typed storage for all variants, not a compact union.
- Updated the parser newline/position regression: it previously used
  unsupported `match` as its invalid token; now it uses a missing binding
  name, preserving the Unicode/newline position assertion.
- Fixed probe test project roots for canonical project imports.

This is a development checkpoint, not a released RC.2. Remaining RC.2
language work includes slice views and their loans, complete sequence methods,
record receiver declarations, cross-target general text interpolation,
full generic inference, typed function values and variadics, layout controls,
and any additional low-level constructs still not implemented. Closure/async
support must be either fully implemented or explicitly documented as rejected.
Full safety/optimization and final build gates are allocated to RC.4, but
existing safety semantics remain mandatory throughout.

## Checkpoint 03 — visibility, owned interpolation, deferred calls

- Canonical `public` record fields now have module visibility; unmarked
  fields are private. Reads, construction, nested assignment and text
  interpolation enforce visibility. Compiler schema fields migrated to
  explicit visibility; legacy `pub struct` remains compatible with RC.3 SDK.
- General text interpolation now constructs owned text on AMD64 Linux and
  Windows, using the same integer, boolean, float and text formatting as
  print. It evaluates each part once, checks allocation size and failure,
  copies bytes before releasing inputs, and verifies the new IR representation.
  Direct print interpolation remains available on other native targets;
  general interpolation values there return E_TARGET.
- `defer call()` registers a checked void-returning call in its lexical
  scope. Scope markers group LIFO deferred calls before owned destructors.
  The CFG inserts cleanup on normal scope exit, return, break, continue and
  Result error propagation. Return values are materialized first when
  necessary. Deferred blocks and non-void calls are rejected.
- The old fixture expecting non-print interpolation to fail now checks
  an invalid dotted interpolation syntax instead.

RC.2 still has pending slices/loans, declared receiver methods, general
generic inference, safe callable types, typed variadics and layout controls.
Existing compiler and SDK compatibility is retained until RC.3. Full
ownership and proof obligations remain scheduled for RC.4.

## Checkpoint 04 — sequence insertion, deletion and capacity

- Added canonical `array.insert(index, value)`, `array.remove(index)` and
  `array.capacity()` methods. The AMD64 implementation uses checked
  allocation growth, validated indices and overlapping storage movement.
  Managed elements transfer ownership without duplicate destruction.
  Invalid insertion returns false, invalid removal returns none;
  immutable and fixed-size receivers cannot be resized.
- Extended IR traversal, effect tracking, TSS representation and loan
  checks for both new operations. Windows x86-64 object emission passed.
  Other backends diagnose unsupported growable insert/remove.
- Grouped native integration: 75 passed, 0 failed, 4 skipped.
  Refreshed the Linux x86-64 seed and verified seed == stage1 == stage2.
  Cross seeds remain unchanged. Logs: `checkpoints/2026-12-20-04/`.

## Checkpoint 05 — safe typed function values

- Implemented `fn(T): R` as a distinct canonical Tick callable type.
  Concrete ordinary functions can be inferred or explicitly annotated as
  values, passed to typed parameters and called indirectly with the native
  Tick ABI. Supported signatures include scalar, text and record values.
- Separates Tick callables from C ABI function pointers in type interning,
  native layout and IR verification; checks exact argument/result types,
  null targets and forwarding of the optional native argument vector.
  Constrained results/parameters and borrowed region signatures are not
  addressable as safe function values yet. Hosted AMD64 only.
- Native integration: 76 passed, zero failed, four skipped. Strict Linux
  seed == stage1 == stage2 verification passed. Windows object emission
  passed. Logs: `checkpoints/2026-12-20-05/`.

## Checkpoint 06 — typed variadics

- Implemented trailing typed parameters (`values: i32...`) and positional
  calls with zero or more values after the fixed arguments. The native
  AMD64 implementation builds a temporary read-only descriptor and stack
  storage in the caller; no array heap allocator is used for the pack.
- Typed IR checks enforce element representation and non-escaping call-only
  view; the caller releases managed elements after the call. Tail-call
  reuse cannot invalidate the temporary storage. C variadics unchanged.
- Prefix arguments cannot be omitted or named in typed-variadic calls yet.
  Generic inference for variadic packs remains incomplete; other target
  backends diagnose unsupported calls. Windows object emission passed.
- Grouped native integration: 77 passed, 0 failed, 4 skipped.
  Strict Linux seed == stage1 == stage2 verification passed.
  Logs: `checkpoints/2026-12-20-06/`.

## Checkpoint 07 — lexical slice views

- Implemented `T[...]`, `array[start..end]`, inclusive `..=`, and
  `array.slice(start, end)` on hosted AMD64. Views use a non-owning
  three-word descriptor, never allocate, and cannot resize or escape.
- Shared views permit shared reads; explicitly typed `ref mut T[...]`
  views permit element updates and exclusively borrow their source.
  Shared subviews are supported. Exclusive subviews remain rejected.
  Scope exits release loans before destroying source storage.
- Slice parameters have a checked borrowed descriptor ABI. TSS now tracks
  slice roots and rejects conflicting writes, invalid cleanup and escaping
  initializers. Runtime range construction traps on reversed/out-of-bounds
  endpoints. Cross-target slice construction is rejected, not emulated.
- Native integration: 78 passed, 0 failed, 4 skipped. Linux x86-64 seed
  reproduced stage1 and stage2 exactly. Logs: `checkpoints/2026-12-20-07/`.

## Checkpoint 08 — Unicode scalars and declared methods

- Added the distinct `char` type with single-quoted scalar literals,
  Unicode escapes, exact comparison and collection/optional support.
  AMD64 prints and interpolates all UTF-8 widths without locale dependence.
  `text_char(text, scalar_index)` returns `char?` and rejects an index
  beyond the scalar count, without conflating UTF-8 bytes and scalars.
- Structures now declare actual type-namespaced methods, with `self`,
  `ref self`, or `ref mut self` receiver. Borrowed methods use a native
  pointer to a checked record region on AMD64. Shared receivers are
  immutable; exclusive receivers require writable storage. Record reads
  and updates preserve managed-text ownership, including nested calls.
  Mutable field replacement is evaluated before reconstructing the record.
- Generic-structure methods and non-AMD64 borrowed receiver calls remain
  rejected. Legacy free-function receiver resolution remains for RC.3 SDK.
- Native integration: 80 passed, 0 failed, 4 skipped. Linux x86-64
  seed == stage1 == stage2. Logs: `checkpoints/2026-12-20-08/`.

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

### M4/M5/M6 — dependent defaults, optional fallback and array traversal

- Omitted arguments use a generated entry per call site. Explicit operands
  run once in source order. Missing values are initialized in declaration
  order with earlier parameters and module constants in scope. Declaration
  checks also cover unused defaults. Entries reuse return cleanup, preserve
  region indirection and forward hidden process arguments.
- Optional expression fallback is right-associative and lazy. The verifier
  checks payload types and merges possible ranges. All native emitters
  branch on the tag of one evaluated temporary, including wide payloads.
- Array bindings support checked reads with `a[i]`, recoverable `a.get(i)`,
  `a.len()` and dynamic `push` / `pop` on supported targets. Failed bracket
  reads trap. The fallback edge is effectful even when the result is unused.
  Methods currently resolve to the existing region operations during migration.
- `for item in a` supports fixed and dynamic array bindings. The length is
  captured once and the source is read-only during traversal. Item cleanup
  uses normal loop exits. Arbitrary sequence expressions and slices are pending.
- Verified with Zig 0.17.1. Refreshed all three seeds. Linux x86-64 and
  QEMU AArch64 fixed points match byte for byte. Two Linux generations
  produced identical Win64 objects and linked PE files (SOURCE_DATE_EPOCH=1).
  Windows execution remains unverified because wineserver cannot create a
  socket in this environment. The Win32 and Win64 runner groups were skipped.
- 65 integration groups passed, 0 failed, 2 skipped, including AArch64 and
  i686 Linux under emulation. Linux bootstrap, compiler phase, 46 memory
  diagnostics, 54 guarded allocations, randomized traces, 8 safety model tests
  and offline reference regeneration passed. The
  archived 239-case replay needs local checkpoints absent from a fresh clone.
  This is not a release gate pass.

### M4/M5 — checked indexed assignments and zero-initialized fixed arrays

- Added indexed writes for writable fixed and dynamic array bindings,
  including packed bytes, exclusive array parameters and compound
  assignments. The index is evaluated once; compound assignments read
  the old value before the right operand. Failed stores trap via the
  existing bounds-trap IR; immutable/shared regions and bad types diagnose.
- `mut buffer: u8[N]` and `mut numbers: i32[N]` initialize all elements
  to zero, including through aliases. Dynamic arrays, scalars and
  noninteger-element arrays require explicit initialization.
- Rebased both expression references for generic fallback/index AST nodes
  and the new indexed assignment node during specialization. Fixed literal
  count is not rebased.
- Added three integration groups with runtime results, error cases,
  invalid-index traps, generic bodies, and four cross-target object checks.
  Full native suite: 66 passed, 0 failed, 4 skipped (target runners absent).
- Linux seed refreshed with Debian 13 GCC 14.2.0-19, using the existing
  stripped seed linker wrapper. The two compiler generations matched
  byte-for-byte. Strict `bootstrap/bootstrap.sh` also passed (seed ==
  stage1 == stage2). Full compiler objects emitted for AArch64 and Win64;
  cross seeds remain the prior generation because configured cross linkers
  and runners are absent. Not a cross release gate or complete RC.2.
  Rendered documentation matches its Markdown source.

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
  canonical spellings work alongside rc.1 syntax; the reachable native compiler sources have
  been migrated; conformance examples and SDK compatibility are still staged. Windows seed execution and the full release gate are
  pending for this increment.
- Array parameter loans and basic transparent aliases are implemented; no general
  ownership/borrow value tracking, no full move analysis, no closures,
  no `async`, no attributes, no general text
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

M4/M5: finish full generic inference, explicit layout controls, generic
record methods and cross-target interpolation, slices and borrowed receivers.
AMD64 lexical slices, sequence methods, Unicode char and concrete declared
receiver methods are implemented. Exhaustive enum matches
are now implemented; extend as needed without rebuilding the existing path. Keep legacy_syntax until canonical migration (including RC.3 SDK). Follow the milestone gates above
for M6–M11. Before release, run Windows hosted verification and restore
the frozen safety checkpoints and SDK corpora. Keep VERSION at RC.1 until
the RC.2 acceptance criteria have been demonstrated.

## Resuming

1. `git log --oneline -5`, `git status --short`, read this file and
   `RC2_DESIGN.md`.
2. Recreate the compiler with `sh bootstrap/bootstrap.sh` (see `bootstrap/README.md`).
3. Never commit `experiments/build/`, `target/`, `build/` or untracked audit
   files.

### Checkpoint 02 verification

The grouped native suite reported 70 passing, one obsolete parser fixture
failing and four skipped; the corrected Unicode/newline diagnostic fixture
subsequently passed against the same compiler without changing its source.
Linux x86-64 seed refreshed with the host GCC linker; strict
seed == stage1 == stage2 verification passed. Logs are in
`checkpoints/2026-12-20-02/`. Existing AArch64 and Windows seeds are
unchanged; no hosted execution claim is made for them.

### Checkpoint 03 verification

Grouped native integration suite: 74 passed, 0 failed, 4 skipped. The
updated Linux x86-64 seed reproduced stage1 and stage2 byte for byte.
AArch64 and Windows seeds remain unchanged; Windows x86-64 interpolation
object emission passed, but hosted execution was not tested. Logs and
checksums are under `checkpoints/2026-12-20-03/`.

### Checkpoint 09 verification

AMD64 C ABI record layout attributes (packed, explicit alignments 1/2/4/8),
inference for scalar expressions/local fields/nested calls, generic record
receiver methods, and function attributes implemented. C roundtrip and
symbol tests included. Native integration: 84 passed, 0 failed, 4 skipped.
Linux x86-64 strict bootstrap: seed == stage1 == stage2. Other seeds not
refreshed. Remaining: exclusive slice reborrowing, more generic forms,
remaining ABI/target gaps and the language acceptance audit. No release tag.

### Checkpoint 10 verification

- Lexical exclusive and shared reborrowing of exclusive slices. Parent
  identity is tracked in the abstract state; live children block conflicting
  access and prevent early release.
- Typed variadics now support named fixed arguments and omitted defaults
  when the variadic pack is empty; positional packs retain evaluation order.
- Added AMD64 compile-time `native_size<T>()` and `native_align<T>()` for
  concrete C ABI layouts, including generic specializations. These are not
  queries of Tick storage layout.
- Native integration: 84 passed, 0 failed, 4 skipped. Linux strict bootstrap
  seed == stage1 == stage2. Cross seeds unchanged.
- Next: generalize generic parameter tuples and finish remaining syntax
  acceptance gaps. RC.2 remains unreleased.

### Checkpoint 11 verification

- Generic parameter tuples are no longer restricted to two types. Parser,
  nested type annotations, specialization keys, substitution and inference
  handle arbitrary tuples subject to the existing resource budgets.
- Generic inference now handles typed variadic packs, explicit typed array
  arguments, inferred array-literal bindings, and indexed element values.
- New regression includes four type parameters, nested record annotations,
  specialized methods, inference, duplicate and wrong-arity diagnostics.
- Native integration: 85 passed, 0 failed, 4 skipped. Linux strict bootstrap
  seed == stage1 == stage2. Cross seeds unchanged.
- Remaining gaps include deeper structural inference and target coverage;
  release criteria are not all established.

### Checkpoint 12 verification

- Structural generic inference now unifies nested record arguments and
  resolves compiler-interned type names during inference. Generic record
  member and already-specialized function result evidence is supported.
- Fixed native layout queries in projects without generic declarations,
  enabled queries and Unicode character literals in constants, and emit
  deprecated-function reference warnings.
- Native integration: 87 passed, 0 failed, 4 skipped. Linux strict bootstrap
  seed == stage1 == stage2. Cross seeds unchanged.
- Next: safe borrowed-region function values and remaining canonical
  syntax/target acceptance gaps. Release is not yet certified.

### Checkpoint 13 verification

- Safe Tick function values now accept shared/exclusive borrowed sequence
  parameters, with IR signature and alias checks for indirect calls. Scoped
  fixed arrays, dynamic arrays, and slices use the Tick calling convention.
- Generic inference includes optional payloads and sequence/range loop
  bindings. Optional comparison to none lowers to a single presence check.
- Native integration: 89 passed, 0 failed, 4 skipped. Linux strict bootstrap
  seed == stage1 == stage2. Cross seeds unchanged.
- Remaining: broader target implementations, canonical syntax audit,
  compiler mechanisms not explicitly specified (typed units), and the
  separately scheduled safety and full release verification.


### Checkpoint 14 — retained previous working tree

- Added cross-target slice object emission, native symbol preservation,
  and checked character conversions. The previous native integration log
  recorded 91 passed, zero failed and four skipped; Linux seed reproduced
  both stages. This is historical evidence, not a test run of checkpoint 15.

### Checkpoint 15 — implementation-only continuation

- Extended generic evidence for local sequence literals, slice expressions
  and slice methods, optional fallback bindings/expressions, ordinary
  function record results, and optional results from concrete and explicitly
  specialized functions. The explicit recursion limit remains enforced.
- Added native ARM64 and i686 checked integer/character conversion emitters:
  destination bounds and Unicode surrogate exclusion, tagged optional
  success/failure, and no unchecked narrowing.
- Added locale-free UTF-8 scalar printing and scalar-indexed text access in
  the ARM64 and i686 emitter paths. Missing or truncated scalar input
  produces an absent result. Existing AMD64 paths are unchanged.
- Extended layout-query lowering beyond AMD64 to C-compatible layouts.
- Added caller-owned scalar typed variadic packs on ARM64 and i686, reserving
  descriptor and element storage around the call and disabling tail-frame
  replacement for pack arguments. Managed packs remain AMD64-only.
- Added cross-target scalar array pop and capacity-query instruction emission.
- Sequence loops can materialize a local array literal or shared view once,
  keeping the temp in the lexical cleanup chain across the body and
  ending its lifetime at normal or break exit and on function return.
- Reserved async/await and added explicit unsupported-feature diagnostics
  for anonymous/capturing functions and async as permitted by design §3.11.
  No partial closure or future implementation is advertised.
- Updated the implemented grammar documentation. No full integration or
  runtime tests were run at the owner's request. The compiler itself was
  rebuilt; the new target paths must be verified before release.

Remaining RC.2 work (not certified complete): target parity for general
owned interpolation, managed typed variadic packs, typed indirect calls,
borrowed record receivers, array insert/remove and managed pop, other AMD64-only mechanisms; remaining
structural/imported generic and canonical grammar gaps, full constant
evaluation, exact ABI/layout coverage and the language acceptance audit.
Typed units have no approved detailed grammar or semantics in the design;
do not silently invent them. Retain legacy library compatibility until
RC.3; full TSS/Smart Memory and release verification are RC.4. Keep VERSION
at rc.1 while the remaining RC.2 implementation gates are open.

Linux compiler build: two successive generations matched byte for byte.
SHA-256: `fbc599b49b3909a2f50e64c348335a40f8ed794da38ad5da0f6f0b73c2d8bfa8`. The Linux seed was refreshed from this binary.
Cross seeds are unchanged. The HTML documentation was not regenerated because
the local Markdown renderer dependency is missing; Markdown is current.

### Continuation after checkpoint 15 — cross-target compiler parity

- ARM64 and i686 emit scalar growable array insertion and removal, using
  checked capacity growth, bounds checks, one evaluation of each argument,
  overlapping storage movement, and failure without mutation. ARM64 also
  emits managed element insertion, pop and removal with ownership transfer.
- Scoped borrowed record receiver reads, writes and address passing are
  emitted on ARM64 and i686, including nested method calls and wide records.
- Typed Tick function addresses and indirect calls now emit on ARM64 and
  i686 ELF/COFF. New relocation kinds preserve the function symbol address;
  indirect calls retain signature checks, null traps, value argument order,
  borrowed region handling and wide-result calling conventions. C function
  pointers remain AMD64-only.
- ARM64 managed variadic packs use caller-owned storage and release the
  owned elements after the call, preserving return registers.
- ARM64 can emit general owned text interpolation with checked allocation,
  UTF-8 scalar encoding, numeric and boolean formatting, and managed
  temporary cleanup. The existing reference-counted text representation is
  reused. i686 owned interpolation and managed variadic/array operations
  remain unsupported.
- Added six cross-target regression cases (native execution plus
  cross-target object emission), and updated the obsolete pre-checkpoint-15
  checked-cast negative fixture: confirmed that it already failed in the
  original checkpoint because integer checked casts had since been
  implemented. The negative floating-conversion check remains.
- Complete native integration suite: 97 passed, 0 failed, 4 skipped.
  The skipped cases require AArch64, Win64, i686 Linux and Win32 execution
  runners. Object emission is not equivalent to executing those targets.
  The environment cannot run a linked i686 binary (Exec format error).
- No new public syntax or dependency. The version remains RC.1; this is
  still unreleased RC.2 development. The normative revised schedule puts
  SDK, TLGP and Glide work in RC.3, and final safety/proof work in RC.4.

Remaining implementation gates: i686 owned text and managed sequence/packs;
remaining C ABI parity, deeper structural/imported generic inference and
canonical acceptance audit. Typed units still require an approved detailed
design; do not silently invent it. RC.3 library modernization and TLGP/Glide
have not been implemented by this continuation.
- Strict Linux bootstrap with the refreshed compressed seed and seed linker
  passed: seed == stage1 == stage2. Seed SHA-256:
  `44100941ff2da248e718b5afdb971b1fc8d2ccd2f9db2601bea5ae336592d9d4`.

### Continuation — i686 ownership, cross-target C scalar ABI and generic result inference

- i686 now emits an owned UTF-8 representation with a reference count,
  immortal literal headers, temporary release, record/optional projection,
  assignment and scope cleanup. General interpolation allocates and copies
  UTF-8 with checked lengths. The UTF-8 validator and argument-vector adapters
  now emit on both 32-bit targets.
- Managed array reads, assignment, fill, insertion, pop/removal and destruction
  emit on i686. Insert/remove move element storage; allocation/bounds failure
  releases staged values without changing the sequence. Typed variadic packs
  support managed elements and preserve return registers during release.
- ARM64/i686 emit scalar C imports, exports, indirect calls and library
  objects. Win32 cdecl exports have the required symbol prefix; no_mangle
  retains its raw spelling. i686 f32 return values bridge C x87 and Tick SSE
  conventions. Unsupported aggregate C signatures and unrepresentable
  variadic values are diagnosed rather than silently miscompiled.
- Generic inference now derives return evidence from structural argument
  unification, inferred constructors, nested calls and scalar direct-import
  results, including named and explicitly specialized calls. Imported
  aggregate result identities remain a limitation.
- Updated SPEC and known issues, and regression coverage for cross-target
  object emission, UTF-8 arguments, C scalar ABI (including f32), generic
  nested results, plus symbol spelling.
- Native integration: 101 passed, 0 failed, 4 skipped. The four runners are
  unavailable here. The new ARM64/i686 paths have object-level coverage,
  not hosted execution or allocation instrumentation. No new public syntax
  or dependencies.

This does not certify RC.2 completion. C aggregate ABI parity and qualified
aggregate generic-result inference remain open, typed units have no approved
grammar/semantics, and the canonical acceptance audit is incomplete. The
revised schedule still defers full TSS/Smart Memory verification to RC.4.
VERSION stays at RC.1 until the applicable implementation gates are satisfied.

Strict native bootstrap after this continuation passed byte-for-byte:
seed == stage1 == stage2, with SHA-256
`ee4d250a9e1268e8d8ccec6571dd05e7b83079c026d8d57221bf98e0a8a35206`.
The Linux compressed seed and bin/tick are updated. Cross seeds remain
historical, and HTML documentation has not been regenerated.

### RC.2 compiler milestone — native ABI, nominal generic identities, units and syntax

- AArch64 emits C aggregate arguments and results, homogeneous floating-point
  aggregate register groups, stack overflow arguments, hidden large-result
  storage, callbacks and exports. Both i686 backends emit representable C
  aggregate calls and exports, including indirect calls and target-specific
  structure-return conventions. Native pointer widths are target-correct.
- Generic inference preserves the module identity of aggregate results,
  including explicit caller-local arguments, inferred generic constructors,
  imported annotations, field evidence and transitively imported return
  types. Same-name declarations do not silently unify.
- Chained `elif` is the only accepted spelling, including expression chains.
  Active Tick source files were migrated. The canonical grammar was audited
  against the source and the remaining legacy SDK compatibility is documented
  for removal after RC.3 migration.
- The owner approved choosing the typed-units design. `@unit struct` adds a
  nominal single-field numeric type, explicit construction and extraction,
  same-unit addition/subtraction/comparison, scalar multiplication/division,
  and same-unit ratios. Ordinary integer proof obligations remain active.
  Other dimension combinations and implicit conversions are rejected.
  No automatic unit algebra, conversion factors or C ABI bypasses are added.
- The revised schedule is used for this RC.2 compiler milestone: existing
  SDK compatibility and library migration go to RC.3; full TSS verification,
  Smart Memory proof audit, compilation benchmarks and hosted platform
  verification go to RC.4. General float constant folding and more advanced
  generic signatures remain documented restrictions, not silently accepted
  behavior. RC.2 is a release candidate, not a stable 1.0 certification.

Final RC.2 verification (Linux x86-64):
- Native integration suite: **106 passed, 0 failed, 4 skipped**. The skipped
  cases require the unavailable hosted ARM64/Win64/i686/Win32 runners.
- Strict native bootstrap: seed == stage1 == stage2, byte for byte.
- SHA-256: `c9f4bb9bf3ad1d8ebf2346b4b7b4a9a9ccea0f2a567a93f86e6f943bd684756c`.
- VERSION, CLI version, Linux seed filename and object cache namespace are
  RC.2. Historical Windows x86-64 and AArch64 seeds are retained for
  recovery only; their refresh requires a configured cross toolchain.
- No Rust compiler or new native dependency was added. Markdown
  documentation is up to date; offline HTML remains historical because
  markdown-it-py is unavailable.

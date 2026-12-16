# Tick 1.0.0-rc.2 — progress

Read `RC2_DESIGN.md` first. This file is the short, always-current checkpoint.

## Current milestone

M2 — native bootstrap and recovery toolchain retirement. **Complete.**
M3 — growable compiler storage and configurable limits is next.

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

- Full RC.2 language redesign (design §3) is not implemented yet; the compiler
  still accepts only rc.1 syntax.
- Fixed limits remain in rc.1 places:
  `bootstrap/loader.tk:13` (80 modules), `:237` (4 MiB project),
  `bootstrap/lexer.tk:59` (100,000 tokens), `bootstrap/generics.tk:93,151`
  (512 templates/jobs), `:313` (262,144 nodes),
  `bootstrap/lower_body.tk:26,28` (4096-byte frame budget).
- No ownership/borrowing (`ref`, `ref mut`), no move analysis, no closures,
  no `async`, no enums/`match`, no `type` aliases, no attributes, no
  `extern "C"`/`export "C"` spelling, no general text interpolation.

## Remaining tasks (order)

1. M3: replace fixed capacities with growable checked storage; add configurable
   limits; extend tests.
2. M4: canonical syntax parser (dual acceptance) + fixtures.
3. M5: semantic analysis (methods, enums/match, type alias, closures,
   interpolation), generics redesign.
4. M6: TSS v2 ownership/borrow/init/cleanup; defer.
5. M7: Smart Memory + proof-driven check elimination.
6. M8: remaining features (async, error handling generalizations, attributes,
   FFI spelling).
7. M9: migrate compiler/stdlib/examples/tests to canonical syntax; refresh seed.
8. M10: remove legacy syntax acceptance; refresh seed; docs reconciliation.
9. M11: final verification record.

## Exact next actionable step

Record the M2 compiler's wall time and peak RSS on a fixed corpus before
changing compiler code (§4.2). Start M3 with the loader's module, project
source and per-file limits (§4.1). Extend the existing loader limit tests to
cover acceptance above the RC.1 ceilings and diagnostics at the configured
limits.

## Resuming

1. `git log --oneline -5`, `git status --short`, read this file and
   `RC2_DESIGN.md`.
2. Recreate the compiler with `sh bootstrap/bootstrap.sh` (see `bootstrap/README.md`).
3. Never commit `experiments/build/`, `target/`, `build/` or untracked audit
   files.

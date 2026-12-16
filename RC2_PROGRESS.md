# Tick 1.0.0-rc.2 — progress

Read `RC2_DESIGN.md` first. This file is the short, always-current checkpoint.

## Current milestone

M1 — baseline, design and progress tracking. **Done.**
Next: M2 — Rust-free native bootstrap (seed, bootstrap script, native test suite).

## Completed changes

### M1 (commit: see git log "rc2: establish baseline, design and progress")
- Verified baseline at `82dcc09` (`1.0.0-rc.1`).
- Wrote `RC2_DESIGN.md` (normative) and this file.

## Baseline facts (verified 2026-12-16, x86-64 Linux, rustc 1.100.1)

- `cargo test --locked --offline`: 72 passed (5 suites).
- `target/debug/tick build bootstrap/compiler.tk --release -o s1`: exit 0 (~1 s).
- `s1 build bootstrap/compiler.tk --release -o s2`: exit 0 (~5 s).
- `s2 build bootstrap/compiler.tk --release -o s3`: exit 0 (~6 s).
- `sha256(s2) == sha256(s3)` (byte-identical fixed point). `s1 != s2` because
  s1 is emitted by the Rust compiler's backend.
- `s2 version` and `s3 version`: `tick 1.0.0-rc.1`.
- `bootstrap/build/` is empty (no committed seed yet).
- The Rust compiler is required today to produce the first compiler binary.

## Repository map (facts)

- Native compiler: `bootstrap/*.tk` (138 files, ~24,655 lines).
- Rust recovery compiler: `src/*.rs` + `src/backend/*.rs` (~17,022 lines),
  `Cargo.toml`, `Cargo.lock`, `tests/beta2_native.rs`, `tests/native.rs`.
- Rust-only helper: `bootstrap/generate_lexer_unicode.rs`.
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
- Rust integration tests exercise the Rust compiler, not the native one; their
  coverage must be ported to a native-runnable suite before Rust is deleted.

## Remaining tasks (order)

1. M2: seed + `bootstrap/bootstrap.sh` (Rust-free) + native test suite ported
   from `tests/*.rs`; verify; delete Rust tree, manifests and docs.
2. M3: replace fixed capacities with growable checked storage; add configurable
   limits; extend tests.
3. M4: canonical syntax parser (dual acceptance) + fixtures.
4. M5: semantic analysis (methods, enums/match, type alias, closures,
   interpolation), generics redesign.
5. M6: TSS v2 ownership/borrow/init/cleanup; defer.
6. M7: Smart Memory + proof-driven check elimination.
7. M8: remaining features (async, error handling generalizations, attributes,
   FFI spelling).
8. M9: migrate compiler/stdlib/examples/tests to canonical syntax; refresh seed.
9. M10: remove legacy syntax acceptance; refresh seed; docs reconciliation.
10. M11: final verification record.

## Exact next actionable step

M2 step 1: commit `bootstrap/seed/` (zstd-compressed fixed-point native compiler
built from `bootstrap/compiler.tk` + SHA-256 of the decompressed binary) and
`bootstrap/bootstrap.sh` that verifies the checksum and reproduces stage1 ==
stage2 == seed without Rust.

## Resuming

1. `git log --oneline -5`, `git status --short`, read this file and
   `RC2_DESIGN.md`.
2. Recreate any scratch compiler with `sh bootstrap/bootstrap.sh` (after M2) or
   `cargo build --locked && target/debug/tick build bootstrap/compiler.tk
   --release -o build/s1` (before M2).
3. Never commit `experiments/build/`, `target/`, `build/` or untracked audit
   files.

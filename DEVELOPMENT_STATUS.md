# Development status — 1.0.0-beta.4

Tick remains a Rust bootstrap with an independent, dependency-free default
machine-code path. Existing syntax and mandatory safety checks are retained.

| Area | Implemented and validated |
|---|---|
| x86-64 | Feature-aware v1–v4 ceilings, OS-aware native selection, modest Zen 3 register tuning. Linux native on Ryzen 5 5600H; Windows PE32+ under Wine. The v4 EVEX path was inspected but not executed on this CPU. |
| i686 | ELF32 on Linux/QEMU and PE32 on Windows/Wine WoW64. 32-bit layouts, cdecl, SSE2 `f32`, and optional BMI forms. `i64`, `u64`, their optional forms and `f64` are rejected. |
| AArch64 | Linux AAPCS64, Armv8-A scalar FP and integer operations, Advanced SIMD product pairs, ELF64 and QEMU execution. No Linux ARM32 or Windows ARM64 backend. |
| Windows | CRT linkage for both x86 widths, NX/dynamic base, probing, x64 shadow space and unwind metadata. The Windows x86-64 compiler cross-build runs frontend commands under Wine; a native Windows host is not verified. |
| Smart Compiler | Nine independent technologies, including conditional propagation, constant division, self-tail calls, hidden-result forwarding and limited SLP. See [optimizations](docs/OPTIMIZATIONS.md) for exact scope. |
| SDK | Existing commands and formats retained, with target-aware compilation, linker/sysroot overrides and per-technology TKC settings. |

See [target support](docs/TARGETS.md) for the matrix, ABI and CPU limitations.
No LTO, PGO, general loop vectorization, Cortex-specific profiles, or general
ownership features are claimed. Unsupported targets and options are errors.

## Bootstrap status — beta.4 completion gate not met

**Estimate: about 20% of the full migration.** The source-to-AST path and
most language/data prerequisites work, but there is no Tick source-to-object
pipeline and none of the three bootstrap gates has been met. This is a
component estimate, not a line-count estimate.

| Status | Component |
|---|---|
| Implemented in Stage 0 and used by Tick code | By-value and cross-module structures, checked fixed arrays, scoped growable arrays, bounded file I/O, owned UTF-8 text construction and cleanup. |
| Implemented in Tick | Bounded source loading, UTF-8 validation, Unicode-aware lexing, token collection, and parsing declarations, statements, types, and Pratt expressions into a source-spanned arena AST. |
| Implemented; validation incomplete | `arg_count` / `arg_at` use a private Stage 0 entry/call ABI. The Tick source probe accepts one file path or reads stdin. Both paths were smoke-tested on Linux x86-64; the argument-specific cross-target and regression checks are still pending. |
| Partial Tick ports | Chunked binary transport, ELF32/ELF64/COFF header writers, and a leaf x86 encoding fragment. These are not a complete object writer or backend. |
| Untouched as Tick compiler ports | Module resolution, semantic/type/safety analysis and diagnostic parity, IR lowering, optimizations, register allocation, CPU profiles, full x86-64/i686/AArch64 emitters and ABI/runtime lowering, object/link orchestration, TKC/TKS, CLI, and project compilation. Rust remains canonical for these and for the compiler as a whole. |
| Approved but not implemented | Shell-free `process_run(executable: text, args: text[]): i32?`. |

| Gate | Status |
|---|---|
| Stage 0 builds complete Tick compiler | Not met. Stage 0 builds probes, not a complete Tick compiler. |
| Stage 1 compiles itself | No Stage 1 executable. |
| Stage 2 rebuilds itself and runs programs without Rust | No Stage 2 executable; isolation and reproducibility have not been tested. |

**Known limitations:** the source probe stops at syntax and reports parser
codes and byte spans, not the full Rust diagnostic messages. Path loading
uses the existing file API; it does not reproduce the Rust module loader's
regular-file, symlink, or identity checks. File descriptors still require
explicit close. Cross-target object emission is not cross-target execution.
Rust/Cargo still build Stage 0. The intended native compiler may retain
the system linker/driver and platform CRT, but not a Rust or Cranelift
fallback.

### Remaining work, in dependency order

1. **Exact next step:** add Stage 0 semantic and IR lowering for the
   approved `process_run(text, text[]): i32?`. Implement synchronous,
   shell-free native launch/wait with separate arguments, inherited
   streams/environment, embedded-NUL rejection, and cleanup on failure.
   Add Linux/Windows target lowering and verify launch failure, arguments,
   and exit status. Cover the existing `arg_count`/`arg_at` paths too.
2. Port module loading, import resolution and source maps/diagnostics.
   Identify the minimal host filesystem operations needed for the existing
   identity checks, safe temporary/output files and project traversal;
   obtain approval for any new public interface before implementing it.
3. Port symbol resolution, types, contracts, semantic analysis, and the
   existing safety analysis. Match the Rust positive and negative cases.
4. Port IR construction and runtime lowering. Port and check existing
   optimization passes, CPU profiles, ABI handling and register allocation.
5. Port and verify full x86-64/i686 and AArch64 emission and ELF32/ELF64/COFF
   writers, including relocations, symbols, unwind metadata and linking.
6. Port TKC/TKS, CLI behavior and project compilation. Connect all Tick
   modules into a native compiler entry point and verify feature/target parity.
7. Use Rust Stage 0 to build the complete Tick compiler into Stage 1.
   Run Stage 1 without Rust, Cargo or Stage 0 available to build Stage 2.
8. Run Stage 2 in the same isolation to rebuild the complete compiler and
   compile/run representative programs. Compare Stage 2 and subsequent
   outputs where reproducibility applies. Only then make Tick canonical
   and retain the Rust bootstrap for recovery.

**Rust versus Tick:** Stage 0 changes are still needed for approved host
operations that Tick cannot express yet: process invocation and any
strictly necessary filesystem boundary. AST consumers, analysis, IR,
optimization, register/CPU handling and binary formatting can already be
ported in Tick with the available data types. No general raw pointers,
FFI, or unchecked escape hatch is required for that work.

See [beta.2 versus beta.3 measurements](experiments/backend-perf/README.md#beta3-comparison)
for historical compiler measurements. No compiler performance comparison
was run for beta.4.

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

```sh
cargo build --locked --features cranelift-reference
d=$(mktemp -d)
for backend in native cranelift; do
    target/debug/tick build bootstrap/source_probe.tk --backend "$backend" --release -o "$d/source-$backend"
    "$d/source-$backend" bootstrap/syntax_program.tk
    "$d/source-$backend" < bootstrap/source_loader.tk
done
cargo test --locked --features cranelift-reference --test native constructed_text_outlives_its_input_and_releases_copies
```

See [bootstrap instructions](bootstrap/README.md) for the parser and earlier
probe commands, and [README](README.md) for the full check commands.

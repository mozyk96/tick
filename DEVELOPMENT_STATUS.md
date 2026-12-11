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

The Rust Stage 0 tool supports `text_len` and bounds-checked `text_byte`,
checked non-escaping frame byte buffers (`zero_bytes`, `buffer_len`,
`buffer_byte`, `buffer_set`, `write_bytes`, `read_bytes`, and
`u8[N]`/`mut u8[N]` parameters), and a minimal checked file layer
(`file_open`, `file_read`, `file_write`, `file_close`) across the existing
Linux and Windows targets. `file_read` and `file_write` now support checked
buffer offsets and lengths. Tick code has a chunked binary transport module,
the ELF64, ELF32 and COFF header writers, the beta.3 x86 encoding fragment,
and a cursor-based lexer for existing Tick syntax. The lexer scans
immutable UTF-8 text into byte spans, including comments, operators,
keywords, identifiers, and numeric and quoted literals. It does not yet
load a compilation unit from disk, build a token collection, or feed a
Tick parser. Stage 0 now supports simple by-value structures, which the
Tick lexer uses for token and digit-run results. It also supports checked
fixed arrays for a token window and frame-owned growable arrays for a
complete token stream. `bootstrap/source_loader.tk` reads bounded chunks
into a growable byte array and validates UTF-8, but cannot yet turn those
bytes into an immutable Tick `text` value.

The lexer conformance executable passes on x86-64 GNU/Linux. Stage 0
also emits relocatable objects for i686 Linux, AArch64 Linux, and both
supported Windows targets; those objects were not linked or run for this
checkpoint.

| Gate | Status |
|---|---|
| Stage 0 builds complete Tick compiler | Not met. Rust Stage 0 builds the Tick fragments and transport module, not a compiler. |
| Stage 1 compiles itself | Not available. |
| Stage 2 recompiles itself and builds programs without Rust | Not available. |

The Rust lexer/parser, AST and semantic analysis, type and safety checks,
IR, optimizer, register allocation and CPU selection, native x86 and
AArch64 emission, full object writing, linking, CLI, TKC/TKS and runtime
lowering remain canonical. The immediate blockers are owned text
construction and its cleanup, arguments, and process/linker invocation.
Growable arrays have lexical ownership; there are no raw pointers,
user-level references, or file-descriptor ownership types.
Rust/Cargo are still needed to build the compiler; normal linking and
startup still use a system linker/driver and the platform CRT. See the
[bootstrap instructions](bootstrap/README.md) and [roadmap](docs/ROADMAP.md).

### Self-hosting migration checkpoint

1. Done: the lexer uses structures and a checked fixed-array token window.
2. Done: growable arrays own their allocations and are used by the lexer
   and source loader. Next implement the approved `text_from_utf8(bytes):
   text?` on fixed and growable byte arrays. Reuse the Tick UTF-8 rules in
   `bootstrap/source_utf8.tk`; constructed text must outlive its input and
   be reclaimed when the last owner drops it. Then connect source loading
   to token collection and use growable arrays for the AST.
3. Add the required arguments/status and linker process boundary. Port the
   module loader, parser, semantic/type/safety passes and IR; then optimization,
   registers/CPU profiles, native emitters, object writers, linking and
   CLI/project/TKC/TKS. Keep Rust Stage 0 as the behavioral reference.
4. Build Stage 1, then isolate it and Stage 2 from Rust, Cargo, and Stage 0.
   Run the complete-source rebuild chain, compare subsequent artifacts, and
   verify compiled programs before changing the canonical implementation.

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

The earlier beta.4 baseline executed the four cross-runner pairs (QEMU
AArch64/i386 and Wine x86-64/WoW64). For the current change, the Stage 0
file I/O and binary stream ran on Linux x86-64, and file-transfer objects
were emitted for all five existing target triples. The target-specific
runtime checks were not rerun without their linkers and runners.
`cargo fmt --check`, `cargo check --locked --all-targets`,
`cargo clippy --locked --all-targets -- -D warnings`, and
`cargo test --locked` (66 tests, cross-runtime cases gated) passed.
The focused `checked_file_io` test also passed with `cranelift-reference`.
The research pilot and source-derived follow-up passed three and four
unit tests respectively.

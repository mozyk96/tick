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

## Bootstrap status

The Rust Stage 0 tool supports `text_len` and bounds-checked `text_byte`,
checked non-escaping frame byte buffers (`zero_bytes`, `buffer_len`,
`buffer_byte`, `buffer_set`, `write_bytes`, `read_bytes`, and
`u8[N]`/`mut u8[N]` parameters), and a minimal checked file layer
(`file_open`, `file_read`, `file_write`, `file_close`) on all four targets.
Paths are NUL-terminated frame buffers; no user-level pointer or heap
operation is exposed. Tick also ports the ELF64, ELF32 and COFF object-header
writers byte-for-byte, the beta.3 x86 encoding probe, and the lexer's
digit-and-separator loop. It does not build a complete compiler written in
Tick. Stages 1 and 2 have not begun; the canonical compiler still lives in
Rust. See the [bootstrap notes](bootstrap/README.md) for the exact blockers
and [roadmap](docs/ROADMAP.md) for the gates. The usual system linker and
platform C runtime dependencies are unchanged.

See [beta.2 versus beta.3 measurements](experiments/backend-perf/README.md#beta3-comparison)
for historical compiler measurements. No compiler performance comparison
was run for beta.4.

## Experimental Tick Safety Synthesis

The [isolated pilot](experiments/safety-synthesis/README.md) ran to completion
as detached PID 45175. It verified exact ordinary-memory access guards in
86 of 100 synthetic finite domains; 14 domains contained no safe state.
The run recorded 425 oracle-validated mutations. There is no real-source
corpus or holdout evaluation yet, and these results are not a general
safety proof. No rule or experiment dependency was integrated into Tick.
The local run lives at `build/tss-beta4-pilot/`; checkpoints, logs, actual
configuration and results are also retained in the research archive.

## Validation

`cargo fmt --check`, `cargo check --locked --all-targets`, and
`cargo clippy --locked --all-targets -- -D warnings` passed. `cargo test
--locked` passed 65 tests with all four cross-runner pairs enabled (QEMU
AArch64/i386 and Wine x86-64/WoW64). The feature-enabled `checked_file_io`,
`beta4_checked_text_and_lexer_fragment` and
`cargo test --locked --features cranelift-reference --test beta2_native
reference` tests passed.
The research pilot's three tests passed via `python3 -B -m unittest -v`
from `experiments/safety-synthesis/`.

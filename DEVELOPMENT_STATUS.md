# Development status — 1.0.0-beta.3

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

## Bootstrapping and measurements

Stage 0 builds the [encoding probe](bootstrap/x86_probe.tk); it is not a
self-hosted compiler. Stages 1–3 remain future work; see the
[roadmap](docs/ROADMAP.md). The
[safety synthesis design](experiments/safety-synthesis/DESIGN.md) remains
research only and was not run or implemented in this release.

See [beta.2 versus beta.3 measurements](experiments/backend-perf/README.md#beta3-comparison)
for build/run latency, executable size and peak build memory on Ryzen 5
5600H, including neutral or negative outcomes.

## Validation

`cargo fmt --check`, `cargo check --locked --all-targets`, and
`cargo clippy --locked --all-targets -- -D warnings` passed. `cargo test
--locked` ran 61 tests with all four cross-runner pairs enabled (QEMU
AArch64/i386 and Wine x86-64/WoW64). The optional reference comparison
also passed via `cargo test --locked --features cranelift-reference --test
beta2_native reference`. Binary inspection confirmed EVEX `vpmullq`, ELF
non-executable stack permissions, PE32/PE32+ NX and dynamic base flags,
and the PE32+ exception directory.

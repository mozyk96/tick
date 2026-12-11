# Development status — 1.0.0-beta.2

The Rust bootstrap now defaults to an original native backend. It implements
the beta.1 language subset; beta.2 is not a self-hosted compiler.

| Area | Implemented |
|---|---|
| Backend | Direct x86-64 byte encoding, instruction selection, reusable spills and aligned frames, internal calls and recursion, scalar integer/float operations, text/optionals, and ELF64 symbols/relocations. The system linker driver and glibc are still required. No native-path Cargo dependencies; the explicit Cranelift reference is optional. |
| Target | x86-64 GNU/Linux only. v1/v2/v3 profiles use the v1 subset, tested on Ryzen 5 5600H; no CPU-specific optimization or separate older-hardware qualification. |
| Language and safety | Established syntax, functions/modules, scalar types, immutable static text, optional values, checked arithmetic, interval contracts and initialized-local analysis. Added nonnegative bitwise interval bounds. Unsupported ownership operations remain errors. |
| Optimization | Constant folding/propagation, integer identities, power-of-two multiplication reduction, immediate shifts, bounded CFG liveness and direct-call reachability through source modules. Packaged libraries and whole-library analysis are not implemented. |
| SDK and TKC/TKS | Existing commands, project layout, console output, diagnostics, standalone TKC formatting and Rust TKC/TKS schema API retained. |

## Bootstrapping

Stage 0 is the Rust bootstrap with the original emitter. It builds and runs
the Tick [encoding probe](bootstrap/x86_probe.tk), which checks a real leaf
port of REX, ModR/M, SIB and displacement-mode decisions. The probe is not a
compiler and does not invoke Rust at runtime. Stages 1–3 do not exist yet,
and no bootstrap reproducibility claim is made. See the
[roadmap](docs/ROADMAP.md) for prerequisites and stage gates.

## Measurements and research

See [backend measurements](experiments/backend-perf/README.md) for actual
beta.1 and beta.2 build/run comparisons, including regressions. The
[safety synthesis design](experiments/safety-synthesis/DESIGN.md) is a
research plan only; no corpus extraction, synthesis, training, or
optimization-rule admission ran for this release.

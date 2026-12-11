# Smart Compiler technologies — beta.3

Select technologies individually. The manifest `optimizations` object accepts
the same names without `--`, as booleans; quote hyphenated keys. CLI flags
enable additional technologies. `--explain-opt` (manifest `"explain-opt"`)
reports counts, target requirements, no eligible sites, or budget skips. An
unsupported flag, backend conflict, or unavailable required CPU feature is
an error. The beta.2 release profile still enables only its original IR
passes (`--const-fold --math-opt --dce --prune-functions`).

| Flag | Implemented transformation |
|---|---|
| `--sccp` | Track executable CFG edges and sparse integer/boolean constants through assignments, joins and loops. Rewrite only after convergence; different incoming constants become unknown. This is SCCP-style dataflow on mutable-local IR, not SSA construction. |
| `--const-fold` | Within-block constant propagation and folding, including short-circuit and constant branch simplification. |
| `--math-opt` | Integer identities, multiplication by a power of two, and unsigned division/remainder by powers of two. |
| `--dce` | Unreachable block elimination plus bounded CFG liveness for dead pure operations and unobserved local stores. Keeps calls and console I/O. |
| `--prune-functions` | Entry-rooted direct-call reachability over the merged source-module IR. Removes unused functions, not packaged libraries or separately compiled objects. |
| `--tail-call` | Direct self-call in return position becomes a back edge. Stage all new arguments left to right before overwriting parameters. No mutual tail calls or accumulator synthesis. |
| `--memory-opt` | Forward a private hidden result pointer through a direct return call. The callee constructs into the final destination instead of creating an intermediate result on the forwarding frame. |
| `--fast-div` | Select high-half multiply/shift for ordinary unsigned constant division and remainder when the rounded-up reciprocal proof succeeds. Otherwise retain scalar division. No changes to signed or checked division. |
| `--simd` | Two adjacent independent integer products with local/literal operands. Pack i32/u32 using SSE4.1 on x86-64 or Advanced SIMD on AArch64; pack i64/u64 using AVX-512F/DQ/VL on x86-64. Unmatched sites stay scalar. No floating reassociation or loop vectorization. |

`src/technology.rs` lists stages in execution order, required analyses,
invalidation, budgets, and target requirements. Liveness and executable-edge
analysis are internal prerequisites of their own pass, not automatically
enabled optional passes. IR rewrites run before instruction selection. The
selection technologies do not run on the optional Cranelift reference.

Safety verification runs first, regardless of flags. Integer strength
reductions preserve verified results; checked arithmetic is not replaced by
unchecked operations. Floating arithmetic is neither reassociated nor fused.
An available SIMD instruction does not imply a performance win; see the
[measurements](../experiments/backend-perf/README.md).

## Goose research

Reviewed [Goose's implementation notes](https://aardappel.github.io/goose/docs/implementation.html)
and upstream [construction](https://github.com/aardappel/goose/blob/master/src/codegen_construct.h),
[call lowering](https://github.com/aardappel/goose/blob/master/src/codegen_calls.h),
[recursion optimization](https://github.com/aardappel/goose/blob/master/src/optimize_tre.h)
and [bounds-check analysis](https://github.com/aardappel/goose/blob/master/src/bce.h).
Goose is Apache-2.0; no code or C backend was imported. Tick independently
applies destination forwarding and a narrower direct tail-recursion
transformation. Its text values were already zero-copy views into static
storage; they do not imply ownership or lifetime analysis for slices.

General in-place construction and compact inline aggregate layouts require
defined compound types, aliasing and layout rules. Relative references require
defined relocation/offset ranges and a backing object's lifetime. Scoped
allocation and zero-copy borrowed slices require non-escape, lifetime and
alias proofs. Bounds-check elimination for slices requires both an index
range and a proof about the particular allocation's length. Tick does not
expose these facilities yet.

Not implemented: GVN/CSE and general copy or memory dataflow; general
inlining, specialization and interprocedural constant propagation; loop
LICM, induction transforms, unrolling and fusion; register coalescing,
scheduling and branch layout optimization; object/module LTO and PGO;
e-graphs and general exponentiation optimization. Unsupported controls such
as `--lto`, `--inline`, and `--pgo` are rejected rather than accepted as no-ops.

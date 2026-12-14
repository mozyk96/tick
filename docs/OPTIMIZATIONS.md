# Smart Compiler technologies in the self-hosted compiler

RC.1 reduces repeated state copies during mandatory range analysis.
The AMD64 selector skips redundant register moves and uses signed
eight-bit immediates when exact. Staged copies of more than four words
use unaligned SSE2 pairs and a scalar tail. Small records retain scalar
loads so individual field stores can feed them efficiently. An array
lookup clears the optional payload on a miss. The success path writes
the complete value. See the [measurements](../experiments/backend-perf/README.md#rc1-comparison).

Select technologies individually. The manifest `optimizations` object accepts
the same names without `--`, as booleans; quote hyphenated keys. CLI flags
enable additional technologies. `--explain-opt` (manifest `"explain-opt"`)
reports scheduled order, requirements, invalidated facts, counts and budget
skips. Unsupported options and incompatible targets are errors. A site
without the required SIMD features uses scalar instructions.
The beta.2 release profile still enables only its original IR
passes (`--const-fold --math-opt --dce --prune-functions`).

| Flag | Implemented transformation |
|---|---|
| `--sccp` | Track executable CFG edges and sparse integer/boolean constants through assignments, joins and loops. Rewrite only after convergence; different incoming constants become unknown. This is SCCP-style dataflow on mutable-local IR, not SSA construction. |
| `--const-fold` | Within-block constant propagation and folding, including short-circuit and constant branch simplification. |
| `--math-opt` | Integer identities, multiplication by a power of two, and unsigned division/remainder by powers of two. |
| `--dce` | Unreachable block elimination plus bounded CFG liveness for dead pure operations and unobserved local stores. Keeps calls and console I/O. |
| `--prune-functions` | Follow entry, exports, calls, callbacks and runtime helpers over the available IR. Opaque native objects remain linked. |
| `--tail-call` | Direct self-call in return position becomes a back edge. Stage all new arguments left to right before overwriting parameters. No mutual tail calls or accumulator synthesis. |
| `--memory-opt` | Forward hidden results, construct eligible unmanaged assignments directly, reuse scalar argument slots, transfer the first managed fill reference and skip self-copies on AMD64. |
| `--fast-div` | Select high-half multiply/shift for ordinary unsigned constant division and remainder when the rounded-up reciprocal proof succeeds. Otherwise retain scalar division. No changes to signed or checked division. |
| `--simd` | Two adjacent independent integer products with local/literal operands. Pack i32/u32 using SSE4.1 on x86-64 or Advanced SIMD on AArch64; pack i64/u64 using AVX-512F/DQ/VL on x86-64. Unmatched sites stay scalar. No floating reassociation or loop vectorization. |
| `--copy-prop` | Forward integer and boolean local copies inside a block. Writing a source invalidates dependent copies. |
| `--bounds-opt` | Use [TSS v1](SAFETY.md) to remove proven fixed local access branches on AMD64. Other accesses retain checked behavior. |
| `--lto` | On AMD64, merge available [portable package IR](SDK.md#native-library-packages) with source units. Inline scalar returns and fold binary operations with constant arguments. |
| `--whole-program` | Meet literal arguments across direct calls to private functions, propagate agreements into entry blocks, then prune from the ABI roots. Works independently of LTO. |

## Scheduling and limits

[The Tick registry](../bootstrap/optimize.tk) schedules the selected bits.
Dependencies order transformations only when both are selected. Each pass
computes its required facts over the current IR. Copy propagation, SCCP
and liveness each have a one-million-unit limit per function. Exceeding
an optional analysis budget loses the corresponding optimization. The
mandatory range budget still fails closed.

LTO examines at most three rounds of single-block, statement-free returns
with up to eight integer or boolean leaf arguments. It accepts a literal,
a parameter or one binary operation on those leaves. Calls with observable
argument evaluation stay intact. Whole-program analysis excludes entry
points, exports, address-taken targets and implicit runtime callbacks from
constant assumptions. It shares one final reachability walk with
`--prune-functions`. Counts describe rewrites at their respective stages,
including rewrites later removed by other passes.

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

AMD64 tail recursion stages arguments before overwriting parameters. Frame
reuse excludes managed locals, owned arrays and borrows of current-frame
storage. Record construction requires independent leaf fields. Scalar
argument slots can be read at call placement because Tick cannot borrow a
scalar local or assign to it from a later argument. Managed stores generally
retain the staged copy and old-value cleanup. A nonempty fixed fill can
transfer its initializer to the first element and retain only later copies.

Arbitrary native object rewriting, general loop vectorization, PGO and
unrestricted inlining remain outside these passes. The Rust recovery
compiler retains its own legacy registry.

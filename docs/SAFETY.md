# Safety in the implemented subset

Integer arithmetic must fit the operand/result representation; an assignment,
call argument, or return must also fit its declared inclusive constraint.
For example:

```tick
let a: u8 = 200
let b: u8 = 100
let c: u8 = a + b
```

This produces `E305` with expected range `0..255`, calculated result `300`,
and a `u16` suggestion. Changing the destination alone does not change the
type of `a + b`.

The verifier tracks definitely initialized locals, integer intervals,
singleton constants, boolean possibilities and function contracts. It computes
an ascending worklist fixed point with a finite budget. Control-flow joins
take the interval hull and the intersection of definite-initialization facts.
At loop headers, after repeated joins a growing endpoint widens to its declared bound. The
compiler replays reachable blocks against the converged states to report
errors; speculative intervals from an invalid edge do not authorize that edge.

Comparisons of locals with constants or other locals can refine branch
intervals. `&&`, `||`, and conditional expressions use lazy evaluation and
refine their taken branches. Nonnegative `|` and `^` cannot introduce a bit
above the highest possible set bit of either operand; `|` is also bounded
below by the larger lower endpoint. Bounds are conservative, not relational or
disjunctive in general. For a signed interval that straddles zero, `x != 0`
cannot represent the hole; split into `x < 0` and `x > 0` cases or use a
more precise contract. Exhausting the analysis budget is an error, not
permission to emit code.

The verifier checks integer add/subtract/multiply/negate, conversions, and left-shift
results, division/remainder zero, signed-minimum division or remainder by
`-1`, shift counts, contract violations and definite initialization.
Floating operations follow the backend's IEEE scalar
semantics and can yield infinities or NaNs; integer proof rules don't apply
to them. Use `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, or
`checked_rem` with `let ... else` if the operands cannot be proven safe.
Division and remainder do not execute the native division on a failure
path and report absence instead. Runtime-checked integer conversions use `checked_cast<T>`; general user-written
`unsafe` is not implemented.

## TSS v1 in the self-hosted compiler

[The checker](../bootstrap/tss.tk) applies the
[single-access theorem](../experiments/safety-synthesis/real/README.md)
during strict replay. Each operation uses its original module and UTF-8
byte range. A local slot identifies one region within a function. A
region is live after initialization, with its declared local, shared or
exclusive mode. Cleanup kills the fact. Joins require definite initialization
and matching modes. Lowering enforces mutable access and disjoint exclusive
arguments. Array parameters borrow descriptors only for the call.

An AMD64 or AArch64 certificate requires a direct fixed region, a matching owner
contract, an initialized element range and permitted access. The frame
base is word aligned and slots occupy whole words. Byte operations require
alignment one. Other strides must be multiples of eight. Length and the
maximum index are scaled with checked multiplication. The computed extent
must fit the actual slot. For width `w`, offset `o` and size `s`, first
require `0 <= o <= s`, then `w <= s - o`. With positive stride, the largest
possible index bounds the end of every access in the interval. Every
offset is aligned by construction. These facts connect the integer theorem
to the memory layout without assuming wrapping address arithmetic.

Only proven accesses can omit a branch with `--bounds-opt`. A definitely
out-of-bounds checked access still returns absence or false. Unknown
indices, growable storage and indirect borrows keep runtime checks. No
heap address or dynamic length survives mutation, reallocation or an opaque
call as a proof fact. Unreached sites never authorize elimination. A missing
required region or an exhausted mandatory analysis budget rejects the
program. Before replay, the checker also validates the representation of every
low-level operation: array and byte indices, text byte indices and lengths,
file offsets and counts, argument vectors, initializer extents and
native-field alignment. A malformed index, count, initializer or aggregate
layout is rejected with `E302` even when a separate runtime guard or replay
certificate would otherwise cover the access. This analysis covers ordinary
Tick accesses within the existing ownership model. It makes no claim about
arbitrary C code or raw pointers.

The archived beta.4 SMT script accidentally retained the first query's
contradiction in the second query. The corrected generator isolates both
implications. Both return unsatisfiable, and a satisfiable second control
checks independence. The archived script remains unchanged. Ordinary
compilation needs no solver.


RC.4's fixed byte C ABI exposes a narrow trusted boundary. The AMD64 export
adapter rejects null, wrapping and overlapping exclusive byte ranges before
entering the function. TSS still checks extent and access in the Tick body.
A foreign caller must supply mapped initialized storage for the call; imports
must not retain or free Tick bytes. These entry checks do not prove arbitrary
C address validity or data-race freedom.

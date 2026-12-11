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
It does not track reference loans or array bounds because those values are
not expressible yet. Floating operations follow the backend's IEEE scalar
semantics and can yield infinities or NaNs; integer proof rules don't apply
to them. Use `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, or
`checked_rem` with `let ... else` if the operands cannot be proven safe.
Division and remainder do not execute the native division on a failure
path and report absence instead. General runtime-checked conversions and
`unsafe` are not implemented.

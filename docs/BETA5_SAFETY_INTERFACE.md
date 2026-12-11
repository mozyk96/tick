# Beta.5 safety integration boundary (design only)

Beta.4 must not load experimental rules. Beta.5 work starts in the
self-hosted compiler after the Stage 2 bootstrap gate; the Rust compiler
remains recovery infrastructure, not the place to integrate these rules.

## Proof input and results

Run analyses over typed CFGs with original source ranges. An obligation
identifies an operation, its source file and UTF-8 byte range, and the facts
that must hold on every reachable execution (for example, nonnegative
offset, sufficient object extent, a live allocation and a permitted access).
Facts carry origin and scope: compiler-established, guaranteed by a check,
an audited trusted boundary contract, or unknown. At CFG merges keep only
universally valid facts or retain separate guarded alternatives.

Return an operation-specific result with an obligation/rule version and
human-readable reason:

| Result | Meaning | Diagnostic presentation |
|---|---|---|
| Proven safe | The trusted facts imply this operation's obligation on all reachable paths within the modeled semantics. | Optional proof/explanation; not a claim about the whole program. |
| Proven invalid | A violation is established, e.g. an always-invalid constant access or a feasible violating path with a validated witness. | Red error with the access's range, failed obligation and relevant originating spans. |
| Unknown | Missing facts, unsupported operations, proof budget exhausted, or a countermodel of an over-approximation with unverified feasibility. | Yellow warning with the exact range, specific missing obligation or reason, and available remediation. |

Unreachable paths are a separate reachability finding; they are not
examples of proven-safe memory access. Do not promote a solver countermodel
of an approximation to a proven error without validating path feasibility.
Do not promote an unverified operation to safe after suppressing a warning.

## Compiler consumers

- **Semantic analysis:** resolve types and access modes, create typed
  places/operations and retain source ranges; avoid committing to an AST-only
  lifetime decision when the CFG is needed.
- **Ownership and lifetime:** track initialization, moves, loans, aliases,
  object identity and destruction edges. Handle allocation success/failure,
  deallocation and use after move/free across calls and control-flow joins.
- **Pointer/reference and bounds analysis:** discharge provenance,
  alignment, permissions, object extents, pointer-width arithmetic and
  initialization separately. Invalidate facts when mutation or a call can
  make them stale.
- **Low-level system operations:** model trusted platform interfaces with
  explicit buffer lengths, read/write effects, returned counts, ownership
  transfers and failure. Reject a proof whose premises exceed the actual
  platform contract.
- **Optimization legality:** a proof can justify eliminating a check or
  changing an access only while its assumptions and dominance still hold.
  Speculation, widening, vectorization and motion across calls need their
  own obligations. Unknown is not permission to optimize.

The TSS corpus and model are research inputs, not trusted compiler facts.
An import gate must name the exact arithmetic/address model, preconditions,
counterexamples, independent proof, and frontend/backend invariants for each
accepted rule. A signed or hashed artifact is provenance, not proof.
Ordinary compilation should use deterministic checks and must not require
an external LLM or online solver service.

## Policy still requires approval

Candidates include retaining dynamic bounds/liveness checks with
source-mapped failures, rewriting an operation to a checked library API
that returns failure, or rejecting when no sound and applicable runtime
protection exists. A trusted low-level boundary needs explicit auditing,
not an implicit fallback to unchecked behavior. The final warning,
protection and rejection policy is not selected here.

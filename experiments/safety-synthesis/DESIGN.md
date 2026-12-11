# Safety synthesis research design

This is the research agenda, not an implementation checklist marked complete.
See the [beta.4 pilot](README.md) for what was implemented and measured.

**Status:** Design for beta.3. Beta.2 collects no corpus, trains no model, and runs no research experiments.

## Research question

Can a portfolio synthesize useful Tick compiler rules under a fixed elapsed-time
budget, with each result justified independently of the search that found it?
Start with two related tasks:

- **Abstract transformers:** Derive interval, initialization, or other abstract
  facts for a Tick operation. The primary obligation is that the transformer
  contains every concrete outcome permitted by the input abstraction. If a rule
  also discharges a safety check, prove the checked condition for every
  represented input on that path. Compare remaining candidates for precision and
  analysis cost. Any integration with fixed-point analysis must additionally
  preserve its required lattice and convergence properties.
- **Local rewrites:** Find a smaller or cheaper sequence in a restricted typed
  IR. For all inputs admitted by the precondition, preserve observable behavior,
  including value, evaluation order where observable, and checked failure
  behavior. Start with pure scalar expressions and small control-flow regions.
  A proof about values alone cannot authorize changes to memory, traps, or
  effects.

Each task carries a typed grammar, reference semantics, explicit preconditions,
observation boundary, objective, and proof obligation. Use mathematical
integers for the specification where appropriate and explicitly model
machine-width operations, overflow and signedness when validating their
implementations. Unknown semantics or unsupported effects make a task
ineligible for synthesis until modeled.

## Prior work and what to borrow

| Resource | Design implication |
| --- | --- |
| [AlphaDev](https://github.com/google-deepmind/alphadev) and its [paper](https://www.nature.com/articles/s41586-023-06004-9) | Treat instruction selection as search over successive small choices with a target-specific cost signal. Separate latency ranking from final correctness; the reward is not a proof. |
| [Probe](https://arxiv.org/abs/2010.08663) | Use partial solutions encountered during bottom-up enumeration to update grammar-production weights during synthesis. Measure the full cost of updates and reranking. |
| [AMURTH](https://arxiv.org/abs/2105.00493) | Give abstract transformers their own DSL and separate the soundness query from the precision query. Counterexamples to either can refine the search; soundness is a gate. |
| [STOKE](https://stanfordpl.github.io/stoke/) | Stochastic search can explore transformations outside the cheapest enumeration layers. Track separately whether an apparent improvement passed tests, bounded verification, or a proof. |
| [Souper](https://github.com/google/souper) | Model candidate discovery as local IR peephole synthesis with solver-checked obligations. Tick must supply its own semantics and preconditions. |
| [cvc5](https://cvc5.github.io/docs/) | Use its [grammar-constrained synthesis example](https://cvc5.github.io/docs/latest/examples/sygus-fun.html) as a starting point for SyGuS and investigate [proof output](https://cvc5.github.io/docs/latest/proofs/proofs.html) for independently checkable obligations. Qualify proof support per theory and solver version before relying on it. |
| [Polonius](https://github.com/rust-lang/polonius) | Keep fact extraction separate from fact analysis, and use fact-level fixtures to validate future ownership analyses independently of rule discovery. Polonius is a reference for this separation; its semantics do not define Tick ownership. |

## Adaptive search portfolio

| Method | When to allocate time |
| --- | --- |
| Typed bottom-up enumeration | First choice for small grammars and short straight-line terms. Enumerate by cost, canonicalize only with justified identities, and allow candidates that agree on examples to separate again when new counterexamples distinguish them. |
| SMT and syntax-guided synthesis (SyGuS) | Try bounded SMT encodings when structure or constants are uncertain, and SyGuS when the specification and typed grammar fit the solver. Time-box queries and distinguish infeasibility of an encoded search space from timeout or `unknown`. |
| Counterexample-guided inductive synthesis (CEGIS) | Use as a loop around enumerative, solver, or heuristic proposal: screen on current examples, check the universal obligation, and replay independently confirmed counterexamples. For abstract transformers, refine precision only after enforcing soundness. |
| Heuristic and evolutionary search | Allocate exploratory time for wider grammars or longer sequences. Apply typed edits to allowed candidate expressions and score against examples and cost estimates; submit promising candidates to the same verifier. |
| Probe-inspired online statistical learning | Begin with default grammar weights; periodically estimate production weights from diverse partial solutions. Reserve an unguided search share so low-scoring grammar choices are still explored. |
| Optional lightweight neural guidance | A small model over structural features can rerank candidates or productions. Keep a CPU-only path with equivalent verification and make training and GPU acceleration opt-in. Language models are not a local synthesis mechanism. |

Use grammar size, expression depth, input widths, control-flow shape and proof
complexity to set starting allocations. Learn subsequent allocations from
development runs and within-task progress (novel candidates, verified results,
counterexample rate, and verification backlog). Reserve time for verification
and a minimum exploration share for eligible workers. Freeze the scheduling
policy before holdout evaluation. Within-task adaptation may use that task's
feedback; reset it at the next holdout so successes do not train later results.

Make total workers and per-method limits configurable. Schedule independent
tasks and strategies dynamically, deduplicate normalized proposals before
checking them, and cap CPU time, elapsed time, memory, solver work and stored
state. Stop at a verified objective threshold, a configured plateau, or the
budget. Keep multiple verified candidates when they trade off code size,
target cost, or precision; use stable tie breaks and cap the frontier.

Derive deterministic seeds from the run seed, task ID and strategy. Record the
configuration, worker assignments and event order; deterministic replay uses a
fixed scheduling policy, since wall-clock stopping and worker races can change
throughput-run results. Cache by normalized task and candidate, semantics and
proof format versions, target, and relevant solver settings. A proof cache hit
requires identical assumptions and a recheckable artifact; cached timeouts are
not negative results. Checkpoint the frontier, counterexamples, current weights,
random state and consumed budgets. A resume must validate the same versions and
budgets before using the state. Isolate all holdout caches and checkpoints from
development.

## Corpus and independent checks

Plan **100 base fragments** from licensed upstream code. These are sampling
targets; licenses, extractability and semantics must be checked before
admission. Assign each base fragment to one primary source and one semantic
category. Cover numeric range/overflow, shifts and bit masks, bounds and layout,
initialization and control flow, ownership and lifetime facts, and modeled
hardware contracts. Keep examples from every source and every semantic category
in the final holdout.

| Source | Example focus | Search development | Method tuning | Holdout |
| --- | --- | ---: | ---: | ---: |
| Linux | Scalar arithmetic and driver field calculations | 9 | 2 | 3 |
| BSD (pin a specific distribution) | Low-level size and layout arithmetic | 7 | 2 | 3 |
| seL4 | Alignment and invariant-related expressions | 7 | 2 | 3 |
| Tock | Typed bounds and ownership contracts | 7 | 2 | 3 |
| Zephyr | Driver masks and modeled register-field arithmetic | 9 | 2 | 3 |
| HACL* | Fixed-width arithmetic with explicit contracts | 7 | 2 | 3 |
| SV-COMP | Small verification tasks and assertions | 7 | 2 | 3 |
| Miri | Memory-model and lifetime fact tasks | 7 | 2 | 3 |
| **Total** | | **60** | **16** | **24** |

For each fragment record the canonical repository, immutable revision, path and
line range, content hash, file-level license, required notices, extraction edits
and their rationale, intended property, and original specification references.
Record widths and signedness, preconditions, alias and initialization
assumptions, layout, endianness, target features and ABI when relevant. For
hardware-derived tasks, record alignment and any register/volatile, memory
ordering, reset or side-effect contracts that affect the extract; reject an
extract if an assumption that determines its behavior cannot be modeled. Use
non-interacting value models for hardware exercises. Only distribute artifacts
whose licenses permit the intended use and redistribution; record exact sources
and recipe metadata for approved reference-only inputs.

Attach unsafe cases as **synthetic violations of a toy model's safety
property**, in the same split as their parent. For example, weaken an interval
fact so it no longer covers a boundary value, or mark an abstract local as
initialized when it was never assigned. Use these to measure whether a proposed
analysis rejects an invalid rule or catches a violated invariant. Do not modify
real driver or system code to introduce defects, recreate known vulnerabilities,
or use real devices, services, exploit payloads, or attack reproductions. Keep
any failing test inputs as in-memory model values. Before admitting a pair, a
reviewer independent of the mutation author checks its assumptions, and an
oracle independent of synthesis confirms the base and the specific mutation
violation. Prefer exhaustive checking of small finite models or independent
reference semantics with a checked witness. If the base or expected violation
cannot be established to the stated evidence level, reject the pair.

Group upstream siblings, ports, duplicate extracts and derived mutations
before splitting, using lineage and normalized similarity checks. Adjust
selection within strata to satisfy both provenance and semantic coverage.
Freeze and hash the manifests. A separate evaluator holds the final artifacts,
oracle labels and witnesses until methods, budgets and thresholds are fixed;
report only aggregate evaluation results to developers until that round closes.
Run counterexample refinement inside a holdout task only as part of its fixed
evaluation protocol, never using holdout feedback to revise later methods. If
holdout results influence design, retire that set and obtain a new unseen set
for the next final evaluation.

## Evidence and production gate

1. **Finite testing:** A separately implemented interpreter or reference
   evaluator checks examples, sampled boundary cases, and counterexample
   witnesses. Passing conveys evidence for those inputs.
2. **Bounded verification:** State the operand widths, memory model, loop bounds
   and preconditions and check every behavior represented by that model. A
   complete finite-domain proof can establish an all-input claim for a specific
   fixed-width, loop-free rule, but cannot be generalized to larger widths,
   unbounded loops or additional effects.
3. **General mathematical proof:** Establish the quantified property over the
   full claimed semantics without experimental cutoffs, using a checked
   certificate or reviewed formal proof. Tie the claim to a versioned semantics
   and record its assumptions and trusted base.

Proposal and acceptance use separate components. Rebuild obligations from the
reference semantics independently of search encodings and replay proofs with an
independent checker where supported. A timeout, unsupported theory, uncheckable
certificate, or inconsistent oracle result yields no acceptance. Production
requires proof covering the rule's complete applicability domain, independent
checking and review, plus regression coverage for its guard and effect on the
compiler. Testing or partial bounded verification alone cannot admit a rule.

## Evaluation

Start with batches of 100 base examples with attached mutations tracked as
separate derived cases, preserving split isolation. Treat **two minutes of
elapsed time per initial batch** as a goal, never a guarantee; report how many
tasks finish under budget. Expand only when measured end-to-end throughput and
verification cost justify it.

Compare unguided enumeration, solver-guided search, heuristic/evolutionary
search, Probe-inspired online learning, and optional neural guidance, and
evaluate the adaptive portfolio against those baselines. Use matched inputs,
seeds, grammars, checker and proof requirements, and equivalent wall-time,
compute, memory and worker budgets. Report CPU-only comparisons by default;
report optional accelerated runs separately with hardware and resource budgets.
Report cold-cache results and label warm-cache runs separately. Include
scheduling, search, learning or inference, counterexample refinement, and
independent verification in total elapsed time. Report optional offline
training cost explicitly, with end-to-end and amortized cost when applicable.

Record verified completion rate, time to first independently verified result,
end-to-end throughput, mutation detection and false rejection, proof status,
timeouts, peak memory and verified quality at budget expiry. Report results by
source and semantic category, with paired run-to-run variation or uncertainty
across seeds. Decide the improvement threshold during tuning; keep learned
guidance only if it clears that threshold on unseen workloads under equal
budgets without weakening any correctness check.

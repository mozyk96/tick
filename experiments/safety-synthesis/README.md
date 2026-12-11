# Tick Safety Synthesis: beta.4 pilot

Hypothesis: a small grammar of reusable access checks can admit safe accesses
that an always-reject rule misses without admitting any unsafe access **in the
declared model**. Counterexamples and task-specific ordering might reduce search
effort. This experiment is not linked into Tick; no rules are shipped in the
production checker. [DESIGN](DESIGN.md) describes the larger research agenda.
The [source-derived evaluation](real/README.md) records the subsequent
bounded workload, proof replay, labels, holdout, and limitations. This
page describes the earlier synthetic pilot.

## Model and verification boundary

Each task fixes a single ordinary byte-addressed region with base `b`, byte
length `s`, and end `b+s <= 16` in the pilot's 4-bit address space. It also
fixes read/write direction, positive access width `w`, and alignment `a`.
Instances enumerate offsets `o` in `[-1,s+1]`, every per-byte initialization
bitmap, and independent liveness, provenance and permission bits. The domain
does not wrap: calculate `p = b+o` in mathematical integers. Each accessed
byte `q` in `[p,p+w)` must be representable and belong to `[b,b+s)`. Require
`p mod a = 0`, a live region, matching allocation provenance, and suitable
permission. A read also requires each accessed byte to be initialized. A
successful write would mark the accessed bytes initialized; the pilot checks
the precondition only. It does not track values or execute code.

Live/dead, provenance-match and permission are input facts, not conclusions
inferred by the engine. E.g., a borrow analysis would have to separately prove
exclusive permission for a write or suitable shared permission for a read.
There is no allocator, deallocation transition, loan protocol, ownership
transfer, thread, race model, alias analysis, MMIO, DMA, foreign call,
hardware effect, or rule composition over program paths. None of those
operations are translated as ordinary memory access. Extending the model
requires explicit semantics and trusted contracts for each effect.

`model.fault` is a byte-store oracle that neither uses the synthesized
predicate nor executes native fragments. `search.examine` separately
evaluates a proposed conjunction and the oracle on every state of its task.
Search uses bit-packed predicate truth tables; a rule counts as
`bounded-exact` only after the verifier checks both directions. This is
exhaustive bounded verification, not a general proof or evidence about the
implementation or soundness of a future production analysis. The verifier
and synthesizer share a domain enumerator and predicate semantics, so a
mistake in that specification can still produce misleading results.

## Workloads and provenance

The first run is **100 synthetic tasks**, a matrix of region shapes and access
kinds. It is not the requested corpus of 100 independent real source excerpts.
The workload generator is checked in. Each task has up to one unsafe mutation
per witnessed fault category. For each mutation, the runner checks that the
original is safe and the modified instance fails the independent oracle, then
stores both states and the fault. Permission and dead-region mutations test
declared facts, not actual ownership programs or lifetimes. There is **no
holdout set**; no generalization claim is made.

One source mapping for future corpus work (not included in the matrix counts):
[xv6-riscv `memset`, lines 4–11 at
`fa2ddcb7ca87a77af579380a6eafd5aff163b44f`](https://github.com/mit-pdos/xv6-riscv/blob/fa2ddcb7ca87a77af579380a6eafd5aff163b44f/kernel/string.c#L4-L11),
[MIT license](https://github.com/mit-pdos/xv6-riscv/blob/fa2ddcb7ca87a77af579380a6eafd5aff163b44f/LICENSE),
Frans Kaashoek, Robert Morris, Russ Cox and Massachusetts Institute of
Technology. For a *single* iteration's byte store (line 9), assume 8-bit
bytes, live writable ordinary storage, provenance preserved by conversion
to `char *`, a nonnegative in-bounds `i`, and a value representable as
`char`. Project away the value and describe the access as a width-one,
alignment-one write to offset `i`. Both descriptions touch precisely the
byte at the base plus `i`. This is a manual access-footprint correspondence,
not a verified translation of the loop, signed counter, value conversions,
pointer return or general C semantics. No upstream code is executed or
included. Collection, full translations, and independent held-out
evaluation across the ten categories are outstanding.

## Search and prior work

Search enumerates combinations of reusable fragments (liveness, provenance,
permission, range, alignment and initialization checks). `enumerate` tries
the grammar in increasing conjunction size. `cegis` solves a finite hitting-set
constraint problem on observed witnesses: a false reject excludes every atom
false on that state; a false accept requires at least one such atom.
`heuristic` uses the development task's known safe rows to filter atoms and
then greedily covers unsafe rows with the remaining fragments. `learned`
adds online production weights to the CEGIS ordering, based on partial
predictions at witnesses. None of the rankings can certify a rule. `auto`
chooses CEGIS or greedy search by domain size; it does not learn scheduling
policies across runs.

- [AMURTH paper](https://arxiv.org/abs/2105.00493) motivates a grammar of
  candidates and counterexamples to soundness and precision; this pilot
  searches preconditions, not synthesizing general abstract transformers.
- [Probe paper](https://arxiv.org/html/2010.08663) motivates learning from
  partial successes in the current task. The pilot uses simple counters,
  not Probe's full synthesis algorithm.
- [Polonius](https://github.com/rust-lang/polonius) and the
  [rustc guide](https://rustc-dev-guide.rust-lang.org/borrow-check.html)
  motivate distinguishing loan, liveness and invalidation facts. The pilot
  does not implement borrow checking.
- [AlphaDev paper](https://www.nature.com/articles/s41586-023-06004-9),
  [official pseudocode](https://github.com/google-deepmind/alphadev),
  [STOKE paper](https://arxiv.org/abs/1211.0557) and
  [project](https://stanfordpl.github.io/stoke/) motivate limiting the action
  space to meaningful building blocks and separating search from validation.
- [Souper paper](https://arxiv.org/abs/1711.04422) and
  [implementation](https://github.com/google/souper) motivate validating
  synthesized candidates against independent semantics. [cvc5](https://cvc5.github.io/docs/)
  is a reference for a future solver adapter, not a dependency of this run.

No SMT/SyGuS backend, evolutionary search, neural model or GPU integration
is implemented. The runner has no external API dependency.

## Reproduce and resume on Linux

From the repository root:

```sh
cd experiments/safety-synthesis
python3 -B -m unittest -v
mkdir -p ../../build/tss-reproduction
nohup setsid --fork python3 -B run.py ../../build/tss-reproduction \
  --workers 2 --count 100 --seed 4 \
  </dev/null >../../build/tss-reproduction/progress.log 2>&1
```

The run writes `process.json`, `config.json`, `checkpoints/*.json`, and
`summary.json`. Repeat the same invocation after it stops to resume from
completed task checkpoints (append to the log if preserving the first
invocation). A lock prevents concurrent writers and the configuration and
source hashes must match. Resume reuses completed results, not arbitrary
rules across tasks. Two low-priority workers pull from a bounded queue;
completion frees a slot immediately. The default 256 MiB virtual address
space and 120 CPU second caps apply **per process**, including the parent.
The wall budget stops *submitting* work, letting the currently active tasks
finish. It is not a strict kill deadline. Each method receives the same
candidate cap for a task (256 or 512 by region size) and stops on verified
success. Internal search costs differ; this is not an equal-wall-time
benchmark. There is no automatic expansion beyond 100 tasks.

## Recorded run

Run PID **45175** finished. Live artifacts are under `build/tss-beta4-pilot/`.
The [machine-readable summary](results/beta4-pilot-summary.json) and
[raw archive](results/beta4-pilot.tar.gz) are retained here; the archive
contains configuration, PID, progress log, summary and all checkpoints,
including mutations and counterexamples.

| Method | Exact tasks | Candidates examined | Distinct certified conjunctions |
|---|---:|---:|---:|
| Enumerative | 15 | 37,031 | 1 |
| CEGIS | 86 | 1,852 | 8 |
| Greedy heuristic | 86 | 86 | 7 |
| Online weights | 86 | 1,594 | 8 |
| Size-based scheduler | 86 | 588 | 7 |

All methods classified the remaining 14 domains as having no safe state.
Certified guards had zero false accepts and zero false rejects within
their task universes. Enumeration exhausted its cap on 71 tasks rather than
certifying an approximate rule. The batch validated 425 mutations and took
1.73 s elapsed; maximum recorded worker high-water RSS was 19,872 KiB (not
aggregate memory). Online weights reduced candidate count versus plain
CEGIS for this seed, but the full-domain greedy method needed only one
proposal per eligible task. This single measured run favors retaining a
cheap deterministic baseline; it does not justify learned guidance on unseen
programs or GPU acceleration.

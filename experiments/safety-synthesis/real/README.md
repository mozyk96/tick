# Source-derived TSS evaluation

This continues the [finite pilot](../README.md). It labels **single-access
contracts**, not entire functions, upstream vulnerabilities, or arbitrary
C/Rust executions. The extracted context assumes live storage of a known
extent, provenance, permission, and suitable initialization when needed.
The main automated sample uses fixed-size local-array writes with constant
indices and no extracted path conditions. seL4 and Tock each contribute one
manually scoped access with checked source anchors. Tock's site covers the
indexed borrow, not later raw-pointer accesses; the seL4 case assumes a
live `cpu_identity_t`. Unsafe cases are abstract mutations of those source
contracts, not unmodified upstream code.

## Run and resume

From the repository root, using the existing local source snapshots and
solver environment:

```sh
mkdir -p build/tss-beta4-real/{corpus,evaluation}
nohup setsid bash experiments/safety-synthesis/real/scan.sh \
    build/tss-beta4-real/corpus >build/tss-beta4-real/corpus/launch.log 2>&1 </dev/null &
```

After the corpus files have been atomically published:

```sh
nohup setsid timeout -k 5s 300s python3 -B -u \
    experiments/safety-synthesis/real/evaluate.py \
    build/tss-beta4-real/corpus build/tss-beta4-real/evaluation \
    >build/tss-beta4-real/evaluation/progress.log 2>&1 </dev/null &
```

Run the same command and output paths to resume; finished corpus files and
case checkpoints are reused. Preserve the snapshots, manifest, checksums,
configuration, progress logs, and `generic.smt2`. A clean machine needs
the exact source snapshots (recorded archive SHA-256s, not just the tags
and branch names) under `build/tss-research/sources`, the matching
`build/tss-research/sources.json`, and the existing local Z3 Python/CLI
environment. The preserved downloader is for fetching snapshots and
creating a manifest, not a guarantee that mutable upstream branch heads
will reproduce the original archives. Local artifact paths were not
uploaded. The scanner uses two workers, each capped at 1.5 GiB virtual
memory and 180 seconds per project; evaluation uses one worker capped at
1 GiB with a 500 ms SMT query budget and an outer timeout. No GPU or LLM,
compilation of upstream code, or execution of deliberately invalid code.

## Verification and recorded results

The grammar consists of conjunctions of the existing safety atoms.
The search proposes smaller conjunctions first and eliminates candidates
against each new SMT counterexample, independently checked by the
concrete oracle. Twelve candidate/mode checks resulted in the existing
six-atom guard, not a novel general-purpose algorithm. A standalone
SMT-LIB replay gave `unsat` in both directions over mathematical
integers, arbitrary nonnegative size/width, and positive alignment.
This run used SMT CEGIS, not an external SyGuS solver or neural guidance.

Independent reasoning: a state with any failed liveness, provenance or
permission check faults before the later checks. If all three hold,
the remaining fault alternatives are misalignment, negative offset,
span past the end, or an uninitialized read. Negating this disjunction
gives exactly alignment, nonnegative offset, full span inside the object,
and write-or-initialized. With `0 <= offset <= size` the span inequality
is equivalent to `width <= size - offset`; in a bounded unsigned lowering
this permits a subtraction after checking the order, rather than a
potentially wrapping addition. The theorem does not discharge any
language-level provenance, reachability or initialization assumptions.

Each corpus label was checked independently by enumerating the fixed
geometry and every assignment of unspecified facts, and by the Z3 fault
query over the corresponding contract. Mixed reachable states and missing
evidence remain unknown. The rule was frozen before holdout selection
and evaluation. All derivatives retain their parent split; whole projects
are held out, and exact duplicates of normalized snippet windows are
filtered. Historical forks and near-clones are not exhaustively detected.

| Split | Base safe | Unsafe mutations | Unknown | False safe | False unsafe | Verified labels |
|---|---:|---:|---:|---:|---:|---:|
| Discovery | 70 | 88 | 9 | 0 | 0 | 158/167 |
| Holdout (OpenBSD, Zephyr) | 30 | 38 | 4 | 0 | 0 | 68/72 |
| Total | 100 | 126 | 13 | 0 | 0 | 226/239 (94.6%) |

There is one primary mutation per base, plus 26 additional mutations and
13 missing-fact controls. Mutations change the abstract index, span width
or permission, and combinations include a bad index, dead storage and
denied permission together. Predictions matched the verified labels and
all 13 unknown controls stayed unknown. Measured aggregate analysis was
18.0 ms and dual-oracle verification 2.82 s, excluding extraction,
synthesis and I/O. Those measurements describe this run, not compiler
performance. Exact verification is for one modeled access only.

The completed run is preserved at `build/tss-beta4-real/`, scanner PID
10452 and evaluation PID 11751. The
[tracked summary](../results/beta4-real-summary.json) lists the pinned
snapshot checksums. Local artifact SHA-256:

| Artifact | Hash |
|---|---|
| `corpus/sources.json` | `4a78b641b87ee48517e27c592b1fd9b37020272ce7001466557ecfbbfb48a081` |
| `evaluation/config.json` | `f8b069afe72fd62e4031a193e2ae8602f47d26183854e41815b95ecde287ac46` |
| `evaluation/frozen-rule.json` | `78d7c5eb626f4b84c5015912bbab1907e54ff28f063c30feb854a52794c4d94b` |
| `evaluation/generic.smt2` | `34d9f19c9bf0206e0d73bb4a8f2ad77a1c167852f85607fbe085394d247314a5` |
| `evaluation/summary.json` | `ea637fcec453dd0fd420348eddfe698440f5455af4a046658747340110afa555` |

Next useful expansion: independently review extractor assumptions on
dynamic guarded accesses, add variable-size allocations and nontrivial
initialization/provenance cases, model multiple accesses and lifetime
transitions, and reserve new holdout groups before tuning. The current
sample does not establish precision on arbitrary code.

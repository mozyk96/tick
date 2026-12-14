# Beta.2 backend measurements

One local comparison on AMD Ryzen 5 5600H, GNU/Linux x86-64, using release
compiler binaries built with rustc 1.100.1. Beta.1 was built from the
original source snapshot with its original backend. Beta.2 used the
independent build. For both versions, `tick build <source> --release --cpu
generic -o <fresh-output>` included process startup and system linking.
Run time included process startup and output capture. Each median uses
nine measured runs after one warmup per version, alternating order.

| Workload | Version | Build (ms) | Run (ms) | Executable (bytes) |
|---|---|---:|---:|---:|
| `examples/hello.tk` | beta.1 | 84.90 | 1.30 | 5,472 |
| `examples/hello.tk` | beta.2 | 82.38 | 1.33 | 5,616 |
| [`loop.tk`](loop.tk), 20M iterations | beta.1 | 84.46 | 60.07 | 5,352 |
| `loop.tk`, 20M iterations | beta.2 | 81.84 | 60.45 | 5,544 |

Each workload matched stdout across versions, and repeated linked files
were byte-identical within each version on this toolchain. The small
end-to-end time differences are not evidence of a general speedup:
build timings include the linker, runtimes are essentially flat in these
samples, and the two beta.2 executables are slightly larger. These are not
isolated code-generation measurements or bootstrap reproducibility tests.

## Beta.3 comparison

AMD Ryzen 5 5600H, GNU/Linux x86-64, rustc 1.100.1, release compiler
binaries. Baseline is commit `1cb18d9` (beta.2). Nine measured trials per
variant after warmup, reversing order on alternating trials. Builds include
process and linker startup; runs include process startup and output capture.
Peak build RSS is GNU `time`'s maximum RSS for the build, including the
linker; it is not isolated compiler memory. Output was equal across all
variants. No AVX-512 executable was run.

```sh
python3 experiments/backend-perf/compare.py /path/to/beta2/tick /path/to/beta3/tick
```

| Workload | Compiler/options | Build (ms) | Run (ms) | Bytes | Peak build RSS (KiB) |
|---|---|---:|---:|---:|---:|
| loop | beta.2 generic | 56.06 | 38.86 | 5,544 | 42,068 |
| loop | beta.3 generic | 56.03 | 39.22 | 5,544 | 42,108 |
| modules | beta.2 generic | 55.85 | 70.49 | 6,032 | 42,172 |
| modules | beta.3 generic | 56.20 | 70.55 | 6,032 | 42,168 |
| modules | beta.2 native | 55.76 | 70.92 | 6,032 | 42,128 |
| modules | beta.3 native | 55.63 | 70.94 | 6,032 | 42,232 |
| modules | beta.3 `--fast-div` | 55.46 | 71.98 | 6,064 | 42,176 |
| modules | beta.3 `--sccp` | 56.38 | 69.04 | 6,016 | 42,192 |
| modules | beta.3 `--tail-call` | 55.16 | 40.81 | 6,032 | 42,072 |
| modules | beta.3 `--simd` | 55.87 | 70.44 | 6,064 | 42,172 |
| modules | beta.3 combined | 55.47 | 41.22 | 6,080 | 42,232 |

Every variant used `--release`. The individual flags and combined case
are relative to beta.3 `--cpu native`. The module workload combines
arithmetic, branches, direct calls and recursion in a loop. Tail-call
elimination reduced this workload's median runtime by about 42%; generic
build/run results were close to beta.2. Fast division increased both size
and median run time here. The SIMD result is not evidence of a speedup.

For a compiler-only memory check, a separate nine-trial run sampled
`/proc/<tick-pid>/status` every 1 ms and recorded the largest observed
`VmHWM` per build process (excluding the linker child). Median on `loop.tk`
was 2,980 KiB for beta.2 versus 3,136 KiB for beta.3; on the module workload
it was 3,000 versus 3,152 KiB. Polling can miss memory peaks immediately
before exit.

## Beta.6 compiler phase

[The driver](beta6.py) compares two already-built Tick compilers on
Linux AMD64. Run it from the repository root with the beta.5 and current
compiler paths. Both compile the same current sources. This sample used
a Ryzen 5 5600H, the verified beta.5 compiler from `2eb04b1` and the
self-hosted compiler with the beta.6 changes.

Both used `--cpu generic --release --tail-call --memory-opt --fast-div`.
The new compiler also enabled `--copy-prop --bounds-opt --lto --whole-program`.
Each workload had one warmup per compiler, then five samples per compiler
(three for self-compilation), alternating order. Every executable returned
zero and stdout matched across variants. For the compiler row, run time
measures the resulting compiler checking the two-module example.

| Case | Build | Compile ms | Run ms | Peak KiB | Object bytes | Frame MOV | JBE |
|---|---|---:|---:|---:|---:|---:|---:|
| loop | beta.5 | 140.57 | 30.20 | 43,056 | 1,296 | 20 | 0 |
| loop | beta.6 | 139.98 | 30.12 | 43,036 | 1,264 | 12 | 0 |
| modules | beta.5 | 160.62 | 42.36 | 43,144 | 2,000 | 103 | 0 |
| modules | beta.6 | 159.98 | 37.04 | 43,096 | 1,888 | 77 | 0 |
| aggregate | beta.5 | 149.14 | 62.94 | 43,064 | 2,888 | 201 | 2 |
| aggregate | beta.6 | 145.00 | 58.97 | 43,160 | 2,552 | 157 | 0 |
| owned text | beta.5 | 135.21 | 1.49 | 43,080 | 8,296 | 530 | 5 |
| owned text | beta.6 | 138.14 | 1.34 | 43,076 | 7,440 | 439 | 3 |
| compiler | beta.5 | 5596.83 | 94.03 | 97,300 | 10,020,168 | 919,539 | 714 |
| compiler | beta.6 | 5739.34 | 92.12 | 96,716 | 9,127,216 | 794,409 | 703 |

Times and peak build RSS are medians. Compilation includes startup,
GNU time, a wrapper copying the input object and host linking. Peak RSS
includes those tools. Object sizes precede linking. The last object per
variant was disassembled with GNU objdump. Frame MOV counts lines with
`mov` and `[rbp`, and JBE counts unsigned below-or-equal branches.
These are static counts, not executed instruction counts.

On [the aggregate workload](aggregate.tk), both ELF and COFF lost the
two checked branches for fixed index 1. The main function frame went
from 336 to 288 bytes on Linux and from 368 to 320 bytes on Win64.
The forwarding call reuses the incoming scalar slot. Both native Linux
and Wine runs printed `37772032` before and after. Win64 retained its
32-byte shadow space and unwind sections.

The compiler object shrank by 8.9% while the build took 2.5% longer.
The module and aggregate medians fell by 12.6% and 6.3% respectively.
The scalar loop was nearly unchanged. The small RSS differences and
short text timings provide little evidence of a general improvement.
The comparison combines several changes and cannot isolate one pass.

## RC.1 comparison

On 2026-12-14 the self-hosted Linux x86-64 compilers from `d56ce8b`
and `5f21a13` built the same frozen beta.6 sources with the same flags.
The later RC.1 fix for unused generic arguments is outside these inputs.
Each row is the median of three alternating trials after one warmup.
Build time includes linking. Run time includes startup and output capture.
For the compiler row the resulting program checks the modules fixture.
The harness compared stdout and exit status, sampled peak RSS with GNU
time and counted frame-relative moves and unsigned JBE instructions in
the captured object. Keep both compiler paths absolute when reproducing.

```sh
frozen=$(mktemp -d)
git archive d56ce8b bootstrap experiments/backend-perf | tar -x -C "$frozen"
python3 "$frozen/experiments/backend-perf/beta6.py" \
    /path/to/beta6 /path/to/rc1 --same-flags --samples 3
```

Both drivers used `--release --memory-opt --tail-call --fast-div --cpu generic --bounds-opt --copy-prop --lto --whole-program`.
The object cache was disabled.

| Case | Build | Compile ms | Run ms | Peak KiB | Object bytes | Frame MOV | JBE |
|---|---|---:|---:|---:|---:|---:|---:|
| loop | beta.6 | 239.19 | 38.35 | 44,160 | 1,264 | 12 | 0 |
| loop | RC.1 | 246.46 | 38.70 | 43,988 | 1,248 | 12 | 0 |
| modules | beta.6 | 269.31 | 47.77 | 43,892 | 1,888 | 77 | 0 |
| modules | RC.1 | 260.55 | 47.69 | 44,096 | 1,872 | 77 | 0 |
| aggregate | beta.6 | 423.61 | 130.00 | 43,960 | 2,552 | 157 | 0 |
| aggregate | RC.1 | 465.74 | 140.57 | 44,064 | 2,552 | 157 | 0 |
| owned text | beta.6 | 361.38 | 2.94 | 43,980 | 7,536 | 439 | 3 |
| owned text | RC.1 | 370.04 | 2.98 | 44,068 | 7,520 | 439 | 3 |
| compiler | beta.6 | 12371.54 | 175.81 | 110,784 | 10,352,320 | 911,872 | 746 |
| compiler | RC.1 | 5711.83 | 176.81 | 106,364 | 8,935,872 | 670,989 | 746 |

The compiler workload took 53.8% less time to build. Its peak memory
fell 4.0% and its object shrank 13.7%. Other results were mixed. An
initial paired-copy implementation took 164.03 ms against 88.11 ms on
the aggregate workload. Keeping up to four words scalar reduced the gap.
The final aggregate median remained 8.1% slower. Small workload timings
varied considerably across runs on this host. These samples do not
establish a general run-time speedup.

In a separate incremental test, the same RC.1 driver built
`bootstrap/stdlib_json_conformance.tk --release` with the SDK directory
configured. Alternating fresh output paths with the cache disabled and a
warm private `TICK_CACHE_DIR` gave medians of 796.79 and 579.13 ms over
three measurements after warmup. Every warm build reported a hit and
produced the same executable bytes. Both paths still link the executable.

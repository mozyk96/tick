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

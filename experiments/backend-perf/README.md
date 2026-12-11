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

# Beta.6 local release checklist

- [x] Preserve inherited SDK and compiler work through 717f8fa on master. Leave experiments/build/ research data untouched.
- [x] Verify scalar threads, process cleanup and hardware snapshots on both targets.
- [x] Finish HTTP framing, headers, streaming, persistence, TLS and failure probes.
- [x] Complete bounded file and standard I/O operations and collections.
- [x] Run JSONTestSuite and TOML 1.0 typed values and round trips.
- [x] Check the SDK, examples, source formatting and generated Markdown and HTML references.
- [x] Run full Rust, self-hosting, ABI, packages, TSS, native memory and optimization tests.
- [x] Bump version after gates, repeat release checks, record limitations and checkpoint locally.

Use build/check6/ for logs, build/b6/wcc for cross linking and build/native-safety/wine
as the runner. Cached corpora and Windows curl are in build/beta6-goal/.

The complete pre-version and final runs are in `build/check6/first-full.log`
and `build/check6/final.log`. The final suite directory is
`build/release.1d6cxL/` with `tick-linux`, `tick.exe`, the matching
objects and per-suite logs. These are local build outputs.
Use `bootstrap/verify_release.sh` and the instructions in
[bootstrap/README.md](bootstrap/README.md) to reproduce the checks.
See [development status](DEVELOPMENT_STATUS.md) for the object hashes
and [known issues](KNOWN_ISSUES.md) for native Windows RC requirements.

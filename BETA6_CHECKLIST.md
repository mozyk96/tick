# Beta.6 local release checklist

- [x] Preserve inherited SDK and compiler work through 717f8fa on master. Leave experiments/build/ research data untouched.
- [x] Verify scalar threads, process cleanup and hardware snapshots on both targets.
- [x] Finish HTTP framing, headers, streaming, persistence, TLS and failure probes.
- [ ] Complete bounded file and standard I/O operations and collections.
- [ ] Run JSONTestSuite and TOML 1.0 typed values and round trips.
- [ ] Check the SDK, examples, source formatting and generated Markdown and HTML references.
- [ ] Run full Rust, self-hosting, ABI, packages, TSS, native memory and optimization tests.
- [ ] Bump version after gates, repeat release checks, record limitations and checkpoint locally.

Use build/check6/ for logs, build/b6/wcc for cross linking and build/native-safety/wine
as the runner. Cached corpora and Windows curl are in build/beta6-goal/.

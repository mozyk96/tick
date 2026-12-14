# Tick 1.0.0-rc.1 local release checklist

The local checkpoint is `v1.0.0-rc.1`, based on `d56ce8b`. It covers
GNU/Linux x86-64 and Windows GNU x86-64 under Wine.

- [x] Bootstrap from Rust, reproduce Linux Stage 2 and Stage 3 objects and compare the Win64 cross-build with two Win64-hosted rebuilds.
- [x] Check Windows-hosted Linux object equality, link the Linux hello example with an external cross driver and run it natively.
- [x] Check existing i686 ELF and COFF and AArch64 ELF emission.
- [x] Run generic and method examples, invalid calls, exclusive-loan failures, worker ordering, stream transfer and semaphore checks.
- [x] Check native and portable packages, reproducible Zstd source packages, deterministic locks, transitive imports and tamper rejection.
- [x] Check a beta.6-created project with its original three-field lock, native archive and portable LTO archive.
- [x] Verify Smart Build ordering, parallel jobs, cycle rejection, cache reuse, transitive invalidation and recovery from damaged entries.
- [x] Run Rust format, check, Clippy, tests and the optional Cranelift reference configuration. Check all SDK, compiler and example Tick source formatting.
- [x] Exercise ABI, callbacks, all 13 optimization flags separately and together, LTO, TSS, Smart Memory, SDK corpora, HTTP and TLS.
- [x] Compare [performance](experiments/backend-perf/README.md#rc1-comparison) on frozen sources. Verify generated Markdown and offline HTML.
- [ ] Before stable 1.0.0, validate on physical Windows with the native toolchain and OS services listed in [known issues](KNOWN_ISSUES.md).

## Reproduction

Follow [bootstrap setup](bootstrap/README.md). Supply the optional
`WIN_LINUX_LINKER` to include the reverse link test. The compiler needs
no Wine installation for cross-emission.

```sh
bootstrap/verify_release.sh /path/to/corpora
cargo test --locked --features cranelift-reference
python3 docs/render.py --check
git diff --check
```

On this workstation the final integrated log is `build/rc1/checkpoint.log`.
The seven suite logs, `tick-linux`, `tick.exe` and matching compiler objects
are in `build/release.LnrTSK/`. The reverse link used a test-only Windows
driver around ld.lld with mapped Linux startup files and libc. Benchmark,
compatibility and reference logs are in `build/rc1/`. These local build
outputs are excluded from Git. See [development status](DEVELOPMENT_STATUS.md)
for the compared object digests and what remains deferred.

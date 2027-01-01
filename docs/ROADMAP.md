# Roadmap

## Restarted 1.0 release line

- Beta.1: diagnostics, CLI quality and isolated release channel (released).
- Beta.2: unify language syntax and semantics, inference, diagnostic/CLI quality and migration (released).
- Beta.3: complete and audit standard libraries and Glide/TLGP APIs (next).
- Beta.4: native async/concurrency and C, C++, Rust FFI bridges.
- Beta.5: native linker, dependency resolver and independent toolchain.
- Beta.6: validate bare-metal, Linux, Windows, ARM, Android and Wasm support, preserving explicit experimental status where appropriate.
- RC: freeze new features, verify supported targets and real applications; publish compatibility and migration rules.
- 1.0.0: first stable release, distinct from historical Legacy / Experimental versions.
- Later: formal semantics and mathematical verification engine.

See [agent handoff and detailed execution plan](../AGENT_HANDOFF.md) and [development checkpoints](../CHECKPOINTS.md).

The remainder of this page records historical plans rather than current release milestones.

The [RC.4 milestone](../RC4_PROGRESS.md) is the final planned candidate before
1.0.0. No RC.5 or RC.6 is planned. Stability and verification take priority
over performance optimization; core physics is now in 1.0, and AI remains deferred to 1.1.
The beta milestones below preserve their original design
goals. See [development status](../DEVELOPMENT_STATUS.md) for delivered
features and [known issues](../KNOWN_ISSUES.md) for the verification boundary.

## Beta.4: complete self-hosting and prepare verified safety research

1. **Places, ownership and cleanup:** represent initialized, moved and
   borrowed places in the CFG. Start with lexical, non-escaping shared and
   exclusive loans. Reject aliases, escaping references and use after move.
   Emit deterministic reverse-order destruction on all scope-exit edges,
   including `break`, `continue`, return, error propagation and partial
   initialization. Test both acceptance and rejection before exposing
   owned resources. See [Memory](MEMORY.md).
2. **Data model:** define layouts and checked access for fixed arrays,
   structures, enums and tagged results. Add non-escaping byte/text views,
   bounds-checked growable lists and byte buffers, capacity overflow checks
   and allocation failure handling. Add only the method resolution and
   module interfaces needed by these types and the compiler.
3. **I/O and diagnostics:** supply a narrow trusted system layer for files,
   command-line arguments, process exit and invoking the linker. Specify
   resource ownership, typed I/O errors, UTF-8 validation, escape processing
   and short read/write handling. Implement TKC/TKS in the Tick CLI. Beta.4 starts this
   with frame-buffer open/read/write/close over NUL-terminated paths;
   offsets and counts now support chunked binary transfers without padding
   output. Arguments, process control and linker invocation remain to be
   designed.
4. **Port and validate:** migrate lexer, parser, resolution and diagnostics,
   CFG and range verification, optimization, x86 byte emission, ABI, ELF,
   linking and CLI. Compare the results against regression fixtures.

See the [bootstrap notes](../bootstrap/README.md) for the current seed,
self-compilation stages and checks.

## Beta.5: validated memory-safety analysis in Tick

After Stage 2, develop beta.5 in Tick using the beta.4 compiler. Start from
the [proposed safety boundary](BETA5_SAFETY_INTERFACE.md); do not integrate
that interface or the research rules before independently validating them
against the production memory model and approving the unresolved-case policy.

## Later 1.0.0 betas

- CLI, `check`, `fmt`, standard library, platform and library-authoring
  APIs, installers and documentation. See [future language directions](FUTURE_LANGUAGE.md).

- Full memory-safety research and advanced Smart Compiler techniques,
  including interprocedural proofs, whole-program and packaged-library
  reachability. See the [safety synthesis plan](../experiments/safety-synthesis/DESIGN.md).
- Stable FFI, native async/executors, threading, synchronization and atomics;
  advanced numeric types and SIMD with independently checked lowering.
- Additional CPU families and operating systems only after their ABI,
  object format and feature-level tests are in place.
- Binary `.tkl` containers with metadata, target ABI, compiled code, optional
  Tick IR, symbols, relocations and lossless compression. A library-authoring
  API belongs in the standard library, not in a separate SDK project.
- `tick add`, deterministic dependency resolution and lockfiles, GitHub-based
  indexes and custom repositories. Define how dependencies and targets
  participate in reachability before optimizing across library boundaries.

## Stable 1.0.0

Comprehensive testing, security audits, reproducible benchmarks and release
preparation. Documentation and progressive tutorials should be available
in English, Ukrainian, Russian, French, German and Polish.

## 1.1 and later

RC.4: final safety, resource ownership, Smart Memory, compiler optimization,
platform execution and release verification.

1.0: Math, rotational planar and spatial Phys, Glide animation/interaction and TLGP camera/mesh APIs.

1.1: Further physics, AI and extended Glide/TLGP features, without breaking documented 1.0 APIs. Native Linux Wayland/EGL GPU integration is included in RC.3; additional
platforms, fuller original GLD coverage and advanced effects remain future work. Extended Smart Code Analysis
and Tick Optimization Synthesis are later research directions. 1.2 and later: Android and additional ecosystem
expansion.

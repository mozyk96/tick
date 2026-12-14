# Roadmap

The current [RC.1 checklist](../RC1_CHECKLIST.md) tracks readiness for
stable 1.0.0. The beta milestones below preserve their original design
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
   and short read/write handling. Make TKC/TKS available to the Tick CLI
   without calling the Rust implementation at runtime. Beta.4 starts this
   with frame-buffer open/read/write/close over NUL-terminated paths;
   offsets and counts now support chunked binary transfers without padding
   output. Arguments, process control and linker invocation remain to be
   designed.
4. **Port and validate:** migrate lexer, parser, resolution and diagnostics,
   CFG and range verification, optimization, x86 byte emission, ABI, ELF,
   linking and CLI. Port against the Rust behavior and regression fixtures.

| Stage | Gate |
|---|---|
| 0 | Retained Rust bootstrap with native code generation and no Cranelift requirement. It builds the probes, not a complete Tick compiler. |
| 1 | The full compiler built by Stage 0 runs and compiles its complete Tick sources itself. |
| 2 | The self-compiled compiler builds itself again and emits and runs representative programs. Compare diagnostics, exit codes, output, normalized artifacts and exact bytes where linker inputs permit. |

The [bootstrap notes](../bootstrap/README.md) explain why the probes do not
constitute Stage 1.
The higher bootstrap stages must run without Rust, LLVM or Cranelift at
runtime; an external system linker is still allowed.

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

1.1: Glide, advanced Smart Memory, Smart Code Analysis and Tick
Optimization Synthesis. 1.2 and later: Android and additional ecosystem
expansion.

# Roadmap

Goals below are not compiler switches. See [development status](../DEVELOPMENT_STATUS.md)
for what runs today.

## Beta.3: prerequisites for a compiler written in Tick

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
   without calling the Rust implementation at runtime.
4. **Port and validate:** migrate lexer, parser, resolution and diagnostics,
   CFG and range verification, optimization, x86 byte emission, ABI, ELF,
   linking and CLI. Port against the Rust behavior and regression fixtures.

| Stage | Gate |
|---|---|
| 0 | Retained Rust compiler, native backend, no Cranelift required. Complete for the beta.2 subset. |
| 1 | Stage 0 compiles the full Tick compiler source; Stage 1 independently emits native code and matches diagnostics and runtime behavior. |
| 2 | Stage 1 compiles that same Tick compiler, with no Rust compiler or backend delegation. |
| 3 | Stage 2 builds the compiler and a representative suite in an isolated directory. Compare diagnostics, exit codes, output, normalized artifacts and exact bytes where linker/toolchain inputs permit. Keep Stage 0 until independent rebuilds are verified. |

Stage 1 is not the [leaf encoding probe](../bootstrap/x86_probe.tk).
The higher bootstrap stages must run without Rust, LLVM or Cranelift at
runtime; an external system linker is still allowed.

## Later ecosystem work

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
- Low-level graphics, Glide, source translation and reverse engineering.

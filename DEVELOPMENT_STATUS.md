# Development status — 1.0.0-beta.1

This workspace implements a usable bootstrap subset, not the full beta.1
feature list.

| Area | Implemented |
|---|---|
| Compiler | UTF-8 lexer, parser and spanned errors; scalar typing; independent typed CFG; Cranelift AOT and ELF linking |
| Language | Explicit or implicit entry, multi-function calls, lexical and mutable bindings, literal constants, conditional expressions, integer range/while/unconditional loops, sibling modules and visibility, identifier interpolation in `print` literals |
| Safety | Fixed-point integer intervals with widening, guard refinement, initialized locals, inclusive contracts, proof-checked integer conversions, optional integer/text values and checked integer arithmetic |
| SDK | `tick` commands for projects and single files, native diagnostic probe, profiles, test executables, safe artifact cleanup, standalone TKC formatting |
| TKC/TKS | Bounded data parser, interpolation and cycle detection, deterministic serialization, schema validation through the bootstrap Rust library |
| Backend/optimization | x86-64 GNU/Linux only, generic and host-native profiles, independent basic constant propagation/folding and dead/unreachable instruction removal, differential native tests |

## Not implemented

- General ownership, loans, destruction, heap storage, references, explicit
  unsafe, structures and methods, enums and matching, generics and interfaces,
  arrays, collections, vectors/SIMD, and general indexing.
- General interpolation into a `text` value, typed results and `?` propagation,
  advanced numerics, additional checked operations and conversions.
- `use lib(...)`, local/external packages and lockfiles, native Tick
  standard library (including Tick-side `std(tkc)`), executable-source
  formatting, C FFI declarations, native library outputs, and hardware APIs.
- Concurrency, async lowering/executor, freestanding support, cross targets,
  CPU models beyond generic/native, feature overrides, LTO, advanced
  optimization, and benchmark results.

There are no experimental features that can bypass these limits.

Self-hosting and a Tick-owned backend remain stable 1.0.0 work. See
[ROADMAP](docs/ROADMAP.md) for the planned order. Unsupported operations must
remain errors until their end-to-end semantics are implemented and tested.

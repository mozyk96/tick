# Bootstrap compiler

1. `syntax` tokenizes and parses bounded UTF-8 input into a spanned AST.
2. `modules` loads sibling `.tk` files and resolves imported public calls.
   The merged AST retains a source map for rendering downstream diagnostics.
3. `semantic` resolves functions and lexical bindings, infers local types and
   checks signatures. It builds typed expressions while lowering statements
   into Tick's own CFG. There is no separately serialized HIR.
4. `ir` defines block-local assignments/evaluations, explicit control-flow
   edges, typed expressions, and integer contracts. It has no Cranelift
   dependency. Integer literals cover all implemented scalar encodings.
5. `range` computes and replays the forward safety analysis before any
   release-only transformation.
6. `optimize` folds and propagates integer/boolean constants within blocks,
   simplifies literal identities, and reduces proved power-of-two
   multiplication to shifts. It folds branches, removes unreachable CFG
   operations, eliminates dead pure assignments via bounded backward
   liveness, and traces direct calls from the entry to discard uncalled
   program/module functions. Calls are conservatively effectful. No
   floating-point expressions are reassociated or constant-folded.
7. `backend/native` selects instructions directly from the typed CFG.
   Locals have frame homes; expression results use an accumulator and a
   two-register temporary pool. A live operand spills to a reusable frame
   slot under register pressure or across a potentially calling subtree.
   Each function reserves its aligned high-water frame size. Forward edges
   are patched as rel32.
8. `backend/x86` handles byte encodings; `backend/abi` independently places
   integer and SSE parameters, stack overflow arguments, and returns.
   The `main` shim and libc boundary follow System V AMD64. Private Tick
   calls flatten text and optional values into scalar parts; they use a
   hidden result pointer for optional text and are not public C-aggregate
   ABI contracts. Calls maintain 16-byte stack alignment.
9. `backend/elf` writes deterministic little-endian ELF64 objects with
   `.text`, `.rodata`, `.symtab`, `.rela.text`, and a non-executable-stack
   marker. Local calls/data use PC-relative relocations; libc calls and
   `stdout` use PLT and GOT relocations. The system `cc` driver links the
   object; no assembly or other intermediary source is emitted.

The runtime boundary is small: text literals are object data, integer
formatting is emitted as native code, and console output uses system libc.
Floating output uses the glibc `strfromf`/`strfromd` functions. No Tick program
can declare foreign functions yet. No user-level pointer operations enter
this boundary.

The sole executable target is x86-64 GNU/Linux. Native `generic` and
`x86-64-v1` target the original x86-64 baseline, including scalar SSE/SSE2.
`x86-64-v2` and `x86-64-v3` allow wider instruction sets, but the selector
currently chooses only v1 instructions under every profile, including
`native`. This is compatibility, not CPU tuning: a Ryzen 5 5600H can run
the output, but gets no Zen-specific scheduling or AVX2 code. The feature
ceiling applies to Tick-generated instructions, not to the system toolchain
or libc. No v4, cross-linking, overrides, parallel builds, or LTO.
`--release` enables the post-verification Tick passes.

With `cranelift-reference`, the former lowering remains available for
explicit differential tests (`--backend cranelift`); only that backend's
`native` uses host feature detection. The default executable neither links
against Cranelift nor falls back to it.

### Design references

[QBE](https://c9x.me/compile/) separates spill decisions from register
allocation; Tick borrows that separation of concerns, not QBE's SSA or
allocator. [Cranelift](https://cranelift.dev/) motivates using allocator and
backend validation; here the former backend is an independent comparison
point. [LLVM's code generation guide](https://llvm.org/docs/CodeGenerator.html)
describes the distinction between selection, allocation and encoding;
Tick uses direct functions instead of a reusable machine IR.
[Chibicc](https://github.com/rui314/chibicc) illustrates simple frame and
overflow-argument handling; Tick emits bytes, not Chibicc's assembly.
The [AMD64 psABI](https://gitlab.com/x86-psABIs/x86-64-ABI) is the reference
for register classes, stack alignment, feature levels and ELF relocations.
No code from these projects was imported into the new backend.

When extending the language, add AST and IR coverage first, define the
safety transfer and contracts, then lower the operation and test it in both
build profiles. Do not use a backend type or instruction as evidence that a
Tick type is sound or supported.

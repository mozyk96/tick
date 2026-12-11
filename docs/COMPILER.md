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
6. `optimize` does block-local integer/boolean constant propagation and
   folding, removes unused literal expression statements, and prunes
   unreachable CFG instructions after folding branches. It does not
   reinterpret or fold floating-point expressions.
7. `backend` lowers into Cranelift functions, emits a PIC relocatable object,
   and invokes the system `cc` driver for linking. It uses only the target
   ABI, not generated intermediary source. Internal Tick ABI details are
   not public FFI contracts. A generated C-ABI `main` calls the Tick entry.

The runtime boundary is small: text literals are object data, integer
formatting is emitted as native code, and console output uses system libc.
Floating output uses the glibc `strfromf`/`strfromd` functions. No Tick program
can declare foreign functions yet. No user-level pointer operations enter
this boundary.

The sole executable target is little-endian x86-64 GNU/Linux, with 64-bit
pointers and the platform System V ABI. Target selection validates the
parsed architecture, OS, ABI environment, and object format. `generic` uses the backend baseline;
`native` uses host feature detection and is unsuitable for distribution to
unknown CPUs. No cross-linking, arbitrary CPU tuning, feature overrides,
parallel builds or LTO is implemented. `--release` enables the Tick passes
and backend speed optimization; the frontend and safety checks are unchanged.

When extending the language, add AST and IR coverage first, define the
safety transfer and contracts, then lower the operation and test it in both
build profiles. Do not use a backend type or instruction as evidence that a
Tick type is sound or supported.

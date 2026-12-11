# Bootstrap compiler

1. `syntax` parses bounded UTF-8 to a spanned AST. `modules` loads sibling
   sources, resolves imports, and preserves a diagnostic source map.
2. `semantic` resolves and types functions and lexical bindings, using the
   target's pointer width, and lowers to Tick's own CFG (`ir`). Assignments,
   evaluation, branches, returns and contracts are explicit. No codegen
   framework types enter the IR.
3. `range` computes and replays the mandatory safety proof. `optimize`
   rewrites the verified IR only; see the [pass registry](OPTIMIZATIONS.md).
4. The x86 selector (`backend/native`) uses a scalar accumulator, per-target
   caller-saved temporaries and reusable spill slots. AArch64 selection
   (`backend/arm64`) has separate encodings, argument banks and frame
   lowering. It stages nested operands and calls in reusable frame slots.
   `backend/x86` and `backend/a64` produce bytes and patch local branches.
   SLP legality and the unsigned reciprocal proof are shared; encoding is not.
5. x86 argument classes, placement and call frames live in `backend/abi`.
   AArch64 uses AAPCS64 integer/FP argument banks and an independent indirect
   result register. Private Tick calls flatten text and optional scalars;
   this is not a C aggregate ABI. The public boundaries are the C entry
   shim and runtime calls. Platform-specific setup, alignment, shadow
   space, large Windows frames and Windows x64 unwind are described in
   [target support](TARGETS.md).
6. `backend/elf` and `backend/coff` serialize deterministic objects with
   text, read-only literals, symbols and format/architecture-specific
   relocations. A system GCC-compatible driver handles final linking. No
   assembly source is generated. System/runtime libraries are not constrained
   by Tick's own instruction selector.

The runtime boundary handles immutable static UTF-8 views, formatting,
console writes, checked frame buffers, and NUL-terminated frame-buffer file
paths. File operations call the platform C runtime (`open`/`read`/`write`/
`close`, and their MinGW/MSVCRT spellings) with explicit binary flags; no
raw pointer, direct syscall or user-level descriptor type is exposed. The 64-bit Linux backends use glibc `strfromf`/`strfromd`
for floating output; 32-bit Linux uses `snprintf` with an exactly promoted
`f32`. Windows uses MinGW formatting and CRT `_write` in binary mode.
There are no user-level pointers, heap operations, or foreign declarations.
`text_len` projects the length from the internal UTF-8 view. `text_byte`
evaluates its operands left to right, compares the native-width unsigned
index against the length, and loads one byte only on the in-bounds path.
Its optional result uses the ordinary Tick representation. The internal
view is not exposed as a source-level pointer or aggregate.

The optional `cranelift-reference` Cargo feature provides the beta.1 backend
for explicit differential testing on x86-64 GNU/Linux; the default compiler
never depends on or falls back to it.

See the [bootstrap notes](../bootstrap/README.md) for the Tick source
fragments and what still runs in Rust.

## Design references

[QBE](https://c9x.me/compile/) separates spill decisions from register
allocation; Tick has a smaller direct selector, not QBE's SSA allocator.
[LLVM's passes](https://llvm.org/docs/Passes.html) and
[vectorizer notes](https://llvm.org/docs/Vectorizers.html) distinguish
analysis, CFG rewrites, SLP, and loop vectorization. Tick implements a
small SLP pattern only. [egg](https://github.com/egraphs-good/egg) is a
reference for bounded rewrite exploration, not a dependency or an
implemented Tick pass. [libdivide](https://libdivide.com/) is a reference
for reciprocal division; Tick uses its own subset proof and scalar
fallback. ABI references include the
[x86-64 psABI](https://gitlab.com/x86-psABIs/x86-64-ABI),
[Arm ABI](https://github.com/ARM-software/abi-aa),
[Microsoft x64](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention),
[Windows ARM64](https://learn.microsoft.com/en-us/cpp/build/arm64-windows-abi-conventions)
and [PE/COFF](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format).

When extending the language, define the type and safety rules in the
frontend first. Add backend coverage in baseline and optimized profiles;
do not treat the existence of an encoding as a safety proof.

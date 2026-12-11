# Future Tick language and library directions

This is a design record, not an extension of the [implemented grammar](SPEC.md).
The compiler migration should not implement unrelated library features.

## Approved direction

- Keep braces, newline-separated statements, `let`/`let mut`, explicit
  parameter types, `: type` results, and inference for unambiguous bindings.
  Author new code with brace-bodied functions. Stage 0 still accepts its
  existing expression bodies for source compatibility; this is not a new
  syntax direction.
- Keep unified `text`, `bool`, the existing explicit and range-constrained
  numeric types, simple structures and fixed arrays, and plan for `char` and
  dynamic collections. Ownership and access control must not require manual
  lifetime annotations, classes, inheritance or an unchecked escape hatch.
- Plan named function arguments, default parameter values, conditions used
  as values, simple match expressions and object initializer blocks.
  The existing `if` value form is already documented in the grammar;
  this does not specify additional conditional forms.
- Keep `use module(name)` with names derived from source filenames. There
  is no planned `use file` import syntax.
- Plan text interpolation with `{name}`, commands such as `@line@` and
  `@tab@`, and `@@` for literal `@`. This goes beyond the current
  print-only interpolation.

These examples show the desired resource and initializer shapes, not
runnable beta.4 code:

```tick
let content: text = file("data.txt")

let document = file.open("data.txt")
document.write("Hello")
```

In a text-producing context the constructor reads the whole file; a
resource handle supports streaming and writing. Error semantics, encoding
failure, open modes and handle ownership need specification before these
examples can be used as conformance tests.

```tick
let window = glide.window {
    title = "LumiOS"
    width = 1280
    height = 720
    resizable = true
}
```

## Errors: decision pending

Preserve the current option payloads, `none`/`some`, checked arithmetic and
`let ... else` with a control-transferring fallback. The implemented
grammar has `T?` optional types, not a postfix propagation operator.
Evaluate an `else error` form that can name and handle a typed failure,
and an explicit error-returning path that propagates the original error
through a function result. Before choosing syntax, specify how each path
type-checks, what can be recovered, and when resources are dropped.
Neither a new propagation operator nor a replacement spelling is approved
by this document.

## Standard library layering

- A small, common API should expose `system.os` and `system.arch`, files
  and directories, and process arguments, exit and child processes. Avoid
  requiring a shell for linker invocations; pass an argument vector.
- Platform implementations belong under the portable interface. Keep
  Linux syscall bindings separable from the CRT so a future Linux build
  need not link glibc. Windows will need its own startup, handle and
  platform call implementations. Platform-specific APIs should remain
  explicit rather than weakening portable guarantees.
- Separate mathematics and deterministic seeded random generators from
  cryptographic randomness. Secure randomness should default to operating
  system facilities and report failure rather than silently weakening the
  source. Direct hardware RNG access is an optional, explicit
  platform capability.
- Plan cryptographic primitives and interfaces for SHA-256, SHA-512,
  AES-GCM and ChaCha20-Poly1305. The standard library will need independently
  checked implementations, known-answer tests and documented key, nonce
  and authentication-failure handling. No implementation is implied here.

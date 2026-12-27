# Tick 1.1.0 for Linux x86-64

This release targets Linux x86-64 with glibc. The 1.0 API snapshot remains
the compatibility baseline. Windows and ARM are outside this release.

## Compiler

Use a compile-time check where a wrong native layout would break an ABI.

```tick
fn main() {
    let _ = static_assert(native_bits<usize>() == 64)
}
```

The compiler evaluates constant booleans during lowering. False assertions
produce E_STATIC_ASSERT. Runtime values produce E_STATIC_CONST. This is
constant evaluation, not a general proof engine. Native bit size includes
padding. Existing native_size, native_align and native_offset remain in bytes.
Release optimization now removes left-hand integer identities such as
0 + expression and 1 * expression while retaining the evaluation of expression.
The object cache has a separate 1.1 namespace.

## SDK and CLI

- std.bits.extract and insert check field ranges and reject truncation.
- std.time.frame_delta bounds animation steps after a stall. next_frame skips
  missed deadlines while preserving cadence and handles overflow.
- tick outdated and tick update operate on a trusted local registry. See
  registry/README.md for version selection and recovery.
- tick completions emits shell definitions for bash, fish and zsh.
- Run Setup once to move from 1.0.0. Future managed installations support
  tick --update, --check and --rollback as documented in INSTALL.md.

The Glide 2.0 graphics bundle adds adaptive grids, switches and SVG rendering. SVG icons require OpenGL and librsvg on Linux.

# Tick 2.0 — development checkpoint

This is a development branch, not a released SDK. Build the compiler from
source using the existing verified seed:

```sh
sh bootstrap/bootstrap.sh --dev
export TICK_STDLIB="$PWD/stdlib"
build/tick --help
```

The SDK version and installer remain 1.3.0 until a complete 2.0 release is
verified. Use the freshly built compiler, not the previous packaged seed.

## First window

```tick
use std.glide.app as glide

fn main() {
    return glide.run("Side", width: 1000, height: 700, backend: "vulkan")
}
```

This opens a blank window using Glide. A GLD file is optional. Add
`interface: "interface.gld"` to render a layout:

```
Column {
    padding: 20
    Text { text: "Hello, Glide"; font-size: 24 }
}
```

Glide handles the native window, frame presentation, resizing, input,
animation, reloading, and cleanup. See [examples/glide-app](../examples/glide-app).
`run_with_actions` additionally accepts a function taking the action name
as text. Hardware remains required unless `hardware: false` is explicitly
selected. Auto-linking supports the native AMD64 desktop adapters; the SDK
adapter artifact and system runtime libraries must be available.

## Compiler quality

- No result annotation is needed for entry-point exit codes or supported
  simple return expressions in ordinary functions. Explicit annotations
  remain available, especially for complex functions, exported ABI and
  generic signatures.
- E215 reports expected and actual types, with conversion guidance only
  for numeric mismatches.
- TKC parser errors identify the file, line, column and offending token.
  Schema errors include field paths and actual/expected types; nested
  existing fields are located at their keys.
- Try checked arithmetic in the experimental stateless native expression
  console: `tick repl`, or `tick eval '6 * 7'`. It compiles each expression
  independently; variables and functions are not retained.

## Import a C header

On Linux x86-64 with GCC installed, select the external scalar functions
you actually need:

```sh
tick bind-c api.h bindings.tk abs labs
```

```tick
use project.bindings as c

fn main() {
    print(c.abs(-42))
}
```

The generated file uses ordinary public `extern "C" fn` declarations.
GCC parses the header and checks the exact C function pointer types and
assembler symbol names. The generator does not overwrite existing files.
Pointers, records, variadic and old-style prototypes, nonstandard calling
conventions, and renamed symbols are rejected. Use reviewed explicit FFI
for unsupported signatures. Link the actual C library separately where
needed. These checks validate the ABI, not the C library's memory safety
or semantic contract; headers and libraries must be trusted.

## Release gates from the Qwen review

| Area | Development state |
|---|---|
| Glide app lifecycle | Implemented; one window and named action callback; live bindings/multiple windows remain |
| Return-type inference | Implemented for main and limited scalar cases; full expression, parameter and generic inference remains |
| Result / Option | Already supported as Result<T,E> and T?; no duplicate spelling introduced |
| Diagnostics and TKC | Improved; terminal color, all codes, multi-error recovery still pending |
| REPL | Native stateless expressions; persistent declarations, multiline input and state pending |
| async/await | Not implemented; requires state-machine lowering, ownership across suspension, executor and cancellation |
| WebAssembly | Not implemented; requires a backend, host ABI and executable tests |
| C interop | GCC-assisted scalar header import with ABI validation on Linux x86-64; pointer/record ownership contracts and cross-target import remain |
| Bootstrap | Preserves verified seed and fixed-point dev build; full release update pending |
| Android / bare-metal | Existing explicit experimental build commands remain separate; platform-specific runtime tests pending |
| Syntax consistency | Keep braces and newline statements; prefer let/mut, dot namespaces and T?; audit legacy elif/else if, mut parameter forms and special-case receiver APIs before removing anything |
| Vulkan | API selects it explicitly; actual hardware tests still required |

No safety checks are relaxed to make examples shorter. Do not label the
branch a stable 2.0 release until these gates are resolved or explicitly
scoped out.

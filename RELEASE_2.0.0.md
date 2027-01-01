# Tick 2.0.0

Tick 2.0.0 prioritizes a simpler native language and application SDK.

- Inferred return types and literal-default parameter types, more useful type and manifest diagnostics, text equality and inequality, and both `elif` and `else if`.
- Glide application lifecycle, automatic native graphics linking, GLD layouts, stateful callbacks, multiple dynamic windows, title/minimize/maximize/restore/close/quit controls.
- Native lazy async scalar tasks, timers, scheduled-task joins, direct child coroutines, cancellation and an async entry point.
- Native scalar REPL and evaluation, GCC-assisted C header binding, and direct freestanding scalar WebAssembly with host imports and exports.
- Updated Linux installer, versioned library packages and isolated object cache.

The release reference target is Linux x86-64. Actual hardware Vulkan, native Windows, cross-host bootstrap, Android runtime and bare-metal runtime are not verified for this release. Nested async suspension, managed coroutine frames, WebAssembly linear-memory values and WASI, aggregate REPL state, general C pointer ownership and unannotated generic inference are incomplete/experimental. See [the guide](docs/TICK_2_0.md) and [known issues](KNOWN_ISSUES.md). No safety checks are removed.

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
The local SDK gate installs that exact compiler into an isolated home and
checks byte identity, native builds, Glide and uninstall. To generate a
local candidate archive from a separately verified development build:

```sh
TICK="$PWD/build/tick" sh packaging/package_linux.sh build/candidate-linux
```

Without an explicit compiler, the packaging script first requires the
strict seed fixed point. The payload builder rejects missing compilers,
wrong binary formats and Linux version mismatches. The Linux payload
rebuilds the native graphics adapter from source. The candidate archive
is not published automatically. To run the full local 2.x candidate gate
from the verified seed, including an optional package, use
`bash bootstrap/verify_2x_candidate.sh --package`. This is not the strict
release gate: the explicit hardware and cross-host checks remain mandatory.
The branch-scoped GitHub Actions candidate workflow runs this same command
and retains the verified Linux package as a CI artifact, not a release.

## Shorter declarations

```tick
fn greet(name = "World") {
    return name
}

fn main() {
    print(greet())
    print(greet(name: "Tick"))
}
```

Ordinary parameters can infer their fixed types from literal defaults.
Native async functions also support i32 and bool literal-default inference
and explicitly typed defaults for their supported scalar parameters.
Nonliteral defaults, generic/variadic functions, native ABI parameters and
defaults with no unique type (such as `none`) still need annotations.
Return types are inferred separately, without silently converting numeric
types or making a function polymorphic.

Text equality is now a normal operation: `name == "Side"` and
`name != "Side"` compare exact UTF-8 bytes, evaluating each operand only
once. Literal comparisons fold at compile time; dynamic comparisons use
a shared checked Tick helper. The development compiler also uses a new
object-cache namespace so 1.3 objects are not silently reused.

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
as text. For live data, use a mutable array of bindings:

```tick
use std.glide.app as glide

fn action(name: text, data: ref mut glide.Binding[]): bool {
    return glide.set(data, "caption", "Updated")
}

fn main() {
    let mut data: glide.Binding[] = array_new()
    if not glide.set(data, "caption", "Click me") { return 1 }
    return glide.run_stateful("Side", "interface.gld", data, action)
}
```

```
Column {
    Button { text: $caption; on-click: "update" }
}
```

Glide applies bound input changes before invoking the callback, reloads
the layout after successful actions, and retains the caller's data
after closing. Callbacks return false to report failure and stop the
runner. `glide.get` reads the current value; `glide.set` inserts or
updates it. The application's bindings are not populated with demo values.
For multiple windows in the same process, create the window descriptions
and run the session once:

```tick
let mut windows: glide.Window[] = array_new()
if not windows.push(glide.window("Editor", 1000, 700, "editor.gld")) { return 1 }
if not windows.push(glide.window("Preview", 600, 400, "preview.gld")) { return 1 }
return glide.run_windows(windows, data, action, backend: "vulkan")
```

The session handles one to eight initially opened windows. Each has its
own native surface, independent input, focus, layout and animation state;
all share the supplied application bindings and action callback. A change
to shared bindings invalidates the other layouts. Closing a window leaves
the remaining windows alive. The runner returns when all close or an
error occurs; it closes already opened windows if startup fails.
For dynamic windows use `glide.run_session`. Its callback receives the
source window's stable ID and a request queue. For example:

```tick
use std.text as strings

fn action(id: usize, name: text, data: ref mut glide.Binding[], requests: ref mut glide.WindowRequest[]): bool {
    if strings.equal(name, "new-window") {
        return glide.open(requests, glide.window("Preview", 600, 400, "preview.gld"))
    }
    if strings.equal(name, "close-window") { return glide.close(requests, id) }
    return true
}
```

The queue also supports `glide.set_title`, `glide.minimize`, and
`glide.maximize(requests, id, false)` to restore. Requests run between
frame rounds in order. IDs start at zero and are never recycled, even
when native slots are reused. Closing an already closed ID is a no-op.
There are at most eight live windows and thirty-two queued requests per
round; an unsuccessful native operation ends the session with a nonzero
status and all windows are closed. Per-window shader registration remains
unexposed. See [examples/glide-session](../examples/glide-session) for a
complete project. Multi-window runtime was exercised using a real
Wayland protocol fixture and software OpenGL; hardware Vulkan and Windows
multi-window behavior still require verification.

Hardware remains required unless `hardware: false` is explicitly
selected. Auto-linking supports the native AMD64 desktop adapters; the SDK
adapter artifact and system runtime libraries must be available.
The lower-level TLGP API also restores the installer window controls:
Wayland negotiates client/server decoration preferences, reports actual
maximize state and sends compositor minimize requests. Windows uses
system chrome and native minimize/maximize controls; runtime validation
on Windows remains outstanding.

## Compiler quality

- No result annotation is needed for entry-point exit codes or ordinary
  literals, arithmetic, local bindings, constants, conditionals, record
  construction/fields, optional values and supported function calls.
  Explicit annotations remain available, and are required for unresolved,
  cyclic, incompatible or unsupported return types and concrete native ABI
  signatures. The compiler still verifies all overflow and ownership rules.
- E215 reports expected and actual types, with conversion guidance only
  for numeric mismatches. Source diagnostics use stderr, expand tab stops,
  suppress source control characters, and color errors red on a detected
  terminal. `TICK_COLOR=always` or `TICK_COLOR=never` overrides detection;
  `NO_COLOR` disables automatic color.
- An inferred main's implicit zero status executes normal ownership
  cleanup and deferred calls, just like explicit return.
- Repeated `let _ = expression` discards the name, not the expression's
  side effects. Normal owned-value cleanup still applies.
- TKC parser errors identify the file, line, column and offending token.
  Schema errors include field paths and actual/expected types; nested
  existing fields are located at their keys.
## Native interactive console

```text
tick repl
let x = 10
mut y = 2
y += 3
x + y
fn twice(n: i32[0..=100]) { return n * 2 }
twice(y)
:vars
:quit
```

Each cell is compiled to native code and executed once. Persistent scalar
bindings (integers, finite floats, bool, char and text) retain their values
and declared types; earlier initializers are not replayed. Constants,
functions, SDK imports and type declarations are retained as checked
declarations. Use `:begin` / `:end` for one multiline declaration,
`:cancel` to discard it, `:do <expression>` for a statement without
printing, and `:reset` to clear the session. `tick eval '6 * 7'` remains
a one-shot expression command.

The REPL is Linux x86-64 only. Each successful cell snapshots scalar
values in a private directory. Failed cells retain the prior session
state; external I/O cannot be rolled back. Process-owned handles,
arrays, aggregates, optional values and nonfinite float state are not yet
persisted. Local project modules are resolved from the temporary cell
directory, not the invoking project's folder.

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

## Freestanding WebAssembly

```tick
fn main() {
    return 42
}
```

```sh
tick build main.tk --target wasm32-unknown-unknown -o main.wasm
node -e 'WebAssembly.instantiate(require("fs").readFileSync("main.wasm")).then(({instance}) => console.log(instance.exports.main()))'
```

The compiler emits WebAssembly directly, without LLVM or a native linker.
Debug and release profiles support verified scalar IR: signed and unsigned
integers through 64 bits, f32/f64, bool, char, scalar functions, conditions,
loops and short-circuit expressions. The target uses 32-bit addresses
(`target.arch == wasm32`, `target.os == wasm`). Explicit C exports accept
host parameters of i32/u32/i64/u64/f32/f64; narrower types, bool and char
are restricted to internal arguments. The module exports `main` and any
explicit C exports. Run it in an external WebAssembly engine.
Explicit nonvariadic `extern "C" fn` declarations map to functions in
the WebAssembly host namespace `env`. Parameters and non-void results must
be i32/u32/i64/u64/f32/f64. For example:

```tick
extern "C" fn twice(value: i32): i32

fn main() {
    return twice(21)
}
```

```sh
tick build main.tk --target wasm32-unknown-unknown -o main.wasm
node -e 'WebAssembly.instantiate(require("fs").readFileSync("main.wasm"), {env:{twice:n=>n*2}}).then(({instance})=>console.log(instance.exports.main()))'
```

The host must implement the declared ABI; missing imports fail instantiation.
The compiler preserves source-order argument evaluation and rejects
variadic, narrow or pointer/aggregate imports and duplicate host names.
Unsupported runtime operations, aggregates, memory and WASI are rejected
rather than silently emulated. This is not yet a browser UI or WASI
application backend.

## Cooperative task runtime

```tick
use std.task

fn work(state: task.Frame, now: u64): task.Step {
    if state.pc == 0 {
        print("Starting")
        return task.suspend(task.frame(1, 42, 0, 0, 0), 100)
    }
    print("Finished")
    return task.ready(i32(state.a & 127))
}

fn main() {
    let mut tasks: task.Task[] = array_new()
    let id = task.spawn(tasks, work) else error cause { return 1 }
    let _ = task.run(tasks) else error cause { return 2 }
    let result = task.outcome(tasks, id) else { return 3 }
    print(result.value)
}
```

This native single-thread executor runs each runnable task at most once per
round, retains its scalar frame across suspension, waits for monotonic
deadlines and supports cancellation without replaying the callback.
Task IDs stay stable until the owning array is dropped. An application can
drive `advance` itself with its monotonic clock instead of calling `run`.
Callbacks must cooperate; there is no preemption or readiness-based I/O.
Only scalar frames and i32 outcomes are supported.

### Native async syntax (experimental)

```tick
use std.task

async fn work(delay: u32): i32 {
    let mut count: i32 = 1
    print(count)
    await task.sleep(delay)
    count = 42
    return count
}

fn main() {
    let mut tasks: task.Task[] = array_new()
    let id = task.schedule(tasks, work(100)) else error cause { return 1 }
    let _ = task.run(tasks) else error cause { return 2 }
    let result = task.outcome(tasks, id) else { return 3 }
    print(result.value)
}
```

Calling an async function constructs a lazy task; only the executor runs
its body. The compiler generates native poll functions with independent
program counters and scalar state. `await` actually suspends the current
task, not the executor thread. Errors in copied code retain original source
locations. The initial implementation supports `u32`, `u64`, `i32`, and
`bool` parameters and locals (simple literal/cast/previous-binding types are
inferred), with sixteen frame slots in total, at most 256 top-level awaits,
and an `i32` or `void` outcome. Returns work inside nested conditionals
and loops, but suspension still has to occur at the top level. An explicitly
i32 function requires a final top-level return. `await task.join(id)` waits for another
scheduled task; `let value = await task.join(id)` restores its i32 result
without replaying either task. Failure/cancellation propagates to the
waiter, and invalid or cyclic dependency IDs fail the task. A timer has the void completion value zero.
Direct composition also works: `let value = await work(100)` starts a lazy
child coroutine on the same executor; its result is restored on completion.
Parent cancellation propagates down directly owned child chains while
independent joins remain independent. Nested suspension, capturing closures, managed
resources or `defer` across suspension are rejected. Parameterless
`async fn main()` is supported: the compiler generates the native executor
entry point and forwards its completed i32 result as the process status. These
restrictions are intentional until the typed frame and cancellation model
can represent those cases safely. Hosted Linux AMD64 execution is tested;
other hosted targets and portable package interop require verification.

## Release gates from the Qwen review

| Area | Development state |
|---|---|
| Glide app lifecycle | Implemented; named callbacks, live shared bindings, one-to-eight-window sessions, dynamic window creation and controls; per-window shaders and hardware verification remain |
| Return-type inference | Main, scalar expressions, lexical locals, constants, record construction/fields, optionals and ordinary calls; literal-default parameter inference; parameters without defaults and unsupported recursive/generic signatures remain |
| Result / Option | Already supported as Result<T,E> and T?; no duplicate spelling introduced |
| Diagnostics and TKC | Improved; color, stderr, token spans, tab alignment; multi-error recovery pending |
| REPL | Native persistent scalar values, mutable assignment, declarations and multiline cells; aggregate/handle state and portability remain |
| async/await | Native lazy timer, scheduled-task join and direct child coroutines; scalar frames, cancellation and original-source diagnostics; nested suspension, managed frames and integration remain |
| WebAssembly | Direct freestanding scalar backend, Node execution tests; explicit scalar env imports; memory, aggregate ABI and WASI remain |
| C interop | GCC-assisted scalar header import with ABI validation on Linux x86-64; pointer/record ownership contracts and cross-target import remain |
| Bootstrap | Preserves verified seed and fixed-point dev build; full release update pending |
| Android / bare-metal | Existing explicit experimental build commands remain separate; platform-specific runtime tests pending |
| Syntax consistency | Keep braces and newline statements; prefer let/mut, dot namespaces and T?; audit legacy elif/else if, mut parameter forms and special-case receiver APIs before removing anything |
| Vulkan | API selects it explicitly; actual hardware tests still required |

No safety checks are relaxed to make examples shorter. Do not label the
branch a stable 2.0 release until these gates are resolved or explicitly
scoped out.

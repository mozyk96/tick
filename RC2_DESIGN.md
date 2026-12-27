# Tick 1.0.0-rc.2 — normative design

Status: normative for RC.2. Where this document and any other document disagree,
this document wins until it is amended. `RC2_PROGRESS.md` records what is
actually implemented; this file records what must be true when RC.2 is done.

Baseline: `82dcc09` (`1.0.0-rc.1`), master. The native compiler written in Tick
(`bootstrap/*.tk`) is the authoritative implementation. The baseline's
recovery compiler is archived in the RC.1 tag. RC.2 bootstraps from native seeds.

## Revised release schedule (2026-12-20)

The owner revised the release sequence. This supersedes earlier milestone
release allocation, not the technical design below.

- RC.2: finish canonical language syntax and compiler mechanisms, including
  convenient low-level constructs. Keep existing safety checks active.
  Migrate compiler sources where supported; legacy library compatibility
  may remain until RC.3 migration, then reject legacy public syntax.
- RC.3: migrate and improve all existing libraries and their APIs, add math
  formulas, complete TLGP and Glide. No phys or AI engine in 1.0.
- RC.4: finish TSS v2, safety and proof-driven optimizations, audit the
  compiler, run full bootstrap/build and target verification. Only then 1.0.0.
- 1.1: phys and AI.

Features requiring safety infrastructure must not be exposed as working
before their required checks exist. No placeholders to satisfy a gate.

## 1. Scope

RC.2 delivers:

1. A canonical public syntax (§3) replacing the rc.1 surface.
2. A compiler pipeline with explicit stages and scalable storage (§4).
3. Mandatory compile-time safety analysis (TSS v2 + Smart Compiler, §6).
4. Smart Memory: placement and lifetime optimization driven by the same proofs (§7).
5. Complete, verified, Rust-independent native self-hosting (§10).
6. Migration of the compiler, standard library, examples, tests and documents
   to the canonical syntax, with the old surface removed (§11).

Out of scope for RC.2: the graphics framework, physics, Glide, the native AI
engine, LumiOS, freestanding/hardware libraries. RC.2 only fixes the compiler
mechanisms and memory foundations those releases need (§8).

## 2. Principles

- One canonical public construct per operation.
- Safety is proven at compile time or checked by a defined runtime contract.
  There is no public `unsafe`, no raw pointer, no GC and no mandatory runtime.
- The safety model is identical in debug and release and at every
  optimization level. Optimization never weakens a check without a proof.
- Nothing is advertised as working unless a test exercises it on a supported
  target.
- Scalable dynamic storage replaces artificial fixed capacities; genuine
  resource-exhaustion defenses stay and produce explicit diagnostics.

## 3. Canonical public syntax

This section is the normative grammar. `docs/SPEC.md` is regenerated from it.
Legacy spellings in §3.9 are accepted only while §11 staged migration is in
progress and are removed before RC.2 completion.

### 3.1 Declarations and statements

```tick
const BLOCK_SIZE = 4096
const MAX_SIZE = BLOCK_SIZE * 2

let name = input()
mut counter: u64 = 0

counter += 1
```

- `const` binds a compile-time evaluable immutable value. Constants may
  reference earlier or later valid constants; the constant evaluator resolves
  dependencies, detects cycles, evaluates with checked arithmetic, and rejects
  operations it cannot evaluate.
- `let` binds an immutable value. `mut` binds a mutable value. Both may carry a
  type annotation and an initializer. `let` requires an initializer.
- `var` and declaration-level `let mut` are removed.
- Statements are separated by newlines and blocks use braces. Semicolons are
  not part of the grammar and are rejected.
- `public` replaces `pub`. Public module visibility and C ABI export
  (`export "C" fn`) are distinct concepts and never imply each other.

### 3.2 Modules, imports, visibility

```tick
use std.math
use std.file
use project.parser
use std.net.http as http

public use project.helpers

let result = math.sqrt(25)
```

- Import paths are dotted. The first segment selects a namespace:
  `std` (standard library source modules), `project` (modules of the current
  project), or a package name from the lockfile.
- Resolution is deterministic: exact namespace match, then the module path
  inside that namespace. There is no environment-dependent fallback and no
  implicit search of arbitrary directories.
- `as` binds an alias; the last segment is the default qualifier.
- `public use` re-exports. Re-exported names are resolved transitively through
  the exporting module.
- Ordinary declarations are module-private. `public` exposes them.
- `::` qualification and `use module(...)` / `use lib(...)` are removed.
  `.` is the only qualification and member operator.

### 3.3 Functions

```tick
fn add(a: i32, b: i32): i32 {
    return a + b
}

fn greet(name: text = "World") {
    print("Hello, {name}")
}

greet(name: "Tick")
```

- Function bodies are ordinary blocks. There is no `= expr` short form.
- Named arguments use `name: value` and may appear in any order after the
  positional prefix.
- Explicit arguments are evaluated exactly once, left to right in source
  order, before the callee is entered. Default expressions are evaluated in
  the callee's frame at entry, left to right in parameter declaration order,
  and may reference only earlier parameters and constants. A default that is
  not needed is not evaluated.
- Variadic parameters are typed and trailing: `fn sum(values: i32...): i32`.
  A variadic call passes the remaining arguments as a non-heap view; the
  callee observes an immutable slice. `extern` variadics keep C promotion
  rules.
- Function values are typed: `let operation: fn(i32): i32 = double`.
  `fn(T...): R` is a safe, checked callable. C function pointers
  (`extern fn(...)`) are a separate, explicitly trusted type. Arbitrary
  integer addresses are never convertible to a callable.

### 3.4 Conditions and operators

```tick
if connected and not blocked {
    start()
} elif ready or waiting {
    update()
} else {
    stop()
}
```

- `elif` is the only spelling for an else-if chain.
- Logical operators are `and`, `or`, `not`, short-circuiting. `&&`, `||` and
  unary `!` are removed from the public grammar. `!=` and bitwise `&`, `|`,
  `^`, `~` remain.
- Conditions produce values (`if c { a } else { b }`), as in rc.1.
- Precedence, highest to lowest: `**` (right associative), unary `- ~ not`,
  `* / %`, `+ -`, `<< >>`, `< > <= >=`, `== !=`, `&`, `^`, `|`, `and`, `or`.
  `and`/`or` sit at the former `&&`/`||` positions.

### 3.5 Loops

```tick
for i in 0..10 { print(i) }
for i in 0..=10 { print(i) }
for item in items { process(item) }
while running { update() }
```

- `for` iterates an integer range or a sequence view.
- `while` is the only conditional loop. `while true` is the infinite loop;
  the `loop` construct is removed.
- `break` and `continue` are the only loop control statements; no labels.

### 3.6 Types and collections

```tick
type Percent = u8[0..=100]

let numbers = [10, 20, 30]
mut buffer: u8[4096]
mut items: i32[] = []

items.push(40)

let first = numbers[0]
let part = numbers[0..2]
let count = numbers.len()
```

- Scalars: `bool`, `void`, `text`, `f32`, `f64`, `i8`, `i16`, `i32`, `i64`,
  `u8`, `u16`, `u32`, `u64`, `isize`, `usize`, `char`.
  `char` is one Unicode scalar value. A numeric type is advertised only when
  the target backend implements it (§8, `E_TARGET_TYPE`).
- Range constraints: `T[lo..hi]` and `T[lo..=hi]` on integral types.
- Fixed arrays: `T[N]`. Dynamic arrays: `T[]`. Slices: `T[...]` view of a
  sequence (immutable unless `ref mut`). Maps and sets are library types built
  on arrays/optionals; the compiler provides no special syntax for them beyond
  `[a, b, c]` array literals.
- `T?` is the optional type. `none` and `some(v)` construct and destruct it;
  `value else fallback` and `value else { ... }` handle absence.
- Indexing is checked. `get(index)` returns an optional for recoverable access;
  `array[i]` traps through the defined bounds-check contract when the index is
  not provably in range. The two are never silently interchanged.
- `len()`, `push`, `pop`, `insert`, `remove`, `slice` are ordinary methods, not
  intrinsics. `array_get`/`array_set`/`array_len` are removed from the public
  surface and remain only as internal lowering targets while migrating.
- Fixed arrays and dynamic arrays are distinct types; a fixed array does not
  decay implicitly.

### 3.7 Generics

```tick
fn max<T>(a: T, b: T): T {
    if a > b { return a }
    return b
}

let value = max(10, 20)
let explicit = max<u64>(10, 20)
```

- Type parameters are inferred from arguments; explicit arguments use
  `<...>` in call position.
- The parser resolves the `<` ambiguity by a lookahead rule: after a callable
  name, `<` starts a type-argument list only if the balanced token sequence
  closes with `>` followed by `(` or a type-argument separator that cannot be
  an expression. No whitespace sensitivity is allowed.
- Specialization is native: one concrete body per distinct type-argument
  tuple. Invalid operations for a concrete type are diagnosed at
  specialization.
- There is no trait system, no dictionary passing, no type erasure.

### 3.8 Structures, methods, enums, matching

```tick
struct Point {
    x: f32
    y: f32

    fn move(ref mut self, x: f32, y: f32) {
        self.x += x
        self.y += y
    }
}

enum Status { Ready  Loading  Failed }

match status {
    case Status.Ready { start() }
    case Status.Loading { wait() }
    case Status.Failed { stop() }
}
```

- Methods are declared inside the structure and take an explicit receiver:
  `self`, `ref self` or `ref mut self`.
- Construction is named or positional: `Point(x: 1.0, y: 2.0)` and
  `Point(1.0, 2.0)`; named and positional forms cannot be mixed in one call.
- Fields are private to the defining module; `public` fields are readable
  everywhere and mutable only through `ref mut`.
- Enums have optional per-case payloads: `case Failed(reason: text)`. Matching
  is exhaustive; a non-exhaustive match is a compile error. Payload binding
  uses `case Status.Failed(reason) { ... }`.
- No classes, inheritance, virtual dispatch or implicit `this`.

### 3.9 Error handling

```tick
let content = file("data.txt") else error err {
    print(err)
    return 1
}

fn load(): Result<text, FileError> {
    let content = try file("data.txt")
    return content
}

let username: text? = none
let name = username else "Guest"
```

- `Result<T, E>` and `T?` are distinct. `none`, `some(v)` and `error(e)` are
  the constructors; `try` propagates a typed error from a `Result`-returning
  callee; `else` handles absence.
- `try` is not an exception mechanism: the error type is part of the signature
  and propagation is visible in the control-flow graph.
- `let value else { ... }` requires the fallback to transfer control. `let
  value else fallback-expression` yields the fallback value.

### 3.10 Text and Unicode

```tick
let name = "Tick"
let message = "Hello, {name}\n"
```

- `text` is immutable UTF-8. Interpolation is a general text-literal feature,
  not a `print` special case.
- Escapes: `\n`, `\r`, `\t`, `\0`, `\\`, `\"`, `\{`, `\}`, `\u{...}`.
  `@line@`, `@tab@`, `@@` are removed.
- `{name}` interpolates an expression that is a name or dotted field path.
  `{{` and `}}` are literal braces. Interpolated values are formatted by the
  same rules as `print`.
- The language distinguishes bytes (`u8`), Unicode scalar values (`char`,
  `text_byte`/`text_char` iteration) and grapheme clusters (library-level
  segmentation). No construct silently conflates them.

### 3.11 Closures and asynchronous functions

```tick
items.filter(fn(value) {
    return value > 10
})
```

- Anonymous functions infer parameter and result types from context. Captures
  are by shared reference by default and by move when the closure outlives the
  borrow (`move fn`). Capture rules are checked by §6.
- `async fn` returns a typed future; `await` suspends. Suspension points are
  explicit in the control-flow graph. There is no mandatory scheduler or
  runtime: the future is a state machine, and driving it is ordinary code.
- References held across `await` must satisfy the same lifetime and aliasing
  rules as any other borrow. A future that would hold a dangling reference is
  rejected.
- A feature in this section is either fully implemented and tested, or it is
  rejected by the compiler and documented as unsupported. No partially
  implemented feature is accepted silently.

### 3.12 Legacy spellings (removed before RC.2 completion)

| rc.1 | rc.2 |
| --- | --- |
| `pub` | `public` |
| `let mut x = v` | `mut x = v` |
| `var` (if encountered) | `mut` |
| `&&`, `\|\|`, `!x` | `and`, `or`, `not x` |
| `else if` | `elif` |
| `loop { }` | `while true { }` |
| `use module(name)` | `use project.name` / `use std.name` |
| `use lib(std(name))` | `use std.name` |
| `use lib(name)` | `use name` |
| `module::name` | `module.name` |
| `f(a, name = v)` | `f(a, name: v)` |
| `fn f(): T = expr` | `fn f(): T { return expr }` |
| `@line@`, `@tab@`, `@@` | `\n`, `\t`, `\\` |
| `{name}` only in `print` | general interpolation |
| `array_get(a, i)` | `a.get(i)` / `a[i]` |

For the revised schedule, library migration may continue during RC.3.
During staged migration both spellings are accepted by one parser and
dispatched internally. The acceptance of a legacy spelling is a single
internal predicate, so removing it is one change (§11).

## 4. Compiler architecture

Pipeline stages, each with a defined input and output and no back-edges except
the documented generic-instantiation worklist:

1. **Source and module resolution** (`loader.tk`, `project.tk`, `packages.tk`).
   Loads the entry unit, manifest, lockfile, packages and reachable modules.
   Owns source bytes, module identity, import edges, qualifiers, visibility.
2. **Lexing** (`lexer.tk`, `numeric_digits.tk`, `lexer_unicode*.tk`). Produces
   a token vector per module with byte spans and diagnostics.
3. **Parsing** (`syntax_*.tk`). Produces a spanned syntax tree per module.
4. **Name resolution** (`loader.tk` + semantic name tables). Resolves imports,
   qualifiers, aliases, re-exports, types, functions, constants, fields.
5. **Type inference and semantic analysis** (`semantic.tk`). Types,
   layouts, conversions, FFI validation, target capability checks.
6. **Generic specialization** (`generics.tk`). Worklist of concrete instances.
7. **Control-flow representation** (`lower_*.tk`, `ir.tk`). Indexed CFG with
   explicit temporaries, branches, calls, contracts.
8. **TSS and ownership analysis** (`tss.tk`, `tss_layout.tk`, `range.tk`,
   `range_eval.tk`, new ownership module). Range proofs, initialization,
   borrow, move and cleanup analysis.
9. **Optimization** (`optimize.tk`, `opt_*.tk`). Rewrites that consume the
   proof results and invalidate them correctly.
10. **Native code generation** (`x86_*.tk`, `i686_native.tk`,
    `aarch64_native.tk`, `elf_object.tk`, `coff_object.tk`).
11. **Linking, packaging, diagnostics** (`artifacts.tk`, `tkl.tk`,
    `smart_build.tk`, `diag.tk`).

Rules:

- Every stage reports through one diagnostic type with a stable identifier, a
  module, a byte span, a message, notes and an optional suggestion. Both human
  and machine-readable output come from that type.
- Data structures are growable vectors and index-based arenas. Fixed-capacity
  arrays remain only for genuinely bounded work (a parser lookahead window).
- Capacity growth is checked: allocation failure or arithmetic overflow
  becomes an explicit resource-exhaustion diagnostic, never a silent truncation
  and never undefined behavior.
- Limits are policy, not architecture: defaults are generous, documented, and
  overridable per project where a limit is legitimate (§4.1).
- No stage re-parses text to recover information an earlier stage already has.

### 4.1 Resource limits

| Resource | rc.1 | rc.2 |
| --- | --- | --- |
| Modules per project | 80 | 4096 (configurable `limits.modules`) |
| Project source bytes | 4 MiB | 256 MiB (configurable `limits.source-bytes`) |
| Single source file | 1 MiB | 16 MiB (configurable `limits.file-bytes`) |
| Tokens | 100,000 | bounded by source bytes; 16 bytes of storage per byte of source |
| Import depth | 32 | 256 |
| Syntax arena | fixed | growable |
| Generic declarations / instances | 512 / 512 | growable, default budget 65536 instances (configurable `limits.generic-instances`) |
| Extra generic nodes | 262,144 | growable |
| Interned generic names | 4096 x 4096 B | growable |
| Fixed-array frame budget | 4096 B/function | 64 KiB default (configurable `limits.frame-bytes`) |
| TKC data/schema | 1 MiB | 8 MiB |
| TKC nodes | 16,384 | 1,048,576 |
| Comment nesting | 64 | 256 |
| Syntax nesting | 64 | 256 |

Exceeding a limit is always a diagnosed error naming the limit, the observed
value and the option that changes it.

### 4.2 Performance

Performance work is measured against a recorded baseline (compiler wall time
and peak RSS on a fixed corpus) before and after each change. Refactoring is
not assumed to be an improvement. The corpus and the measurement procedure are
recorded in `RC2_PROGRESS.md`.

## 5. Semantic rules

- Evaluation order: operands left to right; call arguments left to right in
  source order; `and`/`or` short-circuit; assignments are statements.
- Explicit arguments are evaluated once. Named arguments do not reorder
  evaluation.
- Integer arithmetic is checked by TSS. Overflow, division by zero, invalid
  shifts and lossy implicit conversions are compile-time errors when provable
  and defined runtime failures otherwise. Explicit wrapping uses library
  functions; explicit checked conversions use `checked_cast<T>(v) else { }`.
- No implicit narrowing. `u8(x)`-style casts remain only as the checked
  conversion form with a proof obligation.
- Constants are closed, checked expressions. Invalid operations, cycles and
  overflow are errors.
- Module resolution is deterministic and independent of the working directory
  and environment, given the same manifest, lockfile and standard library.

## 6. TSS v2, Smart Compiler and safety invariants

The memory model is static ownership plus scoped borrows:

```tick
fn read(buffer: ref u8[]) { print(buffer[0]) }
fn clear(buffer: ref mut u8[]) { mem.fill(buffer, 0) }
```

- Values are **copyable** (scalars, `char`, `bool`, fixed arrays of copyable
  elements, and `public` copyable structs) or **owned** (`text`, dynamic
  arrays, resources such as files and sockets, and structs containing them).
- Assignment of a copyable value copies it. Assignment of an owned value moves
  it; the source is uninitialized afterwards.
- `ref` grants shared read access for the duration of the call or borrow.
  `ref mut` grants exclusive access. While an exclusive borrow is live no other
  borrow of the same place may be live, and the place may not be read, written
  or moved through another path.
- Borrows are scoped. Their lifetimes are inferred; a borrow that escapes its
  valid region is rejected. There is no lifetime annotation syntax.
- Every owned value is destroyed exactly once, at the end of its scope, on
  every path: fallthrough, `return`, `break`, `continue`, `else` fallback and
  `try` propagation. Destruction order is reverse declaration order, and
  `defer` runs before the enclosing scope's destructors, last declared first.
- Uninitialized reads, use after move, double free, dangling references,
  invalid lifetime escapes and data races are compile-time errors. A partial
  initialization (for example a moved field of a struct) makes the whole value
  partially initialized: reading an initialized field is allowed, moving or
  destroying the value requires reinitializing the moved field first.
- Smart Memory applies only proven facts: stack placement of non-escaping
  values, elision of redundant copies, reuse of storage whose lifetime and
  aliasing proofs allow it, and removal of cleanup that is proven redundant.
  An unproven fact is never used for an optimization.
- Runtime checks are removed only when TSS proves them redundant. The proof
  obligations are recorded per function and invalidated by every rewrite that
  could invalidate them.
- The safety rules are the same in debug and release and at every
  optimization level. A test compiles the same program under each configuration
  and asserts identical observable behavior and identical acceptance.

### 6.1 Numeric and bounds safety

- Checked arithmetic is the default contract: `a + b` on `u8[0..=100]` is
  proven or rejected. `checked_add`-family builtins remain available for
  explicit handling.
- `array[i]` is bounds-checked; the check is eliminated only with a proof.
- `checked_cast<T>(v) else { }` is the generic checked conversion. Ordinary
  `T(v)` conversions keep their proof obligation.
- Shifts require `0 <= count < width`; division requires a nonzero divisor and
  excludes the signed-minimum / -1 case.

### 6.2 What is not claimed

TSS does not prove termination, does not prove the absence of every resource
leak in the presence of foreign code, and does not make FFI or hardware
operations safe. Those boundaries are explicit and documented.

## 7. Smart Memory

Smart Memory is the set of transformations justified by §6 proofs:

- Stack placement of values whose escape analysis shows they do not outlive
  the frame.
- Copy elision for moves that the backend can construct in place.
- Redundant allocation and destruction elimination.
- Storage reuse between non-overlapping lifetimes with compatible alignment.
- Cleanup coalescing across branches.

Every transformation is recorded in the optimization report with the proof
that justified it, and is disabled when the proof is unavailable. Observable
behavior and destruction points are preserved.

## 8. System-facing foundations

```tick
if target.os == linux { initialize_linux() }
elif target.os == windows { initialize_windows() }
```

- `target.os`, `target.arch` and `target.cpu` tests are compile-time. The
  inactive branch is not name-resolved, type-checked, specialized or emitted.
- Attributes use `@name(...)` on declarations: `@layout(packed)`,
  `@align(n)`, `@packed`, `@no_mangle`, `@inline`, `@cold`, `@deprecated`.
  Unknown attributes are errors.
- `extern "C" fn f(...)` declares a foreign function. `export "C" fn f(...)`
  exports one. Both validate the ABI: allowed types, promotions, aggregate
  layout, calling convention. Generics, `Result` and range contracts are
  rejected at these boundaries.
- Trust boundaries are explicit: FFI, external memory and hardware do not
  inherit Tick's safety guarantees. There is no universal bypass and no
  unrestricted raw-memory type.
- RC.2 defines the compiler mechanisms (attributes, layout control, ABI
  validation, target selection, typed units) and the memory foundations. The
  `mem`, `bits`, `binary`, `cpu` and `device` libraries are RC.3.

### 8.1 Typed units (approved by the owner, 2026-12-20)

Use an existing attributed structure declaration rather than a new keyword:

```tick
@unit
struct Seconds { public value: f64 }

@unit
struct Meters { public value: f64 }

let elapsed = Seconds(1.25) + Seconds(2.75)
let doubled = elapsed * 2.0
let ratio = doubled / elapsed
```

A unit has exactly one public numeric field named `value`, of a supported
integer or floating type. The declaration is nominal and module-qualified,
not an alias. Construction and extraction are explicit; there is no
implicit conversion between a unit and its representation, or between
different units. Same-unit addition, subtraction and comparison are allowed;
multiplication by a matching dimensionless scalar (either order) and division
by a matching scalar preserve the unit. Dividing two values of the same unit
returns their scalar ratio. Other combinations are errors. Derived or scaled
dimensions are expressed with explicitly named types and functions; no
implicit conversion factors or physical-dimension algebra are introduced.
Integer operations retain the existing proof obligations; explicit scalar
checked arithmetic is available through `value`. Units are normal nominal
values for storage, calls, generics and collections. Foreign boundaries
require explicitly extracting the representation; unit layouts cannot be
declared as packed or C-compatible. These rules use existing record and
scalar IR, including normal checked arithmetic and target support.


## 9. Standard library, configuration, diagnostics

- The standard library is migrated to the canonical syntax and reorganized by
  namespace: `std.math`, `std.file`, `std.text`, `std.net.http`, ...
- Public library APIs are separate from privileged compiler intrinsics.
  Ordinary user code cannot call `__tick_*` operations; the compiler rejects
  them outside the standard library and the compiler itself.
- Compiler-special-cased stream behavior is replaced by general resource,
  ownership and method mechanisms.
- `.tkc` keeps deterministic parsing, validation, serialization and bounded
  declarative behavior, with a documented migration for format changes.
  `project.tkc`, lockfiles, `.tkl` archives, Zstandard compression and
  integrity verification are preserved.
- Diagnostics have stable identifiers, accurate spans, notes, suggestions and
  a machine-readable form.
- `docs/SPEC.md`, `API.md`, `SDK.md`, `TKC.md`, `README.md`, examples and CLI
  help are reconciled with implemented behavior. Rust-specific documentation
  leaves the active workflow.

## 10. Bootstrap and removal of Rust

Bootstrap chain (no Rust at any step):

1. `bootstrap/seed/` holds a versioned, integrity-verified native compiler
   binary (and its decompressed SHA-256). The seed is a fixed point: running it
   on `bootstrap/compiler.tk` reproduces itself byte for byte.
2. `bootstrap/bootstrap.sh` verifies the seed checksum, builds stage 1 from
   source, builds stage 2 with stage 1, and requires stage 1 == stage 2 == seed.
3. Cross seeds (Windows, AArch64) are produced from the host seed by the
   compiler's own cross targets and verified the same way.

Removal of the Rust compiler requires: the seed fixed point verified, the
native test suite covering the Rust suite's coverage, and no build, script,
test, CI or documentation step that invokes Cargo. Historical Rust source
remains only in Git history.

## 11. Migration strategy

Staged, always bootstrappable:

- **S0 (current).** Native compiler accepts rc.1 syntax; Rust bootstrap removed;
  native test suite authoritative.
- **S1.** Parser accepts canonical and legacy spellings; the compiler source
  stays in rc.1 syntax. New syntax is tested by fixtures.
- **S2.** Compiler, standard library, examples and tests are mechanically
  migrated to canonical syntax; the seed is refreshed to a compiler that
  accepts both.
- **S3.** Legacy acceptance is removed in one change; fixtures assert that each
  legacy spelling is rejected.
- **S4.** Seed refreshed from the S3 compiler; full bootstrap chain re-verified;
  documentation reconciled.

Each stage is a separate commit with its own verification. No stage may leave
the tree unable to rebuild the compiler.

## 12. Acceptance criteria

RC.2 is complete only when all of the following are demonstrated by committed
tests and recorded results:

1. `bootstrap/bootstrap.sh` builds the compiler from the seed with no Rust
   toolchain present, and stage1 == stage2 == seed.
2. The native compiler compiles its own source and reproduces itself.
3. The canonical syntax in §3 is implemented; every legacy spelling in §3.12
   is rejected with a diagnostic.
4. The safety rules in §6 are enforced, with negative tests for use after move,
   borrow conflicts, dangling references, uninitialized reads, double
   destruction, and cleanup on every exit path.
5. Equivalent safety behavior and identical observable output across debug,
   release and every optimization flag.
6. Generic inference and specialization, including nested generics and
   explicit arguments, with invalid specializations rejected.
7. Evaluation order and single evaluation of explicit arguments.
8. Unicode identifiers, text interpolation, escapes and scalar/byte
   distinctions tested.
9. Bounds, overflow, conversion and initialization safety tested, including
   check elimination.
10. Closures and async lifetime safety tested, or the feature rejected and
    documented as unsupported.
11. Target selection, ABI validation, packages and configuration tested.
12. A project exceeding every obsolete rc.1 limit compiles.
13. Compiler time and memory measured against the recorded baseline.
14. Documentation matches behavior; no active Rust references remain.

## 13. Decisions log

- Keep existing diagnostic identifiers stable where they are already published;
  new features add new identifiers. Renaming is not a goal.
- Keep the existing x86-64/i686/AArch64 backends and the existing ELF/COFF
  writers; extend rather than replace.
- Keep `char` as a Unicode scalar value type, not a grapheme cluster.
- Keep `text` immutable and internally UTF-8; ownership is static at the
  language level even where the implementation uses reference counting.
- `type Name = T` is a new declaration form for type aliases, including
  range-constrained and scalarized aliases; it is not present in rc.1.

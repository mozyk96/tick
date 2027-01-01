# Tick language — implemented grammar (1.0.0-beta.2 development)

The current grammar documents the restarted beta line. Historical spellings and the non-destructive migration command are described below.

Tick files are UTF-8 and use `.tk`. Keywords are case sensitive. Identifiers
start with `_` or an alphabetic Unicode scalar and continue with `_` or
alphanumeric scalars. LF, CRLF and CR line endings are accepted. Line
comments start at `//`. `/* ... */` comments can nest. Newlines separate
statements; a closing brace or end of file can also end the last statement.
Semicolons are not separators.

Parenthesized expressions and argument or parameter lists can span lines.
An infix or prefix operator at the end of a line continues its expression
on the next line. Outside a delimited list, a newline before an infix
operator does not continue the previous expression. An `else` may follow
its closing brace on a subsequent line.

## Declarations and control flow

The following abridged notation describes canonical declarations and control
flow, omitting optional whitespace, comment productions and specialized
forms described in later sections. `NL+` means one or more newlines.

```text
file       := (import | record | declaration | stmt) separated by NL+
import     := ["public"] "use" name ("." name)* ["as" name]
type_params:= "<" name ("," name)* ">"
record     := ["public"] "struct" name [type_params] "{"
              (["public"] name ":" type | method) separated by NL+ "}"
declaration:= ["public"] ["export" "\"C\""] "fn" name [type_params] "(" parameters? ")" [":" type] block
            | ["public"] "extern" "\"C\"" "fn" name "(" parameters? ")" [":" type]
parameters := parameter ("," parameter)* ","?
parameter  := ["mut"] name ":" ["mut"] type ["=" expr]
type       := name ("." name)* [type_params] ["[" integer? "]" | "?"]
            | scalar "[" signed-integer (".." | "..=") signed-integer "]"
block      := "{" (stmt separated by NL+)? "}"
stmt       := ("let" ["mut"] | "mut") name [":" type] "=" expr ["else" (block | expr)]
            | "const" name [":" type] "=" expr
            | name ("=" | compound-assignment) expr
            | "return" [expr]
            | "if" expr block (("else" "if" | "elif") expr block)* ["else" block]
            | "while" expr block
            | "for" name "in" expr (".." | "..=") expr block
            | "for" name "in" name block
            | "break" | "continue" | expr
expr       := literal | name | call | "(" expr ")" | expr "." name
            | prefix expr | expr infix expr | expr "else" expr | name "[" expr "]"
            | "if" expr "{" expr "}" (("else" "if" | "elif") expr "{" expr "}")* "else" "{" expr "}"
call       := name ("." name)* [type_params] "("
              (argument ("," argument)* ","?)? ")"
argument   := [name ":"] expr
```

Bindings are lexical and initialized at declaration. A mutable binding (`mut name` or compatibility `let mut name`)
permits assignment. Mutable record fields and nested field paths support
assignment and compound assignment; immutable roots cannot be modified. It is an error to redeclare a name in the same scope;
an inner scope may shadow it. Both `elif` and `else if` introduce an additional conditional branch in statements and value expressions. Parameters are immutable. A `const` is an immutable compile-time binding. Constants in the same
lexical scope may refer to one another regardless of declaration order;
cycles, runtime dependencies, overflow and unsupported constant operations
are errors. Module constants are visible in that module, including function
default expressions. They do not allocate runtime locals. A module-level
`public const` is accessible through directly imported module qualifiers and
public namespace reexports; private constants cannot be accessed from other
modules. Imported constants are evaluated before their dependents. Integer/bool
expressions and scalar
literals are supported; floating arithmetic is not yet evaluated here.
Functions are resolved independently of declaration order. A block for a
non-void result must return a value on
every reachable exit. A `void` function may fall through, use bare
`return`, or return a `void` expression evaluated for its effects.

Declared functions accept named arguments. A positional prefix may be
followed by named arguments in any order. Each parameter can be supplied
once. Explicit arguments run once in source order. An omitted parameter
must have a default. An ordinary non-generic parameter may omit its type
when its default is a literal: `fn greet(name = "World") { return name }`.
Integer literals (including a leading minus) infer i32, decimal literals
infer f64, and text, bool and character literals infer their corresponding
types. The inferred signature is fixed regardless of call sites; native
ABI, generic and variadic parameters require explicit types. Other defaults,
including `none`, require an explicit type.
Defaults can use literals, constants, earlier parameters,
operators and conditional expressions. The compiler checks types and range
contracts at the declaration, even for unused defaults. A generated entry
evaluates only the missing values in declaration order, then forwards the
completed argument list. For example, in `fn select(x: i32, y: i32 = x)`,
`select(read())` calls `read` once.

`extern "C" fn` declares a function in the target C ABI and
`export "C" fn` defines one. The C symbol uses the function's unqualified
name with platform ABI decoration (a leading underscore for Win32 cdecl).
On AMD64, parameters and results may be integers, `f32` or
`f64`, C function pointers, or structures made from those types. AArch64 supports the same representable scalar and record types, including
homogeneous floating-point aggregates and indirect large results. i686
supports C integers up to 32 bits, `f32`, function pointers and records
composed of these types. Linux i686 uses the SysV structure-result convention;
Win32 uses cdecl with small register-returned records where applicable.
Unrepresentable variadic values are rejected. Hosted verification of these
new ABI paths is pending. The
result can also be `void`. Structure declarations must match the field
order and types of the naturally aligned C declaration. Exported parameters and external
results cannot carry range contracts. Exported functions start with an
empty Tick process argument vector. Native declarations must match the
linked function's signature and behavior. The compiler cannot verify C
code. A C variadic import uses `extern "C" fn name(fixed: T, ...): R` with at
least one fixed parameter. Additional positional arguments use the C
default promotions for `f32`, `bool`, and integers narrower than 32 bits.
A C function pointer has type `extern fn(T): R`. An exported function
name can be used as a value of that type. Pointer calls take positional
arguments and require matching C ABI types. A null pointer traps
before the indirect call.

On AMD64, C imports, exports and C function pointers also accept fixed
byte-region parameters, `ref u8[N]` or `ref mut u8[N]`. The ABI is one
pointer to N contiguous bytes (not a descriptor or a pointer/length pair).
The same fixed length and access mode must match at the Tick call site.
A shared parameter is a C `const uint8_t *`; an exclusive parameter is a
C `uint8_t *`. Tick checks lengths, mutable bindings and overlapping
loans; C exports additionally trap on null pointers, wrapping exclusive
end addresses and overlapping ranges when either range is mutable.
C callers must supply valid initialized accessible storage for the entire
call, and imported C functions must honor bounds, constness and lifetime
(no storing or freeing pointers). C code is a trust boundary, not verified
Tick code. No raw integer-to-pointer conversion, returned borrowed pointer,
dynamic array descriptor or escaping reference is introduced. AArch64
and i686 C byte-region parameters are rejected for now.

`break` and `continue` apply to the innermost loop. The integer range loop
evaluates the lower then upper bound once, with a common integer type.
It binds an immutable index and advances toward the upper bound, excluding
it for `..` or including it for `..=`. A reversed range is empty.

Executable statements outside functions form an implicit, parameterless
`void` entry. An explicit `main` cannot coexist with top-level executable
statements. It takes no parameters and returns `void` (status 0) or `i32`
(passed to the host). The SDK forwards program arguments. Use `arg_count()` and
`arg_at(index)` for the argument count and optional UTF-8 text.

### Local modules

`use project.player` loads the non-symlink sibling file `player.tk`.
Dotted project paths resolve to nested project files. Direct imports are in
scope, and only functions marked `public` may be called through an import
(`player.score()`). Functions within the same file can call one another
without qualification. Dependencies cannot contain executable top-level
statements or their own `main`.
`use project.player as p` binds that file to qualifier `p`; use
`p.score()` or a public type such as `p.Player`.
Multiple qualifiers can refer to the same module. Duplicate qualifiers
and circular imports are diagnosed.
`use std.name` loads an SDK source module from `TICK_STDLIB`.
`use name` loads the public interface from the project's installed
`.tkl` and selects the native object matching the compilation target.
All forms support import aliases. See the [SDK guide](SDK.md).


Calling an import by its qualifier invokes its public `call` function.
For example, `use project.player as p` makes `p(42)` call
`player`'s `call(42)`. Existing local callable bindings, local
declarations and built-in calls retain precedence over an import with
the same name.

The Tick-written compiler recognizes one SDK stream initializer.
In `let mut stream = file.open(path) else error cause { return 1 }`,
the binding receives the zero-initialized `usize[1]` slot passed as the
second argument to the SDK's public `open`. It is visible only on success.
The slot follows the ordinary storage budget and exclusive loan rules.
It cannot be copied or returned. The caller closes it explicitly.
This form follows the resolved SDK module, including aliases. A local
function named `open` keeps its declared signature.

A module can re-export an import using `public use project.child` or
`public use std.child`. Given a direct import of `parent`,
`parent.child.score()` follows the public `child` qualifier and calls
its public `score` function. Every intermediate qualifier must be
re-exported by its parent. An `as` clause sets the exported qualifier.
A direct import takes precedence over a receiver of the same name.
A single dot can also select a [method](#methods). Dots in value expressions
access record fields.

### Structures

```tick
struct Token {
    kind: u8
    end: usize
}

fn stop(token: Token): usize {
    return token.end
}

print(stop(Token(3, 7)))
```

Structure names and constructors are local to their file unless marked
`public struct`. A directly importing module names a public structure
`module.Name`. A public function may also accept or return private
structure values; callers can use an inferred value and read its fields.
The constructor takes one argument per
field in declaration order, evaluating left to right. Field access binds
more tightly than infix operators. Structures are copied by value. Fields
are read-only; a mutable binding may be assigned a whole replacement
value. Structures may contain scalars other than `void`, supported scalar
options, and other structures. Range-constrained fields, empty structures,
and recursive by-value layouts are rejected. The limit is 128 machine-word
slots per structure, counting nested fields and multiword scalars.

### Field visibility

Fields in canonical structures are private to their defining module by
default. Prefix a field with `public` to make it accessible from other
modules. Outside construction cannot initialize private fields; export a
factory instead. Public fields on mutable record bindings are assignable.
Nested assignments and interpolation enforce the same visibility.

### Array methods

`array.len()`, `array.get(index)`, `array.push(value)` and
`array.pop()` use the existing checked sequence operations.
Growable arrays also support
`array.insert(index, value): bool`, `array.remove(index): T?` and
`array.capacity(): usize`. Insertion allows indices through length
(inclusive) and returns false for invalid indices or allocation failure;
removal returns none for an invalid index. Both require writable array
storage and preserve ownership of managed elements. Fixed array capacity
is its length. These are native operations, not an SDK implementation.
AMD64 supports scalar and managed elements; ARM64 and i686 emit both
for their representable element types. New ARM64/i686 paths still require
execution verification.

### Methods

A local record binding can call a function in the record's defining module
by placing the receiver before a dot. The first parameter must have the
receiver type. Its name is conventional. Remaining arguments follow
the usual positional, named and default rules.

```tick
struct Page { title: text }

fn has_title(self: Page, minimum: usize = 1): bool {
    return text_len(self.title) >= minimum
}

let page = Page("Tick")
print(page.has_title(minimum: 4))
```

The call above is equivalent to `has_title(page, minimum: 4)`. Methods
on imported records must be public. C ABI functions, arbitrary expressions
as receivers, chained calls and overload resolution are outside this rule.
Ordinary function calls and dotted module qualification continue to work.

A successful short SDK `file.open` also supports receiver calls. The
compiler uses the original file module even with an import alias. Pass
`mode:` as the second argument to specify a writable mode. The receiver
borrows the stream slot exclusively. `document.write(text)` calls
`file.write_text(document, text)`. See [the example](../examples/methods.tk).

Likewise, `let mut area = mapping.open(size) else error cause { ... }`
with `use std.mem.mapping` owns a scoped virtual-memory mapping. Receiver
calls such as `area.write32(4,42)` and `area.atomic_load32(4)` use the
mapping module; an immutable binding cannot call writable methods. Both
short forms register cleanup on lexical exit and hide their slots from
non-SDK helpers. The SDK's explicit `sync.spawn_stream` move remains
available for file streams. See [resource ownership](MEMORY.md).

### Generics

The native driver accepts multiple explicit type parameters on ordinary
functions and structures, subject to the generic-instance resource budget. Scalar and local record type arguments are supported, including nested
local record specializations such as `Box<Box<i32>>`. Attach
`<` to the name in declarations and calls. The type arguments in an
expression must be followed by the call parentheses. Balanced generic arguments followed by a call determine the syntax; ordinary
comparisons do not require particular whitespace. The existing `Result<T, E>` syntax and
its nested closing angles remain supported.

```tick
struct Box<T> { value: T }

fn wrap<T>(value: T): Box<T> {
    return Box<T>(value)
}

let boxed: Box<i32> = wrap<i32>(42)
print(boxed.value)
```

Type parameters may appear in annotations, parameters, results, fields,
array element types, optional payloads and other specializations.
Use a scalar or a local concrete record as an argument. Through a direct
import use scalars, including `text`. Use `alias.Name<u8>` for imported
record types. Type arguments can be inferred for functions and constructors from supported
literals, visible scalar-typed parameters and local bindings, scalar
expressions and indexed values, typed and inferred array bindings, slices, loop
variables, optional payloads and fallback expressions, and typed variadic packs. More than two type parameters are supported in declarations,
calls and nested record annotations. Explicit arguments remain necessary
when inference cannot determine a consistent concrete type, for example some
foreign nested record types or match payload bindings.
See [two parameters and a collection](../examples/generics.tk).

The compiler parses all declarations and checks each requested instance
in its defining module. An invalid operator or an unproved arithmetic
operation in an instantiated function is an error. The ordinary by-value
layout limit, recursive-layout rejection and array loan rules apply.
There are no erased values, runtime dictionaries or type constraints.
Use concrete signatures at C boundaries. The implementation limits each
program by its configurable specialization budget (default 65,536 instances)
and checked growable arenas, rather than the RC.1 fixed generic tables.

### Enums and exhaustive matching

```tick
enum Status {
    Ready
    case Loading(percent: i32)
    case Failed(reason: text)
}

fn show(status: Status) {
    match status {
        case Status.Ready { print("Ready") }
        case Status.Loading(percent) { print(percent) }
        case Status.Failed(reason) { print(reason) }
    }
}
```

Enums are nominal types; a public enum may be accessed through its imported
module. Construct payloads with positional or named arguments; bind each
payload positionally inside its case. Each variant must occur exactly once
in a match. The subject is evaluated once and payload bindings are scoped to
their arm. The current native representation is a tag plus disjoint typed
payload storage with inactive fields initialized to zero. This is not a
compact union and is not an exposed C ABI type.

## Deferred calls

`defer close(resource)` registers a void-returning call for lexical scope
exit. Arguments are evaluated when the call executes, using the lexical
bindings at registration. Calls execute in last-registered-first order before
the scope's destruction operations, including on return, break, continue
and typed error propagation. A return expression is evaluated before
deferred calls. Blocks and non-void calls are not accepted as defers.
A successfully bound short-form SDK file stream also registers a
compiler-generated idempotent close at scope exit. Explicit slot-based
resources may use their SDK cleanup functions with `defer`.

## Expressions and types

Implemented scalar types: `bool`, `void`, `text`, `f32`, `f64`, `i8`, `i16`,
`i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `isize`, and `usize`. `void` is a
function result, not a value that can be bound or passed. `isize` and
`usize` are aliases for the signed and unsigned pointer-width integers:
`i64`/`u64` on 64-bit targets and `i32`/`u32` on i686 and wasm32. The i686 code generators
reject explicit `i64`, `u64`, `f64`, and their optional forms; use a 64-bit
target or change the program to use narrower types explicitly.

Integer literals can be decimal, `0x` hexadecimal, or `0b` binary. Separators
are underscores between digits, not part of the value. Decimal floats use
a decimal point and/or exponent. Integer and floating literals default to
`i32` and `f64`, respectively. Integer literals may take an expected
integer representation; float literals may take `f32`. A typed peer can
provide context for literal operands. Values of different integer types
or signedness do not implicitly convert; integer casts use a type name as
a function, e.g. `u16(x)`, and require a proof that the value fits.
Floating literals round to their representation; non-finite literals
are diagnosed. Floating arithmetic and comparisons follow IEEE scalar
semantics. On Linux and Windows x86-64, `f32(x)` and `f64(x)` explicitly
convert integer and floating-point values. A checked integer conversion
such as `checked_cast<u16>(x)` returns an optional value. The legacy
`checked_u16(x)` spelling remains a supported checked-operation alias.
The destination is a built-in integer or `char` type (or a generic parameter
specialized to one). The ARM64 and i686 backend implementations accept integer
and character operands; the new paths still require target execution tests.
For floating-point operands on AMD64, an integer destination accepts
finite inputs from the destination minimum up to the exclusive power-of-two
upper bound and truncates toward zero.

Integer constraints such as `u8[0..100]` include both endpoints. They are
contracts on bindings, parameters and return values, not separate machine
representations. A constrained destination does not allow arithmetic to
overflow its underlying representation.

`bool` literals are `true` and `false`. No implicit truthiness is provided.
`text` is immutable UTF-8. Double-quoted literals support `\\`, `\"`,
`\n`, `\r`, `\t`, and `\0`; raw line breaks inside them are invalid.
The escapes `@line@`, `@tab@`, and `@@` emit LF, horizontal tab, and
a literal `@`, respectively. Other uses of `@` remain literal.
Double braces `{{` and `}}` produce literal braces. A literal passed directly
to `print` can contain `{name}` for a scalar local or parameter; this writes
the pieces in order without building a new text value. Interpolation in
other contexts or with arbitrary expressions is not implemented.
`text_len(value: text): usize` returns the number of UTF-8 bytes, not
Unicode scalar values. `text_byte(value: text, index: usize): u8?` returns
the byte at the zero-based index, including any embedded NUL or UTF-8
continuation byte. It returns `none` if the index is at or beyond the
length, without reading memory. These names are resolved as intrinsic
calls only when no local function of the same name exists. They do not
create references, change text or expose raw pointers.
`text_from_utf8(bytes): text?` accepts a fixed or growable byte array and
copies its entire logical contents (including embedded NULs) into an
independent text value. Invalid UTF-8 or allocation failure yields `none`.
The result can outlive the byte array. Constructed text is reclaimed when
its last owning value is dropped.
A byte buffer is a fixed-size, zero-initialized frame region created by
`zero_bytes(N)` for positive `N` within the frame budget. It cannot be reassigned, copied,
printed or returned. `buffer_len(value)` returns `N`. `buffer_byte` and
`buffer_set` bounds-check the index and return an optional or `bool`
respectively; `write_bytes` writes the whole buffer to standard output and
`read_bytes` fills it from standard input, returning `usize?` with `none`
on failure and zero at EOF. Read-only and exclusive buffer parameters are
written `u8[N]` and `mut u8[N]`; the length must match exactly at the call
site and the same buffer cannot be passed to two exclusive parameters.
`file_open(path, create)` accepts a `u8[N]` of at most 4096 bytes whose last byte is NUL, opens
the path read-only or creates/truncates it for writing, and returns
`usize?`. `file_read(fd, buffer)` and `file_write(fd, buffer)` require a
valid descriptor and return the transferred count as `usize?`. The four-
argument forms `file_read(fd, buffer, offset, count)` and
`file_write(fd, buffer, offset, count)` operate on a checked byte span
within the buffer, not a position in the file. Offsets and counts are
`usize`. Out-of-bounds spans return `none` without calling the file
runtime. The offset may equal the buffer length for a zero-byte transfer.
The two-argument forms use the whole buffer. Transfers can be short;
zero from a nonempty read denotes EOF. `file_close(fd)` returns `bool`.
Descriptors are plain integers at this
boundary; there is no intrinsic ownership type. The SDK provides separate
file, process and scope-cleanup interfaces.
`print(value)` writes one scalar value followed by a newline, printing
decimal integers, `true`/`false`, UTF-8 bytes, or a formatted float.
It returns `void`. A print attempt is not a recoverable I/O operation.

### Fixed arrays

`T[N]` is a non-escaping frame array of scalars or structures. Initialize it
with `let a: T[N] = array_fill(value, N)`, or omit the annotation to infer it
from the value and length. `N` is a positive integer literal and the frame
budget for arrays and byte buffers defaults to 64 KiB per function.
Set `limits.frame-bytes` in `project.tkc` to override it. Each individual
array or buffer must also fit the backend's 524,280-byte region limit.
The initializer is evaluated once and copied to every element. Arrays cannot
be reassigned, copied, used as structure fields, or returned. `u8[N]` also
supports the existing byte-buffer operations and `zero_bytes`.

For an array binding `a`, `a[i]` reads a value at a zero-based `usize`
index. An invalid index traps (UD2 on x86, BRK on AArch64). Use `a.get(i)`
to recover from an invalid index with `none`. Both use the existing
bounds analysis. `a.len()` returns a `usize`. A writable dynamic array
also accepts `a.push(value)` returning a success flag and `a.pop()` returning
an optional element on supported targets.

Writable arrays accept `a[i] = value` and compound assignments such as
`a[i] ^= mask`. The index is evaluated once. Compound assignments read the
old element before evaluating the right operand and retain the same checked
arithmetic rules as scalar assignments. An out-of-bounds write traps instead
of silently discarding a failed store. Shared loans and immutable bindings
cannot be written. The legacy recoverable `array_set` remains during migration.

A mutable fixed integer array can omit its initializer: `mut buffer: u8[4096]`
or `mut numbers: i32[16]`. Every element starts at zero, including through
transparent type aliases. This form does not expose uninitialized storage;
scalars, dynamic arrays and non-integer element types still require an
explicit initializer.

`for item in a { ... }` visits elements in index order. The loop captures
the length once, borrows the array for reading, and initializes an immutable
element binding on each iteration. Mutations and exclusive calls on the
source are rejected until the loop ends. The source must be a binding.

`array_get(a, index): T?` returns `none` for an out-of-bounds `usize`
index. `array_set(a, index, value): bool` returns `false` without storing
if the index is out of bounds. Mutating an array requires `let mut` on its
binding, or an exclusive parameter `dst: mut T[N]`. The existing prefix
`mut dst: T[N]` parameter spelling is also accepted. Element type and
length must match a borrowed parameter exactly. An exclusive argument
cannot overlap another array borrow in the same call.

### Growable arrays

`T[]` is a frame-owned growable array. `let mut a: T[] = array_new()`
creates an empty array; the type annotation is required. `array_len(a)`
returns the current element count as `usize` (the fixed length for `T[N]`).
`array_push(a, value): bool` appends on success and leaves the array unchanged
if capacity arithmetic or allocation fails. `array_get` and `array_set`
check the current length. On the primary targets, `array_capacity(a)` returns
the allocated element count, and `array_pop(a)` takes the last element or
returns `none` when empty. A growable `u8[]` is not a fixed byte buffer and
cannot be passed to the fixed-buffer file primitives.

The owner is the declaring binding. Growable arrays cannot be copied,
returned, or used as structure fields. A function parameter `T[]` borrows
the value for that call; `mut T[]` borrows it exclusively. The allocation
is released in reverse declaration order when its scope exits normally
or via `return`, `break`, or `continue`.

### Operators


Operator precedence, highest first (operators at the same level associate
left unless noted):

| Level | Operators |
|---|---|
| Power | `**` (right-associative, constant integer operands only) |
| Prefix | `-`, `!`, `~` |
| Product | `*`, `/`, `%` |
| Sum | `+`, `-` |
| Shift | `<<`, `>>` |
| Order | `<`, `<=`, `>`, `>=` |
| Equality | `==`, `!=` |
| Bitwise AND | `&` |
| Bitwise XOR | `^` |
| Bitwise OR | `\|` |
| Logical AND | `and` |
| Logical OR | `or` |

`else if` is the preferred conditional-chain spelling for statements and expressions.
`elif` remains accepted for compatibility. Tick rejects legacy
`pub`, parenthesized imports, `::` qualification, `&&`/`||`/`!`,
`loop { ... }`, short expression-bodied functions, and implicit C ABI
function declarations. `mut` is preferred; `let mut` remains accepted. The command `tick migrate FILE.tk` normalizes these two compatible spellings and historical `pub`, `loop`, `&&`, `||`, `!`, and `::` tokens, without rewriting comments or string literals. It is not a semantic or API migration. A local
`let _ = expression` evaluates the expression but introduces no usable
name. Multiple discards in one scope are valid; owned values still
receive normal cleanup.
Target tests such as `if target.os == linux` and `if target.arch == x86_64`
select their branch during compilation. The experimental kernel object mode
recognizes `target.os == baremetal` and does not select Linux or Windows branches.

The freestanding `wasm32-unknown-unknown` target selects
`target.arch == wasm32` and `target.os == wasm`, not a hosted OS.
It emits executable WebAssembly modules with scalar functions and control
flow, supports i64/u64/f64 despite 32-bit addresses, and exposes explicit C
exports with full-width scalar host arguments. Explicit nonvariadic C
extern declarations with only i32/u32/i64/u64/f32/f64 parameters and
results (or void return) map to WebAssembly imports from the host
namespace `env`; parameter and result ABI types remain checked. The
host supplies implementations. Memory-backed values, WASI and native
system operations are not supported.

See [the kernel guide](KERNEL.md). Target tests support equality,
inequality, and boolean combinations of target tests. Only the selected
branch is type checked and emitted. CPU profile tests use the requested
build profile as a string literal, e.g. `target.cpu == "x86-64-v3"`.
Supported names are the same as `--cpu`; when not specified, the default
profile is `"generic"`. A `"native"` test identifies the selected native
profile, not a particular detected hardware model. Unknown names and
ordering comparisons are errors. CPU profile selection is part of the
incremental object cache key.

`and`, `or`, and conditional expressions are lazy. Other operands are
evaluated left to right. Explicit call arguments are evaluated once in
source order, including named arguments; omitted defaults then run in
parameter order. The two operands of a binary operation use one
representation. Comparisons yield `bool`; bools admit equality and logic
but not ordering. Text supports equality and inequality (`==`, `!=`)
by exact UTF-8 bytes, including empty text, without Unicode normalization.
Text ordering and arithmetic are not supported.
Integer division truncates toward zero, and remainder has the dividend's
sign when nonzero. Signed right shift fills with the sign bit; unsigned
right shift fills with zero. Left shift multiplies by a power of two and
must fit. Shift counts are nonnegative and strictly below the width.
Assignments are statements, not expressions. Compound forms are `+=`, `-=`,
`*=`, `/=`, `%=`, `**=`, `&=`, `|=`, `^=`, `<<=`, and `>>=`; their ordinary
operator restrictions still apply, so `**=` cannot use a mutable base.

### Inferred function results (2.0 development)

An unannotated root `main()` with a non-void return uses an `i32` exit status;
falling through that inferred entry returns zero. A root main with no
valued return, or only a known void expression, retains its void behavior. Explicit result annotations
retain their original checking rules.

Ordinary unannotated functions infer a result from literals, typed
parameters, lexical local bindings, constants, arithmetic and conditional
expressions, scalar conversions, optional constructors, record constructors
and fields, ordinary calls including forward and imported calls, explicitly typed declared methods on concrete record receivers, and the payload of an ordinary optional binding with an else fallback, and elements read from local fixed arrays or annotated array parameters. An explicit Result-returning direct call handled with `else error cause` can also supply an inferred success-payload type. The fallback and the success path are still checked by normal lowering. An unannotated function using `try` must still declare its propagated error contract.
Numeric literals may take a concrete numeric operand's type; an explicitly
typed value is never implicitly converted. Unresolved/cyclic signatures,
incompatible returns, and unsupported expressions report `E_INFER` and
require an explicit result type; public interfaces and foreign ABI
declarations should remain explicitly typed. Inference does not authorize
unchecked numeric conversions or bypass range, ownership, and return-path
checks.

The existing optional type `T?` and typed `Result<T, E>` below are the
canonical representations; they do not require additional wrappers.

### Optional values

`T?` is implemented for unconstrained scalar and structure values. Its internal
representation has a presence tag and payload; it is not a nullable reference.
Use `none` where an expected optional type is known, or construct a present
value with `some(value)`. Use `value == none` or `none != value` to test
absence or presence without extracting the payload. `checked_add`, `checked_sub`, `checked_mul`,
`checked_div`, and `checked_rem` take two operands of one integer type and
return an option of that type. They return `none` for overflow or underflow.
Division and remainder also return `none` for a zero divisor or a signed
minimum operand paired with `-1`.

```tick
fn report(divisor: u8) {
    let value: u8 = checked_div(100, divisor) else {
        print("division was not possible")
        return
    }
    print(value)
}
```

`let ... else` unwraps the initializer on success. A block fallback must transfer
control out of the binding site with `return`, `break`, or `continue`.
An expression fallback (for example `let name = maybe_name() else "Guest"`)
initializes the binding with the fallback only when the initializer is absent.
The initializer is evaluated once, and neither fallback can see the new binding.
Outside a binding, `value else fallback` has lower precedence than logical
operators and associates to the right. The left operand runs once. The
fallback must have the payload type and runs only on absence. For example,
`return a.get(i) else b.get(i) else 0` tries the second array only if the
first lookup failed. Standalone optional expression statements are rejected.

### Typed errors

A function returning `Result<T, E>` returns `T` for success and uses
`return error(value)` with an `E` value for failure. It can also return
an existing value of the same Result type.

```tick
fn positive(value: i32): Result<i32, text> {
    if value > 0 { return value }
    return error("expected a positive value")
}

fn main(): i32 {
    let number = positive(42) else error cause {
        print(cause)
        return 1
    }
    print(number)
    return 0
}
```

The error binding is visible in the fallback, which must return, break,
or continue. The success binding is visible after the fallback.
`Result<void, E>` accepts a bare `return` for success. Use `let _` to
handle its error without introducing a success binding. A binding of the
form `let value = try operation()` unwraps the success value or returns
the error from the surrounding Result-returning function. The error
types must match. Use `let _ = try operation()` for a void success.
General `try` expressions outside bindings are not yet supported.

## Implementation boundary

The Tick-written compiler is the reference for this grammar. Debug and
release use the same source-level semantics. CPU selection does not
change the grammar, integer proofs, or floating-point comparisons. A NaN
compares unordered (`!=` is true; `==`, `<`, `<=`, `>`, and `>=` are false).

There are no interfaces, complex numbers, `i128`/`u128`, `f16`/`f128`,
general reference creation, language-level raw pointer types, or user-written
`unsafe`. The optional trusted `std.mem.raw` SDK permits explicit mapped
address access and Linux x86-64 syscalls; it does not provide a proof of
address validity or ownership.
Anonymous functions and capturing closures remain explicitly unsupported
(`E_UNSUPPORTED`). Named typed function values are separate from anonymous
closures. Direct Tick callable fields may refer to their containing
record in their parameter/result signatures: their physical layout is one
word, while the full signature is resolved and checked separately. True
by-value record cycles remain invalid. The experimental native `async fn` syntax constructs a lazy
`std.task.Awaitable` descriptor. Top-level `await` statements suspend on
values of this type (timers, scheduled-task joins or child coroutines) and resume in a generated, normally
type-checked poll function. `let value = await task.join(id)` receives the
joined task's i32 outcome; `await worker()` starts a lazy child coroutine
and restores its result. Timers produce zero. Unsuccessful dependencies
propagate failure or cancellation, and canceling a parent also cancels
its directly awaited children (not independently scheduled joins). The frame currently supports up to sixteen `u32`, `u64`,
`i32` or `bool` parameters/locals and up to 256 suspension points. Simple
local initializer types may be inferred. Async parameters support i32 and bool
literal-default inference, and typed defaults for supported frame scalars.
A return may use a conditional expression or exit early from nested control
flow; an explicitly i32 function still requires a final top-level return.
The outcome is `i32` (or zero for
`void`). A parameterless async `main` runs through a native executor and returns its
process status. Nested suspension and resource-bearing frames are rejected rather than emulated with
blocking. See [Tick 2.0](TICK_2_0.md) for the executor
and current restrictions.
Generic inference handles scalar expressions, nested calls, local record
fields, nested generic record parameters, and direct-import aggregate
results with module-qualified identities. Explicit specialization retains
the identity of a caller's record even when the imported module has a
record of the same name. Complex signatures can still require explicit
type arguments. Structures can declare methods with `self`, `ref self` and
`ref mut self`. Calls use `value.method(args)`. Value receivers copy values;
borrowed receivers are scoped to the call, and mutable receiver calls require
a mutable binding. Borrowed receiver methods can be emitted on all native
targets; hosted runtime verification of ARM64/i686 is pending. Generic structures specialize their receiver methods along with their fields;
separate method-level generic parameters remain unsupported.

On AMD64, `@packed` (or `@layout(packed)`) and `@align(1|2|4|8)`
control the C ABI projection of C-compatible records, not internal Tick word
storage. Unsupported alignments and incompatible fields are errors.
`@inline` and `@cold` guide verified LTO; `@no_mangle` preserves a plain
symbol name and the Tick calling convention (not C ABI), and
`@deprecated` warns on direct calls and function references. Unknown or conflicting attributes
are rejected. `native_size<T>()` and `native_align<T>()` are
compile-time queries returning `usize` for C ABI sizes and alignments of
concrete local C-compatible types, including specialized generic records.
They may be used in constants. They do not return Tick storage size, and
reject types with no C ABI layout.

`native_offset<T>(field)` is a compile-time byte offset of a named
field in a concrete C-compatible record. It returns `usize` and follows
the same packed, aligned and nested record layout used for C interoperability.
The field operand is an identifier or a dot-separated path (such as
`header.length`), not a variable or runtime expression.
The query accepts local records, including specialized generic records and
aliases, and checks the visibility of every path component. All three
native layout queries can be used in constants and parameter defaults:

```tick
@packed
struct Header {
    kind: u8
    length: u32
}
const LENGTH_OFFSET = native_offset<Header>(length)
struct Packet {
    tag: u8
    header: Header
}
const PACKET_LENGTH_OFFSET = native_offset<Packet>(header.length)
fn length_offset(value: usize = native_offset<Packet>(header.length)): usize {
    return value
}
```

Here `LENGTH_OFFSET` is 1 and `PACKET_LENGTH_OFFSET` is 2. This query says nothing about Tick's internal
word storage or whether any particular address is valid.

`char` is a distinct Unicode scalar type, not an integer or grapheme cluster.
Single-quoted literals such as `'Ї'` and `'\u{1f680}'` support scalar
escapes and reject surrogates and multiple scalars. Characters support
comparison and use in arrays, records and optional values. The native backends
implement UTF-8 char printing and direct print interpolation, and
`text_char(value, scalar_index)` returns `char?` using a zero-based scalar
index rather than a byte offset; missing indices return none.
The new ARM64 and i686 character paths have compiled into the compiler but
have not been executed in the integration suite yet.

A `let view = items[begin..end]` binding creates a read-only slice
with no allocation. `..=` includes the final index. The equivalent
exclusive-end method is `items.slice(begin, end)`. Invalid bounds trap.
`let view: ref mut T[...] = items[begin..end]` creates an exclusive view
when the source is writable. While shared views are live the source cannot
be modified; while an exclusive view is live the source cannot be accessed.
Views end at lexical scope exit, cannot be resized, stored in structures or
returned. Functions may accept `T[...]` or `ref mut T[...]`. Shared and
exclusive subviews are supported. A shared child prevents mutation of its
parent, and an exclusive child prevents all access to its parent. The parent
becomes usable again on child scope exit. The native backends support slice
object emission; cross-target execution must still be verified. Sequence loops
can use a local array literal or a shared slice expression; the temporary
sequence is evaluated once and released on loop exit.
Typed variadic declarations use `fn sum(values: i32...): i32`.
The trailing parameter is a read-only array view backed by a temporary
caller-frame descriptor and storage, not an allocated growable array.
Callers may supply every fixed parameter followed by zero or more positional
values of the element type, or use named/default fixed arguments with an empty
variadic pack. Values are evaluated once in source order,
and managed elements are released by the caller after the return.
AMD64 implements scalar and managed variadic packs. ARM64 and i686 emit
managed packs as well, with caller-side release and return preservation.
General interpolation produces owned UTF-8 text on Linux/Windows x86-64;
ARM64 and i686 emit owned interpolation too, with runtime verification pending.
Direct print interpolation remains available across the existing native targets.
On all native targets, safe Tick function values have syntax
`fn(i32): i32`. Ordinary functions with concrete, unconstrained value and scoped borrowed
sequence parameters can be bound, passed, returned and called through a
variable.
The compiler verifies the signature and forwards the native Tick ABI,
including process argument context. Range-constrained signatures, borrowed structure receivers, and typed
variadic callables are not yet exposed as safe function values. Borrowed
sequence arguments have the same alias checks as direct calls. Integer addresses
cannot construct them. C function pointers have a separate `extern fn`
type and cannot be implicitly converted to or from a Tick callable.
Scalar C function pointers and Tick callables emit on ARM64 and i686,
with object-level regressions but not hosted execution results yet.
The bootstrap does not parse these constructs as successful stand-ins.
See [SAFETY](SAFETY.md) for proof limits and
[development status](../DEVELOPMENT_STATUS.md) for the remaining work.
See [future language directions](FUTURE_LANGUAGE.md) for requirements that
are not part of this implemented grammar.

## Typed units

```tick
@unit struct Seconds { public value: f64 }
@unit struct Meters { public value: f64 }

let elapsed = Seconds(1.25) + Seconds(2.75)
let doubled = elapsed * 2.0
let ratio = doubled / elapsed
print(doubled.value)
```

An attributed unit structure has exactly one public numeric field named
`value`. A unit is nominal, not an alias. Its constructor and `value`
projection are explicit conversions. The compiler permits addition,
subtraction and comparison only between identical unit types; scalar
multiplication and division preserve the unit, and a same-unit division
produces the underlying scalar. Mixed dimensions and implicit conversions
are rejected. Scalar operands must have the unit's exact underlying type.
Compound addition, subtraction, multiplication by a scalar, and division
by a scalar are supported. Integers retain all ordinary overflow proof
obligations; a dynamic sum that cannot be proven safe requires explicit
`checked_add(a.value, b.value)` and construction of a new unit. A unit
cannot be passed directly to C or carry native layout attributes. There is
no automatic dimensional algebra or conversion-factor system, and
compile-time constants of record type are not supported.

## Tick 1.1 compile-time layout checks

`native_bits<T>()` is the target C ABI size in bits including padding.
It accepts the same types as `native_size<T>()`.
`let _ = static_assert(native_bits<u32>() == 32)` requires a foldable
boolean. Success yields true. A false value fails compilation with
E_STATIC_ASSERT and an unresolved runtime condition with E_STATIC_CONST.

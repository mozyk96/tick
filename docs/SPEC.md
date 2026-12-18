# Tick language — implemented grammar (1.0.0-rc.1)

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

The following notation omits optional whitespace and comment productions.
`NL+` means one or more newlines.

```text
file       := (import | record | declaration | stmt) separated by NL+
import     := ["pub"] "use" ("module" "(" name ")" |
              "lib" "(" (name | "std" "(" name ")") ")") ["as" name]
type_params:= "<" name ["," name] ">"
record     := ["pub"] "struct" name [type_params] "{" (name ":" type) separated by NL+ "}"
declaration:= ["pub"] ["export"] "fn" name [type_params] "(" parameters? ")" [":" type]
              (block | "=" expr)
            | ["pub"] "extern" "fn" name "(" parameters? ")" [":" type]
parameters := parameter ("," parameter)* ","?
parameter  := ["mut"] name ":" ["mut"] type ["=" expr]
type       := [name "::"] name [type_params] ["[" integer? "]" | "?"]
            | scalar "[" signed-integer ".." signed-integer "]"
block      := "{" (stmt separated by NL+)? "}"
stmt       := "let" ["mut"] name [":" type] "=" expr ["else" block]
            | "const" name [":" type] "=" expr
            | name ("=" | compound-assignment) expr
            | "return" [expr]
            | "if" expr block ["else" (block | if-stmt)]
            | "while" expr block | "loop" block
            | "for" name "in" expr (".." | "..=") expr block
            | "break" | "continue" | expr
expr       := literal | name | call | "(" expr ")" | expr "." name
            | prefix expr | expr infix expr
            | "if" expr "{" expr "}" "else" ("{" expr "}" | if-expr)
call       := ([name "::"] name | name ("." name)+) [type_params] "("
              (argument ("," argument)* ","?)? ")"
argument   := [name ":"] expr
```

Bindings are lexical and initialized at declaration. Only `let mut`
permits assignment. It is an error to redeclare a name in the same scope;
an inner scope may shadow it. Parameters are immutable. A `const` is an immutable compile-time binding. Constants in the same
lexical scope may refer to one another regardless of declaration order;
cycles, runtime dependencies, overflow and unsupported constant operations
are errors. Module constants are visible in that module, including function
default expressions. They do not allocate runtime locals. A module-level
`public const` is accessible through directly imported module qualifiers and
public namespace reexports; private constants cannot be accessed from other
modules. Imported constants are evaluated before their dependents. Integer/bool
expressions and scalar
literals are supported; floating arithmetic is not yet evaluated here.
Functions are resolved independently of declaration order. An expression body
returns its value; a block for a non-void result must return a value on
every reachable exit. A `void` function may fall through, use bare
`return`, or return a `void` expression evaluated for its effects.

Declared functions accept named arguments. A positional prefix may be
followed by named arguments in any order. Each parameter can be supplied
once. An omitted parameter must have a default. Defaults are closed
constant expressions built from literals, operators and conditional
expressions. The compiler type-checks them and verifies their range
contracts at the declaration, even when all calls supply the parameter.
The Tick-written compiler supports these forms.

On Linux and Windows x86-64, `extern fn` declares a function in the
target C ABI and `export fn` defines one. The C symbol has the function's
unqualified name. Parameters and results may be integers, `f32` or
`f64`, C function pointers, or structures made from those types. The
result can also be `void`. Structure declarations must match the field
order and types of the naturally aligned C declaration. Exported parameters and external
results cannot carry range contracts. Exported functions start with an
empty Tick process argument vector. Native declarations must match the
linked function's signature and behavior. The compiler cannot verify C
code. A C variadic import uses `extern fn name(fixed: T, ...): R` with at
least one fixed parameter. Additional positional arguments use the C
default promotions for `f32`, `bool`, and integers narrower than 32 bits.
A C function pointer has type `extern fn(T): R`. An exported function
name can be used as a value of that type. Pointer calls take positional
arguments and require matching C ABI types. A null pointer traps
before the indirect call.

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

`use module(player)` loads the non-symlink sibling file `player.tk`.
Direct imports are in scope, and only functions marked `pub`
may be called through an import (`player::score()` or `player.score()`). Functions within
the same file can call one another without qualification. Dependencies
cannot contain executable top-level statements or their own `main`.
`use module(player) as p` binds that same file to the qualifier `p`
in the importing file. Use `p::score()` or a public type such as
`p::Player`. The alias replaces the default qualifier for that import.
Multiple qualifiers can refer to the same module. Duplicate qualifiers
and circular imports are diagnosed. `as` remains an identifier elsewhere.
When `TICK_STDLIB` is set, an absent sibling can resolve to an SDK source
module. SDK modules resolve their sibling imports within the SDK directory.
See [standard-library source modules](SDK.md#standard-library-source-modules).
`use lib(std(name))` explicitly loads an SDK source module.
`use lib(name)` loads a public interface from the project's installed
`.tkl` and selects the native object matching the compilation target.
Both forms support import aliases.

Calling an import by its qualifier invokes its public `call` function.
For example, `use module(player) as p` makes `p(42)` call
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

A module can re-export an import using `pub use module(child)` or
`pub use lib(std(child))`. Given a direct import of `parent`,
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
`pub struct`. A directly importing module names a public structure
`module::Name`. A public function may also accept or return private
structure values; callers can use an inferred value and read its fields.
The constructor takes one argument per
field in declaration order, evaluating left to right. Field access binds
more tightly than infix operators. Structures are copied by value. Fields
are read-only; a mutable binding may be assigned a whole replacement
value. Structures may contain scalars other than `void`, supported scalar
options, and other structures. Range-constrained fields, empty structures,
and recursive by-value layouts are rejected. The limit is 128 machine-word
slots per structure, counting nested fields and multiword scalars.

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
Ordinary function calls and `::` continue to work.

A successful short SDK `file.open` also supports receiver calls. The
compiler uses the original file module even with an import alias. Pass
`mode:` as the second argument to specify a writable mode. The receiver
borrows the stream slot exclusively. `document.write(text)` calls
`file.write_text(document, text)`. See [the example](../examples/methods.tk).

### Generics

The native driver accepts one or two explicit type parameters on ordinary
functions and structures. Use simple type names as arguments. Attach
`<` to the name in declarations and calls. The type arguments in an
expression must be followed by the call parentheses. Write comparisons
with spaces to avoid ambiguity. The existing `Result<T, E>` syntax and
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
import use scalars, including `text`. Use `alias::Name<u8>` for imported
record types. Concrete type arguments are explicit even for constructors.
See [two parameters and a collection](../examples/generics.tk).

The compiler parses all declarations and checks each requested instance
in its defining module. An invalid operator or an unproved arithmetic
operation in an instantiated function is an error. The ordinary by-value
layout limit, recursive-layout rejection and array loan rules apply.
There are no erased values, runtime dictionaries or type constraints.
Use concrete signatures at C boundaries. The implementation limits each
program to 512 generic declarations, 512 distinct instances and 262,144
additional body nodes, with up to 4,096 interned names of 4,096 bytes each.

## Expressions and types

Implemented scalar types: `bool`, `void`, `text`, `f32`, `f64`, `i8`, `i16`,
`i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `isize`, and `usize`. `void` is a
function result, not a value that can be bound or passed. `isize` and
`usize` are aliases for the signed and unsigned pointer-width integers:
`i64`/`u64` on 64-bit targets and `i32`/`u32` on i686. The i686 code generators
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
`checked_u16(x)` spelling remains available during RC.2 migration.
The destination is a built-in integer type (or a generic parameter
specialized to one). For floating-point operands it accepts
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
boundary; there is no ownership type, seek, or process interface.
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
| Logical AND | `&&` |
| Logical OR | `\|\|` |

`elif` and `else if` have the same semantics for statements and expressions.
Target tests such as `if target.os == linux` and `if target.arch == x86_64`
select their branch during compilation. Target tests support equality,
inequality, and boolean combinations of target tests. Only the selected
branch is type checked and emitted. CPU profile tests use the requested
build profile as a string literal, e.g. `target.cpu == "x86-64-v3"`.
Supported names are the same as `--cpu`; when not specified, the default
profile is `"generic"`. A `"native"` test identifies the selected native
profile, not a particular detected hardware model. Unknown names and
ordering comparisons are errors. CPU profile selection is part of the
incremental object cache key.

`&&`, `||`, and conditional expressions are lazy. Other operands are
evaluated left to right. Call arguments are evaluated in parameter order.
For a positional call, this is left to right. The two operands of a binary
operation use one representation. Comparisons yield `bool`; bools admit
equality and logic but not ordering; text has no comparison or arithmetic.
Integer division truncates toward zero, and remainder has the dividend's
sign when nonzero. Signed right shift fills with the sign bit; unsigned
right shift fills with zero. Left shift multiplies by a power of two and
must fit. Shift counts are nonnegative and strictly below the width.
Assignments are statements, not expressions. Compound forms are `+=`, `-=`,
`*=`, `/=`, `%=`, `**=`, `&=`, `|=`, `^=`, `<<=`, and `>>=`; their ordinary
operator restrictions still apply, so `**=` cannot use a mutable base.

### Optional values

`T?` is implemented for unconstrained scalar and structure values. Its internal
representation has a presence tag and payload; it is not a nullable reference.
Use `none` where an expected optional type is known, or construct a present
value with `some(value)`. `checked_add`, `checked_sub`, `checked_mul`,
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
Standalone optional expression statements are rejected.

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
handle its error without introducing a success binding.

## Implementation boundary

The Tick-written compiler is the reference for this grammar. Debug and
release use the same source-level semantics. CPU selection does not
change the grammar, integer proofs, or floating-point comparisons. A NaN
compares unordered (`!=` is true; `==`, `<`, `<=`, `>`, and `>=` are false).

There are no enums, interfaces, generic argument inference,
complex numbers, `char`, `i128`/`u128`, `f16`/`f128`,
reference creation, raw pointers, user-written `unsafe`, or async.
The bootstrap does not parse these constructs as successful stand-ins.
See [SAFETY](SAFETY.md) for proof limits and
[development status](../DEVELOPMENT_STATUS.md) for the remaining work.
See [future language directions](FUTURE_LANGUAGE.md) for requirements that
are not part of this implemented grammar.

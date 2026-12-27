# TKC data format

TKC is a standalone text format for data such as project manifests. The examples
below illustrate the data and schema syntax. The native compiler uses
[tkc.tk](../bootstrap/tkc.tk) and TKS validation for project manifests,
canonical dependency locks and [Smart Build graphs](SDK.md#smart-build).
RC.1 fixes a cursor stall on long inputs, including documents with over
100,000 leading spaces. See [source packages](SDK.md#source-packages)
for lock verification. There is no public `std.tkc` module.

## Example manifest

```tkc
# The top-level object may omit its braces.
package = {
  name: "hello"
  version: "0.1.0"
}
entry = "src/main.tick"
target = "build/${package.name}"
features = ["logging", "metrics"]
timeout = 250ms
workers = 4
```

## Schema for the example

```tkc
package: {
  name: string
  version: string
}
entry: string
target?: string
features?: [string]
timeout?: unit
workers?: int[1..64]
```

## Tick project manifests (RC.4)

```tkc
project: {name: "demo", entry: "src/main.tk"}
build: {
  targets: ["x86_64-linux-gnu", "x86_64-pc-windows-gnu"]
  graphics-backend: "auto"
}
```

In a project, `tick build` builds the listed targets; `--linux`,
`--windows` or `--target <triple>` overrides this set. Use either
`build.target` or `build.targets`, not both. An optional graphics-backend
is a hard target requirement: Linux x86-64 accepts auto/vulkan/opengl/gles;
Win64 accepts auto/dx11/dx12. Explicit Vulkan builds are rejected for
Windows and DirectX builds are rejected for Linux. DX10 is unsupported.
Hosted graphical executables link the native TLGP adapter and required
system libraries; Win64 requires the separately built experimental
adapter. The manifest does not automatically rewrite application-specific
graphics API choices or provide a cross linker. See SDK.md and TARGETS.md.

## Data syntax

- A document is one value or an unbraced top-level object. Nested objects use
  `{}` and arrays use `[]`. Use either `:` or `=` between a key and its value.
  Separate entries or items with commas or line breaks; trailing commas are
  accepted. Objects reject duplicate keys.
- Keys are double-quoted strings or ASCII identifiers. Identifiers start with
  a letter or underscore and can also contain digits and hyphens after the first
  character. Strings support JSON escapes, including `\uXXXX` and paired UTF-16
  surrogates. The only bare word values are `true`, `false`, and `null`.
- `#` and `//` introduce line comments; `/* ... */` is a non-nesting block
  comment. A line break inside a comment can separate entries or items.
- Numbers use decimal notation: an optional minus sign, integer digits
  without leading zeroes, an optional fraction, and an optional exponent.
  A fraction or exponent requires digits. TKC preserves spelling and does
  not evaluate numeric values during parsing. An adjacent `%` or ASCII letter
  followed by zero or more ASCII letters, digits, or underscores is a unit
  suffix. For example, `250ms`, `3.5GiB`, and `95%` are units. No conversions
  or unit registry are provided. `e` or `E` followed by a digit or sign starts
  an exponent; otherwise it can start a unit suffix.

## Interpolation

`${package.name}` references a value from the root object. Paths use
dot-separated identifier keys; there are no array indices, quoted path
segments, or environment variable lookups. References can point forward.
Strings, numbers, booleans, `null`, and units render as text; objects and
arrays are errors. References inside a referenced string are resolved before
its text is inserted. Inserted text is never scanned again.

Use `$$` for a literal dollar, as in `"$${package.name}"`. Interpolation
applies to decoded string values, including values inside arrays; it does
not apply to object keys or to schemas. Unknown keys, malformed references,
and cycles are errors. The returned `Value` holds the resolved strings only.

## Validation and formatting

An object schema lists the allowed keys. Keys are required unless suffixed
with `?` (inside the quotes for a quoted key), and unexpected keys are
rejected. The suffix is reserved in schemas: a literal key ending in `?`
requires another `?` to mark it optional. An array schema `[rule]` applies
`rule` to every element and accepts an empty array. Type names can be bare or
quoted: `any`, `object`, `array`, `string`, `number`, `bool` (or `boolean`),
`null`, `unit`, and `int` (or `integer`). Bare `object` and `array` only
check the container type.

`int` accepts signed 128-bit integers written without a fraction or an
exponent. `int[lower..upper]` adds inclusive bounds; both bounds are required
and must be in order. For example, `int[-10..10]` accepts `-10` and `10`, but
rejects `-11`, `1.0`, and `3ms`. Schemas have no unions, defaults, coercion,
unit-specific rules, or rules that compare multiple fields.

`serialize` emits sorted keys, quoted strings and keys, two-space
indentation, trailing commas in nonempty containers, and a final newline.
It preserves numeric and unit lexemes and escapes dollar signs in strings
so they do not turn into references. Comments and original layout are lost.
The formatter expects well-formed numeric and unit lexemes in manually
constructed `Value`s and does not enforce parse limits on its output;
formatting can make a document exceed the input-size limit.

## Limits and diagnostics

Data and schema input are each limited to 8 MiB of UTF-8, 1,048,576 value nodes,
and nesting depth 64 (root depth is zero). Resolving strings allows 64
active string expansions, at most 32 MiB of cumulative string bytes examined,
and at most 8 MiB of cumulative resolved string bytes. Validation allows
65,536 steps, counting rule applications, schema fields visited, and input
object keys checked for unknown fields. There is no file access or code
execution.

Syntax errors include a byte span in the data or schema source. Other
diagnostics may use an empty span at byte zero; validation failures include
a path such as `$["workers"]` or `$["features"][0]`. Validation checks an
already-parsed `Value`, which does not retain source locations.

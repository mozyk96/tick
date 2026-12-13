# Tick SDK

Tick 1.0.0-beta.4 ships one Rust bootstrap compiler. Use a stable Rust
toolchain compatible with `Cargo.lock` and a system linker driver for the
selected target. See [target support](TARGETS.md) for drivers, runtime
requirements and validation status.

From the Tick repository:

```sh
cargo build --locked --release
cargo install --locked --path .
tick --version
tick doctor
```

The first command also produces `target/release/tick`, which can be run
directly. `tick doctor` compiles, links, and runs a small native program.

## Projects and single files

```sh
tick new hello
cd hello
tick check
tick run
tick build --release
tick test
```

`tick new hello` creates a directory named `hello`. `tick init` scaffolds the
current directory. Both create `project.tkc`, `src/main.tk`, `tests/`, and
`build/`; they refuse to overwrite existing scaffold files. The generated
program prints `Hello, Tick!`.

`tick build`, `tick run`, and `tick check` accept a project directory or a
single `.tk` file. When no path is provided, Tick searches the current
directory and its ancestors for `project.tkc`. An explicit `.tk` file is used
as the entry point without reading a nearby manifest. Both forms support
local module imports.

```sh
tick check ./examples/hello.tk
tick run ./examples/hello.tk -- first "second argument"
tick build ./examples/hello.tk -o ./hello
```

`tick check` runs the frontend and static checks without linking. `tick run`
starts a temporary native executable in the caller's working directory,
inherits standard input/output/error, forwards arguments after `--`, and
returns the program's exit status. On Unix, a signal termination is reported
as `128 + signal`. Programs can read their arguments through
`arg_count` and `arg_at` on the primary targets.

### Native link inputs

Use repeatable `--link <file>` options with `build`, `run`, or `test`
to pass object files or external libraries to the linker in order.
Paths are relative to the invocation directory. Pick files matching the
program's target ABI. For example, `tick build main.tk --link ./libmath.a`
links the static archive after the generated Tick object. With
`emit-object`, supply the same inputs to the linker directly.

### Standard-library source modules

Set `TICK_STDLIB` to the SDK's `stdlib` directory. Use an absolute
path when building from multiple working directories.

```sh
TICK_STDLIB="$PWD/stdlib" tick run bootstrap/math_conformance.tk
```

```powershell
$env:TICK_STDLIB = (Resolve-Path .\stdlib).Path
tick run bootstrap/math_conformance.tk
```

Import SDK modules with `use lib(std(math))` or `use lib(std(text)) as strings`.
`use module(math)` also searches the configured SDK directory after looking
for a sibling source file. SDK modules resolve their own imports from the
SDK directory.

| Module | Available functions |
|---|---|
| `math` | Checked integer helpers, floating-point roots, powers, trigonometry, logarithms, exponentials, rounding, interpolation and angle conversion |
| `text` | UTF-8 validation, byte and scalar indexing, slicing, splitting, joining, trimming, replacing, text construction, decimal parsing and formatting |
| `bytes` | `equal`, `find`, `append` |
| `files` | `read_text`, `write_text`, `read_bytes`, `write_bytes` |
| `file` | Callable UTF-8 read, binary read, write, append, exists, size, copy, rename, remove, mkdir, rmdir, open, stream reads and writes, seek, flush, close |
| `io` | Standard-stream text and byte operations, buffered line reading |
| `sys` | `argument_count`, `argument`, `run`, `execute`, `process_id`, `environment`, `cwd`, `chdir`, `os`, `architecture`, `read_text`, `write_text` |
| `time` | Monotonic milliseconds, Unix seconds, durations, deadlines, sleep, UTC calendar conversion and UTC timestamp parsing and formatting |
| `mem` | Checked layout calculation and byte-array resizing, filling, copying, moving and comparison |
| `random` | Seeded xorshift128, bounded samples, unit floats, byte-array shuffling and OS-backed random bytes |
| `json` | RFC 8259 parser, exact number text, typed access, quoting, compact and indented serialization |
| `toml` | TOML 1.0 parsing, typed access, source-preserving serialization and canonical encoding |
| `entropy` | `fill` on the Tick-written Linux and Windows x86-64 compiler |
| `crypto` | SHA-256, SHA-512, HMAC-SHA-256, HKDF-SHA-256, PBKDF2-SHA-256, AES-GCM, ChaCha20-Poly1305, OS randomness, byte comparison, hexadecimal and Base64 |
| `net` | Blocking IPv4 TCP `listen`, `local_port`, `connect`, `accept`, `receive`, `send`, `close` |
| `sync` | Counting semaphore creation, wait, signal, and close |
| `testing` | `check`, `equal_i64`, `equal_text` |

`math::isqrt` rounds down. Optional numeric results report overflow or
an invalid bound. Text search and slice positions are UTF-8 byte offsets.
`text::slice_bytes` requires the two endpoints to be UTF-8 boundaries.
`text::scalar_at` returns the Unicode scalar at a byte offset and returns
`none` at a continuation byte or outside the string. `text::scalar_count`
counts Unicode scalars, so a grapheme can contribute several scalars.
Scalar-indexed operations are named `scalar_offset` and `slice_scalars`.
Decimal parsers report the failing byte offset and distinguish syntax
from overflow. `split`, `append_bytes` and `push_scalar` restore the
destination length on failure.

`math.sqrt` and the other C floating-point functions use the platform
math library on x86-64. The Linux driver adds `-lm` for direct calls to
these functions. When manually linking an emitted Linux object that
calls them, pass `-lm`. Win64 uses the C runtime selected by its linker.
The earlier `sqrt_f64` and `pow_f64` keep their optional results.

Construct a duration with `time.millis` or `time.seconds`. Deadlines
use the monotonic clock, and calendar operations use Unix seconds.
`time.parse_utc` accepts `YYYY-MM-DDTHH:MM:SSZ` for years 0000 through
9999, using the proleptic Gregorian calendar. `time.format_utc` emits
that form. Timestamp conversion checks calendar dates and uses whole
seconds with no leap-second representation.

`random.seed(high, low)` initializes reproducible state. A draw returns
both the sample and the next state. `random.bounded` samples from
`[0, bound)` using rejection sampling and returns `none` for an empty
range. `random.secure_fill` and `random.secure_bytes` obtain their
bytes from the OS instead of the deterministic generator.

`json.parse(text)` returns a validated source-backed value. Objects and
arrays are queried with `json.get(value, key)` and
`json.item(value, index)`. A missing member is `none`. Typed accessors
are `boolean`, `string`, `number`, `integer` and `unsigned`. Number
text preserves the exact decimal spelling. Integer accessors reject
fractions, exponents and values outside their respective 64-bit ranges.
Duplicate object names are preserved by serialization, and `get`
selects the last occurrence. The parser bounds containers to 64 nested
levels and rejects escaped unpaired surrogates. Errors carry a UTF-8
byte offset.

`json.stringify(value)` emits compact text. Supply an indent width
from 1 through 16 for pretty output. `json.quote` appends a properly
escaped JSON string to a growable byte array. The parser accepted all
95 mandatory valid cases and rejected all 188 mandatory invalid cases
from JSONTestSuite revision `1ef36fa`. [JSONTestSuite](https://github.com/nst/JSONTestSuite/tree/1ef36fa01286573e846ac449e8683f8833c5b26a/test_parsing)

`toml.parse(text)` returns a document with a typed `root`. Use
`toml.get(root, key)` for a table member, `toml.item(value, index)`
for an array element, and `toml.kind`, `toml.scalar`, `toml.integer`
and `toml.boolean` for value access. Scalars retain their exact text
where needed for fractional seconds and floating-point precision.
The parser reports duplicate definitions and byte locations for
invalid input. Table and array nesting is bounded to 48 levels.

`toml.stringify(document)` preserves the source, including comments.
`toml.encode(root)` emits TOML from the typed tree. Its canonical
output represents nested tables with inline syntax. The TOML 1.0
corpus at revision `96fd088` passed 208 typed decode cases, 509
rejections, and 208 encoder round trips. Python's `tomllib` also
accepted every generated encoder case. [toml-test corpus](https://github.com/toml-lang/toml-test/tree/96fd088448ec0f4d9f061c730ed7854399c46faf/tests)

`sys::read_text(path, max_bytes)` returns `none` on I/O errors, invalid
UTF-8, or when the file exceeds the byte limit. `sys::write_text` creates
or truncates a file and reports I/O failure with `false`. A write can
fail after replacing part of the file. `sys::run` passes arguments
directly to an executable and returns its exit status or `none` if it
cannot execute it.

On Linux and Win64, `file(path)` reads UTF-8 text. Pass `max_bytes` to
bound the read. `file.bytes(path, destination)` appends bytes to a
caller-owned growable array and returns the number appended. It restores
the original length on failure. `file.exists(path)` returns a successful
`false` for a missing path. `file.rename` moves within a filesystem to
a new name. `file.copy` creates a new destination and may leave partial
output on transfer failure.

Allocate a stream slot with `let mut slot: usize[1] = array_fill(usize(0), 1)`
and pass it to `file.open(path, slot)`. Use the slot only through the
file API. Call `file.close(slot)` on every exit path. The slot is
invalidated even when native close reports failure. A successful
zero-byte read with a nonzero request denotes EOF. Streams use
caller-owned transfer buffers. Use a separate function for the
4096-byte transfer buffer when the caller owns the slot, to stay
within the frame storage budget.

File errors carry a `code` field. The values are 1 for a host or
transfer error, 2 for the read limit, 3 for allocation failure, 4 for
an invalid path encoding or extent, 5 for a UTF-8 conversion failure
or allocation failure during conversion, and 6 for invalid stream
state or options. Open streams require explicit cleanup because the
language has no general resource destructor.

`io.read_line` uses a caller-owned `u8[2048]` buffer and a zero-initialized
`usize[2]` cursor. Reuse both for the next line. It strips LF and an
immediately preceding CR, returns `none` at EOF and consumes an
oversize line before reporting error 2. Other error codes are 1 for a
transfer or state failure, 3 for allocation failure and 4 for UTF-8
conversion or allocation failure during conversion. The standard
output and error APIs write directly, with no SDK output buffer.

`sys.execute` passes arguments directly and returns a typed failure
when the child cannot be run. `sys.cwd` returns the current UTF-8
working directory. `sys.chdir` changes it for the entire process.
System errors carry code 1 for a host failure, 2 for an invalid path,
3 for allocation or conversion failure and 4 for an unsupported
architecture.

`crypto.hkdf_sha256` and `crypto.pbkdf2_sha256` append the requested
number of bytes to a caller-owned array and restore its length on
failure. `crypto.hex` and `crypto.base64` expose `encode` and `decode`.
Base64 requires the RFC 4648 standard alphabet and canonical padding.

`crypto.aes_gcm.seal` and `crypto.aes_gcm.open` accept 16-, 24-, or
32-byte keys, a 12-byte nonce, associated data and a 16-byte tag.
The caller supplies a distinct nonce for each encryption under a
given key. Open authenticates the ciphertext before modifying the
input. The same nonce rule and authentication order apply to the
existing ChaCha20-Poly1305 API.

The Tick compiler supports the time, crypto, TCP, and semaphore host
services on Linux and Windows x86-64. TCP sends and receives report the
number of bytes transferred. A receive of zero with a nonzero request
means end of stream. Close each opened socket once. A TCP listener
created with port zero can query the assigned port through `local_port`.

### Linux x86-64 kernel I/O

On Linux x86-64, `file_open`, `file_read`, `file_write`, `file_close`,
and `read_bytes` use direct system calls. For binary output in a
standalone program, use `file_write` with descriptor 1 and handle short
writes. If the emitted object has no external runtime references,
`tick build` and `tick run` use a kernel entry point and link the
executable without libc. The bootstrap verifier exercises this path
with `bootstrap/linux_syscall_conformance.tk`.

### Local modules

`use module(player)` loads `player.tk` from the same directory as the file
containing the import. For example, `src/main.tk` can use:

```tick
use module(player)

fn main() {
    player::announce()
}
```

With this in `src/player.tk`:

```tick
pub fn announce() {
    print("Player ready")
}
```

Only `pub fn` declarations can be called across a module boundary. Qualified
calls require a direct import in the calling file. Imported modules may
import their own siblings; the loader rejects cycles and bounds recursive
loading.

## Manifest and build flags

```tkc
project: {
  name: "hello"
  version: "0.1.0"
  entry: "src/main.tk"
}
build: {
  target: "x86_64-unknown-linux-gnu"
  cpu: "generic"
}
optimizations: {
  sccp: true
  "tail-call": true
  "explain-opt": true
}
profiles: {
  debug: { optimization: 0 }
  release: { optimization: 3 }
}
dependencies: {}
```

`project.name` is required; `version` is optional metadata and `entry`
defaults to `src/main.tk`. The entry must be a project-relative `.tk` path;
it cannot contain `..` or resolve outside the project. The remaining top-level
sections are optional. `tick add` records a library's source, version, and
pin in the manifest and `tick.lock`, and installs the container in
`.tick-deps`. Local `use module(...)` imports resolve independently.

### Native library packages

1. Compile library source with `tick emit-library-object src/lib.tk out.o --target <triple>`.
   The source uses `export fn` for its native entry points.
2. Put the public declarations in a separate Tick interface using `pub extern fn`.
   Use `tick pack <name> <version> <interface.tk> <output.tkl> <triple> <object>`
   to make a container. Append a second target and object to ship Linux and
   Windows x86-64 in one file.
3. From a consumer project, run `tick add <path-to-library.tkl>` and
   import it with `use lib(name)` or `use lib(name) as alias`.

The self-hosted compiler also accepts a closed library unit as input.

```sh
tick pack arithmetic 1.2.3 api.tk arithmetic.tkl --lto implementation.tk
tick add arithmetic.tkl
tick build --lto --whole-program --explain-opt
```

This opt-in format **includes the implementation source**. It requires
a single file without imports or an entry point. Use the same ordered
export signatures in the interface and implementation, including parameter
names and spacing from each name through its return type. Public record
declarations must match exactly. Private helpers are permitted.

`TICKTKL2` stores both verified AMD64 native objects and a `TIR1` syntax
arena with source spans. Each node carries two one-byte fields (tag and
operation) and six little-endian 32-bit fields (span endpoints, three
operands and label). The decoder checks the version, exact length, root
and every node against a fresh parse before using indices. Limits include
64 MiB per archive, 1 MiB per unit and 262,144 nodes. The combined program
gets new symbol, type, layout and CFG indices and undergoes mandatory
verification for the selected target.

With `--lto`, each imported portable unit replaces the corresponding native
object. Without it, the driver selects the native object. Existing
`TICKTKL1` archives always use their native object. Invalid portable payloads
are errors. Older compilers require the original native-only format.
Package validation does not authenticate code or establish the behavior of
third-party native binaries.

GitHub sources use `tick add https://github.com/owner/repo@tag` or a full
commit ID after `@`. The repository supplies `library.tkl` at its root.
Omitting the pin resolves the remote HEAD. Tick records the resolved
commit and uses the installed container for subsequent builds.

`tick build`, `tick run`, and `tick test` accept:

| Flag | Effect |
| --- | --- |
| `--target <triple>` | Override the manifest target; see [target matrix](TARGETS.md). Use `build` and a suitable runner for cross-target programs. |
| `--cpu <name>` | Override compatibility ceiling or tuning profile. `generic` is the default; valid names depend on the [target](TARGETS.md). |
| `--backend native\|cranelift` | Select the backend. `native` is the default; `cranelift` requires a compiler built with Cargo feature `cranelift-reference` and supports `generic`, `x86-64-v1`, or host-detected `native`. |
| `--release` or `--profile debug\|release` | Select a named profile. `debug` is the default. |
| `--sccp`, `--const-fold`, `--math-opt`, `--dce`, `--prune-functions`, `--tail-call`, `--memory-opt`, `--fast-div`, `--simd` | Independently enable an [implemented optimization](OPTIMIZATIONS.md). |
| `--bounds-opt`, `--copy-prop`, `--lto`, `--whole-program` | Select individual self-hosted passes. Bounds elimination and LTO require AMD64. |
| `--explain-opt` | Report pass order, transformations and skips. The self-hosted compiler prints this report to stdout. |

The legacy `--opt 0|3` spelling and `profiles.*.optimization` remain accepted
for beta.2 projects. They control only the four prior release passes, not the
new technologies. No additional optimization levels are available.
The technology flags may be combined. Options such as
`--features`, `--jobs`, and unsupported CPU profiles are rejected.

`tick build` prints the path to its executable. By default each build gets its
own directory under `build/` in the project root (or next to the standalone
source file). To choose a stable path, use `-o <file>` or `--output <file>`.
The destination's parent must exist, and Tick refuses to replace an existing
file.

`tick clean [path]` removes default build artifacts it recognizes and keeps
the `build/` directory. It leaves unrelated files, modified artifacts, and
explicit `--output` paths alone. `tick run` and `tick test` use temporary
executables and do not populate `build/`.

## Testing and formatting

`tick test [project]` discovers regular `tests/*.tk` files in a project and
runs them in sorted filename order. Each is its own program with its own
entry point. Exit zero means pass; a compile error or nonzero exit means fail.
Tick reports the total and exits nonzero if any test failed. No test source
means zero tests ran. Every regular `.tk` directly under `tests/` is discovered
as a test program, including files imported by other tests.

`tick fmt [file.tkc]` prints canonical TKC to standard output; with no path it
uses `project.tkc`. Use `tick fmt --check [file.tkc]` to require canonical
formatting without printing it. Formatting serializes parsed values, so its
output drops comments and replaces interpolation expressions with resolved
text. It does not edit input files. Tick `.tk` source formatting and `.tks`
schema formatting are unavailable. CLI entry files, test files, and TKC files
must be UTF-8 and are limited to 1 MiB per file.

For all commands and flags, see `tick --help`. See [the language
specification](SPEC.md) and [TKC format documentation](TKC.md) for implemented
syntax and limitations.


`files::read_bytes` reads a whole file into a writable `u8[4096]` and
returns its length. It leaves the destination unchanged on I/O failure
or if the file exceeds 4096 bytes. `files::write_bytes` writes a prefix
of a fixed buffer. It checks the count before opening the destination.
The `sys` text functions also remain available through `files`.

`bytes::append` copies a half-open range from a separate growable byte
array. Invalid ranges leave the destination unchanged. If allocation
fails, the destination may contain a partial append. `bytes::find`
returns the index of the first match.


`time::monotonic_millis()` returns a millisecond reading suitable for
measuring elapsed intervals or `none` when the clock fails. The origin
is platform-defined. `entropy::fill(buffer)` fills a writable `u8[256]`
from the operating system and clears it on failure. Linux uses direct
syscalls for both services. Windows object-only builds using entropy
need `-lbcrypt` when linked manually. The Tick driver adds it automatically.

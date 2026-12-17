# Tick SDK

Build the self-hosted driver on x86-64 GNU/Linux using the
[verified seed and matching linker](../bootstrap/README.md). See
[target support](TARGETS.md) for runtime requirements, cross drivers
and validation status.

From the Tick repository, run

```sh
sh bootstrap/bootstrap.sh
export PATH="$PWD/build:$PATH"
export TICK_STDLIB="$PWD/stdlib"
tick --version
tick doctor
```

Use the Tick-written driver for the SDK host operations. `tick doctor` compiles, links, and runs a small native program.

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

### Project limits

Set `limits` in `project.tkc` to override the compiler defaults. Each
setting is optional and takes a positive integer.

```tkc
limits: {modules: 4096, source-bytes: 268435456, file-bytes: 16777216, generic-instances: 65536, frame-bytes: 65536}
```

`modules` counts the entry and distinct imported modules, including SDK and
package modules. `source-bytes` caps their combined UTF-8 byte count, and
`file-bytes` caps each source separately. Multiple imports of the same module
count once. Import depth is capped at 256 edges from the entry. Standalone
`.tk` compilations use the defaults.

`generic-instances` caps the number of distinct generic specializations
across the project. Reusing a specialization does not consume another slot.
`file-bytes` must fit an unsigned 32-bit token offset.

`frame-bytes` caps array and buffer storage charged to each function.
Borrowed arrays use storage in their caller's frame.

### Native link inputs

Use repeatable `--link <file>` options with `build`, `run`, or `test`
to pass object files or external libraries to the linker in order.
Paths are relative to the invocation directory. Pick files matching the
program's target ABI. For example, `tick build main.tk --link ./libmath.a`
links the static archive after the generated Tick object. With
`emit-object`, supply the same inputs to the linker directly.

The native driver accepts separate `TICK_WIN64_LINKER` and
`TICK_LINUX64_LINKER` paths and corresponding `_SYSROOT` settings.
See [linking and ABI](TARGETS.md#linking-and-abi) for precedence.
Wine is only needed to execute Windows binaries on Linux.

### Standard-library source modules

See the [API reference](API.md) for signatures and runnable examples.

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
| `files` | `read_text`, `write_text`, `read_bytes`, `write_bytes`, `read_array`, `write_array` |
| `file` | Callable UTF-8 read, binary read, write, append, exists, size, copy, rename, remove, mkdir, rmdir, open, stream reads and writes, seek, flush, close |
| `io` | Standard-stream text and byte operations, buffered line reading |
| `sys` | `argument_count`, `argument`, `run`, `execute`, `spawn`, `wait`, `terminate`, `process_id`, `environment`, `cwd`, `chdir`, `os`, `architecture`, `read_text`, `write_text` |
| `time` | Monotonic milliseconds, Unix seconds, durations, deadlines, sleep, UTC calendar conversion and UTC timestamp parsing and formatting |
| `mem` | Checked layout calculation and byte-array resizing, filling, copying, moving and comparison |
| `random` | Seeded xorshift128, bounded samples, unit floats, byte-array shuffling and OS-backed random bytes |
| `json` | RFC 8259 parser, exact number text, typed access, quoting, compact and indented serialization |
| `toml` | TOML 1.0 parsing, typed access, source-preserving serialization and canonical encoding |
| `entropy` | `fill` on the Tick-written Linux and Windows x86-64 compiler |
| `crypto` | SHA-256, SHA-512, HMAC-SHA-256, HKDF-SHA-256, PBKDF2-SHA-256, AES-GCM, ChaCha20-Poly1305, OS randomness, byte comparison, hexadecimal and Base64 |
| `net` | IPv4, IPv6, DNS, TCP, UDP, HTTP/1.1 and HTTPS |
| `hw` | CPU, memory, volume, display adapter, battery and temperature snapshots |
| `collections` | Sorting, search, sorted sets and ordered text maps |
| `sequence` | Generic first, last, reverse, truncate and extend operations on growable arrays |
| `sync` | Counting semaphores, worker spawn and join, ordered parallel map and stream transfer |
| `testing` | Assertions, expected failures and elapsed time measurements |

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

### Processes and synchronization

Use a separate zero-initialized `usize[1]` slot for each child or worker.
Pass the program, argument array and slot to `sys.spawn`. Call `sys.wait`
once, including after `sys.terminate`. The returned `Exit` contains an exit
code or a Linux termination signal. Error 5 indicates invalid slot state.
`sys.execute` is the blocking alternative. Neither operation needs a shell.

`sync.spawn` takes an exported `extern fn(usize): u32` callback, a scalar
argument and its own slot. `sync.join` consumes the live slot and returns
the worker's exit value. Error 1 indicates a host failure and 2 indicates
invalid state. Keep all arrays, text and managed values local to their
creating activation. Never pass a pointer disguised as an integer.
A semaphore handle may be used as a scalar argument. Signal or wait
using the same live handle and close it once after all workers join.
The [worker example](../bootstrap/stdlib_sync_conformance.tk) also tests
duplicate spawn and repeated join.

### Generic sequences

`sequence.first<T>` and `sequence.last<T>` return `none` for empty arrays.
`reverse<T>` updates the array in place. `truncate<T>` rejects a length
greater than the current one. `extend<T>` appends a distinct source array
and rolls back appended elements if growth fails.

### Workers and stream transfer

`sync.parallel_map(entry, inputs, output, workers: 4)` runs batches of
1–64 independent native workers. Each takes a `usize` and returns a
`u32`. The parent joins the batch before starting more work and appends
results in input order. On failure it attempts every outstanding join and
rolls output back to its original length. A worker must never wait for a
later batch to start. There is no cancellation or timeout.

`sync.spawn_stream(entry, document, worker)` moves an open SDK stream
into a worker and clears the sender's slot. A failed start restores the
slot. In the callback create `let mut slot: usize[1] = array_fill(argument, 1)`
and close it once with `file.close(slot)`, even on a failed read. The
sender must still join the worker. This convention relies on the caller
keeping both slots opaque. See [the tested implementation](../bootstrap/workers_conformance.tk).
General managed sharing remains unsupported.

### Files and standard streams

The [stream example](../examples/streams.tk) uses
`let mut stream = file.open(path) else error cause { return 1 }`.
The compiler reserves a zeroed `usize[1]` in the caller and passes it to
the public `open` function. Use `file.open(path, mode: file.truncate())`
to open for writing. Keep the explicit slot form for reuse.
`document.read(max_bytes: 4096)` returns UTF-8 from the current position
through EOF. A limit failure can consume one extra byte. For a recoverable
read error save the result, close the document, then unwrap the result.
`document.write(value)`, `document.seek(offset)`, `document.flush()` and
`document.close()` borrow the same slot. `file.position` returns a byte
offset. `file.write_text` writes UTF-8 to an open stream.
`file.list(path, names)` appends UTF-8 entry names in filesystem order,
excluding the two dot entries. The default maximum is 65,536 new names.
Failure restores the input length.

`file.read_exact` and `io.read_exact` fill a requested byte range or
report failure. A premature EOF has code 7 and leaves the prefix read
so far in place. `io.read_all` appends at most 16 MiB by default and
restores the destination length on failure. A limit check can consume
one extra byte. Finish buffered line reads before changing input APIs
because the caller's line buffer may hold unread bytes.

### Collections

`collections.sort` is in-place ascending heapsort on `i64[]`.
`lower_bound` and `binary_search` require sorted input. Call `dedup`
after sorting to collapse runs and obtain the unique length. On a
sorted unique array, `insert` and `remove` report whether it changed.
For a text map, initialize an empty `collections::Entry[]`. `put`
returns true on insertion and false on replacement. `get` returns
optional text. `erase` reports whether a key was present. Preserve the
key order by using these operations exclusively. Lookup uses binary
search in UTF-8 byte order. Updates can shift a linear number of entries.
Error 1 indicates invalid array state and 2 indicates allocation failure.

### Network addresses and sockets

Use `net.tcp.connect(address)` or `net.tcp.listen(address)` with
`host:port` or `[IPv6]:port`. Resolve an ASCII name or numeric address
through `net.dns.resolve` with version 0, 4 or 6. The resolver returns
one address. `connect` retries the other family on connection failure.
Use `net.tcp.local` to obtain the endpoint for a listener on port zero.
Set receive and send timeouts separately with `net.tcp.timeout` in
milliseconds. Zero disables the timeout. DNS and initial TCP connect
use OS deadlines. Close accepted sockets separately from the listener.

`net.udp.bind` creates a local endpoint. Use `receive_from` and
`send_to` for individual datagrams. The last 32 bytes of their
4096-byte buffer hold endpoint metadata. Oversized receives report
an error. A zero-byte datagram is valid. Connected sockets also support
`send` and `receive`. TCP and UDP errors use 1 for an invalid address,
2 for resolution and 3 for native transport failure.

### HTTP and HTTPS

`net.http.get(url)` and `net.http.post(url, body)` return a status, raw
headers and UTF-8 body. HTTP error statuses are still responses.
`net.http.header(headers, name, occurrence)` looks up the zero-based
occurrence in the final response or a server request. `json_body`
parses a text response. For custom headers pass a `text[]` of complete
field lines to `request`. The transport controls framing. Use
`request_bytes` for a binary response, `put_from` for a streamed file
upload, and `get_to` to stream to a new file on the destination
filesystem. A batch of up to 64 URLs passed to `get_many` shares one
connection cache and rolls back the output array on failure.

The client invokes a current curl executable directly with HTTP/1.1.
Use a trusted executable and temporary directory. The default is
`curl` or `curl.exe`, 30 seconds per transfer, 16 MiB per response,
no redirects and the provider's normal certificate store. Construct
`net_http::Client` after importing `net_http` to override these values.
The last field accepts an optional PEM CA path. Certificate and hostname
verification stay enabled. An HTTPS start forbids HTTP redirects.
Following redirects can forward custom fields or replay a body to
another origin. Leave redirects disabled for sensitive requests.
The maximum redirect count is 20. Header capture is limited to 256 KiB
when read into Tick. Temporary disk usage also depends on the provider.

Client error codes distinguish invalid arguments (1), request setup (2),
transport failure (3 with `transport_status`), response or file failure
(4), UTF-8 conversion (5) and cleanup failure (6). Server errors indicate
syntax or state (1), bounds or allocation (2), or socket failure (3).

`net.http.server.read` accepts one HTTP/1.1 request. For persistent
connections use `read_next` with a dedicated 4096-byte buffer and a
zeroed `usize[2]` cursor per connection. Reuse both to preserve read-ahead.
The body appends to a separate byte array, with a default 16 MiB limit.
The request line has an 8192-byte limit and the head a 32 KiB limit.
The parser accepts fixed-length and chunked bodies, handles
`100-continue`, and rejects conflicting framing. Close after any error.
Pass `head_only: true` for HEAD. `respond` closes at the protocol level.
`reply` accepts additional headers and a keep-alive flag. Enable it only
when `reusable(request)` is true. For a streamed response start with
`begin_chunks`, send nonempty ranges with `chunk` and finish once with
`end_chunks`. The application always closes the socket.

The [HTTP example](../examples/http.tk) serves one request on loopback
when launched without arguments. Run it again with a URL to fetch a
response. For HTTPS, run a maintained TLS listener such as stunnel in
front of the local socket. In a copy of [https.conf](../examples/https.conf)
set the connect port to the port printed by the server and supply
the certificate chain and private key paths. Run `stunnel https.conf`.
The client arguments are the URL, curl executable and optional CA path.
The test harness generates a private test CA and checks both trusted
and rejected connections. The connection between stunnel and Tick
is plaintext and should remain on a trusted loopback interface.

### Hardware snapshots

`hw.cpu` separates advertised AVX and AVX2 from usable features by
checking OSXSAVE and XCR0. Linux topology comes from procfs. Windows
reports active logical processors across groups. These are host counts,
which can exceed an application's CPU quota. `hw.memory` reports
physical bytes, and `hw.storage(directory)` reports capacity, free
bytes and space available to the caller. Linux reads procfs and statfs.
Windows uses the native memory and volume APIs.

`hw.gpu(index)` reads Linux DRM cards or Windows display adapters.
`hw.gpu_list` appends discovered devices, scanning through index 63
by default. Sparse indices are valid. `none` means unavailable for
optional fields, including names, PCI IDs, VRAM, battery state and
Linux package temperature. Missing required snapshots report a typed
error. A missing adapter or sensor does not establish physical absence.
See the [inspection example](../examples/inspect.tk).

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

### Source packages

Ship a single UTF-8 source module with at least one public declaration.
It may import SDK modules and other explicitly installed libraries.
Sibling imports, top-level statements and `main` are rejected. For example,
run these commands from the repository root with the driver on PATH.

```sh
tick pack sequence 1.0.0 stdlib/sequence.tk sequence.tkl --source
tick new client
cd client
tick add ../sequence.tkl
```

In the client, use `use lib(sequence)` and call `sequence.first<u16>(items)`.
The package carries source, including private declarations. Resolution
follows the imports recursively, checks cycles and preserves visibility.
Install every required package using `tick add`. Missing names fail the
build. There is one pinned version per name and no implicit network
fetch during compilation.

Source packing and installation use the optional `zstd` executable on PATH.
The file is a single checksummed, single-segment Zstandard frame without a
dictionary. Its payload begins with `TICKTKL3`, then three little-endian
32-bit lengths and the UTF-8 name, version and module, in order. Limits
are 64 bytes, 128 bytes and 1 MiB. The decoder rejects trailing frames,
oversized lengths and invalid source. The installed copy is the decoded
payload, so ordinary builds require no compressor or target-specific archive.

New dependencies pin the SHA-256 of the installed bytes, including the
metadata. For native archives this covers the original container. Local
origins use the filename. The lock is the sorted canonical TKC dependency
object. Check it into version control with the manifest. The compiler
checks both their agreement and imported payloads. Existing three-field
beta locks still load for native formats. Adding the same artifact again
upgrades its record. A digest detects changes relative to a trusted lock.
Review third-party source and binaries before use.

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
| `--backend native` | Explicitly select the native backend, the only available backend. |
| `--release` or `--profile debug\|release` | Select a named profile. `debug` is the default. |
| `--sccp`, `--const-fold`, `--math-opt`, `--dce`, `--prune-functions`, `--tail-call`, `--memory-opt`, `--fast-div`, `--simd` | Independently enable an [implemented optimization](OPTIMIZATIONS.md). |
| `--bounds-opt`, `--copy-prop`, `--lto`, `--whole-program` | Select individual self-hosted passes. Bounds elimination supports AMD64 and AArch64; LTO requires AMD64. |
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

## Smart Build

For incremental builds set `TICK_CACHE_DIR` to a private, trusted directory.
The driver hashes the loaded module contents, paths, import edges, target,
CPU features, pass selection and cache revision. A hit reuses a verified
native object and its linker metadata. Each build links afresh. Checks,
optimization reports, package projects and direct object emission bypass
the cache. A failed integrity check causes recompilation. Remove stale cache
files separately from `tick clean`. Keep separate cache directories for
locally modified compilers.

For independent release builds, compile the optional native runner once
with the Tick-written compiler. From the repository root with
`TICK_STDLIB` set, save this as `build/jobs.tkc`.

```tkc
hello: {path: "examples/hello.tk"}
files: {path: "examples/streams.tk"}
demo: {path: "examples/methods.tk", after: ["hello", "files"]}
```

```sh
tick build bootstrap/smart_build.tk --release -o build/tick-smart
export TICK_CACHE_DIR="$PWD/build/object-cache"
build/tick-smart "$PWD/build/tick" build/jobs.tkc 2
```

Each job supplies a source or project path relative to the working directory,
an optional `target` triple and optional `after` names. The runner validates
up to 64 jobs before launching any. The last argument allows 1–9 concurrent
compiler processes. It waits for each batch, stops after a failed batch
and reports failure to the caller. `after` controls scheduling. The actual
imports determine cache invalidation. Each job retains its ordinary
marked build directory. Single programs retain whole-program verification
and optimization in one process.

## Testing and formatting

`tick test [project] --filter name` selects filenames containing the given substring.
Without a filter, `tick test [project]` discovers regular `tests/*.tk` files in a project and
runs them in sorted filename order. Each is its own program with its own
entry point. Exit zero means pass; a compile error or nonzero exit means fail.
Tick reports the total and exits nonzero if any test failed. No test source
means zero tests ran. Every regular `.tk` directly under `tests/` is discovered
as a test program, including files imported by other tests.

`tick fmt [file.tkc]` prints canonical TKC to standard output; with no path it
uses `project.tkc`. Use `tick fmt --check [file.tkc]` to require canonical
formatting without printing it. Formatting serializes parsed values, so its
output drops comments and replaces interpolation expressions with resolved
text. It does not edit input files. For `.tk` files, `tick fmt path.tk` normalizes line endings to LF,
expands leading tabs to four spaces, removes trailing spaces and tabs,
and terminates the last line. It preserves tokens and comments.
Use `--check` for a read-only comparison. Schema formatting remains unavailable. CLI entry files, test files, and TKC files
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

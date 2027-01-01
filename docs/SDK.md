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

### Multi-target projects

A project can select one target with `build.target` or several with
`build.targets` (1–16 entries, not both fields). For example:

```tkc
project: {name: "clock", entry: "src/main.tk"}
build: {targets: ["x86_64-linux-gnu", "x86_64-pc-windows-gnu"]}
```

`tick build` builds each configured target in its own generated build directory;
the target and artifact path are printed. Linux executables are ELF, Windows
executables PE (.exe). Install each target's linker/CRT; a Windows cross build
on Linux requires MinGW or a compatible configured linker. A failed target
stops the build; previous successful artifacts remain. `tick check` checks
all configured targets without linking. Use `tick build --linux`,
`tick build --windows`, or `--target TRIPLE` to build a single target.
A multi-target project requires explicit `--target` for run/test or `-o`
when building multiple outputs.

Use existing compile-time conditions `if target.os == linux`,
`if target.os == windows`, `target.arch`, and `target.cpu` instead of
duplicating portable code. The SDK `std.time`, `std.sys`, `std.files`,
`std.net`, and `std.sync` expose common APIs with target-specific
implementations; see TARGETS.md for supported operations and architectures.
The example `examples/multi-target` uses the same time and OS API on both targets.

An optional `build.graphics-backend` declares a hard backend requirement:
`auto`, `vulkan`, `opengl` and `gles` are accepted on Linux x86-64.
`dx11` and `dx12` are accepted on Win64 only and require the experimental
Windows adapter object. DX10 is unsupported. This validates the manifest, not arbitrary undocumented third-party
FFI calls. A supported declared graphics backend automatically links the
bundled native TLGP object and the required system shared libraries in
hosted executables. See `examples/glide-project`. Install the system graphics
libraries, set `TICK_STDLIB` to the SDK directory, and run `tick build`
in the project. The adapter object can be rebuilt on Linux x86-64 using:

```sh
cc -std=gnu11 -O2 -Wall -Wextra -Werror -c native/tlgp/wayland_gpu.c -o native/tlgp/wayland_gpu.o
```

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

Import SDK modules with `use std.math` or `use std.text as strings`.
Use `use project.name` for project modules. Legacy parenthesized imports
are rejected; explicit SDK imports resolve from
`TICK_STDLIB` and dotted SDK paths map to the corresponding flat source files.

| Module | Available functions |
|---|---|
| `math` | Checked integer helpers, floating-point roots, powers, trigonometry, logarithms, exponentials, rounding, interpolation, angle conversion, geometry, percentages and smoothstep |
| `text` | UTF-8 validation, byte and scalar indexing, slicing, splitting, joining, trimming, replacing, text construction, decimal parsing and formatting |
| `bytes` | `equal`, `find`, `append` |
| `files` | `read_text`, `write_text`, `read_bytes`, `write_bytes`, `read_array`, `write_array` |
| `file` | Callable UTF-8 read, binary read, write, append, exists, size, copy, rename, remove, mkdir, rmdir, open, stream reads and writes, seek, flush, close |
| `io` | Standard-stream text and byte operations, buffered line reading |
| `sys` | `argument_count`, `argument`, `run`, `execute`, `spawn`, `wait`, `terminate`, `process_id`, `environment`, `cwd`, `chdir`, `os`, `architecture`, `read_text`, `write_text` |
| `time` | Monotonic milliseconds, Unix seconds, durations, deadlines, sleep, UTC calendar conversion and UTC timestamp parsing and formatting |
| `mem` | Checked layout calculation and byte-array resizing, filling, copying, moving and comparison |
| `bits`, `bits.wide` | Checked bit indices, population count, rotations and byte reversal on u32 / u64 |
| `binary`, `binary.wide` | Checked endian reads and writes on u16/u32 / u64 |
| `cpu`, `device` | Typed wrappers over the existing host CPU and hardware information APIs |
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

The RC.3 modules `std.bits` and `std.binary` use a portable
u32/u16 representation. Their `std.bits.wide` and `std.binary.wide`
counterparts use u64 and require a target supporting it. Endian writes
check the entire range before touching the destination, preserve its
length, and return false for invalid ranges. Reads return none when a
range is unavailable. Bit indices outside the word width return none;
rotation distances are reduced modulo the word width. CPU and device
queries inherit the host support of `std.hw`; they do not imply direct
hardware or MMIO access. The new mathematical formula helpers use IEEE
floating-point arithmetic and reject invalid domains and non-finite results.

`math.isqrt` rounds down. Optional numeric results report overflow or
an invalid bound. Text search and slice positions are UTF-8 byte offsets.
`text.slice_bytes` requires the two endpoints to be UTF-8 boundaries.
`text.scalar_at` returns the Unicode scalar at a byte offset and returns
`none` at a continuation byte or outside the string. `text.scalar_count`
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

`sys.read_text(path, max_bytes)` returns `none` on I/O errors, invalid
UTF-8, or when the file exceeds the byte limit. `sys.write_text` creates
or truncates a file and reports I/O failure with `false`. A write can
fail after replacing part of the file. `sys.run` passes arguments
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
state or options. Explicit slots require explicit cleanup or a deferred SDK guard. Short-form
file streams are closed automatically at lexical exit; there is no general
resource destructor for arbitrary user-defined types.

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
the public `open` function and registers an idempotent close upon success.
The slot is opaque to direct array operations; explicit close remains
available to observe errors. Use `file.open(path, mode: file.truncate())`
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
For a text map, initialize an empty `collections.Entry[]`. `put`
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
`net_http.Client` after importing `net_http` to override these values.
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

`use project.player` loads `player.tk` from the same directory as the file
containing the import. For example, `src/main.tk` can use:

```tick
use project.player

fn main() {
    player.announce()
}
```

With this in `src/player.tk`:

```tick
public fn announce() {
    print("Player ready")
}
```

Only `public fn` declarations can be called across a module boundary. Qualified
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
`.tick-deps`. Local `use project.name` imports resolve independently.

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

In the client, use `use sequence` and call `sequence.first<u16>(items)`.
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
   The source uses `export "C" fn` for its native entry points.
2. Put the public declarations in a separate Tick interface using `public extern "C" fn`.
   Use `tick pack <name> <version> <interface.tk> <output.tkl> <triple> <object>`
   to make a container. Append a second target and object to ship Linux and
   Windows x86-64 in one file.
3. From a consumer project, run `tick add <path-to-library.tkl>` and
   import it with `use name` or `use name as alias`.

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


`files.read_bytes` reads a whole file into a writable `u8[4096]` and
returns its length. It leaves the destination unchanged on I/O failure
or if the file exceeds 4096 bytes. `files.write_bytes` writes a prefix
of a fixed buffer. It checks the count before opening the destination.
The `sys` text functions also remain available through `files`.

`bytes.append` copies a half-open range from a separate growable byte
array. Invalid ranges leave the destination unchanged. If allocation
fails, the destination may contain a partial append. `bytes.find`
returns the index of the first match.


`time.monotonic_millis()` returns a millisecond reading suitable for
measuring elapsed intervals or `none` when the clock fails. The origin
is platform-defined. `entropy.fill(buffer)` fills a writable `u8[256]`
from the operating system and clears it on failure. Linux uses direct
syscalls for both services. Windows object-only builds using entropy
need `-lbcrypt` when linked manually. The Tick driver adds it automatically.


## TLGP and Glide

The pure-Tick `std.tlgp` core is a caller-owned RGB software raster surface.
`std.tlgp.image` exports PPM; `std.tlgp.terminal` presents truecolor
terminal frames; both use hosted x86-64 SDK services. These remain useful
for tests and headless output. `std.tlgp.gpu` provides the optional native
Wayland GPU path separately.

## Native Wayland and GPU

For x86-64 Linux Wayland, install system runtime libraries
libwayland-client.so.0, libwayland-egl.so.1, libvulkan.so.1, libEGL.so.1, libGLESv2.so.2,
libpangocairo-1.0.so.0, libpango-1.0.so.0, libcairo.so.2 and
libgobject-2.0.so.0, plus a C compiler and linker. On Arch, packages include
wayland, vulkan-icd-loader, libglvnd, pango, cairo and glib2; install your
GPU's Vulkan ICD and EGL driver. shaderc enables custom Vulkan effects. No Rust/GPUI/WGPU runtime is used. The optional system adapter in
native/tlgp is C because Tick's current FFI cannot express the required
pointer and callback types. All public handles are checked numeric IDs,
not pointer addresses; calls are confined to one graphics thread.

```sh
bin/glide check examples/window.gld
bin/glide run examples/window.gld
bin/glide run examples/window.gld --fps 120
bin/glide run examples/window.gld --effect aurora examples/aurora.glsl
bin/glide run examples/window.gld --software
bin/glide build build/glide-app
build/glide-app examples/window.gld examples/aurora.glsl --hardware aurora 120
```

Use `bootstrap/build_tlgp_wayland.sh app.tk output` to link a custom Tick
application against the adapter. GPU rendering is the default native path;
`gpu.open` rejects recognized software renderers unless explicitly allowed.
`gpu.renderer` gives the driver string. `gpu.headless` creates an EGL
pbuffer for tests. Default frame pacing uses EGL vsync; a nonzero fps
limit (1–1000) requests vsync off and uses a millisecond frame budget.
The compositor/driver can constrain presentation rate.

A minimal native window:

```tick
use std.tlgp
use std.tlgp.gpu as gpu

fn main(): i32 {
    let window = gpu.open("Hello Tick", 640, 480) else error cause { return 1 }
    while gpu.alive(window) {
        if not gpu.pump(window, 0) { break }
        if not gpu.alive(window) { break }
        if not gpu.clear(window,tlgp.rgb(14,20,30)) { break }
        if not gpu.rectangle(window,tlgp.Rect(40,40,200,100),tlgp.rgb(44,130,246),14.0) { break }
        if not gpu.present(window) { break }
    }
    let _ = gpu.close(window)
    return 0
}
```

Window events include configure/resize, close, motion, button press/release,
raw keyboard and scroll; each pointer event stores its own coordinates.
`gpu.begin_move` consumes a Wayland pointer serial for client-side titlebar
dragging; `gpu.maximize` requests compositor maximization. A simple
toplevel uses stable xdg-shell v1. Native text shaping uses Pango/Cairo
alpha masks uploaded to GPU textures, cached per window; the scene and
effects are drawn through OpenGL ES. The portable bitmap font remains an
optional `font-family: "bitmap"`.

### Declarative GLD and effects

GLD remains a separate file. The new `std.glide.gld` parses nested Column,
Row, Grid, Stack, Panel, Glass, Text, Button, Spacer, Separator, Progress, Checkbox and
Slider, Input and ScrollList. Input requires a text binding; ScrollList requires
an integer row-offset binding. Supported properties include width/height, full/grow, padding,
gap, align, justify, columns (Grid), text-align (Text), text, id, disabled, font-size, font-family, color/background,
gradient-end, gradient-angle, radius, opacity, shadow, effect,
effect-param, blur, fade-in-ms, checked/value, bind and on-click/on-change.
Layout uses bounded weighted growth and fixed sizes; the full=false leaf
or grow=0 leaf uses intrinsic approximate size. Colors accept hex
#RRGGBB/#RRGGBBAA and basic named colors with or without quotes.
Unknown properties or unsupported constructs produce errors. The parser
caps source at 1 MiB, tree depth at 32 and total nodes at 4096.

```gld
Column {
    padding: 20
    gap: 8
    background: #141b29
    Text { text: $title; font-size: 22; color: white }
    Row {
        height: 40
        Button { text: "OK"; on-click: "confirm"; radius: 9; background: blue }
        Checkbox { text: "Enabled"; bind: "enabled"; on-change: "toggle" }
    }
    Input { bind: "title"; on-change: "rename" }
    Glass { radius: 15; blur: 6; background: #849cff55
        Text { text: "GPU glass" }
    }
}
```

`gld.Binding` supplies text state accessed through $name; use set_binding
and resolve_document to refresh. Checkbox and slider bind values are
boolean text and integer 0–100. `gui.change_value` and
`gld.apply_value` write back to the state. Named events are routed to
application actions. The native demo includes a count, a motion toggle and
a slider driving shader parameters/progress, and supports extra bindings
via repeated `--bind NAME VALUE`. Its source and shader reload on disk
changes; rejected edits preserve the last valid renderable configuration.
The check command validates at 800x520 with provided state; custom shader
registration is validated by the runtime.

Built-in GPU effects: rounded geometry, vertical or angled gradients,
shadow, opacity, entry fade, scene blur and a lightweight glass
tint/refraction approximation. Custom effects are named GLSL ES fragment
shaders compiled via `gpu.compile_shader`, registered as `gui.Effect`
and selected by `effect: "name"`. Set separate parameters through
`gpu.parameter(window,index,value)` (0–7). The shader may use:
`varying vec2 uv`, `uniform vec2 resolution`, `uniform vec4 rect`,
`uniform vec2 pointer`, `uniform float time`, `uniform float param`,
`uniform vec4 color`, `uniform vec4 params0, params1`, and
`uniform sampler2D backdrop`. Use mediump float precision for compatible
shared uniforms. The backdrop is the previously painted scene sampled from
a GPU texture. No shader source is sent externally; invalid shaders
return driver compile/link diagnostics. Shader/window IDs cannot access
arbitrary memory and deleted IDs are rejected. Up to 16 active shaders
per window, up to 64 KiB each; eight windows per process.

Native single-line Input controls use a required binding and accept Unicode
scalar events from Linux xkbcommon or Windows WM_CHAR. `std.glide.input`
exposes editor, selection, insertion, deletion and navigation. The default
limit is 4096 scalars. Tab moves focus; Shift+arrows extend a selection.
Mouse click/drag sets the caret and selection; Ctrl+A selects all, and
Ctrl+C/X/V use the system text clipboard through Wayland or Windows, with a
runner-local fallback if the native clipboard is unavailable. Clipboard data
is limited to 64 KiB of UTF-8 and excludes embedded NUL. Wayland copy requires
a recent input event and a compositor exposing the data-device protocol.
The renderer measures the native font, highlights selection and keeps the
caret visible in a horizontally cropped single-line view. Bidirectional caret
geometry and IME composition, grapheme-aware editing, platform accessibility
and full composable declarative components are not yet implemented. Glass is
a configurable refraction and highlight approximation. The headless
integration server is a validation fixture, not a production compositor.

## Binary stream regions and statistics

`file.read_into` appends remaining raw bytes from an open stream and
restores the original array length on failure (the stream cursor may
advance). `file.write_region` checks the complete requested range before
transfer. `file.write_bytes` and `file.append_bytes` open, transfer and
close binary files. A failed write can leave partial file content.

`math.statistics` returns population mean and variance using a one-pass
algorithm, or none for empty input or nonfinite results.

Most `__tick_*` runtime-private intrinsics are rejected in ordinary
project code. The compiler's bounded host-specific bootstrap operations
remain exceptions for self-hosting. SDK origin is resolved from imports;
the SDK directory configured by TICK_STDLIB is a trusted toolchain input.
This is API encapsulation, not a security sandbox or proof of resource ownership.

### Glide component kit, themes and GPU policy

```sh
bin/glide gpus
bin/glide check examples/kit.gld --theme light
bin/glide run examples/kit.gld --backend opengl --gpu low --quality low --theme light
```

GLD presets: `Toolbar`, `Sidebar`, `MenuBar`, `Menu`, `MenuItem`,
`TabBar`, `Tab`, `StatusBar`, `Card`, `Heading`, `Caption`,
`Badge`, `PrimaryButton`, `SecondaryButton`, `DangerButton` and
`Switch`, plus inline `Dialog` and `Notice`. Menu items and tabs use named actions just like buttons.
Menus are inline containers (not OS-native popup menus), and Switch uses the
existing checkbox renderer. `visible: $binding` collapses a subtree and
reflows siblings. The application controls the binding and actions. The
example kit demonstrates toggling a menu. Native focus navigation and bound
single-line text fields and virtual lists are available; IME, popup positioning and platform
accessibility are still pending.

`std.glide.widgets` exposes ready-made Tick widget constructors.
`std.glide.layout` provides row/column/grid geometry,
`std.glide.navigation` menu items/tabs/panels,
`std.glide.effects` composable visual modifiers,
and `std.glide.dialogs` inline notice/panel/action builders (not modal).

`std.glide.theme` provides `Palette`, `dark()`, `light()`, `named()`,
and `style()`. Pass a custom palette to `std.glide.gld.resolve_themed`;
per-widget explicit GLD properties win over preset defaults. The runner uses
the palette surface and style. System theme detection and third-party style
replicas are not implemented.

`std.tlgp.gpu.config(backend, adapter, require_hardware)` and
`open_configured` configure the first GPU window. `adapter_count()` and
`adapter_name(index)` expose PCI render nodes (PCI identity, vendor/device,
driver). Adapter preference `auto` uses driver defaults; `low`/ `high`
use a heuristic (boot VGA, NVIDIA discrete preference) rather than measured
performance or power; one detected adapter leaves default selection alone.
An explicit numeric index requests the corresponding PCI device and fails
if EGL cannot confirm it. Unsupported driver selection, multi-NVIDIA exact
selection and unverified physical devices are limitations. Mesa receives
DRI_PRIME PCI hints and proprietary NVIDIA receives its PRIME offload hint.
Selection occurs before initialization and is process-wide. Reusing the
same policy supports additional windows; changing the adapter requires restarting the program. On this host the tests
only have Mesa llvmpipe, not a physical multi-GPU machine.

Backend `vulkan` uses native Vulkan compute dispatch, GPU storage buffers,
SPIR-V pipelines and a Wayland swapchain. Built-in primitives, text masks,
gradients, shadows and backdrop blur/glass have embedded SPIR-V. Custom GLSL ES
effects use shaderc to translate the supported fragment subset to compute
GLSL/SPIR-V; unsupported uniforms or syntax fail with diagnostics. Vulkan
selects compatible physical devices directly: low prefers integrated GPUs,
high prefers discrete GPUs, and exact PCI selection requires
VK_EXT_pci_bus_info. This is not a benchmark-based performance ranking.
`auto` prefers Vulkan and falls back to EGL on initialization failure or a software-only Vulkan result
when hardware is required;
`opengl` and `gles` both mean EGL/OpenGL ES 2, not desktop OpenGL.
gpu.open defaults to auto; gpu.headless retains the EGL test path on Linux.
Use open_configured or headless_configured to explicitly select the backend.

Win64 accepts `dx11` and `dx12` using the experimental native C++ adapter.
DX12 uses D3D11On12, not an independent D3D12 compute implementation.
Custom Windows effects use HLSL. See examples/directx-project,
examples/directx-test and examples/aurora.hlsl. Build using
`sh bootstrap/build_tlgp_windows.sh examples/directx-project build/directx.exe`.
The Windows C++ adapter and physical Vulkan rendering have not been validated
on the release build host. DX10, WGPU and X11 are not included.
`--quality low` defaults to a 30 FPS cap and skips built-in shadows and
backdrop blur/glass (solid tint remains). Custom GLSL effects still run.
`--quality high` retains all effects; `--fps` can override the cap.
This quality setting is independent of GPU selection.


## Freestanding objects and bounded C interop

On Linux/Win64 AMD64, fixed byte buffers can cross the C ABI by reference.
```tick
extern "C" fn device_read(bytes: ref mut u8[32]): i32
fn read(): i32 {
    let mut bytes = zero_bytes(32)
    return device_read(bytes)
}
```
Use C declarations with a byte pointer and the same documented fixed extent.
C code must not retain, free, or access outside the buffer. See SPEC for
the caller's validity and alias obligations. C export entry guards reject
null, integer wrapping and overlapping exclusive ranges; they cannot
establish that an arbitrary address is mapped or initialized.

The freestanding example uses a separate assembly entry and no C runtime:
```sh
mkdir -p build
bin/tick emit-library-object examples/freestanding.tk build/core.o
cc -c bootstrap/freestanding_start.S -o build/start.o
ld -o build/freestanding build/start.o build/core.o
./build/freestanding
nm -u build/core.o
```
The final command should have no unresolved symbols. The sample uses only
integer operations and fixed buffers. It is not a complete kernel: hardware
privilege transitions, MMIO, interrupts, kernel-specific linker layout,
SIMD context policy and boot integration remain outside this tested example.

### High-level Glide apps (2.0 development)

Use `std.glide.app` to open a window without exposing TLGP or writing a
render loop. The hosted AMD64 linker detects the native graphics symbols,
so a separate manifest graphics setting is not required.

```tick
use std.glide.app as glide

fn main() {
    return glide.run("Side", width: 1000, height: 700, backend: "vulkan")
}
```

An optional `interface: "interface.gld"` supplies a GLD layout. Use
`glide.run_with_actions(title, interface, callback, ...)` to receive named
widget actions in a typed `fn(text): void` callback. The API owns opening,
drawing, events, resizing, input, hot reload and cleanup. Use
`glide.run_stateful` with a mutable array of
`glide.Binding` and a callback to update application data using
`glide.get` and `glide.set`. `glide.window` creates a window description;
`glide.run_windows` runs up to eight independently rendered windows with
shared application bindings. Use `glide.run_session` for dynamic window
requests in an action callback: `glide.open`, `glide.close`,
`glide.set_title`, `glide.minimize`, and `glide.maximize`. Callback IDs
are stable, and commands execute between frames. See [the development
tutorial](TICK_2_0.md).

The shared Glide runner is `std.glide.runner.run()`. Both platform entry
points use it; Win64 uses HLSL rather than GLSL for custom effects.
Build `examples/glide-windows` via bootstrap/build_tlgp_windows.sh on a
MinGW-capable host. Select TLGP_BACKEND=dx11/dx12, TLGP_ADAPTER=auto/low/high
or an index, GLIDE_QUALITY and GLIDE_THEME through the process environment.
The first argument is the GLD path; an optional second is shader source.


### Trusted low-level memory and direct Linux syscalls

The AMD64 assembly bridge is optional and explicitly linked:
```sh
cc -c native/system/x86_64_raw.S -o build/raw.o
bin/tick build app.tk --link build/raw.o
```

```tick
use std.mem.raw
fn write_mmio(mapped_address: usize): bool {
    let region = raw.assume_mapped(mapped_address, 4096, true) else { return false }
    let written = raw.write32(region, 0, 1)
    raw.fence()
    return written
}
```
This example assumes a valid mapping and a device register for which the
write is valid. It does not map physical memory or establish privileges.
Never pass arbitrary hardware addresses from userspace. Supported widths
are 8/16/32/64, natural alignment is enforced and out-of-range requests
return absence/false. `raw.syscall6` returns the raw Linux x86-64 signed
result; negative values are kernel errors. It is a userspace interface.
Win64 does not expose NT syscall numbers. This is an explicit trust
boundary, not a new safe pointer syntax.

For shared, ordinary cacheable RAM (never device MMIO), aligned 32/64-bit
`atomic_load`, `atomic_exchange`, `atomic_add`, `atomic_and`, `atomic_or`,
`atomic_xor` and `atomic_cas` variants are available, with the word width
appended to the name. Each returns the observed old word, except load
which simply returns the current word; CAS succeeds if the old word
equals the expected value. Addition wraps at the chosen width. Bitwise
updates use a compare/exchange retry loop and are lock-free, not
wait-free. Exchange can also be used for an atomic store. All concurrent
accesses must use compatible atomics; these operations do not prove the
region lifetime. Invalid bounds, alignment or write permission return none.

The external Kbuild example in `examples/kernel-module` demonstrates how
a Tick freestanding object can be linked into a native x86-64 module.
Its `bootstrap/verify_kernel_object.py` preflight accepts a restricted
integer-only, closed-world ELF object with a bounded non-recursive
modeled call stack, rejecting hosted dependencies, FP/SIMD, syscalls
and unmodeled control or stack operations. This is a conservative
compiler-output check, not a proof of full kernel ABI conformance.
Kernel build/runtime validation requires matching kernel headers and a
test VM; it has not been performed in the development environment.

### Native CPU queries

`std.cpu.native` exposes AMD64 processor instructions without using host
hardware-discovery files or libc. Link the optional assembly adapter:

```sh
cc -c native/system/x86_64_cpu.S -o build/cpu.o
bin/tick build app.tk --link build/cpu.o
```

```tick
use std.cpu.native as cpu
fn basic_leaf(): u32? {
    let registers = cpu.cpuid(0) else { return none }
    return some(registers.eax)
}
```

`cpuid(leaf, subleaf: 0)` returns typed EAX/EBX/ECX/EDX values and
checks the advertised maximum basic or extended leaf. Subleaf meaning
is CPU-specific; hypervisor leaf ranges are not exposed. `xcr0()` checks
XSAVE and OSXSAVE before XGETBV(0), useful for distinguishing reported CPU
features from enabled extended state. `timestamp_counter()` checks TSC
support and returns a fenced counter sample; it is not a wall clock,
calibrated interval or cross-core monotonicity guarantee. These instructions
require permission in the current context. In particular, host restrictions
on CPUID or RDTSC are not bypassed or converted to Tick errors. This optional
bridge is AMD64 only; its Linux runtime and Win64 register ABI are tested,
with native Windows execution still separate.

### Scope cleanup

```tick
use std.file
fn process(): Result<void, file.Error> {
    let mut slot: usize[1] = [0]
    let _ = file.open("data.txt", slot) else error cause { return error(cause) }
    defer file.close_if_open(slot)
    let _ = file.read(slot) else error cause { return error(cause) }
    return
}
```

The deferred guard covers lexical returns, errors, breaks and continues.
An explicit close clears the slot, so the guard is idempotent. Guard
functions suppress cleanup results; where errors matter, call the
non-void explicit API first. The SDK also offers scoped semaphore slots
(`semaphore_open`, `semaphore_wait`, `semaphore_signal`,
`semaphore_close`, `semaphore_close_if_open`), child wait and worker join
guards.

### Hardware graphics release gates

On a live Linux Wayland GPU session, run:
```sh
python3 bootstrap/verify_tlgp_vulkan.py --require-hardware --window
```
On a Windows host or with an explicitly configured Win64 runner, run:
```sh
python3 bootstrap/verify_tlgp_directx.py --require-hardware --window
```
Set TICK and CXX_WIN64 as needed. These strict options fail rather than
silently accepting missing drivers or runtime environments.

### Scoped virtual memory

`std.mem.mapping` manages anonymous read/write virtual memory on Linux and
Windows x86-64. Compile and link both optional assembly bridges
(`native/system/x86_64_raw.S` and `native/system/x86_64_mapping.S`) when
using it; use the target's assembler on Windows. The Linux bridge makes
system calls directly and the Windows bridge uses VirtualAlloc/VirtualFree.

```tick
use std.mem.mapping
fn example(): bool {
    let mut slot: usize[2] = [0,0]
    let _ = mapping.open(4096,slot) else error cause { return false }
    defer mapping.close_if_open(slot)
    if not mapping.write32(slot,4,42) { return false }
    let old = mapping.atomic_or32(slot,4,1) else { return false }
    return old == 42 and (mapping.atomic_load32(slot,4) else 0) == 43
}
```

A slot is a non-escaping fixed array: it cannot be returned or copied as
an ordinary value. Do not modify or duplicate its words manually. Read/write
methods check alignment and the requested (not page-rounded) extent.
For lexical ownership, the short form omits the slot and automatically
attempts cleanup on scope exit:

```tick
use std.mem.mapping
fn check(): bool {
    let mut area = mapping.open(4096) else error cause { return false }
    if not area.write32(4,42) { return false }
    return (area.atomic_load32(4) else 0) == 42
}
```

The hidden slot is opaque and may only be loaned to this SDK module.
Use `let` for read-only loans, `let mut` for writes or explicit close.
The explicit slot form above remains available for manual lifetimes.
Automatic cleanup is best-effort; use `area.close()` and check errors
when close failure matters.

Opening a live slot fails; a successful close clears the slot. The mapping
does not expose an address as a public return value. All 32/64-bit atomic
operations are also available on the slot. Loads borrow it read-only;
updates take an exclusive loan. The API does not transfer mappings to
workers or prove concurrent lifetime synchronization. This is opt-in
scoped ownership, not a general affine type system.

### Scoped TCP and UDP

`std.net.scoped` (also `net.scoped`) uses non-escaping `usize[2]` slots
instead of returning a copyable OS descriptor. Initialize to `[0,0]`,
open with `tcp_listen`, `tcp_connect`, `tcp_connect_to`, `tcp_accept`,
`udp_bind` or `udp_connect`, and register `close_if_open` with `defer`.
The slot rejects incompatible operations, clears before closing a descriptor,
and refuses to replace an already open resource. As with file slots, do not
forge or manually copy the implementation words.

### Trusted kernel primitives

The optional `std.sys.kernel` module and
`native/system/x86_64_kernel.S` provide low-level x86-64 System V ABI
operations: reading flags, local IRQ save/restore, port I/O, reading the
fault address (CR2), local TLB invalidation and pause. Privileged operations
require an authorized kernel environment; support for the CPU does not
grant permission to execute them. IRQ restoration is a same-CPU operation,
not a cross-CPU lock. TLB shootdown and device-specific ordering remain
kernel responsibilities. Only the unprivileged flags/pause operations are
executed by the Linux conformance test. Privileged instructions are statically
checked; a matching kernel/VM is required for execution.


## Math and Phys

`std.math` offers ready-made formulas: areas, percentages, distance,
statistics, vectors, linear/quadratic equations, polynomial evaluation and
derivatives. `math.approximately` and `math.quadratic_check` are numerical
checks, not symbolic proofs. Use ordinary public Tick functions for your own
reusable formulas; no additional language syntax is required.

```tick
use std.phys
use std.math

fn main(): i32 {
    let roots = math.solve_quadratic(1.0,-3.0,2.0) else { return 1 }
    let force = phys.force_si(phys.Mass(2.0),phys.Acceleration(5.0)) else { return 2 }
    print(roots.first)
    print(force.newtons)
    return 0
}
```

The distinct SI records prevent accidental interchange at typed call sites,
but do not implement general dimensional analysis. Invalid domains and
unrepresentable finite results return none where the signature is optional.

`phys.spring_step` integrates scalar underdamped, critically damped and
overdamped motion analytically. Supply angular frequency in inverse seconds,
damping ratio, and elapsed seconds. `critical_step` remains available.

### Exact formula identities

`std.math.formula` supports univariate polynomials with signed 64-bit integer
coefficients, ordered from constant term to highest degree. It expands
products, adds polynomials, computes exact symbolic derivatives, evaluates
at an integer argument, and proves equality by comparing coefficients.
The empty coefficient array denotes zero. Up to 256 coefficients are
supported. Checked overflow or an excessive degree returns failure;
operations require empty output arrays and leave them empty on failure.
It is not a general symbolic algebra or theorem-proving system.

```tick
use std.math.formula

fn main(): i32 {
    let mut a: i64[] = array_new()
    let mut expected: i64[] = array_new()
    let mut expanded: i64[] = array_new()
    if not formula.coefficients(a,1,1) { return 1 }
    if not formula.coefficients(expected,1,2,1) { return 2 }
    if not formula.multiply(a,a,expanded) { return 3 }
    let proven = formula.equal(expanded,expected) else { return 4 }
    return if proven { 0 } else { 5 }
}
```

This proves (1+x)² = 1+2x+x² exactly. Physics formulas that reduce to
integer polynomial identities can use the same tools; arbitrary real-valued
functions still use numerical checks.

### Physical scenes

`std.phys.world` simulates translating spheres and axis-aligned boxes, in
3D or planar mode (circles and rectangles in XY). Body mass zero is static;
nonzero mass, position, velocity, force, restitution and friction are explicit.
Use `world.step` at a fixed frame interval, for example 1/60 second, with a
configuration of gravity, substeps and collision iterations. The solver
uses semi-implicit Euler, contact normals, impulse response, penetration
correction and Coulomb friction. Forces act for one step and are then cleared.
Failed steps leave caller-owned bodies unchanged. The solver is limited to
1024 bodies, 64 substeps, 32 iterations and a 0.25-second step. It is a
translational baseline: no rotations, joints, continuous collision detection,
arbitrary convex meshes, soft bodies, sleeping or broad-phase acceleration.

### Angular planar rigid bodies

`std.phys.rigid2` adds angular inertia, torque, off-centre impulses, circles,
rotated boxes with separating-axis contacts, friction, restitution, and
local-anchor distance joints. Use fixed timesteps and separate substeps.
A mass of zero is static. This API is distinct from the 3D translational
world. It uses a single contact feature per pair and is not a continuous
collision detector, a general three-dimensional constraint
engine. See the tested example in
`bootstrap/stdlib_phys_rigid2_conformance.tk`.

### Angular spatial rigid bodies

`std.phys.rigid3` provides spheres, oriented boxes, quaternion orientation,
local principal-axis inertia, angular momentum, off-centre impulses, torque,
restitution, Coulomb friction and local-anchor distance joints. Its oriented
box contacts test 15 separating axes. The solver uses fixed substeps and
single-contact impulses; it does not provide stacking manifolds, continuous
collision detection or arbitrary mesh collisions. Limits: 1024 bodies, 4096
joints, 64 substeps, 32 iterations, and a 0.25-second step.

```tick
use std.phys.rigid3 as rigid
use std.math
use std.tlgp.scene as scene

fn main(): i32 {
    let mut bodies: rigid.Body[] = array_new()
    let joints: rigid.Joint[] = array_new()
    let box = rigid.box(math.Vec3(0.0,3.0,0.0),math.Vec3(0.5,0.5,0.5),1.0) else { return 1 }
    if not bodies.push(box) { return 2 }
    if not rigid.step(bodies,joints,rigid.config(math.Vec3(0.0,-9.81,0.0)),1.0/60.0) { return 3 }
    let body = bodies.get(0) else { return 4 }
    let transform = scene.Transform(body.position,body.orientation,math.Vec3(1.0,1.0,1.0))
    let point = scene.transform_point(transform,math.Vec3(0.0,0.0,0.0)) else { return 5 }
    return 0
}
```

See `bootstrap/stdlib_phys_rigid3_conformance.tk` for tested collision,
pendulum, impulse and rendered geometry integration.

## Glide animation and interaction

`std.glide.animation` supplies linear, cubic and smooth easing, scalar
keyframes, one-shot/repeat/ping-pong playback, and independent transforms
for scale, position and opacity. A keyframe's curve is the incoming interval.
Use `gui.render_transforms` to apply your own transforms to named widget IDs
or `gui.render_interactions` for spring-based pointer interactions. Visual
motion never modifies the logical hit rectangle. Buttons expand and stretch
toward the pointer while pressed and settle naturally on release. Keyboard
Tab and Shift+Tab move focus; Enter/Space activate buttons and checkboxes
through `std.glide.focus`. Programs can use the separate focus and render APIs.

GLD Row/Column `justify` supports start, center, end and space-between on
the main axis; `align` controls the cross axis. Grid uses `columns` and
`gap`; Stack overlays children in draw order. On Grid and Stack, `align`
sets horizontal alignment and `justify` sets vertical alignment.
Text supports `text-align: start | center | end` in native GPU rendering.
Use `--theme lumios` for the neutral dark palette.

`effect: liquid-glass` adds a lens-like edge highlight, backdrop blur and
refraction. Set background RGBA alpha for matteness (0 is clear, 255 is
opaque tint), and `blur` in pixels; `opacity` controls the entire layer.
`std.glide.effects.liquid_glass` exposes the same material in native Tick.
For direct TLGP mode 6, color is the tint and color2 alpha is layer opacity.
The old blur and glass modes are retained.

### Virtual scrolling

`ScrollList` lays out only complete visible rows, each with the requested
`row-height` and optional gap. Bind to a nonnegative integer offset;
`gld.scroll_list` changes it one row at a time using pointer coordinates.
The native runner applies vertical wheel events automatically. Offscreen
rows are not drawn or hit-testable. Smooth pixel clipping/scrolling is not
part of this control.

```gld
ScrollList {
    bind: "offset"
    row-height: 40
    gap: 6
    Button { text: "First" }
    Button { text: "Second" }
    Button { text: "Third" }
}
```

## 3D graphics

`std.tlgp.scene` provides cameras, projection, near/far clipping, opaque
triangles, indexed faces, transforms and flat directional lighting. The
portable CPU path draws to an RGB surface with reciprocal-depth testing.
The OpenGL ES path uses homogeneous clip coordinates and native depth
testing; call `gpu.clear` once per frame to reset depth, and
`scene.draw_gpu` or `scene.draw_mesh_gpu` for graphics. UI rectangles may
be drawn over the resulting scene. Test `gpu.mesh_supported(window)` before
using the mesh path. It returns false on backends without the mesh pipeline.
Vulkan and DirectX implement the same opaque mesh interface using compute
rasterization and storage-buffer depth. OpenGL ES readback is verified;
Vulkan shader compilation is verified but runtime rendering requires an ICD.
The Windows adapter still needs compilation and native execution. Hardware
acceleration is separate from pipeline availability: llvmpipe executes the
OpenGL API in software.

`math.quaternion_axis`, `quaternion_mul`, `quaternion_rotate` and
`quaternion_slerp` support 3D orientation. The mesh API validates face
indices before rendering and keeps vertex and face arrays caller-owned.
Texture sampling, skeletal animation, advanced materials and model-file
import are not implemented.

## ZIP archives and raw compression

`std.compress.deflate` implements raw RFC 1951 streams: stored, fixed and
dynamic Huffman decoding, and fixed-Huffman LZ77 encoding. The codec bounds
input and decoded output to 64 MiB per call, and rolls back a failed append.
It does not write zlib or gzip headers.

`std.archive.zip` reads ZIP32 methods 0 and 8, including streaming data
descriptors, directory names and archive comments. Call `add` for every
entry, then `finish`; specify `compress: true` or pass true as the final
argument to select DEFLATE when it shrinks the data. Read/extract validate
CRC-32 and local/central directory consistency. Limits: 64 MiB compressed
archive, 64 MiB total expanded data, 4096 entries. Names are safe relative
slash-separated paths, with directories ending in slash. ZIP64, encryption,
split archives and arbitrary local record ordering are not supported. The
codec never extracts filesystem paths itself; applications own that policy.

## Publishing library packages

Use the [registry guide](../registry/README.md). Package authors build and
test `library.tkl`, commit it with its source and license, and submit a pull
request with the exact Git commit and archive SHA-256. The registry is
append-only and currently empty. Consumers explicitly select a trusted local
index, name and version:

```sh
tick registry check /path/to/index.txt
tick registry add /path/to/index.txt name 1.0.0
```

The compiler fetches the GitHub commit, checks the raw archive hash and
internal name/version before adding it to the existing locked dependency
cache. There is no automatic network access during builds or dependency
solver. The registry repository itself has not been published.

## Glide 2.0 edge panels

Use one `std.glide.motion.Reveal` per surface. Initialize with
`motion.reveal(true)` and retain the result of each update.

```tick
let next = motion.advance_reveal(dock,seconds,auto_hide,engaged,reduced_motion,0.45) else { return none }
let offset_x = motion.reveal_offset(next,88.0) else { return none }
```

Pass elapsed monotonic seconds. Set engaged while the pointer is on the
activation edge or panel, keyboard focus is inside, a linked menu is open,
or a drag is active. Keep an edge sensor reachable when hidden. Apply the
signed offset in the compositor before clipping. For a left dock use negative
horizontal travel. For a top bar use negative vertical travel. Include the
gap in the travel distance. Reduced motion keeps the delay and skips sliding.
The controller owns no Wayland surfaces or event listeners.

## Glide 2.0 for Tick 1.1 on Linux x86-64

Run `glide demo` for an interactive dock preview or `glide demo dock.ppm`
to render an offscreen frame. The example only changes local state. Use Tab,
Space or Enter to change the selected edge, transparency and appearance.
Escape closes the window. Install librsvg, a C compiler and the graphics
component. Comfortaa is optional. Pango falls back to installed fonts.

### Components and style

Use `theme.desktop(theme.lumios())` to create a theme. Override family,
body_size, spacing, colors, reduced_motion and transparency on a mutable
copy. Apply it to a widget with `theme.apply`. Reduced motion removes fades.
Pass the same flag to advance_reveal for edge slides. Disabling transparency
turns blur, glass and liquid glass into solid panels. `effects.frosted`
adds a tinted blur. Use `widgets.choice` for a selected option and
`widgets.toggle` for a focusable switch row. Reserve ID zero for decoration.
Recreate controls from your model on change. Keep focus and pointer state
between frames. See examples/glide2.tk.

### Responsive layout and icons

`layout.adaptive(bounds,count,index,minimum,gap,limit)` fits as many columns
as possible, down to one. Zero limit means unlimited. A GLD Grid accepts
`min-column-width` in pixels, which overrides fixed columns. A short final
row retains the earlier column widths.

```
Grid {
  min-column-width: 96
  gap: 8
  Svg { source: $icon; color: #5fbfaf; width: 32; height: 32 }
  Text { text: "Library" }
}
```

Use trusted inline SVG text, including a viewBox, in source. Omit color
to keep the original colors. The same feature is exposed as widgets.icon
and gpu.svg. A tint uses the alpha channel as a mask. The Linux OpenGL
renderer loads librsvg at runtime. It caches rasterizations by source
and pixel size per window. Limits are 64 KiB and 512 by 512 pixels per
icon. Use a bounded cell. With an invalid SVG, missing librsvg or an
unsupported backend, rendering returns false. GLD check validates layout
and bindings only. The SVG path currently requires OpenGL.

```sh
glide check examples/glide2.gld --bind count 0
glide run examples/glide2.gld --backend opengl --software --bind count 0
```

Glide applications may queue `glide.restore(requests, id)` to unmaximize a window or `glide.quit(requests)` to end the session and close all windows.

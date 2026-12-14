# Tick 1.0.0-rc.1 standard library

Use the [SDK guide](SDK.md) for error codes, limits, platform support and resource lifetimes. Set `TICK_STDLIB` to the absolute path of `stdlib`. Each section names the module for `use lib(std(name))`. A public `call` also accepts the import qualifier as its function name. Qualified record types use `::`. The signatures below omit implementation bodies.

[sys](#sys) · [file](#file) · [files](#files) · [io](#io) · [math](#math) · [text](#text) · [time](#time) · [collections](#collections) · [sequence](#sequence) · [sync](#sync) · [random](#random) · [mem](#mem) · [bytes](#bytes) · [crypto](#crypto) · [sha512](#sha512) · [hex](#hex) · [base64](#base64) · [aes_gcm](#aes_gcm) · [entropy](#entropy) · [json](#json) · [toml](#toml) · [toml_value](#toml_value) · [net](#net) · [net_addr](#net_addr) · [net_dns](#net_dns) · [net_tcp](#net_tcp) · [net_udp](#net_udp) · [net_http](#net_http) · [net_http_server](#net_http_server) · [hw](#hw) · [testing](#testing)

## Examples

### generics

[examples/generics.tk](../examples/generics.tk) — Build a typed pair and reverse a growable array.

```tick
use lib(std(sequence)) as list
use lib(std(text))

struct Pair<K, V> {
    key: K
    value: V
}

fn identity<T>(value: T): T {
    return value
}

fn make<K, V>(key: K, value: V): Pair<K, V> {
    return Pair<K, V>(identity<K>(key), value)
}

fn main(): i32 {
    let key = text.concat("Ti", "ck") else { return 1 }
    let item: Pair<text, i32> = make<text, i32>(key, 42)
    let mut pairs: Pair<text, i32>[] = array_new()
    if !array_push(pairs, item) { return 2 }
    let pair = array_get(pairs, 0) else { return 3 }
    if !text.equal(pair.key, "Tick") || identity<i32>(pair.value) != 42 { return 4 }
    let mut values: u16[] = array_new()
    if !array_push(values, 7) || !array_push(values, 3) { return 5 }
    if !list.reverse<u16>(values) { return 6 }
    let first = list.first<u16>(values) else { return 7 }
    return if first == 3 { 0 } else { 8 }
}
```

### methods

[examples/methods.tk](../examples/methods.tk) — Read examples/hello.tk from the repository root and check a document prefix.

```tick
use lib(std(file)) as fs
use lib(std(text))

struct Document {
    contents: text
}

fn starts_with(self: Document, prefix: text = "Tick"): bool {
    return text.starts_with(self.contents, prefix)
}

fn main(): i32 {
    let mut document = fs.open("examples/hello.tk") else error cause { return 1 }
    let result = document.read(max_bytes: 4096)
    let _ = document.close() else error cause { return 2 }
    let source = result else error cause { return 3 }
    let page = Document(source)
    if page.starts_with() || !page.starts_with(prefix: "fn") { return 4 }
    let again = document.read() else error cause { return if cause.code == 6 { 0 } else { 5 } }
    return 6
}
```

### streams

[examples/streams.tk](../examples/streams.tk) — Read a UTF-8 path supplied as the first argument and compare the stream length.

```tick
use lib(std(file))
use lib(std(text))

fn main(): i32 {
    let path = arg_at(0) else { return 1 }
    let data = file(path, max_bytes: 1048576) else error cause { return 10 + i32(cause.code) }
    let mut stream = file.open(path) else error cause { return 20 + i32(cause.code) }
    let result = file.seek(stream, 0, file.from_end())
    let _ = file.close(stream) else error cause { return 30 + i32(cause.code) }
    let length = result else error cause { return 40 + i32(cause.code) }
    if length != text_len(data) { return 2 }
    print(text.scalar_count(data))
    return 0
}
```

### inspect

[examples/inspect.tk](../examples/inspect.tk) — Inspect host resources, enumerate files and convert a configuration label to JSON.

```tick
use lib(std(hw))
use lib(std(file))
use lib(std(collections)) as table
use lib(std(json))
use lib(std(text))
use lib(std(toml))

fn main(): i32 {
    let cpu = hw.cpu() else error cause { return 1 }
    let memory = hw.memory() else error cause { return 2 }
    let disk = hw.storage() else error cause { return 3 }
    let mut devices: hw::Gpu[] = array_new()
    let displays = hw.gpu_list(devices) else error cause { return 4 }
    print(cpu.architecture)
    print(memory.total)
    print(disk.available)
    print(displays)
    let mut names: text[] = array_new()
    let count = file.list(".", names) else error cause { return 5 }
    print(count)
    let document = toml.parse("name = 'Tick'") else error cause { return 6 }
    let field = toml.get(document.root, "name") else error cause { return 7 }
    let value = field else { return 8 }
    let name = toml.scalar(value) else error cause { return 9 }
    let mut labels: table::Entry[] = array_new()
    let inserted = table.put(labels, "project", name) else error cause { return 10 }
    let label = table.get(labels, "project") else { return 11 }
    let mut encoded: u8[] = array_new()
    let _ = json.quote(label, encoded) else error cause { return 12 }
    let result = text_from_utf8(encoded) else { return 13 }
    print(result)
    return if inserted && text.equal(label, "Tick") { 0 } else { 14 }
}
```

### http

[examples/http.tk](../examples/http.tk) — Run without arguments to serve one request. Pass a URL to run the client.

```tick
use lib(std(net))
use lib(std(net_tcp))
use lib(std(net_http))
use lib(std(text))
use lib(std(io))

// With no URL, serve one local request. Otherwise fetch the given URL.
fn main(): i32 {
    let url = arg_at(0) else { return serve() }
    let provider = arg_at(1) else { return display(net.http.get(url)) }
    let headers: text[] = array_new()
    let client = net_http::Client(provider, 5, 65536, 0, arg_at(2))
    return display(net.http.request(client, "GET", url, none, headers))
}

fn display(result: Result<net_http::Response, net_http::Error>): i32 {
    let response = result else error cause { return 10 + i32(cause.code) }
    if response.status != 200 { return 2 }
    print(response.body)
    return 0
}

fn serve(): i32 {
    let listener = net.tcp.listen("127.0.0.1:0") else error cause { return 3 }
    let status = accept_one(listener)
    let _ = net.tcp.close(listener) else error cause { return 4 }
    return status
}

fn accept_one(listener: net_tcp::Socket): i32 {
    let local = net.tcp.local(listener) else error cause { return 5 }
    let port = text.format_u64(u64(local.port)) else error cause { return 6 }
    let line = text.concat(port, "\n") else { return 7 }
    let _ = io.write(line) else error cause { return 8 }
    let socket = net.tcp.accept(listener) else error cause { return 9 }
    let status = reply(socket)
    let _ = net.tcp.close(socket) else error cause { return 20 }
    return status
}

fn reply(socket: net_tcp::Socket): i32 {
    let _ = net.tcp.timeout(socket, 5000) else error cause { return 21 }
    let _ = net.tcp.timeout(socket, 5000, receive: false) else error cause { return 22 }
    let mut body: u8[] = array_new()
    let request = net.http.server.read(socket, body, 65536) else error cause { return 23 }
    let head = text.equal(request.method, "HEAD")
    let code: u16 = if head || text.equal(request.method, "GET") { 200 } else { 405 }
    let _ = net.http.server.respond(socket, code, "Tick", head_only: head) else error cause { return 24 }
    return 0
}
```

## sys

Arguments, environment, working directory and child processes · [Source](../stdlib/sys.tk)

```tick
pub struct Error {
    code: u8
}
pub struct Exit {
    code: u32?
    signal: u8?
}
pub fn os(): text
pub fn architecture(): text
pub fn argument_count(): usize
pub fn argument(index: usize): text?
pub fn process_id(): u32?
pub fn run(program: text, arguments: text[]): i32?
pub fn execute(program: text, arguments: text[]): Result<i32, Error>
pub fn spawn(program: text, arguments: text[], child: mut usize[1]): Result<void, Error>
pub fn wait(child: mut usize[1]): Result<Exit, Error>
pub fn terminate(child: mut usize[1]): Result<void, Error>
pub fn cwd(): Result<text, Error>
pub fn chdir(path: text): Result<void, Error>
pub fn read_text(path: text, max_bytes: usize): text?
pub fn write_text(path: text, value: text): bool
pub fn environment(key: text): text?
```

## file

UTF-8 files, paths, directories and owned streams · [Source](../stdlib/file.tk)

```tick
pub struct Error {
    code: u8
}
pub fn read_only(): u8
pub fn truncate(): u8
pub fn append_mode(): u8
pub fn from_start(): usize
pub fn from_current(): usize
pub fn from_end(): usize
pub fn bytes(path: text, destination: mut u8[], max_bytes: usize = 18446744073709551615): Result<usize, Error>
pub fn call(path: text, max_bytes: usize = 18446744073709551615): Result<text, Error>
pub fn write(path: text, data: text): Result<void, Error>
pub fn append(path: text, data: text): Result<void, Error>
pub fn exists(path: text): Result<bool, Error>
pub fn size(path: text): Result<usize, Error>
pub fn mkdir(path: text): Result<void, Error>
pub fn mkdir_private(path: text): Result<void, Error>
pub fn join(parent: text, name: text): Result<text, Error>
pub fn rmdir(path: text): Result<void, Error>
pub fn remove(path: text): Result<void, Error>
pub fn rename(source: text, destination: text): Result<void, Error>
pub fn copy(source: text, destination: text): Result<void, Error>
pub fn open(path: text, slot: mut usize[1], mode: u8 = 0): Result<void, Error>
pub fn read(slot: mut usize[1], max_bytes: usize = 18446744073709551615): Result<text, Error>
pub fn read_stream(slot: mut usize[1], buffer: mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
pub fn write_stream(slot: mut usize[1], buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn seek(slot: mut usize[1], offset: i64, origin: usize = 0): Result<usize, Error>
pub fn flush(slot: mut usize[1]): Result<void, Error>
pub fn close(slot: mut usize[1]): Result<void, Error>
pub fn list(path: text, names: mut text[], limit: usize = 65536): Result<usize, Error>
pub fn position(slot: mut usize[1]): Result<usize, Error>
pub fn write_text(slot: mut usize[1], value: text): Result<void, Error>
pub fn read_exact(slot: mut usize[1], buffer: mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
```

## files

Compatible whole-file helpers · [Source](../stdlib/files.tk)

```tick
pub fn read_array(path: text, max_bytes: usize, destination: mut u8[]): bool
pub fn read_text(path: text, max_bytes: usize): text?
pub fn write_text(path: text, value: text): bool
pub fn read_bytes(path: text, destination: mut u8[4096]): usize?
pub fn write_bytes(path: text, buffer: u8[4096], count: usize): bool
pub fn write_array(path: text, bytes: u8[]): bool
```

## io

Standard input, output and error streams · [Source](../stdlib/io.tk)

```tick
pub struct Error {
    code: u8
}
pub fn read(buffer: mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
pub fn write_bytes(buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn write_error_bytes(buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn write(value: text): Result<void, Error>
pub fn write_error(value: text): Result<void, Error>
pub fn read_line(buffer: mut u8[2048], state: mut usize[2], limit: usize = 1048576): Result<text?, Error>
pub fn read_exact(buffer: mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn read_all(destination: mut u8[], limit: usize = 16777216): Result<usize, Error>
```

## math

Numeric functions and checked integer arithmetic · [Source](../stdlib/math.tk)

```tick
pub extern fn sqrt(value: f64): f64
pub extern fn cbrt(value: f64): f64
pub extern fn pow(base: f64, exponent: f64): f64
pub extern fn sin(radians: f64): f64
pub extern fn cos(radians: f64): f64
pub extern fn tan(radians: f64): f64
pub extern fn asin(value: f64): f64
pub extern fn acos(value: f64): f64
pub extern fn atan(value: f64): f64
pub extern fn atan2(y: f64, x: f64): f64
pub extern fn exp(value: f64): f64
pub extern fn exp2(value: f64): f64
pub extern fn log(value: f64): f64
pub extern fn log2(value: f64): f64
pub extern fn log10(value: f64): f64
pub extern fn floor(value: f64): f64
pub extern fn ceil(value: f64): f64
pub extern fn trunc(value: f64): f64
pub extern fn round(value: f64): f64
pub extern fn hypot(x: f64, y: f64): f64
pub extern fn fmin(left: f64, right: f64): f64
pub extern fn fmax(left: f64, right: f64): f64
pub extern fn copysign(magnitude: f64, sign: f64): f64
pub fn pi(): f64
pub fn e(): f64
pub fn radians(degrees: f64): f64
pub fn degrees(radians: f64): f64
pub fn clamp_f64(value: f64, minimum: f64, maximum: f64): f64?
pub fn lerp(start: f64, end: f64, fraction: f64): f64
pub fn abs_f64(value: f64): f64
pub fn sqrt_f64(value: f64): f64?
pub fn min_i64(left: i64, right: i64): i64
pub fn max_i64(left: i64, right: i64): i64
pub fn clamp_i64(value: i64, min: i64, max: i64): i64?
pub fn abs_i64(value: i64): i64?
pub fn gcd(left: u64, right: u64): u64
pub fn lcm(left: u64, right: u64): u64?
pub fn pow_u64(base: u64, exponent: u32): u64?
pub fn isqrt(value: u64): u64
pub fn pow_f64(base: f64, exponent: i32): f64?
pub fn hypot_f64(left: f64, right: f64): f64?
```

## text

UTF-8 bytes, Unicode scalars and decimal conversion · [Source](../stdlib/text.tk)

```tick
pub struct Error {
    code: u8
    offset: usize
}
pub fn starts_with(value: text, prefix: text): bool
pub fn ends_with(value: text, suffix: text): bool
pub fn find(value: text, needle: text): usize?
pub fn slice_bytes(value: text, start: usize, end: usize): text?
pub fn concat(left: text, right: text): text?
pub fn scalar_at(value: text, start: usize): u32?
pub fn scalar_count(value: text): usize
pub fn equal(left: text, right: text): bool
pub fn is_whitespace(scalar: u32): bool
pub struct Scalar {
    value: u32
    next: usize
}
pub fn next_scalar(value: text, start: usize): Scalar?
pub fn scalar_offset(value: text, index: usize): usize?
pub fn slice_scalars(value: text, start: usize, end: usize): text?
pub fn append_bytes(destination: mut u8[], value: text): Result<void, Error>
pub fn push_scalar(destination: mut u8[], scalar: u32): Result<void, Error>
pub fn valid_utf8(bytes: u8[]): bool
pub fn split(value: text, separator: text, destination: mut text[]): Result<usize, Error>
pub fn join(parts: text[], separator: text): Result<text, Error>
pub fn parse_u64_span(value: text, start: usize, end: usize): Result<u64, Error>
pub fn parse_u64(value: text): Result<u64, Error>
pub fn parse_i64_span(value: text, start: usize, end: usize): Result<i64, Error>
pub fn parse_i64(value: text): Result<i64, Error>
pub fn format_u64(value: u64): Result<text, Error>
pub fn format_i64(value: i64): Result<text, Error>
pub fn trim(value: text): text?
pub fn replace(value: text, needle: text, replacement: text): text?
```

## time

Monotonic time, durations and UTC · [Source](../stdlib/time.tk)

```tick
pub fn monotonic_millis(): u64?
pub fn sleep_millis(duration: u32): bool
pub fn unix_seconds(): i64?
pub struct Duration {
    milliseconds: u64
}
pub struct Deadline {
    clock_millis: u64
}
pub struct Utc {
    year: u16
    month: u8
    day: u8
    hour: u8
    minute: u8
    second: u8
}
pub struct Error {
    code: u8
}
pub fn millis(value: u64): Duration
pub fn seconds(value: u64): Result<Duration, Error>
pub fn deadline(delay: Duration): Result<Deadline, Error>
pub fn remaining(deadline: Deadline): Result<Duration, Error>
pub fn sleep(duration: Duration): Result<void, Error>
pub fn leap_year(year: u16): bool
pub fn timestamp(utc: Utc): Result<i64, Error>
pub fn utc(seconds: i64): Result<Utc, Error>
pub fn parse_utc(value: text): Result<i64, Error>
pub fn format_utc(seconds: i64): Result<text, Error>
```

## collections

Integer sequences, sorted sets and ordered text maps · [Source](../stdlib/collections.tk)

```tick
pub fn lower_bound(values: i64[], key: i64): usize
pub fn binary_search(values: i64[], key: i64): usize?
pub fn sort(values: mut i64[]): bool
pub struct Error {
    code: u8
}
pub fn insert(values: mut i64[], key: i64): Result<bool, Error>
pub fn remove(values: mut i64[], key: i64): Result<bool, Error>
pub fn dedup(values: mut i64[]): Result<usize, Error>
pub struct Entry {
    key: text
    value: text
}
pub fn get(entries: Entry[], key: text): text?
pub fn put(entries: mut Entry[], key: text, value: text): Result<bool, Error>
pub fn erase(entries: mut Entry[], key: text): Result<bool, Error>
```

## sequence

Generic operations on growable arrays · [Source](../stdlib/sequence.tk)

```tick
pub fn first<T>(values: T[]): T?
pub fn last<T>(values: T[]): T?
pub fn reverse<T>(values: mut T[]): bool
pub fn truncate<T>(values: mut T[], length: usize): bool
pub fn extend<T>(values: mut T[], source: T[]): bool
```

## sync

Native workers, ordered batches, stream transfer and counting semaphores · [Source](../stdlib/sync.tk)

```tick
pub struct Semaphore {
    handle: usize
}
pub struct Error {
    code: u8
}
pub fn spawn(entry: extern fn(usize): u32, argument: usize, slot: mut usize[1]): Result<void, Error>
pub fn join(slot: mut usize[1]): Result<u32, Error>
pub fn semaphore(initial: u32): Semaphore?
pub fn wait(semaphore: Semaphore): bool
pub fn signal(semaphore: Semaphore): bool
pub fn close(semaphore: Semaphore): bool
pub fn spawn_stream(entry: extern fn(usize): u32, stream: mut usize[1], worker: mut usize[1]): Result<void, Error>
pub fn parallel_map(entry: extern fn(usize): u32, inputs: usize[], output: mut u32[], workers: usize = 4): Result<void, Error>
```

## random

Reproducible draws and OS randomness · [Source](../stdlib/random.tk)

```tick
pub struct State {
    x: u32
    y: u32
    z: u32
    w: u32
}
pub struct Sample {
    state: State
    value: u64
}
pub struct Unit {
    state: State
    value: f64
}
pub struct Error {
    code: u8
}
pub fn seed(high: u64, low: u64 = 0): State
pub fn next(state: State): Sample
pub fn bounded(state: State, bound: u64): Sample?
pub fn unit(state: State): Unit
pub fn index(state: State, length: usize): Sample?
pub fn shuffle(state: State, values: mut u8[]): State?
pub fn secure_fill(buffer: mut u8[256]): Result<void, Error>
pub fn secure_bytes(destination: mut u8[], count: usize): Result<void, Error>
```

## mem

Byte array operations and checked layout · [Source](../stdlib/mem.tk)

```tick
pub struct Layout {
    size: usize
    alignment: usize
}
pub fn layout(size: usize, alignment: usize): Layout?
pub fn truncate(bytes: mut u8[], length: usize): bool
pub fn resize(bytes: mut u8[], length: usize, value: u8 = 0): bool
pub fn fill(bytes: mut u8[], start: usize, end: usize, value: u8): bool
pub fn copy(destination: mut u8[], offset: usize, source: u8[], start: usize, end: usize): bool
pub fn move_bytes(bytes: mut u8[], destination: usize, start: usize, end: usize): bool
pub fn compare(left: u8[], right: u8[]): i32
```

## bytes

Byte search, comparison and append · [Source](../stdlib/bytes.tk)

```tick
pub fn equal(left: u8[], right: u8[]): bool
pub fn find(value: u8[], byte: u8): usize?
pub fn append(destination: mut u8[], source: u8[], start: usize, end: usize): bool
```

## crypto

Hashes, key derivation and authenticated encryption · [Source](../stdlib/crypto.tk)

```tick
pub use module(base64)
pub use module(hex)
pub use module(aes_gcm)
pub struct Error {
    code: u8
}
pub struct Sha256 {
    a: u32
    b: u32
    c: u32
    d: u32
    e: u32
    f: u32
    g: u32
    h: u32
}
pub fn random_bytes(destination: mut u8[256]): bool
pub fn sha512(input: u8[]): Result<sha512::Digest, Error>
pub fn write_sha512(digest: sha512::Digest, destination: mut u8[64]): Result<void, Error>
pub fn sha256(input: u8[]): Sha256?
pub fn write_sha256(digest: Sha256, destination: mut u8[32]): bool
pub fn hmac_sha256(key: u8[], message: u8[]): Sha256?
pub fn hkdf_sha256(input: u8[], salt: u8[], info: u8[], destination: mut u8[], count: usize): Result<void, Error>
pub fn pbkdf2_sha256(password: u8[], salt: u8[], iterations: u32, destination: mut u8[], count: usize): Result<void, Error>
pub fn constant_time_equal(left: u8[], right: u8[]): bool
pub fn chacha20_poly1305_seal(key: u8[32], nonce: u8[12], aad: u8[], data: mut u8[], tag: mut u8[16]): bool
pub fn chacha20_poly1305_open(key: u8[32], nonce: u8[12], aad: u8[], data: mut u8[], tag: u8[16]): bool
```

## sha512

SHA-512 digest representation · [Source](../stdlib/sha512.tk)

```tick
pub struct Digest {
    a: u64
    b: u64
    c: u64
    d: u64
    e: u64
    f: u64
    g: u64
    h: u64
}
pub fn digest(input: u8[]): Digest?
pub fn write(value: Digest, output: mut u8[64]): bool
```

## hex

crypto.hex · [Source](../stdlib/hex.tk)

```tick
pub struct Error {
    code: u8
    offset: usize
}
pub fn digit(byte: u8): u8?
pub fn encode(bytes: u8[]): Result<text, Error>
pub fn decode(value: text, destination: mut u8[]): Result<usize, Error>
```

## base64

crypto.base64 · [Source](../stdlib/base64.tk)

```tick
pub struct Error {
    code: u8
    offset: usize
}
pub fn encode(bytes: u8[]): Result<text, Error>
pub fn decode(value: text, destination: mut u8[]): Result<usize, Error>
```

## aes_gcm

crypto.aes_gcm · [Source](../stdlib/aes_gcm.tk)

```tick
pub struct Error {
    code: u8
}
pub fn seal(key: u8[], nonce: u8[12], aad: u8[], data: mut u8[], tag: mut u8[16]): Result<void, Error>
pub fn open(key: u8[], nonce: u8[12], aad: u8[], data: mut u8[], tag: u8[16]): Result<void, Error>
```

## entropy

OS random source · [Source](../stdlib/entropy.tk)

```tick
pub fn fill(buffer: mut u8[256]): bool
```

## json

Exact JSON values, iteration and serialization · [Source](../stdlib/json.tk)

```tick
pub struct Value {
    source: text
    start: usize
    end: usize
    kind: u8
}
pub struct Error {
    code: u8
    offset: usize
}
pub struct Entry {
    name: text
    value: Value
    cursor: usize
}
pub fn null_kind(): u8
pub fn boolean_kind(): u8
pub fn number_kind(): u8
pub fn string_kind(): u8
pub fn array_kind(): u8
pub fn object_kind(): u8
pub fn parse(source: text): Result<Value, Error>
pub fn get(value: Value, key: text): Result<Value?, Error>
pub fn item(value: Value, index: usize): Result<Value?, Error>
pub fn next(value: Value, cursor: usize = 0): Result<Entry?, Error>
pub fn boolean(value: Value): Result<bool, Error>
pub fn number(value: Value): Result<text, Error>
pub fn integer(value: Value): Result<i64, Error>
pub fn unsigned(value: Value): Result<u64, Error>
pub fn string(value: Value): Result<text, Error>
pub fn quote(value: text, output: mut u8[], escape_del: bool = false): Result<void, Error>
pub fn stringify(value: Value, indent: u8 = 0): Result<text, Error>
```

## toml

Typed TOML 1.0 documents · [Source](../stdlib/toml.tk)

```tick
pub struct Document {
    source: text
    root: json::Value
}
pub fn parse(source: text): Result<Document, toml_value::Error>
pub fn stringify(document: Document): text
pub fn get(value: json::Value, name: text): Result<json::Value?, toml_value::Error>
pub fn item(value: json::Value, index: usize): Result<json::Value?, toml_value::Error>
pub fn kind(value: json::Value): text
pub fn scalar(value: json::Value): Result<text, toml_value::Error>
pub fn integer(value: json::Value): Result<i64, toml_value::Error>
pub fn boolean(value: json::Value): Result<bool, toml_value::Error>
pub fn encode(root: json::Value): Result<text, toml_value::Error>
```

## toml_value

TOML scalar types and error offsets · [Source](../stdlib/toml_value.tk)

```tick
pub struct Error {
    code: u8
    offset: usize
}
pub struct Scalar {
    value: text
    kind: text
    next: usize
}
pub fn byte(source: text, index: usize): u8
pub fn next(index: usize): usize
pub fn horizontal(source: text, start: usize): usize
pub fn newline(source: text, at: usize): usize?
pub fn comment(source: text, start: usize): Result<usize, Error>
pub fn spaces(source: text, start: usize): Result<usize, Error>
pub fn key(source: text, start: usize): Result<Scalar, Error>
pub fn quoted(source: text, start: usize, allow_multiple: bool): Result<Scalar, Error>
pub fn integral_spelling(source: text): bool
pub fn atom(source: text, start: usize): Result<Scalar, Error>
```

## net

Networking namespaces and compatible IPv4 operations · [Source](../stdlib/net.tk)

```tick
pub use module(net_addr) as address
pub use module(net_dns) as dns
pub use module(net_tcp) as tcp
pub use module(net_udp) as udp
pub use module(net_http) as http
pub struct IPv4 {
    a: u8
    b: u8
    c: u8
    d: u8
}
pub struct Socket {
    handle: usize
}
pub struct SocketAddress {
    ip: IPv4
    port: u16
}
pub fn parse_ipv4(value: text): IPv4?
pub fn connect(ip: IPv4, port: u16): Socket?
pub fn listen(ip: IPv4, port: u16): Socket?
pub fn local_address(socket: Socket): SocketAddress?
pub fn local_port(socket: Socket): u16?
pub fn accept(listener: Socket): Socket?
pub fn receive(socket: Socket, bytes: mut u8[4096], offset: usize, count: usize): usize?
pub fn send(socket: Socket, bytes: u8[4096], offset: usize, count: usize): usize?
pub fn send_all(socket: Socket, bytes: u8[4096], offset: usize, count: usize): bool
pub fn close(socket: Socket): bool
```

## net_addr

net.address · [Source](../stdlib/net_addr.tk)

```tick
pub struct Ip {
    version: u8
    first: u64
    second: u64
    scope: u32
}
pub struct Endpoint {
    ip: Ip
    port: u16
}
pub struct HostPort {
    host: text
    port: u16
}
pub struct Error {
    code: u8
}
pub fn ipv4(a: u8, b: u8, c: u8, d: u8): Ip
pub fn ipv6(first: u64, second: u64, scope: u32 = 0): Ip
pub fn octet(endpoint: Endpoint, index: usize): u8
pub fn pack_v4(endpoint: Endpoint, output: mut u8[16]): bool
pub fn pack_v6(endpoint: Endpoint, output: mut u8[28]): bool
pub fn unpack(buffer: u8[28]): Endpoint?
pub fn split(value: text): Result<HostPort, Error>
```

## net_dns

net.dns · [Source](../stdlib/net_dns.tk)

```tick
pub struct Error {
    code: u8
}
pub fn resolve(host: text, version: u8 = 0): Result<net_addr::Ip, Error>
```

## net_tcp

net.tcp · [Source](../stdlib/net_tcp.tk)

```tick
pub struct Socket {
    handle: usize
}
pub struct Error {
    code: u8
}
pub fn connect(address: text): Result<Socket, Error>
pub fn connect_to(endpoint: net_addr::Endpoint): Result<Socket, Error>
pub fn listen(address: text): Result<Socket, Error>
pub fn listen_at(endpoint: net_addr::Endpoint): Result<Socket, Error>
pub fn local(socket: Socket): Result<net_addr::Endpoint, Error>
pub fn accept(listener: Socket): Result<Socket, Error>
pub fn receive(socket: Socket, buffer: mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
pub fn send(socket: Socket, buffer: u8[4096], count: usize, offset: usize = 0): Result<usize, Error>
pub fn send_all(socket: Socket, buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn close(socket: Socket): Result<void, Error>
pub fn timeout(socket: Socket, milliseconds: u32, receive: bool = true): Result<void, Error>
```

## net_udp

net.udp · [Source](../stdlib/net_udp.tk)

```tick
pub struct Socket {
    handle: usize
}
pub struct Error {
    code: u8
}
pub struct Datagram {
    count: usize
    source: net_addr::Endpoint
}
pub fn bind(specification: text): Result<Socket, Error>
pub fn connect(specification: text): Result<Socket, Error>
pub fn local(socket: Socket): Result<net_addr::Endpoint, Error>
pub fn receive_from(socket: Socket, buffer: mut u8[4096], count: usize = 4064, offset: usize = 0): Result<Datagram, Error>
pub fn receive(socket: Socket, buffer: mut u8[4096], count: usize = 4064, offset: usize = 0): Result<usize, Error>
pub fn send_to(socket: Socket, endpoint: net_addr::Endpoint, buffer: mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn send(socket: Socket, buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn close(socket: Socket): Result<void, Error>
pub fn timeout(socket: Socket, milliseconds: u32, receive: bool = true): Result<void, Error>
```

## net_http

net.http · [Source](../stdlib/net_http.tk)

```tick
pub use module(net_http_server) as server
pub struct Client {
    executable: text
    timeout_seconds: u32
    max_body: usize
    redirects: u8
    ca_file: text?
}
pub struct Response {
    status: u16
    headers: text
    body: text
}
pub struct Metadata {
    status: u16
    headers: text
}
pub struct Error {
    code: u8
    transport_status: i32
}
pub fn client(): Client
pub fn get(url: text): Result<Response, Error>
pub fn post(url: text, body: text, content_type: text = "text/plain; charset=utf-8"): Result<Response, Error>
pub fn request(config: Client, method: text, url: text, body: text?, headers: text[]): Result<Response, Error>
pub fn json_body(response: Response): Result<json::Value, json::Error>
pub fn request_bytes(config: Client, method: text, url: text, body: text?, headers: text[], output: mut u8[]): Result<Metadata, Error>
pub fn put_from(config: Client, url: text, source: text, headers: text[], output: mut u8[]): Result<Metadata, Error>
pub fn get_to(config: Client, url: text, destination: text, headers: text[]): Result<Metadata, Error>
pub fn get_many(config: Client, urls: text[], headers: text[], destination: mut Response[]): Result<usize, Error>
pub fn header(headers: text, name: text, occurrence: usize = 0): Result<text?, Error>
```

## net_http_server

net.http.server · [Source](../stdlib/net_http_server.tk)

```tick
pub struct Request {
    method: text
    target: text
    headers: text
    body_bytes: usize
}
pub struct Error {
    code: u8
}
pub fn read(socket: net_tcp::Socket, body: mut u8[], limit: usize = 16777216): Result<Request, Error>
pub fn read_next(socket: net_tcp::Socket, buffer: mut u8[4096], state: mut usize[2], body: mut u8[], limit: usize = 16777216): Result<Request, Error>
pub fn respond(socket: net_tcp::Socket, status: u16, body: text, content_type: text = "text/plain; charset=utf-8", head_only: bool = false): Result<void, Error>
pub fn reusable(request: Request): bool
pub fn reply(socket: net_tcp::Socket, status: u16, body: text, headers: text[], content_type: text = "text/plain; charset=utf-8", head_only: bool = false, keep_alive: bool = false): Result<void, Error>
pub fn begin_chunks(socket: net_tcp::Socket, status: u16, headers: text[], content_type: text = "application/octet-stream", keep_alive: bool = false): Result<void, Error>
pub fn chunk(socket: net_tcp::Socket, buffer: u8[4096], count: usize, offset: usize = 0): Result<void, Error>
pub fn end_chunks(socket: net_tcp::Socket): Result<void, Error>
```

## hw

CPU, RAM, storage, display adapters and sensors · [Source](../stdlib/hw.tk)

```tick
pub struct Error {
    code: u8
}
pub struct Cpu {
    vendor: text?
    model: text?
    architecture: text
    logical_cores: u32?
    physical_cores: u32?
    cpu0_khz: u64?
    sse2: bool
    avx_hardware: bool
    avx2_hardware: bool
    aes: bool
    sha: bool
    avx: bool
    avx2: bool
}
pub struct Memory {
    total: u64
    available: u64?
}
pub struct Storage {
    total: u64
    free: u64
    available: u64
}
pub struct Gpu {
    index: u32
    name: text?
    vendor: u32?
    device: u32?
    driver: text?
    vram: u64?
    available_vram: u64?
}
pub struct Battery {
    percent: u8?
    charging: bool?
}
pub fn cpu(): Result<Cpu, Error>
pub fn memory(): Result<Memory, Error>
pub fn storage(path: text = "."): Result<Storage, Error>
pub fn gpu(index: u32 = 0): Gpu?
pub fn gpu_list(destination: mut Gpu[], maximum_index: u32 = 63): Result<usize, Error>
pub fn battery(): Battery?
pub fn cpu_temperature_millicelsius(): i64?
```

## testing

Assertions and elapsed time · [Source](../stdlib/testing.tk)

```tick
pub fn check(condition: bool, label: text): bool
pub fn equal_i64(actual: i64, expected: i64, label: text): bool
pub fn equal_text(actual: text, expected: text, label: text): bool
pub fn equal_u64(actual: u64, expected: u64, label: text): bool
pub fn near_f64(actual: f64, expected: f64, tolerance: f64, label: text): bool
pub fn equal_bool(actual: bool, expected: bool, label: text): bool
pub fn expect_failure(failed: bool, label: text): bool
pub struct Measurement {
    iterations: u64
    elapsed_millis: u64
}
pub fn start(): u64?
pub fn measure(started: u64, iterations: u64): Measurement?
```

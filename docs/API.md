# Tick 1.0.0-beta.1 standard library

Use the [SDK guide](SDK.md) for error codes, limits, platform support and resource lifetimes. Set `TICK_STDLIB` to the absolute path of `stdlib`. Each section names its canonical `use std.name` import. A public `call` also accepts the import qualifier as its function name. Qualified record types use `.`. The signatures below omit implementation bodies.

[sys](#sys) · [mem_mmio](#mem_mmio) · [android](#android) · [sys_state](#sys_state) · [sys_interrupt](#sys_interrupt) · [mem_paging](#mem_paging) · [sys_pci](#sys_pci) · [sys_acpi](#sys_acpi) · [boot_limine](#boot_limine) · [sys_kernel](#sys_kernel) · [file](#file) · [files](#files) · [io](#io) · [stream](#stream) · [phys](#phys) · [phys_world](#phys_world) · [phys_rigid2](#phys_rigid2) · [phys_rigid3](#phys_rigid3) · [compress_deflate](#compress_deflate) · [archive_zip](#archive_zip) · [glide_animation](#glide_animation) · [glide_focus](#glide_focus) · [glide_input](#glide_input) · [tlgp_scene](#tlgp_scene) · [glide_motion](#glide_motion) · [math](#math) · [math_formula](#math_formula) · [text](#text) · [time](#time) · [task](#task) · [collections](#collections) · [sequence](#sequence) · [sync](#sync) · [random](#random) · [mem_address](#mem_address) · [mem_raw](#mem_raw) · [mem_mapping](#mem_mapping) · [mem](#mem) · [bits](#bits) · [bits_wide](#bits_wide) · [binary](#binary) · [binary_wide](#binary_wide) · [cpu](#cpu) · [cpu_native](#cpu_native) · [tlgp](#tlgp) · [tlgp_gpu](#tlgp_gpu) · [glide_app](#glide_app) · [glide_runner](#glide_runner) · [glide_theme](#glide_theme) · [glide_layout](#glide_layout) · [glide_navigation](#glide_navigation) · [glide_effects](#glide_effects) · [glide_dialogs](#glide_dialogs) · [glide_widgets](#glide_widgets) · [glide_gpu](#glide_gpu) · [tlgp_image](#tlgp_image) · [tlgp_font](#tlgp_font) · [tlgp_terminal](#tlgp_terminal) · [glide](#glide) · [glide_gld](#glide_gld) · [device](#device) · [bytes](#bytes) · [crypto](#crypto) · [sha512](#sha512) · [hex](#hex) · [base64](#base64) · [aes_gcm](#aes_gcm) · [entropy](#entropy) · [json](#json) · [toml](#toml) · [toml_value](#toml_value) · [net](#net) · [net_addr](#net_addr) · [net_core](#net_core) · [net_dns](#net_dns) · [net_tcp](#net_tcp) · [net_udp](#net_udp) · [net_scoped](#net_scoped) · [net_http](#net_http) · [net_http_fields](#net_http_fields) · [net_http_server](#net_http_server) · [hw](#hw) · [testing](#testing)

## Examples

### generics

[examples/generics.tk](../examples/generics.tk) — Build a typed pair and reverse a growable array.

```tick
use std.sequence as list
use std.text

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
    if not array_push(pairs, item) { return 2 }
    let pair = array_get(pairs, 0) else { return 3 }
    if not text.equal(pair.key, "Tick")  or  identity<i32>(pair.value) != 42 { return 4 }
    let mut values: u16[] = array_new()
    if not array_push(values, 7)  or  not array_push(values, 3) { return 5 }
    if not list.reverse<u16>(values) { return 6 }
    let first = list.first<u16>(values) else { return 7 }
    return if first == 3 { 0 } else { 8 }
}
```

### methods

[examples/methods.tk](../examples/methods.tk) — Read examples/hello.tk from the repository root and check a document prefix.

```tick
use std.file as fs
use std.text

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
    if page.starts_with()  or  not page.starts_with(prefix: "fn") { return 4 }
    let again = document.read() else error cause { return if cause.code == 6 { 0 } else { 5 } }
    return 6
}
```

### streams

[examples/streams.tk](../examples/streams.tk) — Read a UTF-8 path supplied as the first argument and compare the stream length.

```tick
use std.file
use std.text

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
use std.hw
use std.file
use std.collections as table
use std.json
use std.text
use std.toml

fn main(): i32 {
    let cpu = hw.cpu() else error cause { return 1 }
    let memory = hw.memory() else error cause { return 2 }
    let disk = hw.storage() else error cause { return 3 }
    let mut devices: hw.Gpu[] = array_new()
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
    let mut labels: table.Entry[] = array_new()
    let inserted = table.put(labels, "project", name) else error cause { return 10 }
    let label = table.get(labels, "project") else { return 11 }
    let mut encoded: u8[] = array_new()
    let _ = json.quote(label, encoded) else error cause { return 12 }
    let result = text_from_utf8(encoded) else { return 13 }
    print(result)
    return if inserted  and  text.equal(label, "Tick") { 0 } else { 14 }
}
```

### glide

[examples/glide.tk](../examples/glide.tk) — Render a Glide declaration to a PPM image or truecolor terminal.

```tick
use std.glide
use std.glide.gld as gld
use std.tlgp
use std.tlgp.image as image
use std.tlgp.terminal as terminal
use std.file
use std.text as strings

fn main(): i32 {
    let path = arg_at(0) else { return 1 }
    let output = arg_at(1) else { return 2 }
    let source = file(path) else error cause { return 3 }
    let size = tlgp.Size(360, 200)
    let mut widgets: glide.Widget[] = array_new()
    let mut actions: gld.Action[] = array_new()
    let _ = gld.parse(source, tlgp.Rect(0,0,size.width,size.height), widgets, actions) else error cause {
        print("GLD error {cause.code} near byte {cause.offset}")
        return 4
    }
    let mut state = glide.initial_state()
    let maybe_x = arg_at(2)
    let maybe_y = arg_at(3)
    let sx = maybe_x else { return draw(size,widgets,state,output) }
    let sy = maybe_y else { return 5 }
    let x = strings.parse_u64(sx) else error cause { return 5 }
    let y = strings.parse_u64(sy) else error cause { return 5 }
    if x >= u64(size.width) or y >= u64(size.height) { return 5 }
    let press = glide.dispatch(widgets,glide.Pointer(usize(x),usize(y),true),state)
    let release = glide.dispatch(widgets,glide.Pointer(usize(x),usize(y),false),press.state)
    state = release.state
    let id = release.activated else { return draw(size,widgets,state,output) }
    let action = gld.action(actions,id) else { return draw(size,widgets,state,output) }
    print(action)
    return draw(size,widgets,state,output)
}

fn draw(size: tlgp.Size, widgets: ref glide.Widget[], state: glide.State, path: text): i32 {
    let mut pixels: u8[] = array_new()
    if not tlgp.initialize(pixels,size) { return 6 }
    if not tlgp.clear(pixels,size,tlgp.rgb(14,17,25)) { return 7 }
    if not glide.render(pixels,size,widgets,state,glide.theme()) { return 8 }
    if strings.equal(path, "-") {
        if not terminal.present(pixels,size,80,25) { return 9 }
    } else {
        if not image.save_ppm(pixels,size,path) { return 9 }
    }
    return 0
}
```

### http

[examples/http.tk](../examples/http.tk) — Run without arguments to serve one request. Pass a URL to run the client.

```tick
use std.net
use std.net.tcp as net_tcp
use std.net.http as net_http
use std.text
use std.io

// With no URL, serve one local request. Otherwise fetch the given URL.
fn main(): i32 {
    let url = arg_at(0) else { return serve() }
    let provider = arg_at(1) else { return display(net.http.get(url)) }
    let headers: text[] = array_new()
    let client = net_http.Client(provider, 5, 65536, 0, arg_at(2))
    return display(net.http.request(client, "GET", url, none, headers))
}

fn display(result: Result<net_http.Response, net_http.Error>): i32 {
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

fn accept_one(listener: net_tcp.Socket): i32 {
    let local = net.tcp.local(listener) else error cause { return 5 }
    let port = text.format_u64(u64(local.port)) else error cause { return 6 }
    let line = text.concat(port, "\n") else { return 7 }
    let _ = io.write(line) else error cause { return 8 }
    let socket = net.tcp.accept(listener) else error cause { return 9 }
    let status = reply(socket)
    let _ = net.tcp.close(socket) else error cause { return 20 }
    return status
}

fn reply(socket: net_tcp.Socket): i32 {
    let _ = net.tcp.timeout(socket, 5000) else error cause { return 21 }
    let _ = net.tcp.timeout(socket, 5000, receive: false) else error cause { return 22 }
    let mut body: u8[] = array_new()
    let request = net.http.server.read(socket, body, 65536) else error cause { return 23 }
    let head = text.equal(request.method, "HEAD")
    let code: u16 = if head  or  text.equal(request.method, "GET") { 200 } else { 405 }
    let _ = net.http.server.respond(socket, code, "Tick", head_only: head) else error cause { return 24 }
    return 0
}
```

## sys

Arguments, environment, working directory and child processes · `use std.sys` · [Source](../stdlib/sys.tk)

```tick
use std.files
use std.stream

public struct Error {
    public code: u8
}
public struct Exit {
    public code: u32?
    public signal: u8?
}
public fn os(): text
public fn architecture(): text
public fn argument_count(): usize
public fn argument(index: usize): text?
public fn process_id(): u32?
public fn run(program: text, arguments: ref text[]): i32?
public fn execute(program: text, arguments: ref text[]): Result<i32, Error>
public fn spawn(program: text, arguments: ref text[], child: ref mut usize[1]): Result<void, Error>
public fn wait(child: ref mut usize[1]): Result<Exit, Error>
public fn wait_if_open(child: ref mut usize[1])
public fn terminate(child: ref mut usize[1]): Result<void, Error>
public fn cwd(): Result<text, Error>
public fn chdir(path: text): Result<void, Error>
public fn read_text(path: text, max_bytes: usize): text?
public fn write_text(path: text, value: text): bool
public fn environment(key: text): text?
```

## mem_mmio

Exact-width device register views · `use std.mem.mmio` · [Source](../stdlib/mem_mmio.tk)

```tick
use std.mem.raw

public struct Register8 {
    words: raw.Words8
    readable: bool

    public fn read(self): u8? {
        if not self.readable { return none }
        let view = self.words
        return view.read(0)
    }

    public fn write(self, value: u8): bool {
        let view = self.words
        return view.write(0,value)
    }
}
public fn register8(region: raw.Region, offset: usize, readable: bool = true, writable: bool = false): Register8?
public struct Register16 {
    words: raw.Words16
    readable: bool

    public fn read(self): u16? {
        if not self.readable { return none }
        let view = self.words
        return view.read(0)
    }

    public fn write(self, value: u16): bool {
        let view = self.words
        return view.write(0,value)
    }
}
public fn register16(region: raw.Region, offset: usize, readable: bool = true, writable: bool = false): Register16?
public struct Register32 {
    words: raw.Words32
    readable: bool

    public fn read(self): u32? {
        if not self.readable { return none }
        let view = self.words
        return view.read(0)
    }

    public fn write(self, value: u32): bool {
        let view = self.words
        return view.write(0,value)
    }
}
public fn register32(region: raw.Region, offset: usize, readable: bool = true, writable: bool = false): Register32?
public struct Register64 {
    words: raw.Words64
    readable: bool

    public fn read(self): u64? {
        if not self.readable { return none }
        let view = self.words
        return view.read(0)
    }

    public fn write(self, value: u64): bool {
        let view = self.words
        return view.write(0,value)
    }
}
public fn register64(region: raw.Region, offset: usize, readable: bool = true, writable: bool = false): Register64?
```

## android

Native Android activity and permission queries · `use std.android` · [Source](../stdlib/android.tk)

```tick
public fn supported(): bool
public fn camera(): i32
public fn microphone(): i32
public fn location(): i32
public fn notifications(): i32
public fn api_level(): i32?
public fn permission_granted(kind: i32): bool
```

## sys_state

Zero-initialized atomic kernel state cells · `use std.sys.state` · [Source](../stdlib/sys_state.tk)

```tick
use std.mem.raw

public struct Cell {
    region: raw.Region

    public fn load(self): u64? {
        let memory = self.region
        return memory.atomic_load64(0)
    }

    public fn exchange(self, value: u64): u64? {
        let memory = self.region
        return memory.atomic_exchange64(0,value)
    }

    public fn add(self, value: u64): u64? {
        let memory = self.region
        return memory.atomic_add64(0,value)
    }

    public fn compare_exchange(self, expected: u64, desired: u64): u64? {
        let memory = self.region
        return memory.atomic_cas64(0,expected,desired)
    }
}
public fn cell(index: usize): Cell?
```

## sys_interrupt

Initial ring-0 interrupt adapter · `use std.sys.interrupt` · [Source](../stdlib/sys_interrupt.tk)

```tick
public fn install(): bool
public fn exception(vector: u64): bool
public fn has_error_code(vector: u64): bool
public fn breakpoint()
```

## mem_paging

Checked AMD64 page-table entry encoding · `use std.mem.paging` · [Source](../stdlib/mem_paging.tk)

```tick
use std.mem.address

public struct Indices {
    public pml5: u16
    public pml4: u16
    public pdpt: u16
    public pd: u16
    public pt: u16
    public offset: u16
}
public fn indices(value: u64, width: u8 = 48): Indices?
public fn page_entry(physical: u64, width: u8, writable: bool = false, user: bool = false, executable: bool = true, nx_supported: bool = false): u64?
public fn page_address(entry: u64, width: u8): address.Physical?
```

## sys_pci

Checked legacy PCI address and identity encoding · `use std.sys.pci` · [Source](../stdlib/sys_pci.tk)

```tick
public fn config_address(bus: u8, device: u8, function: u8, offset: u16 = 0): u32?
public struct Identity {
    public vendor: u16
    public device: u16
}
public fn identity(word: u32): Identity?
```

## sys_acpi

Bounded ACPI root and SDT validation · `use std.sys.acpi` · [Source](../stdlib/sys_acpi.tk)

```tick
use std.mem.raw

public struct Header {
    public signature: u32
    public size: u32
    public revision: u8
}
public fn header(region: raw.Region): Header?
public struct Root {
    public revision: u8
    public rsdt: u32
    public xsdt: u64
}
public fn root(region: raw.Region): Root?
```

## boot_limine

Borrowed Limine boot memory map and framebuffer · `use std.boot.limine` · [Source](../stdlib/boot_limine.tk)

```tick
use std.mem.raw

public struct MemoryEntry {
    base: u64
    size: u64
    kind: u64

    public fn address(self): u64 { return self.base }
    public fn length(self): u64 { return self.size }
    public fn type_id(self): u64 { return self.kind }
    public fn usable(self): bool { return self.kind == 0 }
}
public struct MemoryMap {
    entries: raw.Words64

    public fn length(self): usize {
        let entries = self.entries
        return entries.length()
    }

    public fn entry(self, index: usize): MemoryEntry? {
        let entries = self.entries
        let pointer = entries.read(index) else { return none }
        let data = raw.assume_mapped(usize(pointer),24) else { return none }
        let base = data.read64(0) else { return none }
        let size = data.read64(8) else { return none }
        let kind = data.read64(16) else { return none }
        let _end = checked_add(base,size) else { return none }
        return some(MemoryEntry(base,size,kind))
    }
}
public fn memory_map(): MemoryMap?
public fn direct_map_offset(): u64?
public struct Framebuffer {
    pixels: raw.Words32
    columns: usize
    rows: usize
    stride: usize
    red: u8
    green: u8
    blue: u8

    public fn width(self): usize { return self.columns }
    public fn height(self): usize { return self.rows }

    public fn pixel(self, x: usize, y: usize, red: u8, green: u8, blue: u8): bool {
        if x >= self.columns or y >= self.rows { return false }
        let row = checked_mul(y,self.stride) else { return false }
        let index = checked_add(row,x) else { return false }
        let color = place(red,self.red) | place(green,self.green) | place(blue,self.blue)
        let pixels = self.pixels
        return pixels.write(index,color)
    }
}
public fn framebuffer(index: usize = 0): Framebuffer?
public fn rsdp_physical(): u64?
```

## sys_kernel

Explicit trusted x86-64 kernel primitives · `use std.sys.kernel` · [Source](../stdlib/sys_kernel.tk)

```tick
public fn supported(): bool
public fn flags(): u64
public fn interrupts_enabled(): bool
public fn irq_save(): u64
public fn irq_restore(previous: u64)
public fn port_read8(port: u16): u8
public fn port_read16(port: u16): u16
public fn port_read32(port: u16): u32
public fn port_write8(port: u16, value: u8)
public fn port_write16(port: u16, value: u16)
public fn port_write32(port: u16, value: u32)
public fn fault_address(): usize
public fn invalidate_page(address: usize)
public fn pause()
public fn halt()
```

## file

UTF-8 files, paths, directories and owned streams · `use std.file` · [Source](../stdlib/file.tk)

```tick
use std.stream
use std.text as strings

public struct Error {
    public code: u8
}
public fn read_only(): u8
public fn truncate(): u8
public fn append_mode(): u8
public fn from_start(): usize
public fn from_current(): usize
public fn from_end(): usize
public fn bytes(path: text, destination: ref mut u8[], max_bytes: usize = 18446744073709551615): Result<usize, Error>
public fn call(path: text, max_bytes: usize = 18446744073709551615): Result<text, Error>
public fn write(path: text, data: text): Result<void, Error>
public fn append(path: text, data: text): Result<void, Error>
public fn exists(path: text): Result<bool, Error>
public fn size(path: text): Result<usize, Error>
public fn mkdir(path: text): Result<void, Error>
public fn mkdir_private(path: text): Result<void, Error>
public fn join(parent: text, name: text): Result<text, Error>
public fn rmdir(path: text): Result<void, Error>
public fn remove(path: text): Result<void, Error>
public fn rename(source: text, destination: text): Result<void, Error>
public fn copy(source: text, destination: text): Result<void, Error>
public fn open(path: text, slot: ref mut usize[1], mode: u8 = 0): Result<void, Error>
public fn read(slot: ref mut usize[1], max_bytes: usize = 18446744073709551615): Result<text, Error>
public fn read_stream(slot: ref mut usize[1], buffer: ref mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
public fn write_stream(slot: ref mut usize[1], buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn seek(slot: ref mut usize[1], offset: i64, origin: usize = 0): Result<usize, Error>
public fn flush(slot: ref mut usize[1]): Result<void, Error>
public fn close(slot: ref mut usize[1]): Result<void, Error>
public fn close_if_open(slot: ref mut usize[1])
public fn list(path: text, names: ref mut text[], limit: usize = 65536): Result<usize, Error>
public fn position(slot: ref mut usize[1]): Result<usize, Error>
public fn write_text(slot: ref mut usize[1], value: text): Result<void, Error>
public fn read_exact(slot: ref mut usize[1], buffer: ref mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn read_into(slot: ref mut usize[1], destination: ref mut u8[], max_bytes: usize = 18446744073709551615): Result<usize, Error>
public fn write_region(slot: ref mut usize[1], source: ref u8[], start: usize, end: usize): Result<void, Error>
public fn write_bytes(path: text, source: ref u8[]): Result<void, Error>
public fn append_bytes(path: text, source: ref u8[]): Result<void, Error>
```

## files

Compatible whole-file helpers · `use std.files` · [Source](../stdlib/files.tk)

```tick
use std.stream

public fn read_array(path: text, max_bytes: usize, destination: ref mut u8[]): bool
public fn read_text(path: text, max_bytes: usize): text?
public fn write_text(path: text, value: text): bool
public fn read_bytes(path: text, destination: ref mut u8[4096]): usize?
public fn write_bytes(path: text, buffer: ref u8[4096], count: usize): bool
public fn write_array(path: text, bytes: ref u8[]): bool
```

## io

Standard input, output and error streams · `use std.io` · [Source](../stdlib/io.tk)

```tick
use std.stream

public struct Error {
    public code: u8
}
public fn read(buffer: ref mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
public fn write_bytes(buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn write_error_bytes(buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn write(value: text): Result<void, Error>
public fn write_error(value: text): Result<void, Error>
public fn read_line(buffer: ref mut u8[2048], state: ref mut usize[2], limit: usize = 1048576): Result<text?, Error>
public fn read_exact(buffer: ref mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn read_all(destination: ref mut u8[], limit: usize = 16777216): Result<usize, Error>
```

## stream

Internal checked descriptor transfer helpers · `use std.stream` · [Source](../stdlib/stream.tk)

```tick
public fn encode_path(path: text, name: ref mut u8[4096]): bool
public fn encode_path_at(path: text, name: ref mut u8[4096], offset: usize, capacity: usize): bool
public fn write_text(fd: usize, value: text, standard: bool): bool
public fn write_all(fd: usize, buffer: ref u8[4096], offset: usize, count: usize, standard: bool): bool
public fn read_all(fd: usize, limit: usize, destination: ref mut u8[], standard: bool = false): u8
public fn read_exact(fd: usize, buffer: ref mut u8[4096], offset: usize, count: usize, standard: bool): u8
```

## phys

SI quantities, physical formulas and analytic spring motion · `use std.phys` · [Source](../stdlib/phys.tk)

```tick
use std.math

public struct Spring {
    public position: f64
    public velocity: f64
}
public fn spring(position: f64, velocity: f64 = 0.0): Spring
public fn critical_step(state: Spring, target_value: f64, frequency: f64, seconds: f64): Spring?
public fn force(mass: f64, acceleration: f64): f64?
public fn acceleration(force_value: f64, mass: f64): f64?
public struct Mass {
    public kilograms: f64
}
public struct Acceleration {
    public metres_per_second_squared: f64
}
public struct Force {
    public newtons: f64
}
public fn force_si(mass: Mass, acceleration_value: Acceleration): Force?
public fn acceleration_si(force_value: Force, mass: Mass): Acceleration?
public fn spring_step(state: Spring,target_value: f64,frequency: f64,damping: f64,seconds: f64): Spring?
public fn kinetic_energy(mass: f64,speed: f64): f64?
public fn momentum(mass: f64,velocity: f64): f64?
public fn displacement(velocity: f64,acceleration_value: f64,seconds: f64): f64?
public fn final_velocity(velocity: f64,acceleration_value: f64,seconds: f64): f64?
```

## phys_world

Planar and spatial translational collision simulation · `use std.phys.world` · [Source](../stdlib/phys_world.tk)

```tick
use std.math

public struct Body {
    public position: math.Vec3
    public velocity: math.Vec3
    public force: math.Vec3
    public half: math.Vec3
    public radius: f64
    public inverse_mass: f64
    public restitution: f64
    public friction: f64
    public shape: u8
}
public struct Contact {
    public normal: math.Vec3
    public depth: f64
}
public struct Config {
    public gravity: math.Vec3
    public planar: bool
    public substeps: u32
    public iterations: u32
}
public fn config(gravity: math.Vec3,planar: bool = false,substeps: u32 = 4,iterations: u32 = 4): Config
public fn sphere(position: math.Vec3,radius: f64,mass: f64,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn box(position: math.Vec3,half: math.Vec3,mass: f64,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn contact(a: Body,b: Body,planar: bool = false): Contact?
public struct Pair {
    public a: Body
    public b: Body
}
public fn impulse(body: Body,value: math.Vec3,planar: bool = false): Body?
public fn step(bodies: ref mut Body[],options: Config,seconds: f64): bool
```

## phys_rigid2

Angular planar rigid bodies and distance joints · `use std.phys.rigid2` · [Source](../stdlib/phys_rigid2.tk)

```tick
use std.math

public struct Body {
    public position: math.Vec2
    public velocity: math.Vec2
    public force: math.Vec2
    public angle: f64
    public angular_velocity: f64
    public torque: f64
    public half: math.Vec2
    public radius: f64
    public inverse_mass: f64
    public inverse_inertia: f64
    public restitution: f64
    public friction: f64
    public shape: u8
}
public struct Contact {
    public normal: math.Vec2
    public point: math.Vec2
    public depth: f64
}
public struct Pair {
    public a: Body
    public b: Body
}
public struct Joint {
    public a: usize
    public b: usize
    public anchor_a: math.Vec2
    public anchor_b: math.Vec2
    public length: f64
}
public struct Config {
    public gravity: math.Vec2
    public substeps: u32
    public iterations: u32
}
public fn config(gravity: math.Vec2,substeps: u32 = 4,iterations: u32 = 8): Config
public fn circle(position: math.Vec2,radius: f64,mass: f64,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn box(position: math.Vec2,half: math.Vec2,mass: f64,angle: f64 = 0.0,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn contact(a: Body,b: Body): Contact?
public fn impulse(b: Body,value: math.Vec2,point: math.Vec2): Body?
public fn joint(a: usize,b: usize,anchor_a: math.Vec2,anchor_b: math.Vec2,length: f64): Joint?
public fn step(bodies: ref mut Body[],joints: ref Joint[],options: Config,seconds: f64): bool
```

## phys_rigid3

Spatial angular rigid bodies and distance joints · `use std.phys.rigid3` · [Source](../stdlib/phys_rigid3.tk)

```tick
use std.math

public struct Body {
    public position: math.Vec3
    public velocity: math.Vec3
    public force: math.Vec3
    public orientation: math.Quaternion
    public angular_velocity: math.Vec3
    public torque: math.Vec3
    public half: math.Vec3
    public radius: f64
    public inverse_mass: f64
    public inverse_inertia: math.Vec3
    public restitution: f64
    public friction: f64
    public shape: u8
}
public struct Contact {
    public normal: math.Vec3
    public point: math.Vec3
    public depth: f64
}
public struct Pair {
    public a: Body
    public b: Body
}
public struct Joint {
    public a: usize
    public b: usize
    public anchor_a: math.Vec3
    public anchor_b: math.Vec3
    public length: f64
}
public struct Config {
    public gravity: math.Vec3
    public substeps: u32
    public iterations: u32
}
public fn config(gravity: math.Vec3,substeps: u32 = 4,iterations: u32 = 8): Config
public fn sphere(position: math.Vec3,radius: f64,mass: f64,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn box(position: math.Vec3,half: math.Vec3,mass: f64,orientation: math.Quaternion? = none,restitution: f64 = 0.0,friction: f64 = 0.5): Body?
public fn contact(a: Body,b: Body): Contact?
public fn impulse(b: Body,value: math.Vec3,point: math.Vec3): Body?
public fn joint(a: usize,b: usize,anchor_a: math.Vec3,anchor_b: math.Vec3,length: f64): Joint?
public fn step(bodies: ref mut Body[],joints: ref Joint[],options: Config,seconds: f64): bool
```

## compress_deflate

Raw DEFLATE compression and decompression · `use std.compress.deflate` · [Source](../stdlib/compress_deflate.tk)

```tick
public fn decompress(data: ref u8[],begin: usize,end: usize,out: ref mut u8[],limit: usize = 67108864): bool
public fn compress(data: ref u8[],out: ref mut u8[]): bool
```

## archive_zip

Bounded ZIP32 stored and compressed entries, CRC-32 · `use std.archive.zip` · [Source](../stdlib/archive_zip.tk)

```tick
use std.binary
use std.bytes
use std.text as strings
use std.compress.deflate

public struct Entry {
    public name: text
    public offset: usize
    public size: usize
    public crc32: u32
    public header: usize
    public packed_size: usize
    public method: u16
}
public fn valid_name(name: text): bool
public fn directory_name(name: text): bool
public fn crc32(data: ref u8[]): u32
public fn add(out: ref mut u8[],entries: ref mut Entry[],name: text,data: ref u8[],compress: bool = false): bool
public fn finish(out: ref mut u8[],entries: ref Entry[]): bool
public fn read(data: ref u8[],entries: ref mut Entry[]): bool
public fn extract(data: ref u8[],entry: Entry,out: ref mut u8[]): bool
```

## glide_animation

Keyframes, easing, playback, transforms and elastic interactions · `use std.glide.animation` · [Source](../stdlib/glide_animation.tk)

```tick
use std.math
use std.phys
use std.glide
use std.tlgp

public fn linear(): u8
public fn ease_in(): u8
public fn ease_out(): u8
public fn ease_in_out(): u8
public fn smooth(): u8
public fn easing(kind: u8,fraction: f64): f64?
public struct Keyframe {
    public seconds: f64
    public value: f64
    public curve: u8
}
public fn sample(frames: ref Keyframe[],seconds: f64): f64?
public struct Playback {
    public time: f64
    public duration: f64
    public speed: f64
    public mode: u8
    public running: bool
}
public fn once(): u8
public fn repeat(): u8
public fn ping_pong(): u8
public fn playback(duration: f64,mode: u8 = 0,speed: f64 = 1.0): Playback?
public fn tick(clock: Playback,seconds: f64): Playback?
public fn playhead(clock: Playback): f64
public struct Transform {
    public scale_x: f64
    public scale_y: f64
    public offset_x: f64
    public offset_y: f64
    public opacity: f64
}
public fn identity(): Transform
public fn apply(widget: glide.Widget,t: Transform): glide.Widget?
public struct Interaction {
    public id: usize
    public scale_x: phys.Spring
    public scale_y: phys.Spring
    public offset_x: phys.Spring
    public offset_y: phys.Spring
}
public struct Drag {
    public captured: usize?
    public start_x: f64
    public start_y: f64
    public current_x: f64
    public current_y: f64
}
public fn pointer(): Drag
public fn pointer_update(old: Drag,state: glide.State,x: f64,y: f64): Drag
public fn idle(id: usize): Interaction
public fn interaction(widget: glide.Widget,state: glide.State,drag: Drag,old: Interaction,seconds: f64): Interaction
public fn transform(value: Interaction): Transform
public fn advance(widgets: ref glide.Widget[],state: glide.State,drag: Drag,items: ref mut Interaction[],seconds: f64): bool
```

## glide_focus

Keyboard focus traversal and activation · `use std.glide.focus` · [Source](../stdlib/glide_focus.tk)

```tick
use std.glide
use std.tlgp.gpu as gpu

public struct Focus {
    public id: usize?
    public shift: bool
    public keyboard: bool
}
public struct ResultState {
    public focus: Focus
    public activated: usize?
}
public fn initial(): Focus
public fn pick(widgets: ref glide.Widget[],id: usize): glide.Widget?
public fn next(widgets: ref glide.Widget[],current: usize?,reverse: bool = false): usize?
public fn handle(widgets: ref glide.Widget[],state: Focus,event: gpu.Event,pointer: glide.State): ResultState
```

## glide_input

Bounded Unicode scalar text editing · `use std.glide.input` · [Source](../stdlib/glide_input.tk)

```tick
use std.text as strings
use std.tlgp.gpu as gpu

public struct Editor {
    public value: text
    public cursor: usize
    public anchor: usize
    public limit: usize
}
public fn editor(value: text,limit: usize = 4096): Editor?
public fn select(e: Editor,anchor: usize,cursor: usize): Editor?
public fn replace_selection(e: Editor,insert: text): Editor?
public fn backspace(e: Editor): Editor?
public fn delete_forward(e: Editor): Editor?
public fn move_cursor(e: Editor,position: usize,extend: bool): Editor?
public fn event(e: Editor,value: gpu.Event,shift: bool = false): Editor?
public fn display(e: Editor): text?
public fn selected_text(e: Editor): text?
public fn select_all(e: Editor): Editor?
```

## tlgp_scene

Indexed lit meshes, CPU and native GPU depth testing · `use std.tlgp.scene` · [Source](../stdlib/tlgp_scene.tk)

```tick
use std.tlgp
use std.tlgp.gpu as gpu
use std.math

public struct Camera {
    public position: math.Vec3
    public right: math.Vec3
    public up: math.Vec3
    public forward: math.Vec3
    public focal: f64
    public near: f64
    public far: f64
}
public struct Triangle {
    public a: math.Vec3
    public b: math.Vec3
    public c: math.Vec3
    public color: tlgp.Color
}
public struct ScreenVertex {
    public x: f64
    public y: f64
    public reciprocal_depth: f64
}
public fn look_at(position: math.Vec3,target_value: math.Vec3,up: math.Vec3,fov_degrees: f64 = 60.0,near: f64 = 0.1,far: f64 = 1000.0): Camera?
public fn project(camera: Camera,size: tlgp.Size,point: math.Vec3): ScreenVertex?
public fn clear(pixels: ref mut u8[],depth: ref mut f64[],size: tlgp.Size,color: tlgp.Color): bool
public fn draw(pixels: ref mut u8[],depth: ref mut f64[],size: tlgp.Size,camera: Camera,triangle: Triangle): bool
public fn face_normal(triangle: Triangle): math.Vec3?
public fn draw_gpu(window: gpu.Window,camera: Camera,triangle: Triangle): bool
public struct Face {
    public a: usize
    public b: usize
    public c: usize
    public color: tlgp.Color
}
public struct Transform {
    public translation: math.Vec3
    public rotation: math.Quaternion
    public scale: math.Vec3
}
public struct Light {
    public direction: math.Vec3
    public ambient: f64
    public intensity: f64
}
public fn identity(): Transform
public fn transform_point(t: Transform,v: math.Vec3): math.Vec3?
public fn light(direction: math.Vec3,ambient: f64 = 0.2,intensity: f64 = 0.8): Light?
public fn draw_mesh_gpu(window: gpu.Window,camera: Camera,vertices: ref math.Vec3[],faces: ref Face[],transform: Transform,sun: Light): bool
public fn draw_mesh(pixels: ref mut u8[],depth: ref mut f64[],size: tlgp.Size,camera: Camera,vertices: ref math.Vec3[],faces: ref Face[],transform: Transform,sun: Light): bool
```

## glide_motion

Time-based spring animation of Glide widget interactions · `use std.glide.motion` · [Source](../stdlib/glide_motion.tk)

```tick
use std.glide
use std.phys
use std.math
use std.tlgp

public struct Motion {
    public id: usize
    public scale: phys.Spring
}
public fn update(widget: glide.Widget, state: glide.State, previous: Motion, seconds: f64): Motion
public fn transform(widget: glide.Widget, motion: Motion): glide.Widget
public fn advance(widgets: ref glide.Widget[], state: glide.State, motions: ref mut Motion[], seconds: f64): bool
public fn idle(id: usize): Motion
public struct Reveal {
    public slide: phys.Spring
    public idle_seconds: f64
}
public fn reveal(visible: bool = true): Reveal
public fn advance_reveal(old: Reveal, seconds: f64, auto_hide: bool, engaged: bool, reduced_motion: bool = false, delay: f64 = 0.45): Reveal?
public fn reveal_offset(state: Reveal, travel: f64): f64?
```

## math

Numeric functions and checked integer arithmetic · `use std.math` · [Source](../stdlib/math.tk)

```tick
public extern "C" fn sqrt(value: f64): f64
public extern "C" fn cbrt(value: f64): f64
public extern "C" fn pow(base: f64, exponent: f64): f64
public extern "C" fn sin(radians: f64): f64
public extern "C" fn cos(radians: f64): f64
public extern "C" fn tan(radians: f64): f64
public extern "C" fn asin(value: f64): f64
public extern "C" fn acos(value: f64): f64
public extern "C" fn atan(value: f64): f64
public extern "C" fn atan2(y: f64, x: f64): f64
public extern "C" fn exp(value: f64): f64
public extern "C" fn exp2(value: f64): f64
public extern "C" fn log(value: f64): f64
public extern "C" fn log2(value: f64): f64
public extern "C" fn log10(value: f64): f64
public extern "C" fn floor(value: f64): f64
public extern "C" fn ceil(value: f64): f64
public extern "C" fn trunc(value: f64): f64
public extern "C" fn round(value: f64): f64
public extern "C" fn hypot(x: f64, y: f64): f64
public extern "C" fn fmin(left: f64, right: f64): f64
public extern "C" fn fmax(left: f64, right: f64): f64
public extern "C" fn copysign(magnitude: f64, sign: f64): f64
public fn pi(): f64
public fn e(): f64
public fn radians(degrees: f64): f64
public fn degrees(radians: f64): f64
public fn clamp_f64(value: f64, minimum: f64, maximum: f64): f64?
public fn lerp(start: f64, end: f64, fraction: f64): f64
public fn abs_f64(value: f64): f64
public fn sqrt_f64(value: f64): f64?
public fn min_i64(left: i64, right: i64): i64
public fn max_i64(left: i64, right: i64): i64
public fn clamp_i64(value: i64, min: i64, max: i64): i64?
public fn abs_i64(value: i64): i64?
public fn gcd(left: u64, right: u64): u64
public fn lcm(left: u64, right: u64): u64?
public fn pow_u64(base: u64, exponent: u32): u64?
public fn isqrt(value: u64): u64
public fn pow_f64(base: f64, exponent: i32): f64?
public fn hypot_f64(left: f64, right: f64): f64?
public fn finite_f64(value: f64): bool
public fn rectangle_area(width: f64, height: f64): f64?
public fn triangle_area(base: f64, height: f64): f64?
public fn circle_area(radius: f64): f64?
public fn circle_perimeter(radius: f64): f64?
public fn percentage_of(value: f64, percent: f64): f64?
public fn percent_change(before: f64, after: f64): f64?
public fn distance_2d(x1: f64, y1: f64, x2: f64, y2: f64): f64?
public fn smoothstep(start: f64, end: f64, value: f64): f64?
public struct Statistics {
    public count: usize
    public mean: f64
    public variance: f64
}
public fn statistics(values: ref f64[]): Statistics?
public fn pythagoras(a: f64, b: f64): f64?
public fn solve_linear(a: f64, b: f64): f64?
public struct Vec2 {
    public x: f64
    public y: f64
}
public struct Vec3 {
    public x: f64
    public y: f64
    public z: f64
}
public fn vec2_add(a: Vec2,b: Vec2): Vec2
public fn vec2_sub(a: Vec2,b: Vec2): Vec2
public fn vec2_scale(a: Vec2,s: f64): Vec2
public fn vec2_dot(a: Vec2,b: Vec2): f64
public fn vec2_length(a: Vec2): f64
public fn vec3_add(a: Vec3,b: Vec3): Vec3
public fn vec3_sub(a: Vec3,b: Vec3): Vec3
public fn vec3_scale(a: Vec3,s: f64): Vec3
public fn vec3_dot(a: Vec3,b: Vec3): f64
public fn vec3_cross(a: Vec3,b: Vec3): Vec3
public fn vec3_length(a: Vec3): f64
public fn vec3_finite(a: Vec3): bool
public fn vec3_normalize(a: Vec3): Vec3?
public struct RealRoots {
    public first: f64
    public second: f64
}
public fn solve_quadratic(a: f64,b: f64,c: f64): RealRoots?
public fn sphere_volume(radius: f64): f64?
public fn distance_3d(a: Vec3,b: Vec3): f64?
public fn polynomial(coefficients: ref f64[],x: f64): f64?
public fn polynomial_derivative(coefficients: ref f64[],x: f64): f64?
public fn approximately(a: f64,b: f64,absolute: f64 = 0.000000001,relative: f64 = 0.000000001): bool
public fn quadratic_check(a: f64,b: f64,c: f64,root: f64,tolerance: f64 = 0.000000001): bool
public struct Quaternion {
    public x: f64
    public y: f64
    public z: f64
    public w: f64
}
public fn quaternion_identity(): Quaternion
public fn quaternion_normalize(q: Quaternion): Quaternion?
public fn quaternion_axis(axis: Vec3,angle: f64): Quaternion?
public fn quaternion_mul(a: Quaternion,b: Quaternion): Quaternion
public fn quaternion_rotate(q: Quaternion,v: Vec3): Vec3?
public fn quaternion_slerp(a: Quaternion,b: Quaternion,t: f64): Quaternion?
```

## math_formula

Exact integer polynomial identities and symbolic derivatives · `use std.math.formula` · [Source](../stdlib/math_formula.tk)

```tick
use std.sequence

public fn coefficients(output: ref mut i64[],values: i64...): bool
public fn equal(a: ref i64[],b: ref i64[]): bool?
public fn add(a: ref i64[],b: ref i64[],output: ref mut i64[]): bool
public fn multiply(a: ref i64[],b: ref i64[],output: ref mut i64[]): bool
public fn derivative(values: ref i64[],output: ref mut i64[]): bool
public fn evaluate(values: ref i64[],x: i64): i64?
```

## text

UTF-8 bytes, Unicode scalars and decimal conversion · `use std.text` · [Source](../stdlib/text.tk)

```tick
use std.mem

public struct Error {
    public code: u8
    public offset: usize
}
public fn starts_with(value: text, prefix: text): bool
public fn ends_with(value: text, suffix: text): bool
public fn find(value: text, needle: text): usize?
public fn slice_bytes(value: text, start: usize, end: usize): text?
public fn concat(left: text, right: text): text?
public fn scalar_at(value: text, start: usize): u32?
public fn scalar_count(value: text): usize
public fn equal(left: text, right: text): bool
public fn is_whitespace(scalar: u32): bool
public struct Scalar {
    public value: u32
    public next: usize
}
public fn next_scalar(value: text, start: usize): Scalar?
public fn scalar_offset(value: text, index: usize): usize?
public fn slice_scalars(value: text, start: usize, end: usize): text?
public fn append_bytes(destination: ref mut u8[], value: text): Result<void, Error>
public fn push_scalar(destination: ref mut u8[], scalar: u32): Result<void, Error>
public fn valid_utf8(bytes: ref u8[]): bool
public fn split(value: text, separator: text, destination: ref mut text[]): Result<usize, Error>
public fn join(parts: ref text[], separator: text): Result<text, Error>
public fn parse_u64_span(value: text, start: usize, end: usize): Result<u64, Error>
public fn parse_u64(value: text): Result<u64, Error>
public fn parse_i64_span(value: text, start: usize, end: usize): Result<i64, Error>
public fn parse_i64(value: text): Result<i64, Error>
public fn format_u64(value: u64): Result<text, Error>
public fn format_i64(value: i64): Result<text, Error>
public fn trim(value: text): text?
public fn replace(value: text, needle: text, replacement: text): text?
```

## time

Monotonic time, durations and UTC · `use std.time` · [Source](../stdlib/time.tk)

```tick
public fn monotonic_millis(): u64?
public fn sleep_millis(duration: u32): bool
public fn unix_seconds(): i64?
public struct Duration {
    public milliseconds: u64
}
public struct Deadline {
    public clock_millis: u64
}
public struct Utc {
    public year: u16
    public month: u8
    public day: u8
    public hour: u8
    public minute: u8
    public second: u8
}
public struct Error {
    public code: u8
}
public fn millis(value: u64): Duration
public fn seconds(value: u64): Result<Duration, Error>
public fn deadline(delay: Duration): Result<Deadline, Error>
public fn remaining(deadline: Deadline): Result<Duration, Error>
public fn sleep(duration: Duration): Result<void, Error>
public fn leap_year(year: u16): bool
public fn timestamp(utc: Utc): Result<i64, Error>
public fn utc(seconds: i64): Result<Utc, Error>
public fn parse_utc(value: text): Result<i64, Error>
public fn format_utc(seconds: i64): Result<text, Error>
public fn frame_delta(previous_ms: u64, now_ms: u64, limit_ms: u64): u64
public fn next_frame(deadline_ms: u64, now_ms: u64, period_ms: u64): u64?
```

## task

Cooperative native task executor and cancellation · `use std.task` · [Source](../stdlib/task.tk)

```tick
use std.time

public struct Frame {
    public pc: u32
    public a: u64
    public b: u64
    public c: u64
    public d: u64
    public e: u64
    public f: u64
    public g: u64
    public h: u64
    public i: u64
    public j: u64
    public k: u64
    public l: u64
    public m: u64
    public n: u64
    public o: u64
    public p: u64
}
public struct Awaitable {
    kind: u8
    milliseconds: u32
    dependency: usize?
    poll: fn(Frame,u64): Step
    initial: Frame
}
public type Timer = Awaitable
public struct Step {
    frame: Frame
    status: u8
    delay: u32
    value: i32
    dependency: usize?
    resume_slot: u8
    child: Awaitable?
}
public struct Task {
    poll: fn(Frame,u64): Step
    frame: Frame
    status: u8
    wake: u64
    value: i32
    dependency: usize?
    resume_slot: u8
    owns_dependency: bool
}
public struct Outcome {
    public status: u8
    public value: i32
}
public struct Error {
    public code: u8
}
public fn frame(pc: u32 = 0,a: u64 = 0,b: u64 = 0,c: u64 = 0,d: u64 = 0,e: u64 = 0,f: u64 = 0,g: u64 = 0,h: u64 = 0,i: u64 = 0,j: u64 = 0,k: u64 = 0,l: u64 = 0,m: u64 = 0,n: u64 = 0,o: u64 = 0,p: u64 = 0): Frame
public fn pending(): u8
public fn completed(): u8
public fn failed(): u8
public fn canceled(): u8
public fn suspend(next: Frame, milliseconds: u32 = 0): Step
public fn ready(value: i32 = 0): Step
public fn fail(code: i32): Step
public fn spawn_with_frame(tasks: ref mut Task[], poll: fn(Frame,u64): Step, initial: Frame): Result<usize,Error>
public fn spawn(tasks: ref mut Task[], poll: fn(Frame,u64): Step): Result<usize,Error>
public fn outcome(tasks: ref Task[], id: usize): Outcome?
public fn cancel(tasks: ref mut Task[], id: usize): bool
public fn advance(tasks: ref mut Task[], now: u64): Result<usize,Error>
public fn next_deadline(tasks: ref Task[]): u64?
public fn run(tasks: ref mut Task[]): Result<void,Error>
public fn sleep(milliseconds: u32): Awaitable
public fn join(id: usize): Awaitable
public fn suspend_await(next: Frame,wait: Awaitable,slot: u8 = 255): Step
public fn create(poll: fn(Frame,u64): Step, initial: Frame): Awaitable
public fn schedule(tasks: ref mut Task[], future: Awaitable): Result<usize,Error>
public fn execute(future: Awaitable): i32
```

## collections

Integer sequences, sorted sets and ordered text maps · `use std.collections` · [Source](../stdlib/collections.tk)

```tick
use std.text as strings

public fn lower_bound(values: ref i64[], key: i64): usize
public fn binary_search(values: ref i64[], key: i64): usize?
public fn sort(values: ref mut i64[]): bool
public struct Error {
    public code: u8
}
public fn insert(values: ref mut i64[], key: i64): Result<bool, Error>
public fn remove(values: ref mut i64[], key: i64): Result<bool, Error>
public fn dedup(values: ref mut i64[]): Result<usize, Error>
public struct Entry {
    public key: text
    public value: text
}
public fn get(entries: ref Entry[], key: text): text?
public fn put(entries: ref mut Entry[], key: text, value: text): Result<bool, Error>
public fn erase(entries: ref mut Entry[], key: text): Result<bool, Error>
```

## sequence

Generic operations on growable arrays · `use std.sequence` · [Source](../stdlib/sequence.tk)

```tick
public fn first<T>(values: ref T[]): T?
public fn last<T>(values: ref T[]): T?
public fn reverse<T>(values: ref mut T[]): bool
public fn truncate<T>(values: ref mut T[], length: usize): bool
public fn extend<T>(values: ref mut T[], source: ref T[]): bool
```

## sync

Native workers, ordered batches, stream transfer and counting semaphores · `use std.sync` · [Source](../stdlib/sync.tk)

```tick
public struct Semaphore {
    public handle: usize
}
public struct Error {
    public code: u8
}
public fn spawn(entry: extern fn(usize): u32, argument: usize, slot: ref mut usize[1]): Result<void, Error>
public fn join(slot: ref mut usize[1]): Result<u32, Error>
public fn join_if_open(slot: ref mut usize[1])
public fn semaphore(initial: u32): Semaphore?
public fn wait(semaphore: Semaphore): bool
public fn signal(semaphore: Semaphore): bool
public fn close(semaphore: Semaphore): bool
public fn semaphore_open(initial: u32, slot: ref mut usize[1]): Result<void, Error>
public fn semaphore_wait(slot: ref usize[1]): bool
public fn semaphore_signal(slot: ref usize[1]): bool
public fn semaphore_close(slot: ref mut usize[1]): bool
public fn semaphore_close_if_open(slot: ref mut usize[1])
public fn spawn_stream(entry: extern fn(usize): u32, stream: ref mut usize[1], worker: ref mut usize[1]): Result<void, Error>
public fn parallel_map(entry: extern fn(usize): u32, inputs: ref usize[], output: ref mut u32[], workers: usize = 4): Result<void, Error>
```

## random

Reproducible draws and OS randomness · `use std.random` · [Source](../stdlib/random.tk)

```tick
use std.entropy
use std.mem

public struct State {
    public x: u32
    public y: u32
    public z: u32
    public w: u32
}
public struct Sample {
    public state: State
    public value: u64
}
public struct Unit {
    public state: State
    public value: f64
}
public struct Error {
    public code: u8
}
public fn seed(high: u64, low: u64 = 0): State
public fn next(state: State): Sample
public fn bounded(state: State, bound: u64): Sample?
public fn unit(state: State): Unit
public fn index(state: State, length: usize): Sample?
public fn shuffle(state: State, values: ref mut u8[]): State?
public fn secure_fill(buffer: ref mut u8[256]): Result<void, Error>
public fn secure_bytes(destination: ref mut u8[], count: usize): Result<void, Error>
```

## mem_address

Checked x86-64 physical and virtual address arithmetic · `use std.mem.address` · [Source](../stdlib/mem_address.tk)

```tick
public struct Physical {
    value: u64
    width: u8

    public fn bits(self): u64 { return self.value }

    public fn offset(self, bytes: u64): Physical? {
        let next = checked_add(self.value, bytes) else { return none }
        return physical(next, self.width)
    }

    public fn align_down(self, alignment: u64): Physical? {
        let value = down(self.value, alignment) else { return none }
        return physical(value, self.width)
    }

    public fn align_up(self, alignment: u64): Physical? {
        let value = up(self.value, alignment) else { return none }
        return physical(value, self.width)
    }
}
public struct Virtual {
    value: u64
    width: u8

    public fn bits(self): u64 { return self.value }

    public fn offset(self, bytes: u64): Virtual? {
        let next = checked_add(self.value, bytes) else { return none }
        let result = virtual(next, self.width) else { return none }
        // An offset must not jump across the noncanonical hole.
        if (result.value >> 63) != (self.value >> 63) { return none }
        return some(result)
    }

    public fn align_down(self, alignment: u64): Virtual? {
        let value = down(self.value, alignment) else { return none }
        let result = virtual(value, self.width) else { return none }
        if (result.value >> 63) != (self.value >> 63) { return none }
        return some(result)
    }

    public fn align_up(self, alignment: u64): Virtual? {
        let value = up(self.value, alignment) else { return none }
        let result = virtual(value, self.width) else { return none }
        if (result.value >> 63) != (self.value >> 63) { return none }
        return some(result)
    }
}
public fn physical(value: u64, width: u8): Physical?
public fn virtual(value: u64, width: u8 = 48): Virtual?
public fn aligned(value: u64, alignment: u64): bool
```

## mem_raw

Explicitly trusted mapped memory and Linux syscall boundary · `use std.mem.raw` · [Source](../stdlib/mem_raw.tk)

```tick
public struct Region {
    base: usize
    size: usize
    writable: bool
}
public fn supported(): bool
public fn assume_mapped(base: usize, size: usize, writable: bool = false): Region?
public fn length(region: Region): usize
public fn subregion(region: Region, offset: usize, size: usize, writable: bool = false): Region?
public fn read8(region: Region, offset: usize): u8?
public fn read16(region: Region, offset: usize): u16?
public fn read32(region: Region, offset: usize): u32?
public fn read64(region: Region, offset: usize): u64?
public fn write8(region: Region, offset: usize, value: u8): bool
public fn write16(region: Region, offset: usize, value: u16): bool
public fn write32(region: Region, offset: usize, value: u32): bool
public fn write64(region: Region, offset: usize, value: u64): bool
public fn atomic_load32(region: Region, offset: usize): u32?
public fn atomic_load64(region: Region, offset: usize): u64?
public fn atomic_exchange32(region: Region, offset: usize, value: u32): u32?
public fn atomic_exchange64(region: Region, offset: usize, value: u64): u64?
public fn atomic_add32(region: Region, offset: usize, value: u32): u32?
public fn atomic_add64(region: Region, offset: usize, value: u64): u64?
public fn atomic_cas32(region: Region, offset: usize, expected: u32, desired: u32): u32?
public fn atomic_cas64(region: Region, offset: usize, expected: u64, desired: u64): u64?
public fn atomic_and32(region: Region, offset: usize, value: u32): u32?
public fn atomic_or32(region: Region, offset: usize, value: u32): u32?
public fn atomic_xor32(region: Region, offset: usize, value: u32): u32?
public fn atomic_and64(region: Region, offset: usize, value: u64): u64?
public fn atomic_or64(region: Region, offset: usize, value: u64): u64?
public fn atomic_xor64(region: Region, offset: usize, value: u64): u64?
public fn fence()
public fn syscall6(number: usize, a: usize = 0, b: usize = 0, c: usize = 0, d: usize = 0, e: usize = 0, f: usize = 0): i64?
public struct Words8 {
    region: Region
    count: usize

    public fn length(self): usize { return self.count }

    public fn read(self, index: usize): u8? {
        if index >= self.count { return none }
        let offset = checked_mul(index,usize(1)) else { return none }
        return read8(self.region,offset)
    }

    public fn write(self, index: usize, value: u8): bool {
        if index >= self.count { return false }
        let offset = checked_mul(index,usize(1)) else { return false }
        return write8(self.region,offset,value)
    }
}
public fn words8(region: Region, count: usize, offset: usize = 0, writable: bool = false): Words8?
public struct Words16 {
    region: Region
    count: usize

    public fn length(self): usize { return self.count }

    public fn read(self, index: usize): u16? {
        if index >= self.count { return none }
        let offset = checked_mul(index,usize(2)) else { return none }
        return read16(self.region,offset)
    }

    public fn write(self, index: usize, value: u16): bool {
        if index >= self.count { return false }
        let offset = checked_mul(index,usize(2)) else { return false }
        return write16(self.region,offset,value)
    }
}
public fn words16(region: Region, count: usize, offset: usize = 0, writable: bool = false): Words16?
public struct Words32 {
    region: Region
    count: usize

    public fn length(self): usize { return self.count }

    public fn read(self, index: usize): u32? {
        if index >= self.count { return none }
        let offset = checked_mul(index,usize(4)) else { return none }
        return read32(self.region,offset)
    }

    public fn write(self, index: usize, value: u32): bool {
        if index >= self.count { return false }
        let offset = checked_mul(index,usize(4)) else { return false }
        return write32(self.region,offset,value)
    }
}
public fn words32(region: Region, count: usize, offset: usize = 0, writable: bool = false): Words32?
public struct Words64 {
    region: Region
    count: usize

    public fn length(self): usize { return self.count }

    public fn read(self, index: usize): u64? {
        if index >= self.count { return none }
        let offset = checked_mul(index,usize(8)) else { return none }
        return read64(self.region,offset)
    }

    public fn write(self, index: usize, value: u64): bool {
        if index >= self.count { return false }
        let offset = checked_mul(index,usize(8)) else { return false }
        return write64(self.region,offset,value)
    }
}
public fn words64(region: Region, count: usize, offset: usize = 0, writable: bool = false): Words64?
```

## mem_mapping

Owned anonymous virtual memory slots on Linux and Windows x86-64 · `use std.mem.mapping` · [Source](../stdlib/mem_mapping.tk)

```tick
use std.mem.raw

public struct Error {
    public code: u8
}
public fn supported(): bool
public fn open(size: usize, slot: ref mut usize[2]): Result<void, Error>
public fn length(slot: ref usize[2]): usize
public fn read8(slot: ref usize[2], offset: usize): u8?
public fn read16(slot: ref usize[2], offset: usize): u16?
public fn read32(slot: ref usize[2], offset: usize): u32?
public fn read64(slot: ref usize[2], offset: usize): u64?
public fn write8(slot: ref mut usize[2], offset: usize, value: u8): bool
public fn write16(slot: ref mut usize[2], offset: usize, value: u16): bool
public fn write32(slot: ref mut usize[2], offset: usize, value: u32): bool
public fn write64(slot: ref mut usize[2], offset: usize, value: u64): bool
public fn atomic_load32(slot: ref usize[2], offset: usize): u32?
public fn atomic_exchange32(slot: ref mut usize[2], offset: usize, value: u32): u32?
public fn atomic_add32(slot: ref mut usize[2], offset: usize, value: u32): u32?
public fn atomic_and32(slot: ref mut usize[2], offset: usize, value: u32): u32?
public fn atomic_or32(slot: ref mut usize[2], offset: usize, value: u32): u32?
public fn atomic_xor32(slot: ref mut usize[2], offset: usize, value: u32): u32?
public fn atomic_cas32(slot: ref mut usize[2], offset: usize, expected: u32, desired: u32): u32?
public fn atomic_load64(slot: ref usize[2], offset: usize): u64?
public fn atomic_exchange64(slot: ref mut usize[2], offset: usize, value: u64): u64?
public fn atomic_add64(slot: ref mut usize[2], offset: usize, value: u64): u64?
public fn atomic_and64(slot: ref mut usize[2], offset: usize, value: u64): u64?
public fn atomic_or64(slot: ref mut usize[2], offset: usize, value: u64): u64?
public fn atomic_xor64(slot: ref mut usize[2], offset: usize, value: u64): u64?
public fn atomic_cas64(slot: ref mut usize[2], offset: usize, expected: u64, desired: u64): u64?
public fn close(slot: ref mut usize[2]): Result<void, Error>
public fn close_if_open(slot: ref mut usize[2])
```

## mem

Byte array operations and checked layout · `use std.mem` · [Source](../stdlib/mem.tk)

```tick
public struct Layout {
    public size: usize
    public alignment: usize
}
public fn layout(size: usize, alignment: usize): Layout?
public fn truncate(bytes: ref mut u8[], length: usize): bool
public fn resize(bytes: ref mut u8[], length: usize, value: u8 = 0): bool
public fn fill(bytes: ref mut u8[], start: usize, end: usize, value: u8): bool
public fn copy(destination: ref mut u8[], offset: usize, source: ref u8[], start: usize, end: usize): bool
public fn move_bytes(bytes: ref mut u8[], destination: usize, start: usize, end: usize): bool
public fn compare(left: ref u8[], right: ref u8[]): i32
```

## bits

Checked 32-bit bit operations · `use std.bits` · [Source](../stdlib/bits.tk)

```tick
public fn test(value: u32, index: u32): bool?
public fn set(value: u32, index: u32, enabled: bool = true): u32?
public fn toggle(value: u32, index: u32): u32?
public fn count(value: u32): u32
public fn rotate_left(value: u32, distance: u32): u32
public fn rotate_right(value: u32, distance: u32): u32
public fn reverse_bytes(value: u32): u32
public fn extract(value: u32, start: u32, width: u32): u32?
public fn insert(value: u32, field: u32, start: u32, width: u32): u32?
```

## bits_wide

Checked 64-bit bit operations · `use std.bits.wide` · [Source](../stdlib/bits_wide.tk)

```tick
use std.bits

public fn test(value: u64, index: u32): bool?
public fn set(value: u64, index: u32, enabled: bool = true): u64?
public fn toggle(value: u64, index: u32): u64?
public fn count(value: u64): u32
public fn rotate_left(value: u64, distance: u32): u64
public fn rotate_right(value: u64, distance: u32): u64
public fn reverse_bytes(value: u64): u64
public fn extract(value: u64, start: u32, width: u32): u64?
public fn insert(value: u64, field: u64, start: u32, width: u32): u64?
```

## binary

Checked 16/32-bit endian serialization · `use std.binary` · [Source](../stdlib/binary.tk)

```tick
public fn read_u16_le(bytes: ref u8[], offset: usize): u16?
public fn read_u16_be(bytes: ref u8[], offset: usize): u16?
public fn read_u32_le(bytes: ref u8[], offset: usize): u32?
public fn read_u32_be(bytes: ref u8[], offset: usize): u32?
public fn write_u16_le(bytes: ref mut u8[], offset: usize, value: u16): bool
public fn write_u16_be(bytes: ref mut u8[], offset: usize, value: u16): bool
public fn write_u32_le(bytes: ref mut u8[], offset: usize, value: u32): bool
public fn write_u32_be(bytes: ref mut u8[], offset: usize, value: u32): bool
```

## binary_wide

Checked 64-bit endian serialization · `use std.binary.wide` · [Source](../stdlib/binary_wide.tk)

```tick
use std.binary

public fn read_u64_le(bytes: ref u8[], offset: usize): u64?
public fn read_u64_be(bytes: ref u8[], offset: usize): u64?
public fn write_u64_le(bytes: ref mut u8[], offset: usize, value: u64): bool
public fn write_u64_be(bytes: ref mut u8[], offset: usize, value: u64): bool
```

## cpu

CPU architecture and host processor information · `use std.cpu` · [Source](../stdlib/cpu.tk)

```tick
use std.sys
use std.hw

public type Info = hw.Cpu
public type Error = hw.Error
public fn architecture(): text
public fn info(): Result<Info, Error>
```

## cpu_native

Explicit AMD64 CPUID, XCR0 and timestamp counter interface · `use std.cpu.native` · [Source](../stdlib/cpu_native.tk)

```tick
public struct Registers {
    public eax: u32
    public ebx: u32
    public ecx: u32
    public edx: u32
}
public fn supported(): bool
public fn cpuid(leaf: u32, subleaf: u32 = 0): Registers?
public fn xcr0(): u64?
public fn timestamp_counter(): u64?
public struct AddressWidths {
    public physical: u8
    public virtual: u8
}
public fn address_widths(): AddressWidths?
```

## tlgp

Portable software raster graphics · `use std.tlgp` · [Source](../stdlib/tlgp.tk)

```tick
use std.mem

public struct Size {
    public width: usize
    public height: usize
}
public struct Rect {
    public x: usize
    public y: usize
    public width: usize
    public height: usize
}
public struct Color {
    public r: u8
    public g: u8
    public b: u8
    public a: u8
}
public fn rgb(r: u8, g: u8, b: u8): Color
public fn byte_count(size: Size): usize?
public fn initialize(pixels: ref mut u8[], size: Size): bool
public fn valid(pixels: ref u8[], size: Size): bool
public fn contains(rect: Rect, x: usize, y: usize): bool
public fn pixel(pixels: ref mut u8[], size: Size, x: usize, y: usize, color: Color): bool
public fn sample(pixels: ref u8[], size: Size, x: usize, y: usize): Color?
public fn fill(pixels: ref mut u8[], size: Size, rect: Rect, color: Color): bool
public fn clear(pixels: ref mut u8[], size: Size, color: Color): bool
public fn line(pixels: ref mut u8[], size: Size, x1: usize, y1: usize, x2: usize, y2: usize, color: Color): bool
public fn outline(pixels: ref mut u8[], size: Size, rect: Rect, color: Color): bool
```

## tlgp_gpu

Native GPU windows, drawing, shader effects and text · `use std.tlgp.gpu` · [Source](../stdlib/tlgp_gpu.tk)

```tick
use std.tlgp
use std.text as strings

public struct Config {
    public backend: text
    public adapter: text
    public require_hardware: bool
}
public fn config(backend: text = "auto", adapter: text = "auto", require_hardware: bool = true): Config
public fn backend_supported(name: text): bool
public fn adapter_count(): u32
public fn adapter_name(index: u32): text?
public fn select_adapter(name: text): bool
public fn open_configured(title: text, width: u32, height: u32, options: Config): Result<Window, Error>
public struct Window {
    id: u32
}
public struct Shader {
    window: u32
    id: u32
}
public struct Error {
    public code: u8
}
public struct Event {
    public kind: i32
    public a: i32
    public b: i32
    public x: i32
    public y: i32
}
public struct Pointer {
    public x: i32
    public y: i32
}
public fn close_event(): i32
public fn resize_event(): i32
public fn motion_event(): i32
public fn press_event(): i32
public fn release_event(): i32
public fn leave_event(): i32
public fn scroll_event(): i32
public fn key_event(): i32
public fn text_event(): i32
public fn text_scalar(event: Event): u32?
public fn open(title: text, width: u32 = 800, height: u32 = 600, require_hardware: bool = true): Result<Window, Error>
public fn headless(width: u32, height: u32, require_hardware: bool = false): Result<Window, Error>
public fn headless_configured(width: u32, height: u32, options: Config): Result<Window, Error>
public fn set_title(window: Window, title: text): bool
public fn close(window: Window): bool
public fn close_if_open(window: Window)
public fn alive(window: Window): bool
public fn accelerated(window: Window): bool
public fn size(window: Window): tlgp.Size
public fn pump(window: Window, milliseconds: u32 = 0): bool
public fn begin_move(window: Window): bool
public fn minimum_size(window: Window,width: u32,height: u32): bool
public fn maximize(window: Window, yes: bool = true): bool
public fn prefer_client_chrome(): bool
public fn client_chrome(window: Window): bool
public fn maximized(window: Window): bool
public fn minimize(window: Window): bool
public fn pointer(window: Window): Pointer
public fn next_event(window: Window): Event?
public fn last_error(): text?
public fn shader_error(window: Window): text?
public fn clear(window: Window, color: tlgp.Color): bool
public fn vsync(window: Window, enabled: bool = true): bool
public fn parameter(window: Window, index: u32, value: f32): bool
public fn present(window: Window): bool
public fn solid(): u32
public fn gradient(): u32
public fn shadow(): u32
public fn blur(): u32
public fn glass(): u32
public fn liquid_glass(): u32
public fn rectangle(window: Window, bounds: tlgp.Rect, color: tlgp.Color, radius: f32 = 0.0): bool
public fn paint(window: Window, bounds: tlgp.Rect, color: tlgp.Color, color2: tlgp.Color, radius: f32 = 0.0, parameter: f32 = 0.0, mode: u32 = 0): bool
public fn compile_shader(window: Window, source: text): Result<Shader, Error>
public fn delete_shader(window: Window, shader: Shader): bool
public fn delete_shader_if_open(window: Window, shader: Shader)
public fn effect(window: Window, shader: Shader, bounds: tlgp.Rect, seconds: f32 = 0.0, parameter: f32 = 0.0): bool
public fn effect_tinted(window: Window, shader: Shader, bounds: tlgp.Rect, seconds: f32, parameter: f32, color: tlgp.Color): bool
public fn sample(window: Window, x: u32, y: u32): tlgp.Color?
public fn text_width(window: Window,value: text,size: u32 = 14,family: text = "sans-serif"): usize?
public fn text(window: Window, bounds: tlgp.Rect, value: text, color: tlgp.Color, size: u32 = 14, family: text = "sans-serif"): bool
public fn renderer(window: Window): text?
public fn capture_ppm(window: Window, path: ref u8[4096]): bool
public fn text_centered(window: Window, bounds: tlgp.Rect, value: text, color: tlgp.Color, size: u32 = 14, family: text = "sans-serif"): bool
public fn text_right(window: Window, bounds: tlgp.Rect, value: text, color: tlgp.Color, size: u32 = 14, family: text = "sans-serif"): bool
public fn text_box(window: Window,bounds: tlgp.Rect,value: text,color: tlgp.Color,size: u32 = 14,family: text = "sans-serif",align: u32 = 0): bool
public struct ClipVertex {
    public x: f32
    public y: f32
    public z: f32
    public w: f32
}
public fn mesh_supported(window: Window): bool
public fn clip_triangle(window: Window,a: ClipVertex,b: ClipVertex,c: ClipVertex,color: tlgp.Color): bool
public fn clipboard_write(window: Window,value: text): bool
public fn clipboard_read(window: Window): text?
public fn svg(window: Window,bounds: tlgp.Rect,source: text,tint: tlgp.Color? = none): bool
```

## glide_app

High-level window lifecycle and application actions · `use std.glide.app` · [Source](../stdlib/glide_app.tk)

```tick
use std.glide.runner as runner
use std.glide.gld as gld

public type Binding = gld.Binding
public fn run(title: text, width: u32 = 800, height: u32 = 600, interface: text = "", backend: text = "auto", adapter: text = "auto", theme: text = "dark", fps: u32 = 60, hardware: bool = true): i32
public fn run_with_actions(title: text, interface: text, on_action: fn(text): void, width: u32 = 800, height: u32 = 600, backend: text = "auto", adapter: text = "auto", theme: text = "dark", fps: u32 = 60, hardware: bool = true): i32
public fn get(bindings: ref Binding[], name: text): text?
public fn set(bindings: ref mut Binding[], name: text, value: text): bool
public fn run_stateful(title: text, interface: text, bindings: ref mut Binding[], on_action: fn(text, ref mut Binding[]): bool, width: u32 = 800, height: u32 = 600, backend: text = "auto", adapter: text = "auto", theme: text = "dark", fps: u32 = 60, hardware: bool = true): i32
public type Window = runner.WindowSpec
public fn window(title: text, width: u32 = 800, height: u32 = 600, interface: text = ""): Window
public fn run_windows(windows: ref Window[], bindings: ref mut Binding[], on_action: fn(text, ref mut Binding[]): bool, backend: text = "auto", adapter: text = "auto", theme: text = "dark", fps: u32 = 60, hardware: bool = true): i32
public type WindowRequest = runner.WindowRequest
public fn open(requests: ref mut WindowRequest[], spec: Window): bool
public fn close(requests: ref mut WindowRequest[], id: usize): bool
public fn run_session(windows: ref Window[], bindings: ref mut Binding[], on_action: fn(usize,text,ref mut Binding[],ref mut WindowRequest[]): bool, backend: text = "auto", adapter: text = "auto", theme: text = "dark", fps: u32 = 60, hardware: bool = true): i32
public fn set_title(requests: ref mut WindowRequest[], id: usize, title: text): bool
public fn minimize(requests: ref mut WindowRequest[], id: usize): bool
public fn maximize(requests: ref mut WindowRequest[], id: usize, yes: bool = true): bool
public fn restore(requests: ref mut WindowRequest[], id: usize): bool
public fn quit(requests: ref mut WindowRequest[]): bool
```

## glide_runner

Shared Linux and Win64 GLD application runner · `use std.glide.runner` · [Source](../stdlib/glide_runner.tk)

```tick
use std.glide
use std.glide.animation as animation
use std.glide.focus as focus
use std.glide.input as input_edit
use std.glide.theme as theme
use std.sys
use std.glide.gld as gld
use std.glide.gpu as gui
use std.tlgp
use std.tlgp.gpu as gpu
use std.file
use std.text as strings
use std.time

public fn run_window(title: text, width: u32, height: u32, path: text, backend: text, adapter: text, palette_name: text, fps: u32, hardware: bool, on_action: fn(text): void): i32
public fn run_stateful(title: text, width: u32, height: u32, path: text, backend: text, adapter: text, palette_name: text, fps: u32, hardware: bool, bindings: ref mut gld.Binding[], on_state: fn(text, ref mut gld.Binding[]): bool): i32
public fn run(): i32
public struct WindowSpec {
    public title: text
    public width: u32
    public height: u32
    public interface: text
}
public struct WindowRequest {
    kind: u8
    id: usize
    spec: WindowSpec
}
public fn request_open(requests: ref mut WindowRequest[], spec: WindowSpec): bool
public fn request_close(requests: ref mut WindowRequest[], id: usize): bool
public fn request_title(requests: ref mut WindowRequest[], id: usize, title: text): bool
public fn request_minimize(requests: ref mut WindowRequest[], id: usize): bool
public fn request_quit(requests: ref mut WindowRequest[]): bool
public fn request_maximize(requests: ref mut WindowRequest[], id: usize, yes: bool = true): bool
public fn run_windows(specs: ref WindowSpec[], bindings: ref mut gld.Binding[], on_state: fn(text,ref mut gld.Binding[]): bool, backend: text, adapter: text, palette_name: text, fps: u32, hardware: bool): i32
public fn run_session(specs: ref WindowSpec[], bindings: ref mut gld.Binding[], on_action: fn(usize,text,ref mut gld.Binding[],ref mut WindowRequest[]): bool, backend: text, adapter: text, palette_name: text, fps: u32, hardware: bool): i32
```

## glide_theme

Custom Glide palettes and named light/dark themes · `use std.glide.theme` · [Source](../stdlib/glide_theme.tk)

```tick
use std.glide
use std.tlgp
use std.text as strings

public struct Palette {
    public surface: tlgp.Color
    public panel: tlgp.Color
    public text_color: tlgp.Color
    public muted: tlgp.Color
    public accent: tlgp.Color
    public on_accent: tlgp.Color
    public danger: tlgp.Color
    public hover: tlgp.Color
    public pressed: tlgp.Color
    public radius: usize
}
public fn dark(): Palette
public fn light(): Palette
public fn lumios(): Palette
public fn named(name: text): Palette?
public fn style(palette: Palette): glide.Style
public struct Theme {
    public colors: Palette
    public family: text
    public body_size: usize
    public spacing: usize
    public reduced_motion: bool
    public transparency: bool
}
public fn desktop(colors: Palette,reduced_motion: bool = false,transparency: bool = true): Theme
public fn apply(widget: glide.Widget,settings: Theme): glide.Widget
```

## glide_layout

Row, column and grid geometry helpers · `use std.glide.layout` · [Source](../stdlib/glide_layout.tk)

```tick
use std.glide
use std.tlgp

public fn row(bounds: tlgp.Rect, count: usize, index: usize, padding: usize = 0, gap: usize = 0): tlgp.Rect?
public fn column(bounds: tlgp.Rect, count: usize, index: usize, padding: usize = 0, gap: usize = 0): tlgp.Rect?
public fn grid(bounds: tlgp.Rect, rows: usize, columns: usize, index: usize, padding: usize = 0, gap: usize = 0): tlgp.Rect?
public fn adaptive(bounds: tlgp.Rect,count: usize,index: usize,minimum: usize,gap: usize = 0,limit: usize = 0): tlgp.Rect?
```

## glide_navigation

Ready-made navigation widgets · `use std.glide.navigation` · [Source](../stdlib/glide_navigation.tk)

```tick
use std.glide
use std.glide.widgets as widgets
use std.glide.theme as theme
use std.tlgp

public fn menu_item(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette, enabled: bool = true): glide.Widget
public fn tab(id: usize, bounds: tlgp.Rect, label: text, active: bool, palette: theme.Palette): glide.Widget
public fn sidebar(id: usize, bounds: tlgp.Rect, palette: theme.Palette): glide.Widget
public fn toolbar(id: usize, bounds: tlgp.Rect, palette: theme.Palette): glide.Widget
```

## glide_effects

Composable widget effect styling · `use std.glide.effects` · [Source](../stdlib/glide_effects.tk)

```tick
use std.glide
use std.tlgp

public fn rounded(widget: glide.Widget, radius: usize): glide.Widget
public fn shadow(widget: glide.Widget, enabled: bool = true): glide.Widget
public fn gradient(widget: glide.Widget, end: tlgp.Color, angle: usize = 90): glide.Widget
public fn glass(widget: glide.Widget, blur: usize = 6): glide.Widget
public fn custom(widget: glide.Widget, name: text, parameter: usize = 0): glide.Widget
public fn liquid_glass(widget: glide.Widget,tint: tlgp.Color,blur: usize = 8): glide.Widget
public fn frosted(widget: glide.Widget,tint: tlgp.Color,blur: usize = 8): glide.Widget
```

## glide_dialogs

Inline dialog and notice components · `use std.glide.dialogs` · [Source](../stdlib/glide_dialogs.tk)

```tick
use std.glide
use std.glide.widgets as widgets
use std.glide.theme as theme
use std.tlgp

public fn inline_panel(id: usize, bounds: tlgp.Rect, palette: theme.Palette): glide.Widget
public fn notice(id: usize, bounds: tlgp.Rect, message: text, palette: theme.Palette): glide.Widget
public fn confirm(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette): glide.Widget
public fn cancel(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette): glide.Widget
```

## glide_widgets

Ready-made Glide controls and cards · `use std.glide.widgets` · [Source](../stdlib/glide_widgets.tk)

```tick
use std.glide
use std.glide.theme as theme
use std.tlgp

public fn primary(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette, enabled: bool = true): glide.Widget
public fn secondary(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette, enabled: bool = true): glide.Widget
public fn danger(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette, enabled: bool = true): glide.Widget
public fn heading(id: usize, bounds: tlgp.Rect, label: text, palette: theme.Palette): glide.Widget
public fn card(id: usize, bounds: tlgp.Rect, palette: theme.Palette): glide.Widget
public fn checkbox(id: usize, bounds: tlgp.Rect, label: text, checked: bool, palette: theme.Palette): glide.Widget
public fn slider(id: usize, bounds: tlgp.Rect, value: u8, palette: theme.Palette): glide.Widget?
public fn toggle(out: ref mut glide.Widget[],id: usize,bounds: tlgp.Rect,label: text,on: bool,settings: theme.Theme): bool
public fn choice(id: usize,bounds: tlgp.Rect,label: text,selected: bool,settings: theme.Theme): glide.Widget
public fn icon(id: usize,bounds: tlgp.Rect,source: text,tint: tlgp.Color? = none): glide.Widget
```

## glide_gpu

GPU UI rendering, controls and event dispatch · `use std.glide.gpu` · [Source](../stdlib/glide_gpu.tk)

```tick
use std.glide
use std.glide.motion as motion
use std.glide.animation as animation
use std.glide.focus as focus
use std.glide.input as input_edit
use std.tlgp
use std.tlgp.gpu as gpu
use std.tlgp.font as font
use std.text as strings

public struct Effect {
    public name: text
    public shader: gpu.Shader
}
public struct EventResult {
    public state: glide.State
    public activated: usize?
}
public fn render(window: gpu.Window, widgets: ref glide.Widget[], state: glide.State, style: glide.Style, effects: ref Effect[], seconds: f32 = 0.0, quality: u8 = 1): bool
public fn render_motion(window: gpu.Window, widgets: ref glide.Widget[], state: glide.State, style: glide.Style, effects: ref Effect[], motions: ref motion.Motion[], seconds: f32 = 0.0, quality: u8 = 1): bool
public fn render_interactions(window: gpu.Window,widgets: ref glide.Widget[],state: glide.State,style: glide.Style,effects: ref Effect[],items: ref animation.Interaction[],seconds: f32 = 0.0,quality: u8 = 1): bool
public struct AnimatedWidget {
    public id: usize
    public transform: animation.Transform
}
public fn render_transforms(window: gpu.Window,widgets: ref glide.Widget[],state: glide.State,style: glide.Style,effects: ref Effect[],transforms: ref AnimatedWidget[],seconds: f32 = 0.0,quality: u8 = 1): bool
public fn dispatch(widgets: ref glide.Widget[], event: gpu.Event, state: glide.State): EventResult
public fn change_value(widget: glide.Widget, event: gpu.Event): u8?
public fn validate_effects(widgets: ref glide.Widget[], effects: ref Effect[]): bool
public fn render_focus(window: gpu.Window,widgets: ref glide.Widget[],selection: focus.Focus,color: tlgp.Color): bool
public fn editor_hit(window: gpu.Window,widget: glide.Widget,e: input_edit.Editor,x: i32): usize?
public fn render_editor(window: gpu.Window,widget: glide.Widget,editor: input_edit.Editor,style: glide.Style,effects: ref Effect[],seconds: f32 = 0.0,quality: u8 = 1): bool
```

## tlgp_image

Hosted binary PPM image export · `use std.tlgp.image` · [Source](../stdlib/tlgp_image.tk)

```tick
use std.tlgp
use std.file

public fn save_ppm(pixels: ref u8[], size: tlgp.Size, path: text): bool
```

## tlgp_font

Bitmap glyph rendering · `use std.tlgp.font` · [Source](../stdlib/tlgp_font.tk)

```tick
use std.tlgp
use std.text as strings

public fn draw(pixels: ref mut u8[], size: tlgp.Size, bounds: tlgp.Rect, value: text, color: tlgp.Color, scale: usize = 1): bool
public fn row_mask(code: u32, row: usize): u8?
```

## tlgp_terminal

Truecolor terminal presentation · `use std.tlgp.terminal` · [Source](../stdlib/tlgp_terminal.tk)

```tick
use std.tlgp
use std.io
use std.text as strings

public fn present(pixels: ref u8[], size: tlgp.Size, columns: usize = 80, rows: usize = 25): bool
```

## glide

UI layout, rendering and pointer dispatch · `use std.glide` · [Source](../stdlib/glide.tk)

```tick
use std.tlgp
use std.tlgp.font as font

public struct Style {
    public background: tlgp.Color
    public foreground: tlgp.Color
    public hover: tlgp.Color
    public pressed: tlgp.Color
    public padding: usize
    public gap: usize
}
public struct Visual {
    public background: tlgp.Color?
    public foreground: tlgp.Color?
    public gradient_end: tlgp.Color?
    public gradient_angle: usize
    public radius: usize
    public opacity: u8
    public font_size: usize
    public font_family: text
    public padding: usize
    public shadow: bool
    public effect: text
    public parameter: usize
    public fade_ms: usize
}
public fn visual(): Visual
public struct Widget {
    public id: usize
    public rect: tlgp.Rect
    public label: text
    public kind: u8
    public enabled: bool
    public name: text
    public binding: text
    public visual: Visual
    public progress: u8
}
public struct Pointer {
    public x: usize
    public y: usize
    public down: bool
}
public struct State {
    public hovered: usize?
    public captured: usize?
    public down: bool
}
public fn theme(): Style
public fn label(id: usize, bounds: tlgp.Rect, value: text): Widget
public fn aligned_label(id: usize,bounds: tlgp.Rect,value: text,alignment: u8 = 1): Widget?
public fn button(id: usize, bounds: tlgp.Rect, value: text, enabled: bool = true): Widget
public fn input(id: usize,bounds: tlgp.Rect,value: text,enabled: bool = true): Widget
public fn panel(id: usize, bounds: tlgp.Rect): Widget
public fn cell(bounds: tlgp.Rect, count: usize, index: usize, vertical: bool, padding: usize = 0, gap: usize = 0): tlgp.Rect?
public fn hit(widgets: ref Widget[], x: usize, y: usize): usize?
public fn initial_state(): State
public struct Dispatch {
    public state: State
    public activated: usize?
}
public fn dispatch(widgets: ref Widget[], pointer: Pointer, state: State): Dispatch
public fn render(pixels: ref mut u8[], size: tlgp.Size, widgets: ref Widget[], state: State, style: Style): bool
```

## glide_gld

Glide declarative layout subset and named actions · `use std.glide.gld` · [Source](../stdlib/glide_gld.tk)

```tick
use std.glide
use std.glide.theme as theme
use std.tlgp
use std.text as strings
use std.json

public struct Error {
    public offset: usize
    public code: u8
}
public struct Action {
    public id: usize
    public name: text
}
public struct Binding {
    public name: text
    public value: text
}
public fn color(value: text): tlgp.Color?
public fn resolve_themed(source: text, bounds: tlgp.Rect, bindings: ref Binding[], widgets: ref mut glide.Widget[], actions: ref mut Action[], palette: theme.Palette): Result<usize, Error>
public fn resolve_document(source: text, bounds: tlgp.Rect, bindings: ref Binding[], widgets: ref mut glide.Widget[], actions: ref mut Action[]): Result<usize, Error>
public fn parse(source: text, bounds: tlgp.Rect, widgets: ref mut glide.Widget[], actions: ref mut Action[]): Result<usize, Error>
public fn action(actions: ref Action[], id: usize): text?
public fn widget_named(widgets: ref glide.Widget[], name: text): glide.Widget?
public fn binding_value(bindings: ref Binding[], name: text): text?
public fn set_binding(bindings: ref mut Binding[], name: text, value: text): bool
public fn widget_id(widgets: ref glide.Widget[], id: usize): glide.Widget?
public fn apply_value(bindings: ref mut Binding[], widget: glide.Widget, value: u8): bool
public fn apply_text(bindings: ref mut Binding[],widget: glide.Widget,value: text): bool
public fn scroll_list(widgets: ref glide.Widget[],bindings: ref mut Binding[],x: usize,y: usize,down: bool): bool
```

## device

Host memory, storage, graphics and battery information · `use std.device` · [Source](../stdlib/device.tk)

```tick
use std.hw

public type Error = hw.Error
public type Memory = hw.Memory
public type Storage = hw.Storage
public type Gpu = hw.Gpu
public type Battery = hw.Battery
public fn memory(): Result<Memory, Error>
public fn storage(path: text = "."): Result<Storage, Error>
public fn gpu(index: u32 = 0): Gpu?
public fn gpu_list(destination: ref mut Gpu[], maximum_index: u32 = 63): Result<usize, Error>
public fn battery(): Battery?
public fn cpu_temperature_millicelsius(): i64?
```

## bytes

Byte search, comparison and append · `use std.bytes` · [Source](../stdlib/bytes.tk)

```tick
public fn equal(left: ref u8[], right: ref u8[]): bool
public fn find(value: ref u8[], byte: u8): usize?
public fn append(destination: ref mut u8[], source: ref u8[], start: usize, end: usize): bool
```

## crypto

Hashes, key derivation and authenticated encryption · `use std.crypto` · [Source](../stdlib/crypto.tk)

```tick
use std.entropy
use std.bytes
use std.mem
use std.sha512 as wide_hash

public use std.base64
public use std.hex
public use std.aes_gcm
public struct Error {
    public code: u8
}
public struct Sha256 {
    public a: u32
    public b: u32
    public c: u32
    public d: u32
    public e: u32
    public f: u32
    public g: u32
    public h: u32
}
public fn random_bytes(destination: ref mut u8[256]): bool
public fn sha512(input: ref u8[]): Result<wide_hash.Digest, Error>
public fn write_sha512(digest: wide_hash.Digest, destination: ref mut u8[64]): Result<void, Error>
public fn sha256(input: ref u8[]): Sha256?
public fn write_sha256(digest: Sha256, destination: ref mut u8[32]): bool
public fn hmac_sha256(key: ref u8[], message: ref u8[]): Sha256?
public fn hkdf_sha256(input: ref u8[], salt: ref u8[], info: ref u8[], destination: ref mut u8[], count: usize): Result<void, Error>
public fn pbkdf2_sha256(password: u8[], salt: u8[], iterations: u32, destination: mut u8[], count: usize): Result<void, Error>
public fn constant_time_equal(left: ref u8[], right: ref u8[]): bool
public fn chacha20_poly1305_seal(key: u8[32], nonce: u8[12], aad: u8[], data: mut u8[], tag: mut u8[16]): bool
public fn chacha20_poly1305_open(key: u8[32], nonce: u8[12], aad: u8[], data: mut u8[], tag: u8[16]): bool
```

## sha512

SHA-512 digest representation · `use std.sha512` · [Source](../stdlib/sha512.tk)

```tick
use std.hex

public struct Digest {
    public a: u64
    public b: u64
    public c: u64
    public d: u64
    public e: u64
    public f: u64
    public g: u64
    public h: u64
}
public fn digest(input: ref u8[]): Digest?
public fn write(value: Digest, output: ref mut u8[64]): bool
```

## hex

crypto.hex · `use std.hex` · [Source](../stdlib/hex.tk)

```tick
use std.mem

public struct Error {
    public code: u8
    public offset: usize
}
public fn digit(byte: u8): u8?
public fn encode(bytes: ref u8[]): Result<text, Error>
public fn decode(value: text, destination: ref mut u8[]): Result<usize, Error>
```

## base64

crypto.base64 · `use std.base64` · [Source](../stdlib/base64.tk)

```tick
use std.mem

public struct Error {
    public code: u8
    public offset: usize
}
public fn encode(bytes: ref u8[]): Result<text, Error>
public fn decode(value: text, destination: ref mut u8[]): Result<usize, Error>
```

## aes_gcm

crypto.aes_gcm · `use std.aes_gcm` · [Source](../stdlib/aes_gcm.tk)

```tick
public struct Error {
    public code: u8
}
public fn seal(key: ref u8[], nonce: ref u8[12], aad: ref u8[], data: ref mut u8[], tag: ref mut u8[16]): Result<void, Error>
public fn open(key: ref u8[], nonce: ref u8[12], aad: ref u8[], data: ref mut u8[], tag: ref u8[16]): Result<void, Error>
```

## entropy

OS random source · `use std.entropy` · [Source](../stdlib/entropy.tk)

```tick
public fn fill(buffer: ref mut u8[256]): bool
```

## json

Exact JSON values, iteration and serialization · `use std.json` · [Source](../stdlib/json.tk)

```tick
use std.text as strings
use std.hex
use std.mem

public struct Value {
    public source: text
    public start: usize
    public end: usize
    public kind: u8
}
public struct Error {
    public code: u8
    public offset: usize
}
public struct Entry {
    public name: text
    public value: Value
    public cursor: usize
}
public fn null_kind(): u8
public fn boolean_kind(): u8
public fn number_kind(): u8
public fn string_kind(): u8
public fn array_kind(): u8
public fn object_kind(): u8
public fn parse(source: text): Result<Value, Error>
public fn get(value: Value, key: text): Result<Value?, Error>
public fn item(value: Value, index: usize): Result<Value?, Error>
public fn next(value: Value, cursor: usize = 0): Result<Entry?, Error>
public fn boolean(value: Value): Result<bool, Error>
public fn number(value: Value): Result<text, Error>
public fn integer(value: Value): Result<i64, Error>
public fn unsigned(value: Value): Result<u64, Error>
public fn string(value: Value): Result<text, Error>
public fn quote(value: text, output: ref mut u8[], escape_del: bool = false): Result<void, Error>
public fn stringify(value: Value, indent: u8 = 0): Result<text, Error>
```

## toml

Typed TOML 1.0 documents · `use std.toml` · [Source](../stdlib/toml.tk)

```tick
use std.toml_value as lex
use std.json
use std.text as strings

public struct Document {
    public source: text
    public root: json.Value
}
public fn parse(source: text): Result<Document, lex.Error>
public fn stringify(document: Document): text
public fn get(value: json.Value, name: text): Result<json.Value?, lex.Error>
public fn item(value: json.Value, index: usize): Result<json.Value?, lex.Error>
public fn kind(value: json.Value): text
public fn scalar(value: json.Value): Result<text, lex.Error>
public fn integer(value: json.Value): Result<i64, lex.Error>
public fn boolean(value: json.Value): Result<bool, lex.Error>
public fn encode(root: json.Value): Result<text, lex.Error>
```

## toml_value

TOML scalar types and error offsets · `use std.toml_value` · [Source](../stdlib/toml_value.tk)

```tick
use std.hex
use std.text as strings

public struct Error {
    public code: u8
    public offset: usize
}
public struct Scalar {
    public value: text
    public kind: text
    public next: usize
}
public fn byte(source: text, index: usize): u8
public fn next(index: usize): usize
public fn horizontal(source: text, start: usize): usize
public fn newline(source: text, at: usize): usize?
public fn comment(source: text, start: usize): Result<usize, Error>
public fn spaces(source: text, start: usize): Result<usize, Error>
public fn key(source: text, start: usize): Result<Scalar, Error>
public fn quoted(source: text, start: usize, allow_multiple: bool): Result<Scalar, Error>
public fn integral_spelling(source: text): bool
public fn atom(source: text, start: usize): Result<Scalar, Error>
```

## net

Networking namespaces and compatible IPv4 operations · `use std.net` · [Source](../stdlib/net.tk)

```tick
use std.net.core as core

public use std.net.addr as address
public use std.net.dns as dns
public use std.net.tcp as tcp
public use std.net.udp as udp
public use std.net.scoped as scoped
public use std.net.http as http
public struct IPv4 {
    public a: u8
    public b: u8
    public c: u8
    public d: u8
}
public struct Socket {
    public handle: usize
}
public struct SocketAddress {
    public ip: IPv4
    public port: u16
}
public fn parse_ipv4(value: text): IPv4?
public fn connect(ip: IPv4, port: u16): Socket?
public fn listen(ip: IPv4, port: u16): Socket?
public fn local_address(socket: Socket): SocketAddress?
public fn local_port(socket: Socket): u16?
public fn accept(listener: Socket): Socket?
public fn receive(socket: Socket, bytes: ref mut u8[4096], offset: usize, count: usize): usize?
public fn send(socket: Socket, bytes: ref u8[4096], offset: usize, count: usize): usize?
public fn send_all(socket: Socket, bytes: ref u8[4096], offset: usize, count: usize): bool
public fn close(socket: Socket): bool
```

## net_addr

net.address · `use std.net.addr` · [Source](../stdlib/net_addr.tk)

```tick
use std.text as strings

public struct Ip {
    public version: u8
    public first: u64
    public second: u64
    public scope: u32
}
public struct Endpoint {
    public ip: Ip
    public port: u16
}
public struct HostPort {
    public host: text
    public port: u16
}
public struct Error {
    public code: u8
}
public fn ipv4(a: u8, b: u8, c: u8, d: u8): Ip
public fn ipv6(first: u64, second: u64, scope: u32 = 0): Ip
public fn octet(endpoint: Endpoint, index: usize): u8
public fn pack_v4(endpoint: Endpoint, output: ref mut u8[16]): bool
public fn pack_v6(endpoint: Endpoint, output: ref mut u8[28]): bool
public fn unpack(buffer: ref u8[28]): Endpoint?
public fn split(value: text): Result<HostPort, Error>
```

## net_core

Shared network implementation helpers · `use std.net.core` · [Source](../stdlib/net_core.tk)

```tick
use std.net.addr as address

public fn socket(endpoint: address.Endpoint, mode: u8): usize?
public fn local(fd: usize): address.Endpoint?
public fn accept(fd: usize): usize?
public fn close(fd: usize): bool
public fn receive(fd: usize, buffer: ref mut u8[4096], offset: usize, count: usize): usize?
public fn send(fd: usize, buffer: ref u8[4096], offset: usize, count: usize): usize?
public fn send_all(fd: usize, buffer: ref u8[4096], offset: usize, count: usize): bool
public fn timeout(fd: usize, millis: u32, read: bool): bool
```

## net_dns

net.dns · `use std.net.dns` · [Source](../stdlib/net_dns.tk)

```tick
use std.net.addr as address

public struct Error {
    public code: u8
}
public fn resolve(host: text, version: u8 = 0): Result<address.Ip, Error>
```

## net_tcp

net.tcp · `use std.net.tcp` · [Source](../stdlib/net_tcp.tk)

```tick
use std.net.addr as address
use std.net.core as core
use std.net.dns as dns

public struct Socket {
    public handle: usize
}
public struct Error {
    public code: u8
}
public fn connect(address: text): Result<Socket, Error>
public fn connect_to(endpoint: address.Endpoint): Result<Socket, Error>
public fn listen(address: text): Result<Socket, Error>
public fn listen_at(endpoint: address.Endpoint): Result<Socket, Error>
public fn local(socket: Socket): Result<address.Endpoint, Error>
public fn accept(listener: Socket): Result<Socket, Error>
public fn receive(socket: Socket, buffer: ref mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
public fn send(socket: Socket, buffer: ref u8[4096], count: usize, offset: usize = 0): Result<usize, Error>
public fn send_all(socket: Socket, buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn close(socket: Socket): Result<void, Error>
public fn timeout(socket: Socket, milliseconds: u32, receive: bool = true): Result<void, Error>
```

## net_udp

net.udp · `use std.net.udp` · [Source](../stdlib/net_udp.tk)

```tick
use std.net.addr as address
use std.net.core as core
use std.net.dns as dns

public struct Socket {
    public handle: usize
}
public struct Error {
    public code: u8
}
public struct Datagram {
    public count: usize
    public source: address.Endpoint
}
public fn bind(specification: text): Result<Socket, Error>
public fn connect(specification: text): Result<Socket, Error>
public fn local(socket: Socket): Result<address.Endpoint, Error>
public fn receive_from(socket: Socket, buffer: ref mut u8[4096], count: usize = 4064, offset: usize = 0): Result<Datagram, Error>
public fn receive(socket: Socket, buffer: ref mut u8[4096], count: usize = 4064, offset: usize = 0): Result<usize, Error>
public fn send_to(socket: Socket, endpoint: address.Endpoint, buffer: mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn send(socket: Socket, buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn close(socket: Socket): Result<void, Error>
public fn timeout(socket: Socket, milliseconds: u32, receive: bool = true): Result<void, Error>
```

## net_scoped

Non-escaping TCP and UDP socket slots with explicit cleanup · `use std.net.scoped` · [Source](../stdlib/net_scoped.tk)

```tick
use std.net.addr as address
use std.net.core as core
use std.net.tcp as tcp
use std.net.udp as udp

public struct Error {
    public code: u8
}
public fn tcp_connect(specification: text, slot: ref mut usize[2]): Result<void, Error>
public fn tcp_connect_to(endpoint: address.Endpoint, slot: ref mut usize[2]): Result<void, Error>
public fn tcp_listen(specification: text, slot: ref mut usize[2]): Result<void, Error>
public fn tcp_accept(listener: ref usize[2], slot: ref mut usize[2]): Result<void, Error>
public fn udp_bind(specification: text, slot: ref mut usize[2]): Result<void, Error>
public fn udp_connect(specification: text, slot: ref mut usize[2]): Result<void, Error>
public fn local(slot: ref usize[2]): Result<address.Endpoint, Error>
public fn timeout(slot: ref usize[2], milliseconds: u32, receive: bool = true): Result<void, Error>
public fn tcp_receive(slot: ref usize[2], buffer: ref mut u8[4096], offset: usize = 0, count: usize = 4096): Result<usize, Error>
public fn tcp_send_all(slot: ref usize[2], buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn udp_receive_from(slot: ref usize[2], buffer: ref mut u8[4096], count: usize = 4064, offset: usize = 0): Result<udp.Datagram, Error>
public fn udp_send_to(slot: ref usize[2], endpoint: address.Endpoint, buffer: ref mut u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn udp_send(slot: ref usize[2], buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn close(slot: ref mut usize[2]): Result<void, Error>
public fn close_if_open(slot: ref mut usize[2])
```

## net_http

net.http · `use std.net.http` · [Source](../stdlib/net_http.tk)

```tick
use std.file
use std.sys
use std.text as strings
use std.entropy
use std.hex
use std.mem
use std.json
use std.net.http.fields as fields

public use std.net.http.server as server
public struct Client {
    public executable: text
    public timeout_seconds: u32
    public max_body: usize
    public redirects: u8
    public ca_file: text?
}
public struct Response {
    public status: u16
    public headers: text
    public body: text
}
public struct Metadata {
    public status: u16
    public headers: text
}
public struct Error {
    public code: u8
    public transport_status: i32
}
public fn client(): Client
public fn get(url: text): Result<Response, Error>
public fn post(url: text, body: text, content_type: text = "text/plain; charset=utf-8"): Result<Response, Error>
public fn request(config: Client, method: text, url: text, body: text?, headers: ref text[]): Result<Response, Error>
public fn json_body(response: Response): Result<json.Value, json.Error>
public fn request_bytes(config: Client, method: text, url: text, body: text?, headers: text[], output: mut u8[]): Result<Metadata, Error>
public fn put_from(config: Client, url: text, source: text, headers: text[], output: mut u8[]): Result<Metadata, Error>
public fn get_to(config: Client, url: text, destination: text, headers: ref text[]): Result<Metadata, Error>
public fn get_many(config: Client, urls: ref text[], headers: ref text[], destination: ref mut Response[]): Result<usize, Error>
public fn header(headers: text, name: text, occurrence: usize = 0): Result<text?, Error>
```

## net_http_fields

HTTP field parsing and validation · `use std.net.http.fields` · [Source](../stdlib/net_http_fields.tk)

```tick
use std.text as strings

public fn equals_name(line: text, length: usize, name: text): bool
public fn header_name_byte(value: u8): bool
public fn valid_request_header(line: text): bool
```

## net_http_server

net.http.server · `use std.net.http.server` · [Source](../stdlib/net_http_server.tk)

```tick
use std.net.tcp as tcp
use std.net.http.fields as fields
use std.text as strings
use std.hex
use std.mem

public struct Request {
    public method: text
    public target: text
    public headers: text
    public body_bytes: usize
}
public struct Error {
    public code: u8
}
public fn read(socket: tcp.Socket, body: ref mut u8[], limit: usize = 16777216): Result<Request, Error>
public fn read_next(socket: tcp.Socket, buffer: mut u8[4096], state: mut usize[2], body: mut u8[], limit: usize = 16777216): Result<Request, Error>
public fn respond(socket: tcp.Socket, status: u16, body: text, content_type: text = "text/plain; charset=utf-8", head_only: bool = false): Result<void, Error>
public fn reusable(request: Request): bool
public fn reply(socket: tcp.Socket, status: u16, body: text, headers: text[], content_type: text = "text/plain; charset=utf-8", head_only: bool = false, keep_alive: bool = false): Result<void, Error>
public fn begin_chunks(socket: tcp.Socket, status: u16, headers: text[], content_type: text = "application/octet-stream", keep_alive: bool = false): Result<void, Error>
public fn chunk(socket: tcp.Socket, buffer: ref u8[4096], count: usize, offset: usize = 0): Result<void, Error>
public fn end_chunks(socket: tcp.Socket): Result<void, Error>
```

## hw

CPU, RAM, storage, display adapters and sensors · `use std.hw` · [Source](../stdlib/hw.tk)

```tick
use std.file
use std.stream
use std.text as strings
use std.hex
use std.collections
use std.sys

public struct Error {
    public code: u8
}
public struct Cpu {
    public vendor: text?
    public model: text?
    public architecture: text
    public logical_cores: u32?
    public physical_cores: u32?
    public cpu0_khz: u64?
    public sse2: bool
    public avx_hardware: bool
    public avx2_hardware: bool
    public aes: bool
    public sha: bool
    public avx: bool
    public avx2: bool
}
public struct Memory {
    public total: u64
    public available: u64?
}
public struct Storage {
    public total: u64
    public free: u64
    public available: u64
}
public struct Gpu {
    public index: u32
    public name: text?
    public vendor: u32?
    public device: u32?
    public driver: text?
    public vram: u64?
    public available_vram: u64?
}
public struct Battery {
    public percent: u8?
    public charging: bool?
}
public fn cpu(): Result<Cpu, Error>
public fn memory(): Result<Memory, Error>
public fn storage(path: text = "."): Result<Storage, Error>
public fn gpu(index: u32 = 0): Gpu?
public fn gpu_list(destination: ref mut Gpu[], maximum_index: u32 = 63): Result<usize, Error>
public fn battery(): Battery?
public fn cpu_temperature_millicelsius(): i64?
```

## testing

Assertions and elapsed time · `use std.testing` · [Source](../stdlib/testing.tk)

```tick
use std.text

public fn check(condition: bool, label: text): bool
public fn equal_i64(actual: i64, expected: i64, label: text): bool
public fn equal_text(actual: text, expected: text, label: text): bool
public fn equal_u64(actual: u64, expected: u64, label: text): bool
public fn near_f64(actual: f64, expected: f64, tolerance: f64, label: text): bool
public fn equal_bool(actual: bool, expected: bool, label: text): bool
public fn expect_failure(failed: bool, label: text): bool
public struct Measurement {
    public iterations: u64
    public elapsed_millis: u64
}
public fn start(): u64?
public fn measure(started: u64, iterations: u64): Measurement?
```

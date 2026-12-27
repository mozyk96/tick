# Memory and ownership

Native worker entry points receive one scalar. The SDK can transfer an
open stream through [spawn_stream](SDK.md#workers-and-stream-transfer).
The parent relinquishes its slot before launch and regains it on failure.
After a successful launch only the worker may use and close that handle.
Join workers before closing semaphores or releasing other shared resources.
Never copy raw handles or pass managed array descriptors across threads.
The compiler checks loans at the call site. It cannot enforce the worker's
cleanup or prevent a callback from forging a handle.

The implemented subset uses initialized values and immutable UTF-8 text.
Literal text has static backing storage. `text_from_utf8` copies bytes
into owned backing storage that can outlive the source array. Assignments,
parameters, returns, records and array elements copy the text value, not
its bytes. The compiler retains and releases constructed text values;
the backing allocation is freed when the last owner releases it. Neither
form permits mutation of the backing bytes.

Growable arrays own heap storage, but their descriptors stay in the
declaring frame and cannot move or escape. Call parameters borrow arrays
for the duration of the call, exclusively for `mut` parameters. The
compiler releases owned arrays at every lexical exit, including loop
control and returns. This is **not** a general ownership checker:
`&`, `&mut`, raw pointers, manual deallocation, and explicit `unsafe`
blocks are not supported.

The planned ownership model starts with lexical shared and exclusive loans,
initialized/moved state per place, and non-escaping loans. A move of an owned
value invalidates its source; a move of a copyable scalar does not. Owned
values should be dropped in reverse declaration order on every exiting edge,
including return, break and future error propagation. Those rules must be
specified and implemented together with alias checks before exposing
movable resources or user-level references.

For the next design, the useful precedent from
[Rust MIR borrow checking](https://rustc-dev-guide.rust-lang.org/borrow-check.html)
is to derive move facts by dataflow on an explicit CFG and reason separately
about regions and loans. [Goose](https://github.com/aardappel/goose) shows an
allocation strategy with compiler-assigned bump stacks, inline values, and
scope-exit reclamation. Tick may apply that strategy to proven non-escaping
scratch values, not require it for all data. It does not replace lifetime or
alias proofs. Tick will not use a C transpilation stage or copy another
language's ABI.


RC.4 supports fixed byte-region references across the AMD64 C ABI.
Imports receive a borrowed pointer; exports check address nullness, nonwrapping
end and overlapping exclusive regions. These checks are in addition to
ordinary Tick bounds and loan checks. Mapping, initialization, and lifetime
of foreign storage remain the C caller's obligation; this does not add
arbitrary raw pointers or a complete ownership system.


### Explicit raw boundary (1.0.0)

`std.mem.raw` exposes a region constructed by `assume_mapped` from an
integer address and byte extent. Checked subranges, access-mode checks,
natural alignment, and non-wrapping arithmetic precede exact-width
8/16/32/64-bit volatile loads and stores. The native x86-64 assembly bridge
has no libc dependencies. It does not acquire or pin mappings, prove
lifetime, prevent aliasing of raw regions, or provide automatic release.
The caller must ensure device/memory type, access privileges, and correct
ordering; use `fence` only where appropriate to the hardware. For aligned,
ordinary RAM, 32/64-bit atomic load, exchange, fetch-add and compare/exchange
are available. These are not valid for MMIO and do not prove race freedom
for non-atomic accesses.

For ordinary hosted resource slots, register void cleanup functions with
`defer`: `file.close_if_open`, `sync.join_if_open`,
`sync.semaphore_close_if_open`, and `sys.wait_if_open`.
They consume live slots and do nothing for already cleared slots.
Explicit close/wait/join still reports errors. Cleanup waits may block;
waiters must finish before closing a semaphore. These are opt-in
scope guards, not an affine type system or an automatic ownership proof.

Scoped TCP/UDP and anonymous virtual-memory mappings use fixed two-word
slots. Whole-slot copies and overlapping exclusive calls are rejected by
the existing compiler region rules. These interfaces do not return raw
descriptors or mapped addresses, and explicit close invalidates the slot.
They still require callers not to forge or manually copy individual
implementation words. The compiler does not infer universal resource
ownership from arbitrary scalar values.

The short forms `let mut document = file.open(path) else error cause { ... }`
and `let mut area = mapping.open(size) else error cause { ... }` create
compiler-owned, opaque, non-escaping resource storage. The compiler
registers idempotent cleanup on the success edge and attempts to close
the resource on normal lexical exits (including errors and loop control).
Explicit successful close invalidates the slot first. Direct array indexing,
array intrinsics, copying, and loans to arbitrary helpers are rejected.
Only the owning SDK module can normally borrow the hidden storage, using
ordinary functions or receiver calls. The trusted `sync.spawn_stream`
operation can move a file stream to a worker, clearing the sender's slot
on success and restoring it on failure. An immutable `let` permits only
read-only SDK loans; cleanup still runs. Explicit slot APIs remain
available when manual resource lifetime is needed.
Cleanup is best-effort; explicitly close and check its result when the
failure matters. This does not cover traps, termination, arbitrary
records or raw addresses.

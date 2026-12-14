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

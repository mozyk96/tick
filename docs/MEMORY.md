# Memory and ownership

The implemented subset has only initialized scalar values and immutable text
backed by static object data. Text assignments, parameters and returns copy a
view (pointer and byte count), not the bytes. These views can outlive a
function because their backing storage lasts for the process. Mutable
bindings can replace a view but cannot mutate the backing bytes.

There are no user-visible heap allocations, references, pointers, movable
resources, or manual deallocation. Thus there are no destructor obligations
for values in this subset. This is **not** a general ownership checker.
`&`, `&mut`, explicit `unsafe` blocks, and ownership-requiring compound
types are not supported.

The planned ownership model starts with lexical shared and exclusive loans,
initialized/moved state per place, and non-escaping loans. A move of an owned
value invalidates its source; a move of a copyable scalar does not. Owned
values should be dropped in reverse declaration order on every exiting edge,
including return, break and future error propagation. Those rules must be
specified and implemented together with alias checks before exposing
heap-managed values or user-level references.

For the next design, the useful precedent from
[Rust MIR borrow checking](https://rustc-dev-guide.rust-lang.org/borrow-check.html)
is to derive move facts by dataflow on an explicit CFG and reason separately
about regions and loans. [Goose](https://github.com/aardappel/goose) shows an
allocation strategy with compiler-assigned bump stacks, inline values, and
scope-exit reclamation. Tick may apply that strategy to proven non-escaping
scratch values, not require it for all data. It does not replace lifetime or
alias proofs. Tick will not use a C transpilation stage or copy another
language's ABI.

# Tick 1.1.3

Linux x86-64 SDK update, focused on C interoperability for LumiUI.

- Nominal nullable `cptr<Tag>` values in C ABI signatures and callbacks.
- Explicit null checks, same-tag equality, pointer-sized native representation.
- Call-scoped typed C output slots (`ref mut cptr<Tag>[1]`) on AMD64.
- Native Wayland display and event-loop calls, including retained static
  callbacks and typed userdata, tested against libwayland-server.
- Existing escaping-loan and type checks remain in place.

See [FFI_CPTR.md](docs/FFI_CPTR.md) for the API and safety contract.
Foreign pointer ownership and lifetime checking, Tick-owned pinned
C-layout listener storage, and full standalone LumiUI migration remain
open work. This release does not claim otherwise.

Existing Glide 2.0.0, TLGP 1.1.0, Phys 1.1.0 and Math 1.0.0 keep their
versions. Native runtime validation is Linux AMD64; cross-object
generation does not constitute a Windows or ARM runtime release.

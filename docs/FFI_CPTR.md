# Typed foreign object pointers — 1.1.3

`cptr<Tag>` is a nullable, pointer-sized **foreign ABI value**. A declared
structure supplies a nominal tag; its layout is not used to access the pointed-to
object. It can be passed to and returned by C functions, stored in Tick
structures, and used in C callback signatures. Different tags are incompatible.

```tick
struct Display { marker: u8 }
struct EventLoop { marker: u8 }
extern "C" fn wl_display_create(): cptr<Display>
extern "C" fn wl_display_get_event_loop(d: cptr<Display>): cptr<EventLoop>
extern "C" fn wl_display_destroy(d: cptr<Display>)

fn main(): i32 {
    let d = wl_display_create()
    if cptr_is_null(d) { return 1 }
    let events = wl_display_get_event_loop(d)
    let ok = not cptr_is_null(events)
    wl_display_destroy(d)
    return if ok { 0 } else { 2 }
}
```

Use `cptr_is_null(p)` or same-tag equality to test a pointer.
`cptr_null()` constructs a null pointer only in a concrete pointer context.
There is no address arithmetic, integer conversion, or dereferencing operator.

## Call-scoped output pointer

On AMD64, a C `struct Object **out` parameter can be declared as
`out: ref mut cptr<Object>[1]`. Initialize a mutable one-element array with a
typed null pointer and pass it to the call. The C function must not retain that
loan. Tick checks mutable access, element identity and aliasing at the call site.
The pointee remains a foreign object. The one-element array is a call-scoped
slot, NOT a heap-owned listener.

## Callback lifetime and ownership boundaries

The compiler does not yet enforce pointee lifetime, non-null refinements,
ownership transfer or use-after-free for C objects. A foreign declaration is
an ABI trust boundary: it must use the actual C type and respect the declared
borrowed buffer's extent and loan duration. Copies of a `cptr` are aliases.
Do not destroy an object twice or retain an alias beyond its owner's lifetime.
A function returning a borrowed child does not keep its parent alive.
Do not use child pointers after destroying the parent. A null check is explicit,
not a guarantee that a non-null pointer is still alive.

The Wayland test registers a static Tick C callback and a typed userdata
pointer with an idle event source owned by the Wayland event loop. It calls
the callback after registration returns, dispatches the event, and confirms
a serial increment. The display remains live until after dispatch.

This is not yet the full LumiUI migration gate. Tick-owned pinned C-layout
listener storage (e.g. `wl_listener`), a checked removal/cleanup lifecycle,
and compiler-supported foreign ownership/borrowed-object lifetimes are
still required. Do not reinterpret a Tick frame address as retained userdata
or replace missing support with integer casts.

## Verification

```sh
build/tick build bootstrap/compiler.tk --release -o build/cptr-candidate
TICK=build/cptr-candidate python3 -B tests/run_tests.py ffi_typed_opaque_cptr ffi_wayland_retained_callback
```

The Wayland runtime test requires libwayland-server.so.0. The C fixture
covers actual pointer output, nullable results, identity and explicit release.
The test emits foreign target objects but only Linux AMD64 is exercised at
runtime. The Linux AMD64 release contains this implementation.

## Tick 1.1.4: native record storage (AMD64)

`cptr_new(record)` allocates a stable, zero-initialized C-layout allocation, packs the record and returns a nullable typed pointer. Unlike a Tick local's address, the object survives function return. Check for null. `cptr_load_unchecked(p)` copies a record into Tick representation as an optional value (null returns none); `cptr_store_unchecked(p,record)` writes its C fields (null returns false). `cptr_member_unchecked(p,field)` returns a typed pointer to an embedded C-layout record, or null when p is null. `cptr_free_unchecked(p)` deallocates the original allocation, and is a no-op for null.

These are explicit foreign-memory trust boundaries. Non-null does not imply valid, aligned, initialized, live, or owned memory. The caller must exclusively arrange correct allocation size and access, unregister listeners before freeing, synchronize access, and never free interior or foreign-owned pointers. A callback must not access data after freeing. The compiler does not provide linear ownership, bounds, thread safety or lifetime tracking for these pointers. Do not copy an active intrusive list's record to a new address while registered.

C `bool` maps to C99 `_Bool`, normally one byte, not to a Win32 BOOL (use i32 for that). C varargs promote bool to int.

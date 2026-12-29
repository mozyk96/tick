# Tick 1.1.4

- Native C ABI `bool` arguments, return values, callback parameters, record fields and variadic promotion. One-byte native layout, with normalization of incoming narrow values.
- Indirect C calls now accept the same typed output pointer slots as direct calls.
- AMD64 native-layout record storage: `cptr_new`, `cptr_load_unchecked`, `cptr_store_unchecked`, `cptr_member_unchecked` and `cptr_free_unchecked`.
- Real libwayland-server retained listener integration test, including allocation outside the callback, unlinking, cancellation and freeing.
- Existing SDK library versions are preserved.

The raw memory API explicitly does not track ownership or foreign lifetimes. See [FFI_CPTR.md](docs/FFI_CPTR.md). Never dereference a dangling pointer or free a borrowed member. C record memory operations are currently AMD64 only. Other targets reject these operations with E_TARGET; bool ABI object emission has separate coverage.

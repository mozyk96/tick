# Experimental Linux x86-64 kernel integration

This Kbuild example links a freestanding Tick object into a minimal native
Linux module. It only passes an 8-byte stack packet across the C ABI.
It does not use userspace syscalls, libc, allocation, floating-point
operations or global Tick process state in kernel context.

From this directory, on an x86-64 Linux machine with the **matching configured
kernel headers**:
```sh
make
```
Use KDIR to select an alternate configured kernel build tree. The Tick
compiler is taken from ../../bin/tick, or override TICK. The build requires
Python 3 and GNU binutils to preflight the generated object. The preflight
accepts only its restricted integer-only, closed-world AMD64 ELF subset
with no undefined symbols, no privileged/user-mode syscalls, no FP/SIMD,
no indirect control transfers and a bounded, non-recursive modeled Tick
call graph (1024-byte frame and 2048-byte aggregate defaults). It checks
compiler-style stack frame instructions and rejects unmodeled operations.
A preflight failure removes the generated object rather than continuing.

To check the object without kernel headers:

```sh
mkdir -p build  # run these commands at the Tick repository root
bin/tick emit-library-object examples/freestanding.tk build/tick-kernel.o
python3 bootstrap/verify_kernel_object.py build/tick-kernel.o
```

For an isolated, build-only Kbuild gate, run from the repository root:

```sh
KDIR=/path/to/configured/kernel/build python3 -B bootstrap/verify_kernel_module.py build/tick
```

The gate requires a configured tree with `Module.symvers`, rejects Kbuild
warnings, repeats the freestanding preflight, verifies ELF module metadata
and linked symbols, and records hashes and diagnostics in
`build/kernel-module.*`. It does not load the module or claim runtime
verification. The integrated Linux-hosted release verifier includes it.

This is a conservative development gate, not a compiler security proof:
memory through C-provided pointers, stack usage in external contexts,
interrupts, kernel configuration, and actual runtime behavior remain
outside its model.

This source is not a validated kernel module. Kernel-specific codegen
requirements (objtool, return thunks, CET/IBT, stack validation and
architecture flags) vary by kernel configuration. Do not load the resulting
module until its build and validation diagnostics have been reviewed.
Test in a disposable VM first. The development environment does not
contain a kernel build tree or VM runner, so Kbuild and runtime loading
cannot be verified there.

The raw Linux syscall wrapper is for userspace only, not kernel context.
Use bounded native C ABI wrappers around kernel services.

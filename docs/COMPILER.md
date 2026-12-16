# Compiler architecture

## Native compiler

[compiler.tk](../bootstrap/compiler.tk) coordinates commands, target
selection, object emission and linking. The driver loads the entry unit,
manifest, pinned packages and reachable modules. Each module owns its
source and slices of the token and syntax arenas. Import edges preserve
qualifiers and visibility. The optional [object cache](SDK.md#smart-build)
uses that complete closure before semantic analysis.

[generics.tk](../bootstrap/generics.tk) expands requests on a bounded
worklist before layout. It copies syntax nodes, rebases references and
interns concrete names in the defining module. Repeated requests share
one instance. A target-inactive branch does not request an instance.
Method selection resolves a binding to its defining module and passes
the receiver through the ordinary argument and loan checks.

Lowering resolves layouts, functions and control flow. Symbol searches
narrow to sorted module runs. Binding storage is scoped to a function.
The same TSS checks, mandatory range verification, ownership rules and
[optimization passes](OPTIMIZATIONS.md) apply to each concrete function.
The native emitters write ELF and COFF directly. The system linker consumes
the object and target libraries. Independent programs can build
concurrently via [smart_build.tk](../bootstrap/smart_build.tk).

## Native bootstrap

The [bootstrap script](../bootstrap/README.md) checks the seed digest,
builds [compiler.tk](../bootstrap/compiler.tk) twice and requires both
executables to match the seed. Target-hosted verification compares ELF
and COFF objects from successive compiler generations. See [target
support](TARGETS.md) for the supported architectures and ABI boundaries.

## Design references

[QBE](https://c9x.me/compile/) separates spill decisions from register
allocation; Tick has a smaller direct selector, not QBE's SSA allocator.
[LLVM's passes](https://llvm.org/docs/Passes.html) and
[vectorizer notes](https://llvm.org/docs/Vectorizers.html) distinguish
analysis, CFG rewrites, SLP, and loop vectorization. Tick implements a
small SLP pattern only. [egg](https://github.com/egraphs-good/egg) is a
reference for bounded rewrite exploration, not a dependency or an
implemented Tick pass. [libdivide](https://libdivide.com/) is a reference
for reciprocal division; Tick uses its own subset proof and scalar
fallback. ABI references include the
[x86-64 psABI](https://gitlab.com/x86-psABIs/x86-64-ABI),
[Arm ABI](https://github.com/ARM-software/abi-aa),
[Microsoft x64](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention),
[Windows ARM64](https://learn.microsoft.com/en-us/cpp/build/arm64-windows-abi-conventions)
and [PE/COFF](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format).

When extending the language, define the type and safety rules in the
frontend first. Add backend coverage in baseline and optimized profiles;
do not treat the existence of an encoding as a safety proof.

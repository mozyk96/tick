# Roadmap

The implemented beta subset is described in [SPEC](SPEC.md) and
[development status](../DEVELOPMENT_STATUS.md). The steps below are goals,
not features that can be enabled in the current compiler.

1. Add CFG place/loan tracking and cleanup, then owned structures, arrays,
   collections, bounded indexing, and borrowed views.
2. Extend the tagged optional implementation to additional payload types;
   add typed result values, checked conversions and arithmetic, and
   cleanup on failure or propagation. Add enums and exhaustive matching,
   monomorphization and structural interface constraints.
3. Resolve deterministic local packages and lockfiles; build Core and OS
   libraries in Tick; expose TKC APIs from Tick; establish stable trusted
   FFI declarations. Add real console input, files, math, time, and memory APIs.
4. Lower native async functions to explicit state machines with optional
   executor support. Define thread ownership transfer and data-race
   prevention before adding thread, channel, mutex and atomic APIs.
5. Qualify AArch64, other OSes, cross-linking and freestanding targets with
   target ABI tests. Implement advanced numerics and vector math only with
   verified lowering and fallback.
6. Extend Tick optimization with inlining, copy/DCE and loop passes,
   interprocedural and escape analysis, and SIMD. Check differential
   correctness before publishing performance measurements.

## Stable 1.0.0 goals

Use the Rust bootstrap compiler to build a compiler written in Tick, then
build that compiler with itself and compare semantic results across stages.
Keep the Tick IR independent of Cranelift, implement a Tick machine-code and
object emitter, and qualify its output against the bootstrap backend.
Self-hosting and Tick-owned machine-code generation are stable 1.0.0 goals,
not beta.1 capabilities.

Graphics/GPU libraries, Glide UI, further mathematics and systems libraries,
translation and reverse-engineering tools, and LumiOS are separate future
projects, not part of this compiler milestone.

# Tick 1.0.0-rc.4 — 2026-12-21

Final planned release candidate, following RC.3. No RC.5 or RC.6 is planned.
Stability and low-level functionality are the priority, not optional speed
optimization. The candidate is not the stable 1.0.0 release.

## Implemented
- Bounded C ABI byte-region parameters on AMD64 (Linux and Win64):
  `ref u8[N]`, `ref mut u8[N]` map to an ordinary C byte pointer.
  Imports, exports and C function-pointer calls use existing Tick syntax.
  Length/access/loan requirements are validated by lowering and TSS.
- C export entry guards trap null pointers, wrapping end addresses and
  overlap when either fixed byte region is exclusive. A C caller still
  must provide valid initialized memory; a foreign callee must respect
  extent, lifetime and aliasing. No unchecked general raw pointer syntax.
- Freestanding library example and assembly entry: compile to ELF64, link
  directly with ld, and execute without CRT/libc, dynamic interpreter or
  undefined external symbols. This is an isolated integer/buffer module
  test, not a booted or integrated OS kernel.
- Fixed configured creation of additional GPU windows using the same
  process-wide selection; switching adapters after initialization remains
  rejected. Default gpu.open uses automatic backend selection.
- Shared Tick Glide runner for Linux and experimental Win64, with optional
  custom effects; Windows project and COFF output. Preserved Linux CLI,
  hot reload, controls, effects and palette behavior.
- Updated stale native-memory verification and TSS replay scripts to the
  canonical syntax; missing frozen corpus is explicitly skipped for
  independent controls and still required by the full release gate.
- Updated target/spec/SDK/API/memory/safety documentation, generated HTML,
  compiler version, cache namespace and bootstrap seed.

## Verification
- Linux x86-64 native tests: 114 passed, 0 failed, 4 skipped.
  Includes fixed-buffer C ABI, foreign entry guard traps and freestanding
  direct linking and execution.
- Bootstrap: RC.4 seed == stage1 == stage2 byte for byte. SHA-256:
  271859d5a78cd6edebe57195fb3d69ae9e79a576f8a7a0ca04790dcdb70bf079.
- Differential memory verification: 46 diagnostic checks, 54 guarded
  allocation runs and randomized Linux traces.
- Native TSS guard: 167 independent controls passed; separately archived
  239-case frozen corpus is absent, not counted as a pass.
- Linux Wayland/EGL graphics, GPU pixel readback, multi-window test,
  shaders, Unicode, UI kit, GLD hot reload/protocol demo and multi-target
  builds passed with Mesa software EGL and an isolated compositor fixture.
- Vulkan built-in/custom shader SPIR-V compilation passed. No compatible
  Vulkan ICD installed, thus Vulkan pixel/Wayland presentation not run.
- Win64 COFF output for C ABI and the Glide runner passed. Windows C++
  DirectX adapter compile, PE link and execution need MinGW and Windows.
  DX12 uses D3D11On12; no DX10. No Windows executable claimed.
- Physical GPU, native Windows, full cross-target hosted execution and
  kernel integration still require external environment testing.

## Remaining scope at the original archive
- Validate the Vulkan renderer on a real Wayland machine and compile/run
  DX11/DX12 on Windows; fix discovered defects before stable release.
- Repeat Win64 compiler bootstrap and relevant native system/SDK tests
  on Windows. ARM64/i686 execution remains pending where applicable.
- No general raw pointers/MMIO/privileged instructions or portable arbitrary
  syscall API. Existing scoped regions, C aggregate ABI, fixed byte
  interoperability, system wrappers and freestanding object output cover
  a useful subset, not full kernel-development parity with C/Rust.
- General resource ownership, complete cross-thread alias proof, IME,
  clipboard, accessibility and full historical Rust Glide feature parity
  remain incomplete. See KNOWN_ISSUES.md. Physics and AI deferred to 1.1.

## Run
```sh
bin/tick --version
sh bootstrap/bootstrap.sh
TICK="$PWD/bin/tick" python3 tests/run_tests.py
python3 bootstrap/verify_native_memory.py "$PWD/bin/tick"
python3 experiments/safety-synthesis/real/replay_tick.py "$PWD/bin/tick"
python3 bootstrap/verify_tlgp_wayland.py
python3 bootstrap/verify_tlgp_vulkan.py
bin/glide run examples/kit.gld --backend vulkan --gpu high
```


## Post-archive source continuation (not packaged)
- Added explicit x86-64 mapped-region raw memory operations, volatile
  exact-width loads/stores, fence and direct Linux user-mode syscall6
  through a dependency-free native assembly bridge. Verified aligned
  access, boundaries, read-only protection, real mmap/munmap and getpid.
  The raw-address example also runs in a freestanding executable with
  no unresolved symbols or dynamic interpreter.
- Added aligned 32/64-bit atomic load, exchange, wrapping fetch-add and CAS.
  Checked result semantics, invalid regions, concurrent increments by Tick
  threads and Microsoft x64 register ABI on the Linux test host; not native
  Win64 execution.
- Added idempotent scope-exit guards for files, worker joins, child waits,
  and scoped semaphore slots. Debug and release conformance passed.
- Added external kernel-module Kbuild integration example; headers
  and VM runtime are absent. This is source-only, not a tested module.
- Added strict hardware and real-window modes to Vulkan and DirectX
  conformance. Both Tick fixtures check; Win64 C++ toolchain and actual
  Vulkan/DirectX devices remain unavailable.
- No release archive or replacement compiler seed produced for this
  continuation. General affine ownership, native kernel validation,
  real graphics runtime and cross-host verification remain open.

- Native full suite after atomic additions: 116 passed, 0 failed, 4 cross-host skips.
  Win64 COFF emission for the raw module also passes; MS ABI register tests
  are executed on Linux, not a real Windows installation.

## Second source continuation (not packaged)

- Added `std.net.scoped`: non-escaping TCP/UDP slots, occupied/type checks,
  invalidation before close, and idempotent defer cleanup. Loopback TCP and
  UDP, error cleanup and compiler rejection of whole-slot copying and
  overlapping exclusive calls passed.
- Added `std.mem.mapping`: Linux mmap/munmap and Windows VirtualAlloc/
  VirtualFree bridges, aligned bounded access and scoped ownership. Tested
  actual Linux mappings in both profiles, Win64 object emission and the
  Microsoft ABI using host stubs (not Windows execution).
- Added `std.sys.kernel`: System V x86-64 port I/O, local IRQ save/restore,
  CR2 read, local TLB invalidation, flags and pause. Machine code and
  unprivileged operations passed; privileged execution is not validated.
- Added TLGP window/shader cleanup guards and Glide runner scope cleanup.
  Hardened Vulkan acquisition timeout and terminal error handling. Linux
  Wayland fixture, software EGL readback, shader tests and Glide demo passed.
- Current native integration suite: 119 passed, 0 failed, 4 cross-host skips;
  memory verification: 46 diagnostics, 54 guarded runs and randomized traces;
  TSS: 167 independent controls, archived frozen corpus still absent.
- The prior archive and compiler seed remain unchanged. Real hardware
  Vulkan, native Windows DirectX/bootstrapping, booted kernel validation and
  language-wide affine ownership remain open. No stable release claimed.

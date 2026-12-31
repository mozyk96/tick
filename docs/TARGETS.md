# Targets — 1.0.0

RC.1 ran Linux x86-64 natively and Windows x86-64 under Wine. The
Windows-hosted compiler emitted the same Linux hello object as the Linux
compiler and linked an ELF executable that ran on Linux. Native Windows
validation remains open. RC.1 checked object emission for both i686
targets and Linux AArch64. RC.2 additionally checks native object emission
for aggregate ABI, ownership, function values and typed units. Only Linux
x86-64 execution and native fixed-point bootstrap are verified for the new
compiler here; the other execution results in the table are historical.

| Target | Object / linked format | Execution verified on | Default linker driver from Linux |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | ELF64 / ELF64 | Native Linux x86-64 | `cc` on an x86-64 GNU/Linux host, otherwise `x86_64-linux-gnu-gcc` |
| `i686-unknown-linux-gnu` | ELF32 / ELF32 | QEMU i386 | `i686-linux-gnu-gcc` |
| `aarch64-unknown-linux-gnu` | ELF64 / ELF64 | QEMU AArch64 | `aarch64-linux-gnu-gcc` |
| `x86_64-pc-windows-gnu` | AMD64 COFF / PE32+ | Wine x86-64 | `x86_64-w64-mingw32-gcc` |
| `i686-pc-windows-gnu` | i386 COFF / PE32 | Wine WoW64 | `i686-w64-mingw32-gcc` |
| Linux ARMv7-A hard-float | Not implemented | — | — |
| Windows ARM64 | Not implemented | — | — |

The experimental development-only `x86_64-none` object target is available via
`emit-kernel-object` or `emit-library-object --target x86_64-none`.
The separate `build-kernel` command creates a Limine ELF. See [KERNEL.md](KERNEL.md)
for the supported subset and verification boundaries. It is not a full bare-metal
release target yet.

The short `*-linux-gnu` spelling and Windows GCC triplets also work. For
Windows, use the GNU/MinGW target, not MSVC. ARM32 (including hard-float),
Windows ARM64, musl, macOS, and other targets are rejected.

The primary targets are Linux x86-64 and Windows x86-64. Under Wine, the
Windows compiler independently rebuilt itself, drove a Windows LLVM-MinGW
linker, and ran the SDK project workflow. The Windows compiler defaults to
the Windows GNU target and expects MinGW `gcc` on `PATH` or a driver
provided by `TICK_LINKER`. Linux AArch64 compiler-host operation was
verified under QEMU. See [known issues](../KNOWN_ISSUES.md) for secondary
targets and pending compatibility work.

## CPU and language compatibility

- **x86-64:** `generic`/`x86-64-v1` use v1, including scalar SSE/SSE2.
  `x86-64-v2` allows SSE4.1 SLP with `--simd`. `x86-64-v3` adds VEX scalar
  FP, BMI1 `andn`, and BMI2 variable shifts. `x86-64-v4` can additionally
  select EVEX 128-bit integer products (`AVX-512F/DQ/VL`). Narrow SLP does
  not widen to 512 bits. The psABI levels are ceilings, not promises to use
  every family. The selector does not yet use SSE3/SSSE3/SSE4.2-specific
  idioms, POPCNT/LZCNT, AVX2-only packed instructions, FMA, or AVX-512BW/CD.
  In particular it never contracts FP arithmetic into FMA.
- **Zen 3 and host native:** `znver3` selects the v3 ceiling and a larger
  caller-saved expression temporary pool (four rather than two). `native`
  detects individual x86 capabilities, including OS XMM/YMM and opmask/ZMM
  state, and selects that tuning policy on recognized Zen 3 models
  (including Cezanne). Explicit profiles can be built on older hosts;
  `run`/`test` guard execution against an unmet psABI level. v4 bytes were
  inspected, not executed on Ryzen.
- **i686:** `generic`/`i686` require i686 with SSE2; only i8–i32, u8–u32,
  `f32`, `bool`, `text`, and supported integer/text options are implemented.
  Explicit `i64`, `u64`, their optional forms, and `f64` are diagnosed.
  Managed/owned text (argv, `text_from_utf8`, text in records or
  arrays) emits objects; hosted execution remains unverified for the current compiler.
  `isize`/`usize` are 32-bit, as are the pointer and length in a text view.
  On x86 compiler hosts, `native` can select BMI1/BMI2 32-bit forms.
  `--simd` is not available on i686.
- **AArch64:** `generic`/`armv8-a` use Armv8-A with scalar FP and Advanced
  SIMD; `--simd` can pack i32/u32 products. Cortex-specific profiles and
  AArch64 host CPU detection are not implemented.

## Linking and ABI

```sh
tick build example.tk --target aarch64-linux-gnu -o example-arm64
qemu-aarch64 -L /usr/aarch64-linux-gnu ./example-arm64
tick build example.tk --target x86_64-pc-windows-gnu -o example.exe
wine ./example.exe
```

Install a GNU-compatible driver for the target. Windows needs
MinGW-w64 CRT and import libraries. On Linux x86-64, the Tick driver links
without startup objects or libc when the generated object has no
external runtime references. These builds are position-independent and
have no ELF interpreter or needed shared library. The compiler emits a
weak kernel entry point for compatible objects. Programs using features
such as managed text, heap arrays, buffered output, or subprocess
execution still need the CRT and appropriate development libraries.
`TICK_LINKER` overrides the driver path and `TICK_SYSROOT` supplies an
optional `--sysroot`. For x86-64 the native driver first looks for
`TICK_WIN64_LINKER` and `TICK_WIN64_SYSROOT` for Windows, or
`TICK_LINUX64_LINKER` and `TICK_LINUX64_SYSROOT` for Linux. Each setting
falls back independently. Use host paths and a GNU-compatible cross driver
with target startup objects and libraries. A missing driver is distinguished from a failed link, and the
linker's diagnostics are retained. `tick build` does not require an emulator.
Use `build` and invoke the target runner separately when `run` cannot execute
the target in the host OS.

GNU/Linux uses SysV AMD64, SysV i386 cdecl, or AAPCS64. i686 ELF currently
links a non-PIE executable (absolute read-only data addresses). Linux
objects mark a non-executable stack and link with `-z noexecstack`. Windows
uses Microsoft x64 or x86 cdecl at the CRT boundary; x64 reserves home and
outgoing stack space, emits `.pdata`/`.xdata` unwind data, and uses the MinGW
stack probe for large frames. i686 preserves the frame pointer, aligns
outgoing calls, and probes large frames inline; it has no language SEH
handlers or handler metadata. Windows executables link with NX and dynamic
base flags; code and literal data are separate sections. For x86-64 C exports, callbacks and aggregate restrictions see
[the language specification](SPEC.md).

Cross-runtime tests opt in via `TICK_TEST_{AARCH64,I686,WIN64,WIN32}_LINKER`
and matching `_RUNNER` paths. The runner receives one executable argument;
use a wrapper to provide the QEMU sysroot or Wine environment.

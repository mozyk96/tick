# Tick RC.3 — 2026-12-21

Native Linux x86-64 release candidate built from Tick sources. This candidate
contains the portable graphics foundation and native Wayland/Vulkan and EGL graphics
integration. Glide implements an expanded subset of the original GLD language.

## Language and SDK
- All 34 original stdlib files migrated to approved canonical syntax;
  73 original bootstrap/example/test Tick source files migrated.
- Embedded test fixtures migrated while retaining negative syntax and semantic
  tests; default legacy syntax disabled. Confirmed let mut remains accepted.
- SDK-only runtime intrinsic access narrowed by resolved SDK origin; the 15
  bounded compiler host operations remain exceptions for standalone bootstrap.
  This is API encapsulation, not a full TSS resource/ownership proof.
- std.bits, std.bits.wide, std.binary, std.binary.wide, std.cpu, std.device
  implemented; endian accesses check boundaries, CPU/device use existing hw.
- Math checked geometry, percentage, interpolation and statistics formulas.
- Binary file region reads/writes, append and write with close/error handling.
  Failed binary reads restore destination length; file writes are not atomic.
- Existing packaging, exact dependency pins and lockfiles exercised by the
  native integration suite. No package format change.
- SPEC, SDK, generated API and offline HTML updated to current version.

## Graphics
- std.tlgp: caller-owned RGB software raster surface, alpha compositing, clipped
  fills, sample, lines and outlines. Core has no external runtime dependencies.
- std.tlgp.image: binary PPM export using checked file regions.
- std.tlgp.font: small 5x7 bitmap font with one fallback per unsupported Unicode
  scalar. Not a general Unicode font renderer.
- std.tlgp.terminal: resampled ANSI truecolor presentation.
- std.glide: nested row/column/panel layout; labels, buttons, checkbox, slider,
  progress, and pointer hover/capture/release.
- std.glide.gld: independent .gld parsing, nested widgets, named actions and
  state bindings, layout/style properties, named and hexadecimal colors.
- std.tlgp.gpu: native Wayland xdg-shell windows, resize, title, close,
  pointer and raw key events, EGL/GLES2 rendering, vsync, rounded corners,
  gradients, shadow, glass/blur, custom GLSL ES shaders and readback.
- std.glide.gpu: direct GPU rendering, Unicode system fonts through PangoCairo,
  named effects, fade, control values and dispatch.
- Native platform bridge is C; public SDK, GLD parser, layout and runner are
  Tick. The optional Linux graphics bridge uses system Wayland, EGL, GLES2,
  Pango, Cairo and GObject libraries. Hardware rendering is required by default;
  --software explicitly permits Mesa software rendering.
- bin/glide run/check/build, bundled native Linux x86-64 runner and checker,
  hot reload of GLD and custom GLSL, configurable FPS, named bindings.
  examples/window.gld and examples/aurora.glsl demonstrate native operation.

## RC.3 component kit and build targets
- Native compiler parses and checks project.tkc build.targets, checks/builds
  each declared target, supports --linux/--windows or --target overrides.
- graphics-backend manifest requirement rejects invalid/unimplemented API
  combinations and automatically links the bundled TLGP object and system
  libraries for supported Linux x86-64 projects.
- Ready-made GLD toolbar/sidebar/card/menu/tab/status components, semantic
  buttons, heading/caption/badge/switch, visible binding and subtree collapse.
  Tick widget constructors and custom light/dark palette API, modular
  layout/navigation/effects and inline dialog/notice helpers.
- GPU selection before first EGL window: auto/low/high and explicit PCI
  adapter index; low/high use driver hints and a simple heuristic; strict
  explicit GPU selection fails unless EGL verifies the requested PCI device.
- Independent low-quality mode caps default FPS at 30 and bypasses built-in
  shadows/blur/glass.
- Native Vulkan compute backend with Wayland swapchain, device-local
  framebuffer, built-in SPIR-V, custom shaderc effects, per-image presentation
  semaphores, and direct physical GPU selection. Auto prefers Vulkan, then EGL.
- Experimental Win64 Win32/DX11 and DX12 (D3D11On12) adapter, HLSL examples,
  GPU enumeration and selection, and Windows-specific manifest linking.
  DX10 is not supported.
- Cross-platform std.time, std.sys and target.os are existing portable
  interfaces, demonstrated rather than reimplemented.
- Tests cover native ELF, Win64 COFF, multi-target manifest validation,
  automatic graphics link, UI kit action dispatch, visible binding and
  custom palette. Windows PE linking needs MinGW (unavailable here).

## Verification
- VERSION, CLI version and incremental object-cache namespace = 1.0.0-rc.3.
- Native tests: 112 passed, 0 failed, 4 skipped on unavailable target runners.
- Linux x86-64 seed == stage1 == stage2 byte for byte using bootstrap/bootstrap.sh.
  SHA-256: fdce07bb516ae6671257a259734b7509516a842d80752145eff97281d3629628
- TLGP core and system bits/binary probe emitted AArch64, Linux i686,
  Windows i686 and Windows x86-64 objects. Wide bits/binary emitted AArch64
  and Win64. PPM/GLD emitted Win64 objects. These are cross-compilation checks,
  not execution on those operating systems.
- Actual PPM frame output verified, named button action "settings" exercised,
  terminal emits valid ANSI truecolor sequences.
- Offline API/SDK/SPEC HTML regeneration and check passed.
- Separate native graphics tests passed: GPU API and pixel readback, custom shader
  compilation/error handling, gradient/blur, Unicode glyphs, control bindings,
  real Wayland socketpair protocol fixture, configure/ack, EGL frames, pointer
  events, move and close. Mesa llvmpipe provided the OpenGL implementation;
  physical GPU acceleration and a KDE desktop session were not tested here.
- RC.1 bundled cross seeds remain historical. Full cross-host reproduction,
  TSS ownership and compiler optimization are RC.4 work.

## Known scope boundary
Native graphics are validated on Linux x86-64 EGL; Vulkan and Win64 DirectX
are not runtime-validated. The portable raster SDK remains
available separately. Original Rust Glide feature parity is not complete:
editable text input/IME, popup menus, accessibility, the full GLD import/component/theme
grammar and more advanced effects are outside the implemented subset. Custom
effects use GLSL ES or HLSL rather than WGSL. X11 and WGPU native backends
are not implemented. No Vulkan ICD or MinGW toolchain is installed on the
build host. SPIR-V shader compilation and Windows Tick COFF emission passed;
Windows C++ adapter compilation and Vulkan/DirectX execution remain unverified.
Physical GPU and desktop compositor behavior
still need hardware verification. Physics and AI remain deferred to 1.1.

## Run
```sh
bin/tick --version
bin/glide check examples/window.gld
bin/glide run examples/window.gld --fps 120
bin/glide run examples/window.gld --effect aurora examples/aurora.glsl
python3 bootstrap/verify_tlgp_wayland.py
python3 bootstrap/verify_tlgp_vulkan.py
TICK="$PWD/bin/tick" python3 tests/run_tests.py
sh bootstrap/bootstrap.sh
```

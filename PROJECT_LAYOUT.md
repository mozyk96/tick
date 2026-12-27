# Project layout

The compiler and SDK use established paths (bootstrap, stdlib, native/tlgp).
They are intentionally retained so existing projects and released bootstrap
seeds continue to work. Installation has a separate, small runtime layout.

| Directory | Purpose |
|---|---|
| bin | Compiler and Glide launchers |
| bootstrap | Self-hosted compiler sources, seed, target backends and build tooling |
| stdlib | Tick SDK modules, including the portable graphics API |
| native/system | Optional architecture-level assembly bridges |
| native/tlgp | Native Wayland, Vulkan, EGL and Windows graphics adapters |
| installer | Tick Setup shared backend, CLI, Glide GUI and tests |
| packaging | Release payload preparation and bootstrap launchers |
| docs | Language, SDK and reference guides |
| registry | Append-only library index and publishing rules |
| examples | Runnable examples and tutorials |
| tests | Compiler/SDK integration tests |
| experiments | Research and benchmarks, not required by installed applications |
| build | Generated local outputs; excluded from distribution |

Installation payloads contain only the selected components: compiler,
SDK, native adapters, optional docs, examples and Glide. The installed
toolchain has a stable current/bin, current/stdlib, and
current/native/tlgp; previous is an explicitly managed rollback slot.

# Tick 1.1.1 — Glide 2.0 and independent SDK libraries

Linux x86-64 stable SDK. Includes Glide 2.0.0, TLGP 1.1.0, Phys 1.0.0 and Math 1.0.0.
The compiler version and library versions are independent.

- `tick --update`: update the entire SDK from the stable channel.
- `tick libraries`: list installed SDK library versions, offline.
- `tick update glide` (or tlgp, phys, math): fetch a newer compatible library.
- `tick update --all`: update libraries together when their versions depend on one another.
- `tick outdated`: compare installed SDK libraries with the current channel.
- `tick rollback glide`: restore the previous library version, if present and compatible.
- Existing project registry commands with an explicit index remain supported.

The library updater requires Python 3 and curl on Linux. It verifies SHA-256, validates library ownership and dependencies, and atomically exchanges a staged SDK generation. It preserves the compiler, separate SDK rollback generation and optional graphics selection. Packages are tied to the SDK version; exact native dependencies and compatible source-library ranges prevent mixing incompatible native renderers. Rollback is available after a library update, not on a freshly installed SDK.

Glide 2.0 includes responsive grids, themed controls, independent panel reveal and spring motion,
SVG textures with symbolic tint, frosted materials, reduced-motion/transparency options and a runnable demo.
See the Glide 2.0 guide for implementation limits.

Upgrade the existing 1.1.0 installation with `tick --update`.
The legacy 1.1.0 archive is retained for recovery.

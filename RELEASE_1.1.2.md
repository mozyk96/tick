# Tick 1.1.2

A Linux x86-64 SDK maintenance release. The native compiler is self-hosted; the seed and both bootstrap stages reproduce the same executable on the reference build environment.

- Setup detects managed installations, displays installed and bundled versions, and offers local updates and repair. Both CLI and native GUI support checking the stable online SDK channel on Linux.
- Refined native GUI, accessible labels, and preserved existing installation checks and rollback.
- Phys 1.1.0 is bundled, with 36 SI formulas and eight constants across mechanics, thermodynamics, electricity, waves, optics and fluids. Libraries remain independently updateable.
- Fixed 32-bit target emission for `std.bits.insert`; added boundary tests for full-width and high-bit insertions.
- Existing Glide 2.0.0, TLGP 1.1.0 and Math 1.0.0 are unchanged.

## Verification scope

The Linux x86-64 compiler and installer are the release target. Cross-target object emission is exercised by the regression suite; native Windows and other cross-target runtime execution are not claimed in this release. GPU UI tests use an isolated Wayland fixture and software rendering, not physical GPU validation.

[Installation](INSTALL.md) · [Physics](docs/PHYS.md) · [Known issues](KNOWN_ISSUES.md)

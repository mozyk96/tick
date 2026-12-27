# Tick 1.0.0 — release draft

The planned first stable API baseline for Tick. The Linux x86-64 local
verification is current; publication remains pending the required gates.
This document is not a published release.

- Self-hosted native Tick compiler with checked arithmetic, generics, native C ABI, lexical resource checks and ELF/COFF code generation.
- Math vectors, quaternions, numerical formulas and exact integer polynomial identities.
- Phys analytic spring motion, translational scenes, 2D/3D angular rigid bodies and distance joints.
- TLGP rendering, native OpenGL ES depth-tested indexed 3D meshes, Unicode text, glass and effects.
- Glide native Tick UI on TLGP, layout, animation, elastic interactions, keyboard navigation, Unicode editing, clipboard and scrolling.
- DEFLATE, ZIP32 and a pinned, append-only library registry.
- Native Linux Setup with graphical folder selection, component choices, integrity verification, repair, rollback and uninstall.
- Low-level native layout queries including nested field offsets, scoped opaque virtual-memory ownership, 32/64-bit mapped atomic operations, and AMD64 CPUID/XCR0/TSC probes.
- Conservative kernel object preflight for integer-only freestanding code, with a build-only Kbuild metadata verifier; actual kernel integration remains unverified.
- Offline SDK documentation and 872 public declarations pinned for additive 1.x compatibility.

## Linux installation

After the verified release is published, download `Tick-Setup-Linux-x86_64.tar.gz` and `SHA256SUMS`. Verify the download, then extract and run:

```sh
sha256sum -c SHA256SUMS
tar -xzf Tick-Setup-Linux-x86_64.tar.gz
./Tick-Setup/setup-gui.sh
# or: sh Tick-Setup/install.sh
```

The graphical installer requires Wayland and the graphics runtime libraries described in [INSTALL.md](INSTALL.md). Use CLI installation otherwise. The SDK targets x86-64 GNU/Linux.

## Verification and boundaries

- 127 native tests passed (including release-gate controls), four cross-host checks skipped.
- Seed and two self-hosted compiler rebuilds were byte-identical; independently compiled Linux ELF objects and hosted compiler rebuilds also matched.
- 46 memory diagnostic checks, 54 guarded allocation runs and randomized traces passed.
- Local SDK conformance fixtures, native file and worker lifetimes, and Python DEFLATE/ZIP interoperability passed.
- Isolated Wayland, Mesa software EGL/OpenGL ES, clipboard, Unicode, depth and UI readback passed.
- Native Linux Setup CLI/GUI and full SDK install, application builds, verify and uninstall passed. Redesigned native GUI click-to-install also passed at 720×560 and 640×560, including the new vertically centered text renderer.
- Windows COFF emission and Vulkan SPIR-V compilation were checked. This does **not** establish native Windows/DirectX or physical Vulkan rendering support.
- Local HTTP/1.1 and HTTPS client and server regressions, certificate and hostname validation passed. The stunnel example remains unverified in the current environment.
- Frontend, body lowering, optimizer, mutated IR, LTO, source package and smart-build checks passed.
- The strict release gate remains blocked by absent frozen TSS and external format corpora, Z3 tools, Windows linker/runner, configured Kbuild headers and a real graphics session. Native Windows, actual kernel-module integration and other hosted targets remain unverified. No release archive or tag has been produced for this draft. Linux candidate CI has no publication permissions.
- Advanced physics (mesh collision/CCD), IME and accessibility are outside the implemented baseline.

See [KNOWN_ISSUES.md](KNOWN_ISSUES.md) for limits and [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) for the 1.x policy.

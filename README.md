# Tick 1.1.3 — Typed foreign C pointers

Linux x86-64 stable SDK. Update a managed installation with `tick --update`.

[Download Tick 1.1.3](Tick-1.1.3-Linux-x86_64.tar.gz) · [SHA-256 checksums](SHA256SUMS) · [Release notes](https://github.com/mozyk96/tick/blob/master/RELEASE_1.1.3.md)

```sh
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf Tick-1.1.3-Linux-x86_64.tar.gz
sh Tick-Setup/install.sh
```

New: nominal nullable C object pointers, typed output slots on AMD64, and native callbacks with typed userdata. Compiler-managed foreign lifetimes and pinned listener storage are not yet supported.

Libraries remain Glide 2.0.0, TLGP 1.1.0, Phys 1.1.0 and Math 1.0.0. Independent library updates use `tick libraries`, `tick outdated`, `tick update --all` and `tick rollback <library>`.

Tested: 129 compiler tests passed (4 skipped), reproducible native seed, CLI and GUI setup, 1.1.2 → 1.1.3 update, SDK rollback and independent library upgrade/rollback. Earlier archives remain available.

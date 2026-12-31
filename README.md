# Tick 1.2.0 — kernel development SDK

Linux x86-64 SDK. Update a managed installation with `tick --update`.

[Download Tick 1.2.0](Tick-1.2.0-Linux-x86_64.tar.gz) · [SHA-256 checksums](SHA256SUMS) · [Release notes](https://github.com/mozyk96/tick/blob/master/RELEASE_1.2.0.md)

```sh
sha256sum -c SHA256SUMS
tar -xzf Tick-1.2.0-Linux-x86_64.tar.gz
sh Tick-Setup/install.sh
```

Experimental AMD64 kernel objects, Limine ELF builds, checked low-level
memory/boot/firmware APIs, initial interrupt ABI, and a temporary QEMU ISO
runner. Real VM boot and privileged runtime verification remain incomplete.

Verified locally: reproducible compiler seed, 140 native tests passed (4
skipped), CLI/GUI setup, complete SDK installation, 1.1.4 → 1.2.0 upgrade,
SDK rollback and independent library update/rollback. Full cross-platform
and physical hardware gates were not completed. No new Windows binary.

Libraries remain Glide 2.0.0, TLGP 1.1.0, Phys 1.1.0 and Math 1.0.0; previous
SDK archives remain available.

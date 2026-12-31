# Tick 1.3.0 — Android preview SDK

Linux x86-64 SDK. Update a managed installation with `tick --update`.

[Download Tick 1.3.0](Tick-1.3.0-Linux-x86_64.tar.gz) · [SHA-256 checksums](SHA256SUMS) · [Release notes](https://github.com/mozyk96/tick/blob/master/RELEASE_1.3.0.md)

```sh
sha256sum -c SHA256SUMS
tar -xzf Tick-1.3.0-Linux-x86_64.tar.gz
sh Tick-Setup/install.sh
```

Experimental Android backend: Glide to native Material 3 Compose, ARM64 and
x86-64 Tick objects, generated JNI, manifest and Gradle build project.
Real Android SDK APK compilation and device/emulator runtime verification
remain pending. The kernel target is also experimental.

Previous SDK archives and library versions remain available.

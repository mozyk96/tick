# Tick 1.3.0

This Linux x86-64 SDK release introduces an **experimental Android target**.
The stable 1.x language baseline and existing Linux workflows are retained.

- Glide layouts generate native Jetpack Compose Material 3 UI.
- Tick compiles Android ARM64 and x86-64 relocatable native objects.
- Public scalar callbacks receive generated JNI wrappers with a checked ABI.
- The build driver generates the manifest, Gradle project, permissions and
  native bridge. It can request SDK package installation with consent.
- `tick new NAME --android`, `tick android doctor|setup|generate`,
  `tick build --android`, `tick run --android` and debug AAB generation.

See [Android development](docs/ANDROID.md) for supported widgets,
configuration, requirements and limitations. The host-side generator and
callback tests do not substitute for a real APK build and Android runtime
test. The Android backend is not yet production-ready or feature-complete.
The existing kernel target remains experimental.

Install or upgrade through the normal Linux SDK channel.

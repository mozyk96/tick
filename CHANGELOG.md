# Changelog

## 1.0.0-beta.1 — experimental prerelease

First candidate of the restarted release line. The former 1.0.0–2.0.0 releases remain immutable as Legacy / Experimental.

- Separate release channel and prerelease-aware SDK update ordering.
- Explicit legacy-to-beta migration using Setup with rollback.
- SDK-version-specific library archives and manifests.
- More specific lexical diagnostics, up to eight unterminated-string errors across physical lines, and formatting error locations.
- Focused CLI errors, command-specific help and tick update as the SDK update command.
- Conservative did-you-mean suggestions for local names and named arguments.
- Fix the else if regression test, baseline GNU property metadata preflight, and GCC C bool header binding.

The diagnostic and CLI overhaul is ongoing; this prerelease is not a stable language release.

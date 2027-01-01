# Tick 1.0.0-beta.2

Experimental prerelease of the restarted stable-1.0 development line. It supersedes beta.1 on the isolated SDK channel, not the historical 1.x–2.0.0 artifacts.

## Changes

- Bounded independent parser and native function-body diagnostics, precise argument syntax and project manifest errors, JSON diagnostic records and `--diagnostics=json`.
- Non-destructive `tick migrate` for compatibility spellings and historical keyword/operator tokens.
- Inference from ordinary optional bindings, indexed arrays, explicitly typed Result handlers, and declared record methods. Normal type/ownership/range/return checks remain authoritative.
- Updated CLI help, language reference, and SDK documentation.

## Boundaries

Linux x86-64 glibc 2.34+ remains the reference host. Native linking still uses the system C linker. Parser recovery stops on unbalanced delimiters; declaration/range errors remain phase-fatal. Generic/method inference and typed error propagation are not universally inferred. This is not a stable API/ABI promise. Native Windows, hardware Vulkan and other platforms require separate runtime verification. See CHECKPOINTS.md and KNOWN_ISSUES.md.

Next milestone: beta.3, standard library and Glide coherence.

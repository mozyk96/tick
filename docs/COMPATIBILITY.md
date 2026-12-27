# Tick 1.x compatibility policy

This policy takes effect at the published 1.0.0 baseline. Pre-publication
development changes do not constitute a released language version.

- Existing valid 1.0 source projects must continue to compile and retain
  their documented behavior throughout 1.x. New constructs are additive.
  Changing syntax, the meaning of expressions, ownership or documented
  error semantics requires a new major version.
- Documented public standard-library imports, function signatures, record
  fields and construction contracts remain available. Do not add required
  fields to existing public records or remove optional argument defaults.
  Introduce new names or types instead. Internal compiler and native-adapter
  implementation details are not public APIs.
- GLD properties and controls retain their layout and event meaning. Add
  optional properties and new controls rather than reinterpreting existing
  valid documents. Rendering bug fixes and platform font differences do not
  promise pixel-identical appearance.
- Existing TKC/TKL formats remain readable. New formats must be versioned;
  never silently reinterpret existing data or overwrite published package
  digests. Native object ABI compatibility is per documented target, not a
  promise that arbitrary third-party binaries run across architectures.
- New capabilities may be introduced in minor versions, bug fixes in patch
  versions. Unsupported experimental capabilities must be marked as such.
  Security and correctness fixes may reject previously invalid or unsafe
  inputs; document such changes.
- Maintain old source fixtures, representative package installation tests and
  public API snapshots. Run them against each candidate release before
  publication. This is a compatibility commitment, not a guarantee that bugs
  in future unreleased versions cannot occur.

The language, SDK and separate library versions can evolve independently
where the package's declared Tick compatibility permits. The major version
is not a cap on functionality.

The development baseline is stored in [compatibility-1.0.json](compatibility-1.0.json).
Run `python3 -B docs/check_compatibility.py` in the repository to reject removal
or mutation of any of its declarations while allowing new declarations and
modules. It is provisional until publication; after publication do not rewrite
the baseline to bypass a compatibility failure. This check is structural;
runtime semantics still require the existing source and behavior fixtures.

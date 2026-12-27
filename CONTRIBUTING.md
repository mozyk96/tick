# Contributing to Tick

Thank you for exploring Tick. Feedback from people who try the compiler and SDK is especially useful.

## Start here

- [Install the SDK](INSTALL.md) and try [the examples](examples).
- Check [the language specification](docs/SPEC.md), [SDK guide](docs/SDK.md) and [known issues](KNOWN_ISSUES.md).
- Browse [existing issues](https://github.com/mozyk96/tick/issues) before opening a new one.

## Report a bug

Include the output of `tick --version`, operating system and architecture, the exact command, a minimal reproducible Tick program, expected and actual output, and any compiler diagnostics. For graphics bugs, include the GPU, driver, renderer and whether the display session is Wayland. Remove personal information from logs.

## Propose a change

Explain the use case, the smallest example that demonstrates the problem, and any compatibility implications. For a substantial language or API change, discuss the design in an issue before implementation.

## Development

Follow [bootstrap instructions](bootstrap/README.md). On the verified Linux x86-64 reference host, run the relevant native tests and compatibility checks:

```sh
python3 -B tests/run_tests.py
python3 docs/check_compatibility.py
python3 docs/render.py --check
```

Report which tests were actually run and distinguish verified results from untested platforms. Include a regression test for fixes when possible. Keep changes focused and preserve documented 1.x compatibility.

For performance measurements, see [the historical benchmark methodology](experiments/backend-perf/README.md). Report the compiler revision, hardware, flags, workload, trial count, full results and whether output matched. Do not generalize from a single workload.

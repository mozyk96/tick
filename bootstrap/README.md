# Native bootstrap

Run `sh bootstrap/bootstrap.sh` on x86-64 GNU/Linux. It verifies the
decompressed seed against `seed/SHA256SUMS`, builds the compiler twice
from source with the object cache disabled, and installs `build/tick`
only if all three executables match byte for byte. Use `-o PATH` for a
different destination and `TICK_BOOTSTRAP_DIR` for the scratch directory.

Install zstd, grep and GNU coreutils/diffutils. Reproducing this seed requires
the same linker and startup objects. The script adds `-g0 -s` to exclude
host-specific debug paths. The Linux checkpoint seed uses Debian 13 GCC 14.2.0-19 with its
native GNU linker and startup objects. Set `TICK_LINUX64_LINKER`
to the matching driver if the system default differs. Another
linker can produce identical stages with a different final executable,
which fails the seed check. For development, use the verified compiler
to build changed sources directly into a new path, for example
`build/tick build bootstrap/compiler.tk --release -o build/candidate`.

## Cross seeds

The AArch64 and Windows binaries in this checkpoint are the previous
seed generation, kept intact as recovery seeds. Their refresh is pending
a configured target linker/runner. Current cross objects emit successfully;
do not treat that as a target-hosted fixed point.

Run `bootstrap/verify_cross_seed.sh win64` and
`bootstrap/verify_cross_seed.sh aarch64` from the repository root after
the Linux bootstrap. Set `WIN_CC` and `ARM64_CC` to driver wrappers
running Zig 0.17.1 with `cc -target x86_64-windows-gnu -g0 -s "$@"` and
`cc -target aarch64-linux-gnu -g0 -s "$@"` respectively. Set `WINE` and
`ARM64_RUNNER` to Wine and a QEMU wrapper with the target libc sysroot.
Each runner takes the executable followed by its arguments.

The script checks the decompressed target seed, compares it with a
fresh cross-build from the Linux compiler, and runs the target seed
and its successor to recompile the same source. Both objects and binaries
must match. All three links use the same external cross driver with
`SOURCE_DATE_EPOCH=1` to make the PE timestamp deterministic.

## Native tests

After bootstrapping, run `python3 -B tests/run_tests.py` from the repository
root on Linux x86-64. Use Python 3.11 or later and GNU binutils. Pass
substrings of test names to run a subset. Set `TICK` to test a different
compiler. Examples include `python3 -B tests/run_tests.py checked_file_io`
and `TICK=build/candidate python3 -B tests/run_tests.py parser_spans`.

The suite exercises CLI behavior, diagnostics and executable output.
Small Tick probes call the compiler modules directly. Cross-execution
requires a pair of executable paths per target. The runner receives
the program path as its first argument. A missing linker skips that
target, while a configured linker without its runner fails the test.

| Target | Linker | Runner |
| --- | --- | --- |
| Linux AArch64 | `TICK_TEST_AARCH64_LINKER` | `TICK_TEST_AARCH64_RUNNER` |
| Linux i686 | `TICK_TEST_I686_LINKER` | `TICK_TEST_I686_RUNNER` |
| Windows x86-64 | `TICK_TEST_WIN64_LINKER` | `TICK_TEST_WIN64_RUNNER` |
| Windows i686 | `TICK_TEST_WIN32_LINKER` | `TICK_TEST_WIN32_RUNNER` |

## Integrated release checks

Run from the repository root on x86-64 GNU/Linux. The integrated script
uses the native bootstrap above, Bash, Python 3.11 or later, GNU binary
utilities, the zstd CLI, a Linux C toolchain, a MinGW-compatible cross driver, Wine
and a Windows-hosted linker. Use absolute paths for the cross driver
and Wine wrapper. The HTTP tests use loopback, OpenSSL, stunnel and
current curl executables for both platforms. Use a Windows curl build
that supports explicit PEM CA files. No external HTTP service is needed.

Supply a directory containing [JSONTestSuite at 1ef36fa](https://github.com/nst/JSONTestSuite/tree/1ef36fa01286573e846ac449e8683f8833c5b26a)
as `JSONTestSuite/` and [toml-test at 96fd088](https://github.com/toml-lang/toml-test/tree/96fd088448ec0f4d9f061c730ed7854399c46faf)
as `toml-test/`. Both must be clean Git checkouts at the listed commits.
Replace the sample tool paths below with local paths.

```sh
export TICK_LINUX64_LINKER=/path/to/zig-cc-wrapper
export WIN_CC=/usr/bin/x86_64-w64-mingw32-gcc
export WINE=/usr/bin/wine
export WIN_TICK_LINKER='C:\llvm-mingw\bin\gcc.exe'
export WIN_CURL=/opt/windows/curl.exe
export STUNNEL=/usr/bin/stunnel
export KDIR=/path/to/configured/x86-64/kernel/build
python3 bootstrap/release_preflight.py /path/to/corpora
bootstrap/verify_release.sh /path/to/corpora
python3 docs/render.py --check
```

The preflight reports missing tools, corpus inputs, original frozen TSS
checkpoints, a configured Kbuild tree with `Module.symvers`, and a live
Wayland session before the expensive bootstrap.
It does not validate execution. The integrated runner calls it automatically
and must still pass all strict runtime checks. It also requires Python
Z3, the Z3 CLI, and `markdown-it-py`. Actual native Windows validation
remains separate from Wine; use `verify_tlgp_directx.py --require-native-windows
--require-runtime --require-hardware --window` on a Windows host with a
current native Tick binary and MinGW-compatible C++ compiler. The Kbuild
gate only builds and inspects the module. Its runtime gate must be tested
in an appropriate disposable VM separately. The GitHub workflow only
validates a Linux candidate and does not publish any tag or release.

The integrated runner supplies the Win64 test pair from `WIN_CC` and
`WINE`. Configure the remaining pairs above for all-target execution.
The harness saves per-suite logs, primary compiler binaries and compared
objects below `build/release.*`. It always compares Windows-hosted Linux
object emission with native emission. To also link and execute that Linux
example, set `WIN_LINUX_LINKER` to the Windows path of a GNU-compatible
Linux x86-64 cross driver with access to its sysroot. To rerun only
the SDK, use `bootstrap/verify_sdk.sh /path/to/tick /path/to/corpora`.
The reference generator uses `markdown-it-py`. Regenerate after edits
with `python3 docs/render.py`.

## Individual bootstrap probes

Use the integrated scripts to check byte-for-byte object reproduction and
run representative programs after self-compilation:

```sh
sh bootstrap/bootstrap.sh
sh bootstrap/verify_linux_bootstrap.sh
CC=x86_64-w64-mingw32-gcc WINE=wine sh bootstrap/verify_windows_bootstrap.sh
```

The Windows script links the first Win64 compiler from a Linux-hosted
Tick object and compares its output with two successive Win64-hosted
rebuilds under Wine. Set `WIN_TICK_LINKER` to the Windows path of a
GNU-compatible linker driver to also verify the Win64 compiler's own
linker invocation, explicit-output project builds, and project runs.

To exercise individual compiler modules, run the probes directly.

```sh
build/tick run bootstrap/x86_probe.tk --release
build/tick run bootstrap/lexer_probe.tk --release
build/tick run bootstrap/lexer_conformance.tk --release
build/tick build bootstrap/source_probe.tk --release -o build/source-probe
./build/source-probe < examples/hello.tk
build/tick run bootstrap/syntax_expr_conformance.tk --release
build/tick run bootstrap/syntax_program_conformance.tk --release
```

`numeric_digits.tk` scans digits and separators using checked byte access.
The lexer probe covers bases 2, 10 and 16, malformed separators, UTF-8
boundaries and end of input.

`lexer.tk` uses the digit scanner to classify full numeric literals. It also
scans comments, newlines, keywords, Unicode identifiers, punctuation,
operators, and quoted literals. The conformance executable checks kind
codes and byte spans, including diagnostics for malformed input, and reads
tokens through a checked fixed-array window. This is an in-memory token
cursor backed by a complete growable token collection, not a parser.
`source_loader.tk` reads a bounded source file into a growable `u8[]`.
`text_from_utf8` validates and copies those bytes to an independently
owned text value. Its validator is written in Tick in `source_utf8.tk`.
Regenerate the embedded compiler copy after changing the validator with
`python3 bootstrap/generate_utf8_runtime.py > bootstrap/utf8_runtime_source.tk`.
The compiler-phase verification checks that the generated source matches.
The source probe connects the loader to the lexer and parser. The
`syntax_*.tk` modules build a source-spanned arena AST, which is exercised
on entire Tick files, for example `./build/source-probe < bootstrap/lexer.tk`.
The probe stops after parsing; it does not resolve imports or emit code.

The lexer builds with the committed `lexer_unicode_data.tk`. For
regeneration, place Unicode 18.0.0
[DerivedCoreProperties.txt](https://www.unicode.org/Public/18.0.0/ucd/DerivedCoreProperties.txt)
and [DerivedGeneralCategory.txt](https://www.unicode.org/Public/18.0.0/ucd/extracted/DerivedGeneralCategory.txt)
in one directory. Verify the Alphabetic and numeric ranges with

```sh
python3 bootstrap/generate_lexer_unicode.py /path/to/ucd | cmp - bootstrap/lexer_unicode_data.tk
```

The standalone header writers are checked byte for byte against the
compiler's ELF and COFF objects for all five targets.
Checked frame byte buffers and the `file_open`/`file_read`/`file_write`/
`file_close` intrinsics are exercised by the native and cross-runner tests.
`binary_stream.tk` uses checked ranged file transfers for byte-exact chunked
reads and writes, including short-write retries. The module does not own its
descriptors or provide a compiler entry point. Reproduce the object-header
comparison, file I/O and stream tests from the repository root:

```sh
python3 -B tests/run_tests.py tick_object_headers checked_file_io bootstrap_binary_stream
```

See the [architecture notes](../docs/COMPILER.md) for the compiler pipeline.

The compiler includes a generated subset of the SDK SHA-256 module so
that package and cache validation work without a configured SDK. Refresh
with `python3 bootstrap/generate_sha256.py > bootstrap/sha256.tk` after
changing those primitives. The release suite checks this file byte for byte.

## Focused compiler-phase checks

Run these from the repository root with an existing self-hosted compiler.
Set `WIN_CC` to a Win64 GNU-compatible compiler driver and `WINE` to a
runner for additional Win64 callback and aggregate ABI tests.

```sh
bootstrap/verify_compiler_phase.sh /path/to/tick
python3 -B experiments/safety-synthesis/real/replay_tick.py /path/to/tick
(cd experiments/safety-synthesis/real && python3 -B -m unittest discover -s tests)
```

The last two commands use the preserved beta.4 research checkpoints
and local Z3 installation described in the
[research notes](../experiments/safety-synthesis/real/README.md).
The compiler itself requires neither of them.

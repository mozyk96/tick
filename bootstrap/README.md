# Native bootstrap

Run `sh bootstrap/bootstrap.sh` on x86-64 GNU/Linux. It verifies the
decompressed seed against `seed/SHA256SUMS`, builds the compiler twice
from source, and installs `build/tick` only if all three executables
match byte for byte. Use `-o PATH` for a different destination and
`TICK_BOOTSTRAP_DIR` for the scratch directory.

Install zstd, grep and GNU coreutils/diffutils. Reproducing this seed requires
the same linker and startup objects. The seed linker adds `-g0 -s` to
exclude build-machine debug paths. Its `cc` is a shell wrapper running
`zig cc "$@"` with Zig 0.17.1 (LLD 22.1.8). Set `TICK_LINUX64_LINKER`
to the path of that wrapper if the system default differs. Another
linker can produce identical stages with a different final executable,
which fails the seed check. For development, use the verified compiler
to build changed sources directly into a new path, for example
`build/tick build bootstrap/compiler.tk --release -o build/candidate`.

## Cross seeds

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

## Reproduce the RC.1 release checks

Run from the repository root on x86-64 GNU/Linux. The integrated script
uses Bash, the locked Rust toolchain, Python 3.11 or later, GNU binary
utilities, the zstd CLI, a Linux C toolchain, a MinGW-compatible cross driver, Wine
and a Windows-hosted linker. Use absolute paths for the cross driver
and Wine wrapper. The HTTP tests use loopback, OpenSSL, stunnel and
current curl executables for both platforms. Use a Windows curl build
that supports explicit PEM CA files. No external HTTP service is needed.

Supply a directory containing [JSONTestSuite at 1ef36fa](https://github.com/nst/JSONTestSuite/tree/1ef36fa01286573e846ac449e8683f8833c5b26a)
as `JSONTestSuite/` and [toml-test at 96fd088](https://github.com/toml-lang/toml-test/tree/96fd088448ec0f4d9f061c730ed7854399c46faf)
as `toml-test/`. Replace the sample tool paths below with local paths.

```sh
export WIN_CC=/usr/bin/x86_64-w64-mingw32-gcc
export WINE=/usr/bin/wine
export WIN_TICK_LINKER='C:\llvm-mingw\bin\gcc.exe'
export WIN_CURL=/opt/windows/curl.exe
export STUNNEL=/usr/bin/stunnel
bootstrap/verify_release.sh /path/to/corpora
python3 docs/render.py --check
```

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
cargo build --locked
sh bootstrap/verify_linux_bootstrap.sh
CC=x86_64-w64-mingw32-gcc WINE=wine sh bootstrap/verify_windows_bootstrap.sh
```

The Windows script links the first Win64 compiler from a Linux-hosted
Tick object and compares its output with two successive Win64-hosted
rebuilds under Wine. Set `WIN_TICK_LINKER` to the Windows path of a
GNU-compatible linker driver to also verify the Win64 compiler's own
linker invocation, explicit-output project builds, and project runs.

Run from the repository root on x86-64 GNU/Linux with the Rust toolchain
and the SDK's ordinary GCC-compatible system driver:

```sh
cargo build --locked
mkdir -p build
target/debug/tick build bootstrap/x86_probe.tk --release -o build/x86-probe
target/debug/tick build bootstrap/lexer_probe.tk --release -o build/lexer-probe
target/debug/tick build bootstrap/lexer_conformance.tk --release -o build/lexer-conformance
target/debug/tick build bootstrap/source_probe.tk --release -o build/source-probe
target/debug/tick build bootstrap/syntax_expr_conformance.tk --release -o build/syntax-expr-conformance
target/debug/tick build bootstrap/syntax_program_conformance.tk --release -o build/syntax-program-conformance
./build/x86-probe
./build/lexer-probe
./build/lexer-conformance
./build/source-probe < examples/hello.tk
./build/syntax-expr-conformance
./build/syntax-program-conformance
```

`x86_fields.tk` contains the existing beta.3 leaf instruction-field port.
`numeric_digits.tk` ports the digit-and-separator loop from
`src/syntax.rs`, using the new native checked UTF-8 byte access. It returns
a byte offset or `none`; the lexer probe covers base 2, 10 and 16, malformed
separators, UTF-8 boundaries, and EOF. It does not tokenize source or
replace the Rust scanner in the production compiler.

`lexer.tk` uses the digit scanner to classify full numeric literals. It also
scans comments, newlines, keywords, Unicode identifiers, punctuation,
operators, and quoted literals. The conformance executable checks kind
codes and byte spans, including diagnostics for malformed input, and reads
tokens through a checked fixed-array window. This is an in-memory token
cursor backed by a complete growable token collection, not a parser.
`source_loader.tk` reads a bounded source file into a growable `u8[]`.
`text_from_utf8` validates and copies those bytes to an independently
owned text value. Its validator is written in Tick in `source_utf8.tk`.
The source probe connects the loader to the lexer and parser. The
`syntax_*.tk` modules build a source-spanned arena AST, which is exercised
on entire Tick files, for example `./build/source-probe < bootstrap/lexer.tk`.
The probe stops after parsing; it does not resolve imports or emit code.

The Tick lexer uses the committed `lexer_unicode_data.tk` at build time and
does not call Rust for Unicode classification. The table is pinned to the
Unicode version in its header. To refresh it against the Stage 0 reference:

```sh
rustc bootstrap/generate_lexer_unicode.rs -o build/generate-lexer-unicode
./build/generate-lexer-unicode > bootstrap/lexer_unicode_data.tk
```

`elf64_header.tk`, `elf32_header.tk` and `coff_header.tk` port the object
header writers and are checked byte-for-byte against `backend/elf` and
`backend/coff` for the x86-64, AArch64, i686, Win64 and Win32 targets.
Checked frame byte buffers and the `file_open`/`file_read`/`file_write`/
`file_close` intrinsics are exercised by the native and cross-runner tests.
`binary_stream.tk` uses checked ranged file transfers for byte-exact chunked
reads and writes, including short-write retries. The module does not own its
descriptors or provide a compiler entry point. Reproduce the object-header
comparison, file I/O and stream tests from the repository root:

```sh
cargo test --locked --test beta2_native tick_object_headers_match_native_writers
cargo test --locked --test beta2_native checked_file_io
cargo test --locked --test beta2_native bootstrap_binary_stream
```

The Rust recovery compiler builds [compiler.tk](compiler.tk). Each
subsequent stage can build the next from Tick source with a system linker.
Keep the compiler itself within the recovery grammar. Use the Tick-written
driver for RC.1 generics, methods and SDK workflows. See the
[architecture notes](../docs/COMPILER.md).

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

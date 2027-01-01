# Development checkpoints

These commits are buildable source snapshots, not released SDKs.
VERSION tracks the packaged SDK; development checkpoints between releases retain its value.

## Beta.2 checkpoint 1

- Native build and check report up to four independent function-body errors.
- Later errors are collected in fresh lowering arenas; partial IR is never emitted or cached.
- Parser errors, declaration errors and range verification errors still stop the affected phase.
- Regression test checks three independent bodies, failed output suppression and a valid build.

Build from the verified prior seed:

    sh bootstrap/bootstrap.sh --dev

The resulting compiler is build/tick; set TICK_STDLIB to the repository's stdlib when running it directly.

## Beta.2 checkpoint 2

- `tick migrate FILE.tk` normalizes `let mut` to `mut` and `elif` to `else if`, keeping both source spellings accepted.
- Preserves comments and strings verbatim. Refuses lexical errors and never overwrites existing files.
- `--check` reports whether migration is needed; `-o FILE` creates a separate file. This is deliberately not a general 1.x API migration.
- Updated language specification and command help.

## Beta.2 checkpoint 3

- Function calls diagnose missing argument separators and quoted argument labels with actionable suggestions.
- Unsupported backend diagnostics show the actual supported CLI flag (`--backend native`).
- The full checkpoint 2 integration sweep found one message-contract regression; checkpoint 3 addresses it.

## Beta.2 checkpoint 4

- `TICK_DIAGNOSTICS=json tick check FILE.tk` emits structured compiler diagnostic records on stderr for editors and external tooling.
- Records include severity, code, path, message and start/end locations (one-based Unicode scalar lines/columns and zero-based UTF-8 byte offsets). Async source-map remapping is shared with terminal rendering.
- Other CLI/setup output is still human-readable; consumers should parse the JSON record lines only. Default terminal output is unchanged.

## Beta.2 checkpoint 5

- Migration can now normalize historical `pub`, `loop`, `&&`, `||`, `!`, and `::` tokens in addition to the compatible spellings.
- Unrecognized lexical errors still stop migration. No new legacy syntax is accepted by the compiler itself.
- Updated HTML and Markdown specification; regression covers a migrated multi-module program.

Verification at checkpoint 5: bootstrap development stage1 == stage2; full native integration suite 174 passed, 0 failed, 4 skipped. This does not certify a new packaged SDK, native Windows/Android or hardware runtime.

## Beta.2 checkpoint 6

- Infer a function return type from a local optional binding with an else value or control-flow block, without requiring a redundant annotation.
- Retain strict fallback, range, ownership and return-path validation; typed Result/try inference is not extended here.
- Added positive and negative regression tests and the detailed [agent handoff](AGENT_HANDOFF.md).

Verification at checkpoint 6: self-host stage1 == stage2; native integration suite 175 passed, 0 failed, 4 skipped; generated API/HTML matches current Markdown and VERSION (`/usr/bin/python3 docs/render.py --check`). Not a packaged release or new hardware verification.

## Beta.2 checkpoint 7

- Infer function results from indexing a typed local array, an inferred fixed array literal, or an annotated array parameter, including forward calls.
- Infer only the element, not an escaping array or loan; retain normal element, index, bounds and return checks.
- Focused native tests: 4 passed, 0 failed.

## Beta.2 checkpoint 8

- Native and freestanding WebAssembly compile commands accept `--diagnostics text|json` (or `--diagnostics=json`), overriding the environment. Setup/manifest and other CLI errors remain human-readable.
- CLI rejects missing, invalid, or repeated diagnostic-format values; program arguments after `run --` do not affect compiler output.
- Focused native tests: 5 passed, 0 failed.

## Beta.2 checkpoint 9

- Reports up to four independent parser errors in balanced top-level declarations. Recovery synchronizes only at a declaration after a newline with a balanced delimiter stack; mismatches/unclosed delimiters stop recovery.
- Diagnostic-only replay uses fresh syntax arenas. The failed original parse is never lowered, cached or emitted. Lexical recovery is unchanged.
- Focused tests cover three independent errors, a clean declaration between failures, suppression of cascades after unmatched delimiters, and no executable on failure.

Verification at checkpoint 9: stage1 == stage2; full native integration suite 178 passed, 0 failed, 4 skipped; generated documentation check passed.

## Beta.2 checkpoint 10

- Infer the result from a local `let value = call() else error cause { ... }` when the direct callee explicitly returns `Result<T, E>` with a supported success-payload type.
- Works for imported calls and text/scalar payloads; normal lowering checks the handler and return paths. Does not infer a propagated Result contract for `try`, create speculative layout, or resolve arbitrary generic/method signatures.
- Focused tests: 7 passed, 0 failed.

## Beta.2 checkpoint 11

- Manifest semantic validation reports project.tkc source positions and exact field paths for invalid project names/entries, target-list conflicts/duplicates, optimization levels and numeric limits.
- Manifest parse/schema/semantic diagnostics now support the JSON format in addition to compiler diagnostics. Non-manifest CLI/setup errors remain text.
- Focused tests: 7 passed, 0 failed.

Verification at checkpoint 11: stage1 == stage2; full native integration suite 180 passed, 0 failed, 4 skipped. No new hardware/packaged SDK validation.

## Beta.2 checkpoint 12

- Infer function results from explicitly typed declared methods on concrete local or parameter record receivers, including imported records.
- Namespace imports keep priority; normal lowering continues to enforce visibility, argument contracts and writable receiver ownership. Generic, unannotated and implicit module-level method cases are not extended.
- Focused tests: 4 passed, 0 failed.

## Beta.2 release

- Release compiler, installer, cache version and verified seed: 1.0.0-beta.2.
- Strict bootstrap: seed == stage1 == stage2.
- Full native compiler integration: 181 passed, 0 failed, 4 skipped.
- Local SDK regression gate passed, including 872 preserved API declarations, native install/update/uninstall and Glide. Physical Vulkan skipped because no compatible ICD was available.
- Next development stage: beta.3 SDK and Glide.

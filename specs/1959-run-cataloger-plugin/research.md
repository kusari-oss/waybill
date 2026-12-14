# Research: run a cataloger plugin

Read at `1799cdc3` (main at `ffe5d797` plus this spec).

## R1. Where a plugin runs

**Measured** (`cli/scan_cmd.rs`):
- Spec 1958 reads imported files at line 3457, before the dump directory (3472) and the selection (3478).
- The scan root is bound at line 3999 (`let (root_path, …) = …`): for `--path`, the path as given; for `--image`, the extracted root.
- The scan request is built at about line 4193.

**Decision.** Plugins run in `scan_cmd` right after the root is bound, in the order named. Each run yields an `ImportedDocument`, appended to spec 1958's list. From there everything is spec 1958's:
- the documents go to `ScanRequest.imports`;
- `for_member` sets none (FR-004: archive members run no plugin);
- they become `ImportedCataloger`s after the built-in list.

A plugin runs once per scan, before any cataloger runs.

**Two consequences:**
- **C256.** The selection is built at line 3478, before any plugin has run. The plugin documents' ids join it after the runs (`Selection::with_imports`), and C256's record is computed then.
- **The dump directory.** Created at line 3472, it would be left behind, empty, by a plugin that fails later, against FR-010. The "exists and is not a directory" refusal stays before the scan (spec 1957). Creating the directory moves into `write_cataloger_documents`, just before the first document is written. A scan that fails for any reason now leaves no dump directory.

**`--no-package-db`.** Spec 1958's refusal widens to "an import or a plugin" (FR-011). It still comes before anything runs.

## R2. The runner

**Measured** (`scan_fs/package_db/nix/eval/invoke.rs:66`, `run_bounded_program`):
- null stdin;
- stdout and stderr each read to the end on a thread, with no size limit;
- `try_wait` polled until a deadline, then `kill`;
- only `status.success()` reported;
- errors are the Nix tier's `DegradationReason`.

**Decision:** a runner of its own in the new `scan_fs/catalog/plugin.rs`, with the same poll-and-kill loop and four differences:
- **stdin:** the context document is written on a thread, then the pipe is closed. A write error (the plugin exited, or never reads) is ignored; the run's outcome decides.
- **stdout:** read on a thread through `take(SIZE_LIMIT + 1)`, the result sent over a channel. More than `SIZE_LIMIT` bytes means "over the limit": the child is killed and the run refused.
- **The deadline covers the output too** (analyze U1). After the child exits, the runner waits for the stdout result only until the same deadline. A plugin can exit and leave a process of its own holding its stdout (`sleep 30 &`), and waiting for end of file would then outlast any budget. Output still open at the deadline counts as past the budget.
- **stderr:** inherited, so a plugin's own messages reach the operator as it writes them, never mixed into the document.
- **The exit status:** returned whole, so a message can say `exit status: 2` or `signal: 9`.

**Alternative:** generalising `run_bounded_program`. Rejected: its two callers need captured stderr and a null stdin, and their error type is the Nix tier's.

## R3. Naming, resolving and pinning

**Decision:** `sbom scan --plugin <PATH>[@sha256:<HEX>]`, repeatable.
- **Pin:** a value ending in `@sha256:` followed by exactly 64 hex digits (either case) carries a pin. Any other `@sha256:` suffix is refused as a malformed pin, before anything runs. A path that itself contains `@sha256:` cannot be named; the docs say so.
- **Resolving (FR-002):** the path is canonicalised against the working directory, following links, and the canonical path is what runs. `Command::new` searches `PATH` for a bare name such as `plugin`; an absolute path never does.
- **Refusals before the run:**
  - a missing path: "no such file";
  - a directory: "is a directory, not a program";
  - a file that cannot be read for its digest.
- **Digest:** SHA-256 of the canonical file's bytes, compared with the pin before the run.

Plugins are trusted, so a change between the digest and the exec is not defended against.

**Spawn errors:**
- `PermissionDenied`: "is not executable";
- anything else: "cannot be run", with the system's message, e.g. a `.py` file on Windows.

**Measured at T009 and on CI:** an executable file with no `#!` line never succeeds, but it fails differently by platform. On macOS, `Command` runs it with `/bin/sh` (an `execvp`-style fallback for `ENOEXEC`), so it fails on its exit status (127, "command not found" for a non-script). On Linux (CI's runner) the macOS expectation failed; by glibc's `posix_spawn`, which has no shell fallback, it fails to spawn (inference, not measured). The test accepts either, and prints the result if it is anything else.

## R4. What a plugin receives

**Decision** (clarification 1):
- the program is the canonical plugin path;
- `argv[1]` is the scan root, as the scan holds it (for `--path` the path as given, for `--image` the extracted root);
- the working directory and the environment are waybill's;
- stdin carries one line of JSON, then end of file:

```json
{"schema":"waybill-plugin-context/v1","root":"<root>","scan_mode":"path","offline":false}
```

- `scan_mode` is `path` or `image`; `offline` is the global `--offline`.
- The root in the document is the path's text, lossily converted; `argv[1]` passes it exactly.
- The context is under 4 KiB, below any pipe buffer, so writing it never waits on a plugin that does not read it.

## R5. The time budget

**Measured:**
- `--gradle-timeout-secs` defaults to 300, with `value_parser!(u64).range(1..)`, so clap refuses 0 (`scan_cmd.rs:321`).
- The example plugin runs in 0.05 / 0.05 / 0.06 s (min / median / max of 3; Python 3.9.6, this machine).

**Decision** (clarification 4): `--plugin-timeout-secs <N>`, default 300, `range(1..)`, for every plugin. A plugin reads the operator's tree as the Gradle tier does, so the same ceiling. The budget stops a plugin that hangs; it is not a performance target, which is why it sits about 5,000 times above the example's run time.

## R6. Messages

Every message starts `--plugin: <path as named>:`, as spec 1958's start `--import-catalogers: <file>:`:

| Case | Message |
|---|---|
| missing | `no such file` |
| a directory | `is a directory, not a program` |
| malformed pin | `the pin must be @sha256: and 64 hex digits` |
| pin mismatch | `its sha256 is <actual>, not the pinned <pin>` |
| not executable | `is not executable` |
| cannot spawn | `cannot be run: <system message>` |
| non-zero exit | `exited with <status>` |
| timeout | `ran past its <N>-second budget (--plugin-timeout-secs) and was stopped` |
| output over the limit | `wrote more than <SIZE_LIMIT> bytes` |
| document refused | spec 1958's message for the same mistake |

## R7. Reading the output, and provenance

**Decision.** Spec 1958's `read_document(path)` splits in two:
- the file reading (size, bytes);
- `parse_document(bytes, label)`, which does the version read, the parse, the status and `check`, with `label` prefixing every message.

A plugin's stdout goes through `parse_document`. A plugin document's `sha256` is the digest of its stdout (clarification 2).

`ImportedDocument` gains `plugin: Option<String>`, the plugin file's digest:
- `reference()` adds `"plugin": {"sha256": <digest>}` when it is set;
- items for imported files are unchanged, byte for byte, and so is C325.

The repeated-id refusal (spec 1958) runs over files and plugin documents together, after the runs.

## R8. The stderr line

**Decision:** one `WARN` per plugin before it runs (FR-009), so a hang is attributed: `running plugin <path> (sha256 <hex>) with your permissions, unsandboxed; its output is accepted as written`. Spec 1958's import line is not repeated for a plugin's document: there is no file.

## R9. The example

**Measured:** `examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py` has mode `100644` in git, starts with `#!/usr/bin/env python3`, and takes the project directory as its one argument.

**Decision:**
- Make it `100755`; it then runs as a plugin unchanged, with the scan root as its argument.
- `tests/plugin_runs.rs` runs it through `--plugin` on `project/` and compares with spec 1958's import of the committed output. Components, keys, root and edges must be equal; C326 differs only by the `plugin` field (the stdout equals the committed file byte for byte, so even the document digest agrees).
- Windows cannot run it by its `#!` line: the test is Unix-only, as spec 1958's Python rule allows, and fails on CI's Linux and macOS when `python3` is absent.

## R10. Docs and their test

**Measured:** no doc mentions `--plugin` today.

**Decision:**
- `cataloger-documents.md` gains "Running a plugin: `--plugin`". The Trust section gains two lines: running a plugin runs its code with your permissions, and `--offline` reaches a plugin as a request waybill cannot enforce.
- Spec 1958's `plugin_docs_warning` test checks both `--import-catalogers` and `--plugin`, and the help of both options.
- The CLI reference and the CHANGELOG link Trust.

## R11. Tests

- **Unit** (`plugin.rs`): pin parsing; the context JSON; the runner against small `#!/bin/sh` scripts written by the tests:
  - writes a document;
  - copies its stdin into the root (to check the context);
  - never reads stdin;
  - exits 3;
  - sleeps past a 1-second budget;
  - writes past a small limit (the limit is a parameter).
- **Integration** (`tests/plugin_runs.rs`, Unix):
  - US1: path, image, archive member, stderr line, offline in the context, C326's `plugin`, three formats;
  - US2: every failure mode end to end, with no SBOM and no dump directory;
  - US3: pin match and mismatch;
  - US4: the example.

## R12. Iteration

As spec 1958:
- a build-time subset per step;
- the gate as the only full suite;
- push, corpus dispatch and PR together;
- mutations of new logic only.

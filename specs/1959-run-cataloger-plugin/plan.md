# Implementation Plan: Run a cataloger plugin (#453)

**Branch**: `1959-run-cataloger-plugin` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1959-run-cataloger-plugin/spec.md`

## Summary

**How a plugin is named and run.** `sbom scan --plugin <PATH>[@sha256:<HEX>]` (repeatable, unstable) runs each named program once per scan, right after the scan root exists (research R1). The plugin:
- is resolved to a canonical path, so nothing is looked up on `PATH`;
- is digested and checked against an optional pin;
- gets the scan root as its one argument and a one-line context document on stdin (R4);
- inherits waybill's environment and its stderr stream;
- runs under `--plugin-timeout-secs` (default 300, R5).

**What happens to its output.** Its stdout, read up to spec 1958's 64 MiB limit, goes through spec 1958's `parse_document`. It becomes an `ImportedDocument` with the plugin's digest, so everything after (checks, joining, C325, C326, C256) is spec 1958's. C326's item for a plugin document gains `"plugin": {"sha256": …}`, and file imports are unchanged (R7).

**Failure and refusals.** Every failure ends the scan with exit 1, naming the plugin and the reason (R6). The dump directory is now created only when the first document is written, so a failure leaves nothing behind (R1). `--no-package-db` with a plugin is refused.

**The example and the docs.** Spec 1958's example becomes executable and runs as a plugin (R9). The trust docs and their test extend to `--plugin` (R10).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate.
- **Primary dependencies:** existing only: `std::process`, `std::thread`, `sha2` + `data-encoding`, `serde_json`, `clap`, `tracing`, `anyhow`; spec 1958's `catalog::import`. **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:**
  - unit tests in the new `scan_fs/catalog/plugin.rs`, running small `#!/bin/sh` plugins the tests write;
  - `tests/plugin_runs.rs` (Unix);
  - spec 1958's `plugin_docs_warning`, `imported_documents` and `example_plugin` updated;
  - the build-time subset per step, and the gate once.
- **Target platform:** every host waybill builds on. Plugin tests are Unix-only: they need `#!` scripts. On Windows a plugin must be an executable.
- **Project type:** CLI.
- **Performance goals:** none beyond the budget. Without the option nothing new runs.
- **Constraints:** SBOMs byte-identical without the option; a failing plugin leaves no output.
- **Scale:** any number of plugins, run one after another.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. Running an external program follows existing practice (the Nix, Gradle and Go tiers, the git submodule reader). |
| III. Fail closed | Pass. Every plugin failure ends the scan with nothing written. |
| IV. Type-driven correctness | Pass. The pin is parsed into a type before anything runs; the document goes through spec 1958's typed checks. |
| VII. Test isolation | Pass. Test plugins are scripts the tests write; offline. |
| X. Transparency | Pass. Each plugin is named with its digest on stderr and in C326. |
| Strict boundaries | Pass. Scan mode only; no C; no `.unwrap()` in production. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation

```text
specs/1959-run-cataloger-plugin/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/cli.md
├── checklists/requirements.md
└── measurements/
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-cli/src/scan_fs/catalog/plugin.rs     # new: Plugin (path, pin), parse, context, the runner, run() -> ImportedDocument
waybill-cli/src/scan_fs/catalog/import.rs     # read_document split; parse_document(bytes, label); ImportedDocument.plugin; reference(); check_unique
waybill-cli/src/scan_fs/catalog/mod.rs        # module declaration
waybill-cli/src/cli/scan_cmd.rs               # --plugin, --plugin-timeout-secs; refusals; runs after the root; C256 after runs; dump dir created at write time
waybill-cli/src/scan_fs/catalog/document.rs   # nothing (format unchanged)
docs/reference/cataloger-documents.md         # Running a plugin; Trust extended
docs/reference/sbom-format-mapping.md         # C326's plugin field
examples/plugins/waybill-fixture-deps/        # script executable; README
waybill-cli/tests/plugin_runs.rs              # the suite
waybill-cli/tests/plugin_docs_warning.rs      # --plugin added
```

## Order of work

1. **Split the reader** (`parse_document`), add `ImportedDocument.plugin` and its C326 field, and move the repeated-id check into `check_unique`. Spec 1958's tests pass unchanged.
2. **The plugin module, tests first:** pin parsing, resolving, digest, the context, and the runner (stdin, bounded stdout, inherited stderr, budget, exit status), each against a written script.
3. **The options:**
   - `--plugin` and `--plugin-timeout-secs`;
   - refusals before anything runs (malformed pin, `--no-package-db`);
   - the runs after the root is bound, each with its WARN line;
   - repeated ids checked over files and plugins together;
   - C256 after the runs;
   - the dump directory created at write time.
4. **The suite** (`plugin_runs.rs`): US1–US3 end to end.
5. **The example:** executable; the US4 test against spec 1958's import.
6. **Docs:** the reference page, the catalog row, the CLI reference, the CHANGELOG; the docs test covering `--plugin` and its help.
7. **Mutations** of new logic only.
8. **Finish:** the gate, then push, the corpus dispatch and the PR together.

## Complexity Tracking

None.

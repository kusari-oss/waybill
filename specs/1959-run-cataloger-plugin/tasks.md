# Tasks: Run a cataloger plugin (#453)

**Input:** `specs/1959-run-cataloger-plugin/`: the spec (4 clarifications), the plan, research R1–R12, the data model, `contracts/cli.md` and the quickstart.
**Base:** `main` at `ffe5d797`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-006 are tests.

**Rules for every task** (the practice since 2026-12-14):
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test plugin_runs --test imported_documents --test example_plugin --test plugin_docs_warning --test cataloger_documents --test cdx_regression --test spdx_regression --test spdx3_regression`. Drop a `--test` whose file does not exist yet.
- **The gate** is the only full suite. Never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic; the runner selects its subset at build time. Restore with `cp` and check with `cmp`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency. Test trees use synthetic `waybill-fixture-*` names, and test roots are canonicalized (#1977). Test plugins are `#!/bin/sh` scripts the tests write, so plugin tests are Unix-only.
- **Trust stance:** plugins are trusted. The checks catch mistakes, with messages that point at them.
- **Public text:** no mention of moving any built-in cataloger to a plugin.
- **The end:** push, corpus dispatch (`-f branch=`) and PR together; the corpus result is added to the description afterwards; no commit after the corpus run.

## Phase 1: Setup

- [X] T001 Re-derive research's measured facts at the branch head, and correct `research.md` where one has moved:
  - **R1** (`waybill-cli/src/cli/scan_cmd.rs`): imports read, the selection built, the dump directory created, the root bound, the scan request built (line numbers).
  - **R2:** `run_bounded_program` gives a null stdin and captures stderr.
  - **R5:** `--gradle-timeout-secs` is `default_value_t = 300` with `range(1..)`.
  - **R9:** `examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py` is `100644`.
  - **R10:** no doc under `docs/`, `examples/`, `README.md` or `CHANGELOG.md` mentions `--plugin`.

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first in `waybill-cli/src/scan_fs/catalog/import.rs`:
  - **`parse_document(bytes, label)`:** every message starts with `label`; a valid document parses as `read_document` parses it.
  - **`reference()`:** with `plugin: Some(<hex>)` it adds `"plugin": {"sha256": <hex>}`; with `None` it is byte-identical to spec 1958's.
  - **`check_unique`:** refuses two documents with one id, naming both `file`s.
- [X] T003 Implement in `import.rs` (research R7):
  - split `read_document` into the file reading and `parse_document(bytes, label)`;
  - add `ImportedDocument.plugin: Option<String>`, with `reference()` writing it;
  - move the repeated-id check into `check_unique`, used by `read_documents`.

  T002 passes. Spec 1958's suites (`imported_documents`, `example_plugin`) pass unchanged. Commit.

## Phase 3: User Story 1 — run a plugin as part of a scan (P1) 🎯 MVP

**Goal:** `sbom scan --plugin <PATH>` runs the program on the scan root and imports what it writes.

**Independent test:** `cargo nextest run --test plugin_runs -E 'test(/s1959_us1/)'`.

- [X] T004 [US1] Write unit tests first in a new `waybill-cli/src/scan_fs/catalog/plugin.rs`. The tests run `#!/bin/sh` scripts, so the test module and its helpers sit under `#[cfg(all(test, unix))]` (analyze C1). A `return` shim on other platforms fails Windows clippy.
  - **`Plugin::parse`:**
    - a plain path has no pin;
    - `p@sha256:<64 hex>` pins it (upper case is accepted, stored lower case);
    - a suffix of 63 hex digits, or with a non-hex digit, is refused.
  - **`context_line`:** the exact JSON for `path`, `image` and `offline` (research R4).
  - **The runner,** against `#!/bin/sh` scripts written in a tempdir:
    - a script that prints a document returns its stdout;
    - a script that copies its stdin to a file returns, and the file holds the context line;
    - a script that never reads stdin and prints a document returns.
- [X] T005 [US1] Implement `plugin.rs` (data model; research R2–R4, R6–R8):
  - **`Plugin { named, pin }`**, with `parse`.
  - **`resolve`:** canonicalise, refuse a directory, digest, compare the pin.
  - **`context_line`.**
  - **The runner:**
    - the canonical path as the program, the root as `argv[1]`;
    - stdin written on a thread, then closed, with write errors ignored;
    - stdout read through `take(limit + 1)` on a thread, which sends its result over a channel. The runner waits for it only until the same deadline. A plugin that exits but leaves a process holding its stdout is past the budget when the output is still open at the deadline; it never hangs the scan (analyze U1);
    - stderr inherited;
    - the `try_wait` poll with a deadline and `kill`;
    - it returns the bytes or a `RunError` (spawn, exit status, budget, over the limit).
  - **`run(plugin, root, scan_mode, offline, budget) -> anyhow::Result<ImportedDocument>`:** R6's messages, then `parse_document` with label `--plugin: <named>`; `plugin: Some(digest)`.

  Declare the module in `waybill-cli/src/scan_fs/catalog/mod.rs`. T004 passes.
- [X] T006 [US1] Add the options in `waybill-cli/src/cli/scan_cmd.rs` (`contracts/cli.md`):
  - `--plugin <PATH[@sha256:HEX]>`: repeatable, help starting `[unstable]` and naming `docs/reference/cataloger-documents.md#trust`;
  - `--plugin-timeout-secs <N>`: default 300, `range(1..)`.

  Then:
  - **Before anything runs:** parse every `--plugin` (a malformed pin refused), and widen spec 1958's `--no-package-db` refusal to plugins.
  - **After the root is bound:** for each plugin in order, emit research R8's WARN line, then `run` it, and append its document to `imports`. Run `check_unique` over files and plugins together.
  - **Then:** add the plugin ids to the selection (`with_imports`) and compute C256's record.
  - **Test literal:** the `ScanArgs` test literal gets both fields.
- [X] T007 [US1] Move the dump directory's creation from before the scan into `write_cataloger_documents` (research R1). The "exists and is not a directory" refusal stays before the scan. `tests/cataloger_documents.rs` passes unchanged.
- [X] T008 [US1] Write `waybill-cli/tests/plugin_runs.rs` (Unix). Plugins are `#!/bin/sh` scripts that print a v1 document; the test points them at files through an environment variable it sets (which also shows the environment is inherited). Tests `s1959_us1_*`:
  - **Three formats:** the plugin's packages appear with C325. C326's item has `plugin.sha256` equal to the script's digest, and `sha256` equal to the digest of what it printed.
  - **stderr:** the WARN line, with the path and digest, before the scan's other output.
  - **Context:** written to a file named by the environment variable, it equals the context line, with `offline: true` under `--offline`; `argv[1]` equals the root.
  - **Image scan** (`common::synthetic_image`): `argv[1]` is the extracted root, and the plugin's paths resolve under it.
  - **Archive member:** a tree holding a tar member; the plugin appends a line to a counter file and runs once.
  - **`--dump-catalogers`:** the plugin's cataloger has a document saying `ran`.
  - **Resolving:** a bare name (`waybill-fixture-plugin.sh`) is resolved against the working directory, not `PATH`. A different script of that name on `PATH` does not run.

  Subset green. Commit.

## Phase 4: User Story 2 — a failing plugin ends the scan (P1)

**Goal:** every failure names the plugin and the reason, and nothing is written.

**Independent test:** `cargo nextest run --bins --test plugin_runs -E 'test(/s1959_us2|plugin::tests/)'`.

- [X] T009 [US2] Write unit tests in `plugin.rs`:
  - **Runner failures:**
    - a script exiting 3 gives the exit status;
    - `sleep 5` under a 1-second budget gives the budget, and returns in under 3 seconds;
    - a script that starts `sleep 30 &` (holding stdout) and exits 0 gives the budget under a 1-second budget, and returns in under 3 seconds (analyze U1);
    - a script printing past a 16-byte limit gives "over the limit";
    - a non-executable file gives the spawn error;
    - a script with no `#!` line gives the spawn error.
  - **`resolve` failures:** a missing path, a directory, a pin mismatch (naming both digests).
  - **Messages:** each failure renders as research R6's table says.
- [X] T010 [US2] Complete `run`'s mapping of every `RunError` and `resolve` failure to R6's messages, if T005 left any. T009 passes.
- [X] T011 [US2] In `plugin_runs.rs`, tests `s1959_us2_*`: one end-to-end case per failure row of `contracts/cli.md`:
  - `--no-package-db`;
  - a malformed pin;
  - missing; a directory; not executable;
  - exit 3;
  - past `--plugin-timeout-secs 1`;
  - more than 64 MiB on stdout (`head -c 67108865 /dev/zero`);
  - a v0 document; a `waybill:` key; a plugin that writes nothing (analyze C3);
  - a plugin and an imported file with one id.

  Each:
  - exits 1;
  - the message names the plugin and the reason;
  - no SBOM file exists;
  - the `--dump-catalogers` directory given was not created (SC-002).

  Subset green. Commit.

## Phase 5: User Story 3 — pin a plugin to the file that was reviewed (P2)

**Goal:** a pin ties a run to one file.

**Independent test:** `cargo nextest run --test plugin_runs -E 'test(/s1959_us3/)'`.

- [X] T012 [US3] In `plugin_runs.rs`, tests `s1959_us3_*`:
  - **A match:** pinned to its own digest, the plugin runs, and the SBOM equals the unpinned run's. The pin is also accepted in upper case.
  - **A mismatch:** after one byte of the script changes, the same pin is refused before the plugin runs. The script would create a marker file if run, and the marker is absent.
  - **Unpinned:** the digest is on stderr and in C326.
  - **A link (analyze C3):** naming a symlink to the script, the digest on stderr and in C326 is the target's, and a pin to the target's digest runs.

  Subset green. Commit.

## Phase 6: User Story 4 — the example runs as a plugin, and the docs say what that means (P2)

**Goal:** the example works as a plugin; every doc that mentions `--plugin` carries the warning.

**Independent test:** `cargo nextest run --test plugin_runs --test plugin_docs_warning -E 'test(/s1959_us4|s1958_us4/)'`.

- [X] T013 [P] [US4] Make the example executable (`chmod +x`, and `git update-index --chmod=+x examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py`). Add a "Run it as a plugin" section to its `README.md`, under the warning.
- [X] T014 [US4] In `plugin_runs.rs`, `s1959_us4_the_example_runs_as_a_plugin`: with `python3` on `PATH`, scan `project/` with `--plugin <script>`, and scan again with spec 1958's `--import-catalogers expected/…json`. Compare:
  - components, `waybill-fixture-deps:owner`, the root and the edges: equal;
  - C326: equal except the `plugin` field, and the document `sha256` equal.

  Without `python3`: fail when `CI` is set on Linux or macOS, else print `S1959-PYTHON-ABSENT` and return.
- [X] T015 [US4] Write the docs:
  - **`docs/reference/cataloger-documents.md`:** a "Running a plugin: `--plugin`" section (`contracts/cli.md`, the context, pinning, the budget, `--offline` as an unenforceable request). Trust gains the two lines in research R10.
  - **`docs/reference/sbom-format-mapping.md`:** C326's `plugin` field.
  - **`docs/user-guide/cli-reference.md`:** `--plugin` and `--plugin-timeout-secs` rows, linking Trust.
  - **`CHANGELOG.md`:** an `Added` entry linking Trust, and a `Changed` entry: `--dump-catalogers` creates its directory when the first document is written, so a failed scan leaves none (analyze C2).
  - **The dump's wording:** `cataloger-documents.md`'s dump section and the `--dump-catalogers` help say when the directory is created.
- [X] T016 [US4] Extend `waybill-cli/tests/plugin_docs_warning.rs`:
  - the checker covers `--plugin` as well as `--import-catalogers`;
  - the control gains a `--plugin` text with neither the section nor the link;
  - the help test checks both options.

  SC-005. Subset green. Commit.

## Phase 7: Polish

- [X] T017 Write `specs/1959-run-cataloger-plugin/measurements/mutate.py` (spec 1958's runner, with this subset) and `mutations.md`. Mutate the new logic only:
  - **Parsing and resolving:** pin parsing; canonicalising (PATH safety); the directory refusal; the pin comparison.
  - **The context:** each field.
  - **The runner:** stdin closed; the stdout limit; the deadline; the exit status check; stderr inherited.
  - **Provenance and order:** the `plugin` field in `reference()`; `check_unique` over files and plugins together; C256 after the runs; the `--no-package-db` widening.
  - **Wiring:** the dump directory's creation moved; archive members (no plugins); the WARN line.

  Every survivor is explained or killed (SC-006).
- [X] T018 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [ ] T019 Run the gate. Confirm no Cargo file changed against `main`, and that every committed SBOM baseline passed unchanged (SC-004).
- [ ] T020 Push, dispatch the corpus with `-f branch=1959-run-cataloger-plugin`, and open the PR (`Refs #453`), all in one step. Add the corpus result to the description when it reports.

## Dependencies

- **Setup → Foundational:** T001 → T002 → T003.
- **US1** needs T003. T004 → T005 → T006 → T007 → T008.
- **US2** needs T005 for the unit tests (T009, T010) and T006 for the end-to-end tests (T011).
- **US3** needs T006; the pin logic is in T005.
- **US4:** T013 any time. T014 needs T006. T015 and T016 need T006 (the options' names and help).
- **Polish:** T017 after US4; T018 at any time after T008; then T019 → T020.

## Parallel opportunities

T013 (the example's mode and README) and T015 (the docs) are writing, not building, and can be done while a suite runs. Code tasks otherwise run in sequence: they build the same crate.

## Implementation strategy

- **MVP:** Phases 1–3. A plugin runs and its document is imported.
- **Then:** US2 (failures) before anything is pushed: a plugin runner that can silently drop a failure is not shippable.
- **Then:** US3 (pinning), then US4 (the example and docs).
- **Then:** polish.

One PR at the end, as one spec.

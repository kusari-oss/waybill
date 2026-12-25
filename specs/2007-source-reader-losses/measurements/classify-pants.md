# Pants-family reader sites: classification (spec 2005's classes, extended)

Paths are relative to `waybill-cli/src/scan_fs/package_db/`. Line numbers are from
`sites-pants.txt`. The four readers run in their cataloger's `finalize`, so the spec
2005 sink (`package_db/mod.rs:2891`, `losses::during`) is open, **except
`pants_go::enrich`**. That is a component pass (`component_passes.rs:310`), so it runs
after the sink closes and a record made there is dropped (`losses.rs` `with_open`).

Ecosystems each cataloger covers (`covers()`), which a C255 record marks `incomplete`:
`pants` → `pypi`, `pants_jvm` → `maven`, `pants_shell` → `generic`, `pants_go` → `generic`.

Inputs are classified by reading the code. **Nothing was run.** The triggers for N
sites rely on one fact read from `packageurl-0.3.0/src/parser.rs`: name, version and
qualifier values are percent-decoded and then `decode_utf8()?` is applied. A literal
`%ff` therefore makes `Purl::new` fail. `encode_purl_segment` escapes only `+`, so
`%ff` reaches the parser. This is inference and has not been tested.

## Table

| # | Site | Class | What the document loses | File to name (in scope) / declaration | ReaderId | Synthetic trigger (`waybill sbom scan --path <dir>`) |
|---|---|---|---|---|---|---|
| 1 | `pants/lockfile.rs:304` JSON parse failed | **X (covered by #12)** | Nothing on its own. `lockfile::parse` returns `None`, and `mod.rs` then tries the uv.lock fallback. If that succeeds, nothing is lost. If it fails, #12 fires for the same file. No path is in scope here (`parse(bytes)` only). | n/a | PANTS | `3rdparty/python/default.lock` = `{"pex_version": "2.10.0", "locked_resolves": [{"locked_req` (the existing fixture `tests/fixtures/pants_pex/corrupt_lockfile`) |
| 2 | `pants/lockfile.rs:311` pex_version not 2.x | **X (covered by #12)**, see note A | Same as #1: the lockfile goes to the uv fallback, which fails on JSON, and then to #12. | n/a (no path in scope) | PANTS | `3rdparty/python/default.lock` = `{"pex_version": "3.0.0", "locked_resolves": []}`. Only the default glob, `[python].lockfile` and `[python.resolves]` reach it, because the repo-root and `lockfiles/` globs pre-gate on `pex_version` starting with `2.` and skip the file silently. |
| 3 | `pants/lockfile.rs:513` empty project_name | **E** | One locked distribution (component) and its edges | `lockfile_path` | PANTS | `3rdparty/python/default.lock`: a valid Pex lock (copy `pants_pex/implicit_default_python/3rdparty/python/default.lock`) with one entry `"project_name": "  "`. The field is required by serde, so it must be present and blank, not absent. |
| 4 | `pants/lockfile.rs:521` empty version | **E** | One locked distribution | `lockfile_path` | PANTS | As #3, with `"project_name": "waybill-fixture-a", "version": ""` |
| 5 | `pants/lockfile.rs:575` PURL construction failed | **N** | One locked distribution | `lockfile_path`. Declaration: `req.project_name` and `req.version` (e.g. `format!("{} {}", req.project_name, req.version)`, pip's uv.lock form) | PANTS | As #3, with `"project_name": "waybill-fixture-a", "version": "1.0.0%ff"`. Predicted, not run. |
| 6 | `pants/mod.rs:161` `[python.resolves]` value not a string | **U** (`form-not-read`) | A whole resolve (its lockfile is never discovered through the map), unless the same file is also found by a glob. In that case it is read, but as `Discovered`, with no anchor component. Real Pants types `[python].resolves` as `dict[str, str]`, so this is also invalid Pants config. | `pants_toml`. Declaration: `resolve_name` plus `value` (a `toml::Value`, whose `Display` is the TOML form) | PANTS | `pants.toml`: `[python.resolves.waybill-fixture-r]` / `path = "build-support/r.lock"`, plus `build-support/r.lock` (a valid Pex lock). Existing test: `tests/scan_pants_m672.rs:547`. |
| 7 | `pants/mod.rs:171` `[python.resolves]` path missing | **unsure: X (lean) or F** | No file exists. The declared resolve is absent from the document, and `declared_resolves` in `waybill:resolve-ownership` does not list it. There is nothing in the input to list. See note B. | `pants_toml` or `joined` (the declared path). Declaration: `resolve_name = path_str` | PANTS | `pants.toml`: `[python.resolves]` / `ghost = "3rdparty/python/ghost.lock"`, no such file. Existing test: `scan_pants_m672.rs:603`. |
| 8 | `pants/mod.rs:186` pants.toml unparseable | **F** | `[python].lockfile` / `[python.resolves]` lockfiles outside the default globs (whole resolves), and every resolve anchor component. `read_with_summary` re-parses silently, so `declared_resolve_names` is empty. | `pants_toml` | PANTS | `pants.toml` = `not = valid = toml =` (existing fixture `pants_pex/malformed_pants_toml`). A type error such as `[python]` / `lockfile = 5` also fails this reader's struct. |
| 9 | `pants/mod.rs:193` pants.toml unreadable | **F** | Same as #8 | `pants_toml` | PANTS | `pants.toml` with mode 000 (set at test runtime; a root user, e.g. in CI containers, reads it anyway). A *directory* named `pants.toml` also reaches it (`exists()`, then EISDIR), but that loses nothing. |
| 10 | `pants/mod.rs:305` canonicalize failed | **F** (weak; see note B) | A lockfile candidate. In practice the only way to reach it is a dangling symlink found by the default glob, which has no `exists()` check. Every other origin checks `exists()` or reads first. | `candidate.path` | PANTS | `3rdparty/python/default.lock` → symlink to a missing target, plus a `pants.toml` or any other signal |
| 11 | `pants/mod.rs:589` lockfile bytes unreadable | **F** | A whole resolve (all its components and edges) | `candidate.path` | PANTS | `3rdparty/python/default.lock` with mode 000 (runtime chmod, non-root). Alternatively a directory `3rdparty/python/x.lock` (EISDIR), which is a non-loss. |
| 12 | `pants/mod.rs:627` neither Pex nor uv | **F** | A whole resolve | `candidate.path` | PANTS | Existing fixture `pants_pex/corrupt_lockfile`, or #2's file. An empty `default.lock` also reaches it: the JSON parse fails, the TOML parse succeeds, the version is not 1, and no pip record is made. See note C on the record pip already makes. |
| 13 | `pants_go/mod.rs:242` pants.toml unreadable | **F** | The design-tier `pkg:generic/go@<expected_version>` component, if one was declared (which cannot be known). This *is* a component, not a pin that is not one. | `pants_toml` | PANTS_GO | `pants.toml` with mode 000. A directory named `pants.toml` is skipped silently (`is_file()`). |
| 14 | `pants_go/mod.rs:253` pants.toml unparseable | **F** | As #13 | `pants_toml` | PANTS_GO | `pants.toml` = `not = valid = toml =`, or `[golang]` / `expected_version = 121` (a type error fails only this reader's struct) |
| 15 | `pants_go/mod.rs:270` toolchain PURL failed | **N** | The `pkg:generic/go@…` component | `pants_toml`. Declaration: `version`, e.g. `format!("go {version}")` | PANTS_GO | `pants.toml`: `[golang]` / `expected_version = "1.21%ff"`. Predicted, not run. |
| 16 | `pants_go/mod.rs:373` BUILD unreadable | **X** | Only `waybill:pants-target` annotations on existing `pkg:golang/*` components. `enrich` is zero-fabrication and never adds a component or edge. It runs after the sink closes, so a record would be dropped. | (`build_file`) | (PANTS_GO) | BUILD with mode 000 |
| 17 | `pants_go/mod.rs:400` target parse error | **X** | As #16 (one target's ownership annotation) | (`build_file`) | (PANTS_GO) | Existing fixture `pants_go/malformed_build_partial` |
| 18 | `pants_go/ownership_index.rs:51` absolute `main=` | **X** | As #16 (one `go_binary`'s annotation). Runs inside `enrich` via `build_index`. | n/a (no path in scope) | (PANTS_GO) | `cmd/BUILD`: `go_binary(name="waybill-fixture-bin", main="/abs")` |
| 19 | `pants_jvm/lockfile.rs:306` empty g/a/v | **E** | One coursier entry (component) | `lockfile_path` | PANTS_JVM | `3rdparty/jvm/default.lock`: copy `pants_coursier_jvm/minimal_jvm` and set one `[entries.coord]` `version = ""`. All three fields are required by serde, so the value must be present and blank. |
| 20 | `pants_jvm/lockfile.rs:364` PURL failed | **N** | One coursier entry | `lockfile_path`. Declaration: `format!("{group}:{artifact}:{version}")` (trimmed coord fields in scope) | PANTS_JVM | As #19, with `version = "1.0.0%ff"` (or `classifier = "x%ff"`). Predicted, not run. |
| 21 | `pants_jvm/lockfile.rs:389` dependency coord string unparseable | **E** | One dependency edge (not a component) | `lockfile_path` (coord string `s` in scope) | PANTS_JVM | As #19 with valid coords, and on one entry `dependencies = ["dev.waybill.fixture:waybill-fixture-core"]` (two segments) |
| 22 | `pants_jvm/mod.rs:85` `[jvm.resolves]` path missing | **unsure: X (lean) or F** | Same shape as #7 | `pants_toml` or `resolved`. Declaration: `name = rel_path` | PANTS_JVM | `pants.toml`: `[jvm.resolves]` / `ghost = "3rdparty/jvm/ghost.lock"`, no such file |
| 23 | `pants_jvm/mod.rs:112` pants.toml unparseable | **F** | `[jvm.resolves]` lockfiles outside `3rdparty/jvm/` (whole resolves), and their `Configured` anchors | `pants_toml` | PANTS_JVM | Existing fixture `pants_coursier_jvm/malformed_pants_toml`. Also any `[jvm.resolves]` value that is not a string (`HashMap<String,String>` fails the whole parse). |
| 24 | `pants_jvm/mod.rs:119` pants.toml unreadable | **F** | As #23 | `pants_toml` | PANTS_JVM | `pants.toml` with mode 000 |
| 25 | `pants_jvm/mod.rs:351` lockfile unreadable | **F** | A whole resolve | `candidate.path` | PANTS_JVM | `3rdparty/jvm/default.lock` with mode 000 (a directory `3rdparty/jvm/x.lock` also reaches it, which is a non-loss) |
| 26 | `pants_jvm/mod.rs:371` Pants metadata invalid | **F**, see note A | A whole resolve | `candidate.path` | PANTS_JVM | `3rdparty/jvm/default.lock`: the header `# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---` / `# {` / `#   "version": 2` / `# }` / `# --- END PANTS LOCKFILE METADATA ---`. A broken JSON blob between the markers also reaches it. |
| 27 | `pants_jvm/mod.rs:380` TOML body parse error | **F** | A whole resolve | `candidate.path` | PANTS_JVM | Existing fixture `pants_coursier_jvm/corrupt_lockfile`. Non-UTF-8 bytes also land here (`TomlParseError("invalid UTF-8")`). |
| 28 | `pants_shell/component_emit.rs:41` could not hash file | **F** | One script component | `file` (the script) | PANTS_SHELL | `scripts/BUILD`: `shell_source(name="a", source="waybill-fixture-a.sh")`, with that file at mode 000. Also `source="somedir"` naming a directory (`exists()` is true), which is a non-loss. |
| 29 | `pants_shell/component_emit.rs:53` no basename | **unsure: N** (or E) | One script component. Reachable only through a non-UTF-8 filename (`to_str()` → `""`), so Linux only: APFS rejects such names. | `file`. Declaration: `file.to_string_lossy()`. The BUILD file is not in scope here. | PANTS_SHELL | Linux: `scripts/BUILD` `shell_sources(name="s", sources=["*.sh"])` plus a file named `\xff.sh`. Not run. |
| 30 | `pants_shell/component_emit.rs:67` script PURL failed | **N** | One script component | `file`. Declaration: `basename` | PANTS_SHELL | `scripts/BUILD` `shell_sources(name="s", sources=["*.sh"])` plus `scripts/waybill-fixture-%ff.sh`. Predicted, not run. |
| 31 | `pants_shell/component_emit.rs:150` tool pin empty name/version | **X** (unreachable) | Nothing. The only caller passes literal tool names and has already filtered `!v.is_empty()` (`mod.rs:338`). | n/a | PANTS_SHELL | Not reachable from a scan |
| 32 | `pants_shell/component_emit.rs:164` tool-pin PURL failed | **N** | One design-tier `pkg:generic/<tool>@<v>` component | `pants_toml_path` (a parameter). Declaration: `format!("{tool_name} {version}")` | PANTS_SHELL | `pants.toml`: `[shellcheck]` / `version = "v0.9.0%ff"`. Predicted, not run. |
| 33 | `pants_shell/mod.rs:270` BUILD unreadable | **F** | Every script component that BUILD file owns | `build_file` | PANTS_SHELL | `scripts/BUILD` (mode 000) plus a `.sh` |
| 34 | `pants_shell/mod.rs:315` target parse error | **E, and U for one variant** (see note D) | One target: its script components, unless another target owns the same file. | `build_file`. For U: the declaration is the `snippet` in `TargetParseError::NonStringLiteralSource` | PANTS_SHELL | E: existing fixture `pants_shell/malformed_build_partial` (`UnbalancedParens`). U: `scripts/BUILD` `shell_source(name="a", source=SRC)` |
| 35 | `pants_shell/mod.rs:375` pants.toml unparseable | **F** | The shellcheck/shfmt/shunit2 pin components, if declared | `pants_toml_path` | PANTS_SHELL | `pants.toml` = `not = valid = toml =`, or `[shellcheck]` / `version = 1` |
| 36 | `pants_shell/mod.rs:382` pants.toml unreadable | **F** | As #35 | `pants_toml_path` | PANTS_SHELL | `pants.toml` with mode 000 |
| 37 | `pants_shell/target_resolver.rs:72` invalid glob | **E** (unsure; U is arguable) | The scripts that pattern would have matched (unknown) | The BUILD file. It is **not in scope** in `resolve_globs` (only `build_file_dir` and `p`), but it is in scope in `resolve_target` as `build_file`. Pattern `p` is in scope. | PANTS_SHELL | `scripts/BUILD`: `shell_sources(name="s", sources=["waybill-fixture-[.sh"])` (globset `UnclosedClass`). Not run. |
| 38 | `pants_shell/target_resolver.rs:86` glob set build failed | **X (unsure; probably unreachable)** | Every file of the target. `GlobSetBuilder::build` fails only when a regex will not compile, for example at a size limit, after every `Glob::new` has succeeded. | (as #37) | PANTS_SHELL | Not reachable with realistic input, as far as I can tell |
| 39 | `pants_shell/target_resolver.rs:145` `source=` file missing | **unsure: X (lean) or F** | A component for a file that is not in the tree. There is nothing to hash or list. See note B. | `candidate`. Declaration: `rel_path` | PANTS_SHELL | Existing fixture `pants_shell/missing_source_file` |

## Counts

| Class | Sites |
|---|---|
| F | 8, 9, 10, 11, 12, 13, 14, 23, 24, 25, 26, 27, 28, 33, 35, 36 (**16**) |
| E | 3, 4, 19, 21, 37, and 34 (except one variant) (**6**) |
| N | 5, 15, 20, 30, 32, and 29 if reachable (**5 + 1 unsure**) |
| U | 6, and 34's `NonStringLiteralSource` variant (**1 + one variant**) |
| K | none |
| L | none. The only caps found are the shell glob walker's `max_depth` (1 for non-`**` patterns, 32 for `**`). It has no warn site and so is not in the list. |
| X | 1, 2 (both covered by 12), 16, 17, 18 (enrich only), 31 (unreachable), 38 (unreachable) (**7**) |
| unsure X-or-F (declared input absent) | 7, 22, 39 (**3**) |

## Sites always hit together

- **#1 or #2, then #12.** `lockfile::parse` returns `None` only through #1 or #2. When the uv fallback also fails, #12 fires for the same `candidate.path`. When the uv fallback succeeds (a uv.lock at a Pants-declared path), #1 fires and **nothing is lost**. So record once, at #12. #1 and #2 have no path in scope anyway.
- **A root `pants.toml` with a TOML syntax error** hits #8 (pants), #14 (pants_go), #23 (pants_jvm) and #35 (pants_shell) in one scan. pants_jvm's marker fires on any `pants.toml`, and pants_go reads it whenever it is a file. These are four catalogers, so they are four C255 entries, one per reader, not one record. A **type** error (valid TOML) hits only the readers whose struct types that key: `[golang] expected_version = 121` → #14 only; `[shellcheck] version = 1` → #35 only; a non-string `[jvm.resolves]` value → #23 only; a non-string `[python.resolves]` value → #6, not #8.
- **An unreadable `pants.toml`** (mode 000) hits #9, #13, #24 and #36 together. A directory named `pants.toml` hits only #9 and #24 (they use `exists()`, the other two `is_file()`), and loses nothing.
- **Within a file, records collapse.** `attach` deduplicates `unreadable` by (cataloger, relative file). So #3, #4 and #21 on one lockfile, or #34 several times in one BUILD, produce one C255 entry. N and U items are not deduplicated: one item per declaration.
- #33 and #34 are exclusive for one BUILD file. #37 can fire for some of a target's patterns while the rest still resolve.

## Notes

**A. Version-gate sites (#2, #26).** A Pex lock whose `pex_version` is not `2.x`, or a coursier header whose metadata `version` is not 1, is input waybill deliberately does not read. C255 already has `unsupported-lockfile-version`, a known gap that can name a file (spec 1698). The user's class list sends these to F (`unreadable-entry`), and for #2 the record point (#12) cannot tell the version case from a parse failure without a change to `lockfile::parse`'s return. For #26 the error message distinguishes the two (`"unsupported metadata version …"` against `"metadata JSON parse: …"`), but only as a string. This is flagged for the maintainer, not decided here.

**B. Declared but absent (#7, #22, #39; also #10).** The declaration is in `pants.toml` or `BUILD`, but the file it names does not exist, and Pants itself would fail. The scanned tree contains nothing the document omits. That argues for X. On the other side, the document is silent that a declared resolve or target exists, and `declared_resolves` omits it. That argues for F naming the declared path, or a C341 item. My lean is X, but the decision is the maintainer's. An unlisted sibling has the same shape: `pants/mod.rs:150` (`[python].lockfile` path does not exist; falling back to default glob). It is missing from `sites-pants.txt`, probably because the warn's message differs. Whatever is decided for #7 should apply to it. Also unlisted and unchecked against scope: `scan_root.join(path_str)` in #7, #22 and line 150 does not stop a `../` path, so a declared lockfile *outside* the scan root that exists **is read**. pip has the C341 reason `path-outside-scan-root` for this.

**C. A pip record already exists for #12's files (existing behaviour, spec 2005).** `pants/mod.rs:606` calls `pip::uv_lock::parse_uv_lock_bytes`. That function records `unreadable(ReaderId::PIP, …)` when its TOML parse fails (`uv_lock.rs:293`), and that holds for any UTF-8 Pex JSON, because top-level `{` is not TOML. The sink open during pants's finalize takes it under cataloger **`pip`**. So today the existing fixture `pants_pex/corrupt_lockfile` should already produce a `pip` `unreadable-entry` for `3rdparty/python/default.lock`, which is pants's file, misattributed. That is inference from the code and was not run. Adding #12 as PANTS would add a second entry for the same file under `pants`. `attach` deduplicates only by (cataloger, file), so both stay. Its `kept` filter skips only `Lost` catalogers, so a `--catalogers=-pip` scan would still carry the pip entry (unsure; I did not check what status a deselected cataloger has). Also on the pip side: `uv_lock.rs:307` (the fallback's `version != 1`) warns and records nothing, and in the ordinary pip path there may be an equivalent. That belongs to pip, not here.

**D. #34 is three errors in one warn.** `TargetParseError::UnbalancedParens` and `MissingRequiredKwarg` (a `shell_source` with no `source=`, which Pants also rejects) are E. `NonStringLiteralSource` (`source=` is a variable, a concatenation or an f-string) is a declaration in a form the reader deliberately does not evaluate, so it is U. `e` is in scope, and that variant carries `snippet` (the first 80 characters of the target body) and `line`.

**E. pants_go `enrich` (#16–#18) is outside every sink.** The pass runs in `component_passes.rs:310`, after `losses::during` has returned. Even if the loss were counted, `with_open` would drop the record (debug log only). What it loses is the `waybill:pants-target` annotation (C145), never a component or edge. That is the same reasoning spec 2005's D2 used for nuget's licence (`pe_clr.rs:1234`).

**F. Silent skips that are not in the list (no warn), noted for completeness.**
- `pants_shell/build_dsl.rs:95` and `pants_go/build_dsl.rs:93`: a non-UTF-8 BUILD file returns no targets and is counted as `parsed_ok`. For shell this is an unrecorded F-like loss.
- `pants/mod.rs` repo-root and `lockfiles/` globs: a `.lock` that cannot be read, or a Pex JSON whose `pex_version` is not `2.`, is skipped silently by design (m673 FR-004).
- `pants_jvm/lockfile.rs:403`: a coord-table dependency with an empty group or artifact, dropping the edge. This is a warn-site sibling of #21, missing from the list, and E like #21.
- `pants_shell/mod.rs:338`: `[shellcheck] version = ""` is filtered silently before #31.

**G. Prediction aid: existing fixtures that will change if their site records.**
- `pants_pex/corrupt_lockfile`: #12 (`pants`, `3rdparty/python/default.lock`), beside the existing `pip` record (note C).
- `pants_pex/malformed_pants_toml`: #8 `pants`, #14 `pants_go`, #23 `pants_jvm`, #35 `pants_shell`, all naming `pants.toml`. That is three or four new C255 entries, and `generic` and `maven` go `incomplete` in a repo with no Go, shell or JVM content.
- `pants_coursier_jvm/malformed_pants_toml`: the same four entries.
- `pants_coursier_jvm/corrupt_lockfile`: #27.
- `pants_shell/malformed_build_partial`: #34 (`UnbalancedParens`, E) naming `scripts/BUILD`.
- `pants_shell/missing_source_file`: #39 changes only if it is not X.
- `pants_go/malformed_build_partial`: #17 (X), no change.
- `tests/scan_pants_m672.rs:547` (table shape → #6, U) and `:603` (missing path → #7) build their trees in a tempdir.

Tests that use these fixtures: `tests/pants_pex_reader.rs`, `pants_coursier_jvm_reader.rs`, `pants_go_reader.rs`, `pants_shell_reader.rs`, `pants_resolve_membership.rs`.

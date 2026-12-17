# Research: Go modules the reader loses

All measurements 2026-12-17, main `073ff2c1f`, unless stated. Probes are in `measurements/` (written at implement time where noted).

## R1. What a tidied `go.mod` lists (the spec's Go 1.17 assumption)

**Decision:** a `go.mod` with no `go.sum` is read for its requirements, at tier `design` (clarification 2). The set matches what `go.sum` gives today for a tidied module.

**Measured (local Go 1.27.3, network to the module proxy):**
- **Probe:** a module with `go 1.21` that imports `github.com/spf13/cobra`, after `go get cobra@v1.8.0` and `go mod tidy`.
  - `go.mod` requires `cobra v1.8.0`, plus `mousetrap v1.1.0 // indirect` and `pflag v1.0.5 // indirect`: the three modules providing built packages.
  - `go.sum` holds 7 module versions; the 4 extra are `/go.mod`-hash-only entries of the wider graph (`go-md2man`, `blackfriday`, `check.v1`, `yaml.v3`).
  - `go list -m all` gives 8 (the 7 plus the main module).
- **waybill on that module with its `go.sum`:** it emits exactly the three `go.mod` requirements, plus the main module and `stdlib`. It never emits `go.sum`'s hash-only entries.
- **The same module without `go.sum`:** only the main module and `stdlib`.
- **No toolchain effect:** with and without `go` on `PATH`, both scans give identical components (FR-007).

**So:** for a tidied module the component sets are equal, and only tier and hashes differ. An untidied or pre-1.17 `go.mod` may list fewer modules, which the `design` tier already says: declared, unverified.

## R2. Which hidden directories Go enters

**Decision:** for the Go reader only, enter every dot-directory except a fixed exclusion list:
- **VCS metadata:** `.git`, `.hg`, `.svn`, `.bzr`.
- **Tool homes and caches:** `.cache`, `.cargo`, `.rustup`, `.npm`, `.pnpm-store`, `.yarn`, `.m2`, `.gradle`, `.ivy2`, `.sbt`, `.venv`, `.tox`, `.nox`, `.pyenv`, `.rbenv`, `.nvm`, `.local`, `.terraform`, `.direnv`, `.stack`, `.cabal`, `.ghcup`.
- **Editor state:** `.idea`, `.vscode`.

`_`-prefixed directories are already walked; the Go reader's own ancestor filter drops them, and it stops doing so.

**Why per reader:** the shared walk enters a normally skipped directory only for the readers whose `descend_into` matches, so Go's choice changes nothing for other readers. Specs 1613 and 1615 keep their list for pip, npm and CMake.

**Why an exclusion list:**
- **Measured walk cost:** 50,000 files in an ordinary directory cost 2.5–3.5 s more per scan than the same files in a skipped `.cache/` (debug build, 3 runs each: 2.19/1.98/2.48 s against 4.03/5.07/5.79 s). That is with every reader dispatched; a Go-only descent dispatches less.
- **Where it matters:** tool homes in scanned images (`~/.cargo`, `~/.rustup`) commonly hold far more files.
- **Checkouts:** `.git` held 101–159 files in the two checkouts measured, but a repository with loose objects holds more.

**Mechanism:** `ReaderRegistration.descend_into` cannot express "every dot-directory except": a glob set has no negation. It becomes an optional rule with an included set and an optional excluded set. 61 registration literals name the field, but only the ~10 that set it change.

**Module caches:**
- a cached module's directory is named `<last path element>@v<semver>` (for example `cobra@v1.8.0`), wherever the cache sits; an ancestor named so is a cache and is not read (FR-002). The `@v` plus semver shape keeps a pnpm store's `pkg@1.0.0` out, which sits under `node_modules` anyway;
- the existing `go/pkg/mod` window stays.

## R3. The scope of what a hidden module contributes

**Decision:** extend spec 1613's pass (`scan_fs/ci_scope.rs`).
- **The rule:** a runtime `pkg:golang` component whose every source file lies under a `.`- or `_`-prefixed directory below the scan root becomes `Development`, with C62 `waybill:lifecycle-scope-derivation` = `hidden-directory`. A listed CI directory keeps its `ci-directory`.
- **Why that pass:** it runs after de-duplication, so a component also required by a module outside such a directory has a source file outside it and keeps its runtime scope (FR-001's second sentence), the same way a CI requirement shared with a runtime one does today (spec 1613 R8).
- **The vocabulary:** C62 is an open enumeration (`docs/reference/sbom-format-mapping.md`); the new value is documented there.
- **The main module:** a hidden module's own main module is in scope too, a mock or a tool.

## R4. A `go.mod` with no `go.sum`

**Decision:** when the module's directory has no `go.sum` file (absent, not empty), the reader emits each `doc.requires` entry after `replace` and `exclude`, at tier `design`, with no hash.
- **Source path:** the `go.mod`.
- **Edges:** `depends` comes from the existing lookup, the graph map when it knows the module.
- **Skipped requirements:** one satisfied by a workspace member (a `use` in an enclosing `go.work` naming a module with that path), and one `replace`d by a local path. Both are modules of the scan, not downloads.

**Measured:** the committed fixture `golden_inputs/golang/workspace_mode` has members requiring `example.com/mikebomfixture/shared v1.0.0`, itself a workspace member. Emitting it would duplicate a project.

**Committed trees with a `go.mod` and no `go.sum`:** in-repo fixtures, the fixture cache and the cached corpus checkouts.

| Kind | Count | Effect |
|---|---|---|
| under `vendor/` | 35 | not read (unchanged) |
| GOROOT stub (milestone 217) | 2 | skipped (unchanged) |
| no requirements (`cbom_go/programs`, `produces_binaries/golang/*`) | 4 | nothing to emit |
| `workspace_mode` | 2 | their one requirement is a member: no change |
| `mod_why_scaling/{mod-a,mod-b,mod-c,loose}` | 4 | requirements on non-member fixture modules become `design` components |

**Prediction:** scans of `mod_why_scaling` gain those components. Only `tests/mod_why_scaling.rs` reads that fixture, and it keeps no committed baselines, only assertions in code, so the predicted change is in those assertions (T002), not in committed documents.

## R5. `+incompatible` beside `/vN`

**Decision:** the residue filter keeps any `+incompatible` version that `doc.requires` names (path and version, after `replace`), and drops only a `go.sum` entry no requirement names. That is the residue #256 meant. The comments' "Issue #255" becomes #256.

**Measured:** no committed tree or cached corpus checkout requires an `+incompatible` version beside its `/vN` sibling, so no committed document is predicted to change.

## R6. Hidden directories in committed trees

**Measured:** no committed fixture, cached fixture or cached corpus checkout has a `go.mod` under a `.` or `_` directory (outside `testdata/` and module caches). So no committed document is predicted to change from R2 or R3.

**Limits:**
- the local corpus cache holds some targets, not all; the corpus regeneration checks the rest;
- the public repositories (grafana, kubernetes) are measured at implement, by fetching their manifests at the pin.

## R7. Prediction and verification

- **Committed documents:** spec 1973's `predict.py` / `check.py` shape, with this spec's predictions:
  - none expected among the committed documents (`mod_why_scaling`'s change is in its suite's assertions, R4);
  - nothing else.
- **Public repositories:** for each of grafana (`.citools/*`), newrelic/go-agent, argo-cd and kubernetes (`_mock`), fetch the manifests at the pin and predict per module what the fix adds, then scan before and after. For grafana, verify or correct the 247 figure.

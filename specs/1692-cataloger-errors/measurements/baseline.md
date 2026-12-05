# Baselines (T001, T004, T007)

Base commit: `67ecc702048a34392511c5c2d34d4cf89f0a3aad` (main, 2026-12-05). Every file under `waybill-cli/tests/fixtures/cataloger_errors/` was written by `waybill-cli/tests/cataloger_errors.rs` at this commit with `WAYBILL_UPDATE_CATALOGER_ERRORS_BASELINE=1`, before any production change, and then compared three more times without the variable: 7 tests run, 7 passed, each time.

Scans run with the placeholder version (spec 1691), so all three formats are compared whole.

| Tree | Exit | Warnings | Components (CycloneDX) | Notes |
|---|---|---|---|---|
| (a) good: one cargo project, one npm project | 0 | 3 | 4 | root is the synthetic `pkg:generic/waybill-fixture-root@0.0.0` |
| (b) malformed manifests | 0 | 4 | 0 | cargo logs "Cargo.lock parse failed — emitting zero cargo components" |
| (c) (a) plus `legacy/package-lock.json` v1 | 0 | 1 | 1 | see below |
| (d) (a) with `Cargo.lock` `version = 9` | 1 | n/a | no document | see below |
| (e) two crates, one identity | 0 | 1 | 2 | carries `waybill:purl-collisions-detected` |
| (f) (a) plus a tar holding (d)'s lockfile | 0 | 4 | as (a) plus the archive | see below |

## (c): the v1 lockfile today

- The one warning is npm's: `npm package-lock.json v1 unsupported; skipping npm reader for this scan. …  path=<root>/legacy/package-lock.json`.
- No npm component from either project: `waybill-fixture-lib@2.1.0` (the readable `web/` project) is absent too.
- **Nothing in any of the three documents reflects the skip.** `grep -c 'npm\|package-lock'` is 0 in each of `v1-lockfile.cdx.json`, `.spdx.json`, `.spdx3.json`.
- `waybill:graph-completeness` is `complete`. The compositions are: cargo `assemblies: complete`; the root `incomplete_first_party_only`; the root `dependencies: complete`.
- The root is `pkg:cargo/waybill-fixture-app@0.1.0`, not the synthetic root of (a): with npm gone, one main module is left and it is selected.

## The control for SC-001

Tree (a) carries the root's `complete` dependency claim: its `compositions` are cargo `assemblies: complete`, npm `assemblies: complete`, the root `incomplete_first_party_only`, and `{"aggregate":"complete","dependencies":["waybill-fixture-root@0.0.0"]}`. Tree (c) carries it too today (for its cargo root), which is the claim this feature withdraws.

## (d): the fatal error today

```text
Error: scan failed for <root>

Caused by:
    unsupported Cargo.lock format version 9 at <root>/rust/Cargo.lock; supported versions: 1-4
```

Exit status 1. None of the three output files exists.

## (f): the same lockfile inside an opened tar (T007 ii)

The scan succeeds (exit 0). The archive's sub-scan fails and the archive tier logs `scan of an extracted archive failed path=<root>/waybill-fixture-inner.tar error=unsupported Cargo.lock format version 9 at <archives>/1/inner/Cargo.lock; supported versions: 1-4`, and the archive is listed in C252 `waybill:archives-not-opened` with reason `unreadable`. So a fatal cataloger error inside an archive is already recorded in the parent document, by the archive tier. This is kept: the baseline pins the warning (with the per-scan scratch directory masked), the status and the document.

## Can a built-in registration fail? (T007 i)

Every `registration()` returns `anyhow::Result`. In each one read, the only fallible calls are `walk_registry::globset_from_patterns` / `…_case_insensitive` (`walk_registry/mod.rs:430`, `:446`) and `project_roots::listed_dot_dir_globset`, all over constant patterns. A pattern that fails to compile would fail on every scan, and the production registry is built in a unit test (`package_db/mod.rs:4729`). So no built-in registration, on the trait or not, can fail in a released binary.

Decision under spec FR-010: **no reader-to-ecosystem table**. A registration failure is still recorded (reason `registration-failed`) and withholds the root's dependency claim; for a reader not on the trait it names no ecosystem. This limit goes to #1483 slice 2c.

## Do `--split` and `sbom edit` keep a document-scope row of this kind? (T007 iii)

Measured with C252 on a tree with an unreadable `.tar.xz`, a cargo project and an npm project:

- `--split`: all 6 split documents (2 groups × 3 formats) carry `waybill:archives-not-opened`.
- `sbom edit --drop ecosystem=npm`: the edited CycloneDX document carries it.

So neither drops such a row, and C255 following C252's path is expected to behave the same; T020 tests it directly.

## Prediction for tree (c) after the change (T027, written before the run)

Against (c)'s base-commit files, per format:

| | Predicted |
|---|---|
| C255 `waybill:cataloger-failures` | added, value `[{"cataloger":"npm","file":"legacy/package-lock.json","reason":"unsupported-lockfile-version"}]` |
| C104 `waybill:graph-completeness` | `complete` → `partial` |
| C105 `waybill:graph-completeness-reason` | added: `cataloger-failed: npm` |
| The root's dependency claim | CycloneDX: the record `{"aggregate":"complete","dependencies":["pkg:cargo/waybill-fixture-app@0.1.0"]}` is removed (or its aggregate is no longer `complete`). SPDX 3: the root's relationships lose `completeness: complete`. |
| cargo `assemblies` | unchanged, `complete` (npm failed, not cargo; no npm component exists to lower) |
| Components, relationships, hashes | unchanged |
| Warnings | one line added: `cataloger failed; its results are not in the document` naming npm. npm's own line unchanged. |
| Exit status | 0, unchanged |

Nothing else changes. Trees (a), (b), (d), (e), (f) are byte-identical.

### Result (2026-12-05, after npm moved)

Normalised diff of the three regenerated documents and the warnings against the base-commit copies:

| | Predicted | Observed |
|---|---|---|
| C255 | added, with the value above | as predicted, in all three formats |
| C104 | `complete` → `partial` | as predicted, in all three formats |
| C105 | added, `cataloger-failed: npm` | as predicted, in all three formats |
| Root's own dependency record (CycloneDX) | removed | as predicted |
| SPDX 3: the root's relationships lose `completeness: complete` | predicted | **not observed: mismatch** (see below) |
| cargo `assemblies` | unchanged | unchanged |
| Components, relationships, hashes | unchanged | unchanged |
| Warnings | one line added | as predicted: `waybill::scan_fs::catalog::dispatch: cataloger failed; its results are not in the document cataloger="npm" error=package-lock.json v1 not supported; regenerate with npm ≥7` |
| Exit status | 0 | 0 |

Changed lines: CycloneDX 16, SPDX 2.3 14, SPDX 3 18, warnings 1. No other line differs.

**The one mismatch, and why the prediction was wrong.** In tree (c) the document's root is `pkg:cargo/waybill-fixture-app@0.1.0`, a cargo main module (with npm gone it is the only one, so root selection picks it). It is therefore also a member of the cargo ecosystem's claim, and cargo's dependency graph is complete. Spec 1677's rule, which this feature does not change, is that a main-module root that is in an ecosystem set takes the per-component claim. So:

- the root-specific record (`{"aggregate":"complete","dependencies":[<root>]}`) is withdrawn, as designed;
- the root keeps cargo's claim: in CycloneDX it is still listed in cargo's `complete` record, and in SPDX 3 its one `dependsOn` set keeps `completeness: complete`. The two formats agree.

That is accurate about the component: the cargo package's own dependencies are all present. What the document cannot say per component, it says at document scope (C104 `partial`, C105, C255). The spec's FR-008 and SC-001 were reworded to state this; the stricter alternative (strip the root from every `complete` record whenever any cataloger failed) was not taken, because it would mark a complete dependency list incomplete.

The control holds: tree (a) (no failure) still carries the root-specific `complete` record and is byte-identical to its baseline.

## Second prediction for tree (c): three states (2026-12-05, written before the run)

After review the model changed: a loss whose cause waybill knows because it explicitly does not support the input is a **known gap** (`incomplete` / `partial`); any other loss is a **failure** (`unknown`). And the root never keeps a `complete` dependency claim when a cataloger was lost. Tree (c)'s loss is a v1 lockfile, a known gap. Against the files committed in `34565610`:

| | Predicted |
|---|---|
| C255 | unchanged |
| C104 `waybill:graph-completeness` | unchanged, `partial` |
| C105 | `cataloger-failed: npm` → `cataloger-input-unsupported: npm` |
| CycloneDX `compositions` | the root (`pkg:cargo/waybill-fixture-app@0.1.0`) leaves the `dependencies` list of cargo's `complete` record, which keeps `waybill-fixture-dep`; a record `{"aggregate":"incomplete","dependencies":[<root>]}` is added |
| SPDX 3 | the root's `dependsOn` set: `completeness` `complete` → `incomplete` |
| SPDX 2.3 | only the C105 annotation |
| Warnings, components, exit status | unchanged |

## Help text (FR-017)

`waybill --help` and `waybill sbom scan --help` were saved from the base-commit binary (`NO_COLOR=1 COLUMNS=100`) outside the repository and are compared once, at the gate (T033). They are not a committed fixture: a permanent copy of the help text would fail on every later flag change.

SHA-256 of the saved text, first line (which carries the build's version) included: `--help` `a436fea98d21cd8853b938a297de061120e605e0a044461c94358878437b6ae2`; `sbom scan --help` `e1dcbe84d0ef7a07be5e1c3439f8692a7df83bde9daacfbf0f3d82aaceb392fd`. The build reported `waybill 0.20.1-nightly.20261205`: the base commit carries that nightly's tag, and a clean build at a tag reports the tag (spec 1691).

## The gate (T033, 2026-12-05)

`cargo clippy --workspace --all-targets`: exit 0, no warning from this workspace. `./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`: `GATE_RESULT=pass`, `>>> all pre-PR checks passed.`, and

```text
     Summary [ 133.288s] 9944 tests run: 9944 passed, 56 skipped
```

The first run failed one test, unrelated to this change: `version_development::this_build_reports_what_the_rule_says_for_this_checkout` (9,943 of 9,944 passed). The binary reported `0.20.1-nightly.20261205`: this branch was created while `main`'s HEAD carried that nightly's tag, the build script recorded the tag's version, and commits on a branch do not make it re-run (spec 1691 watches `HEAD`, `packed-refs` and `refs/tags`). The test compares the stale value with the live checkout. Touching `build.rs` made the script re-run; the build then reported `0.20.1-dev` and the gate passed. The gap is spec 1691's and is being handled separately.

FR-017: `waybill --help` (below its version line) and `waybill sbom scan --help` are byte-identical to the base commit's. FR-019: `git diff --stat origin/main` over the four manifest and lock files is empty.

## First CI run (2026-12-05)

Windows passed; Linux and macOS failed one test each, `cataloger_errors::an_unsupported_cargo_lock_stops_the_scan_as_before`: CI sets `RUST_BACKTRACE=1`, and a failing scan then prints a stack trace after its error, which the test compared as part of the error text. Reproduced locally with the variable set (10 of 11 passed), and fixed in the test harness, which now runs the scan with `RUST_BACKTRACE=0` and `RUST_LIB_BACKTRACE` unset; 11 of 11 pass with the variable set to `1` and to `full`. The local gate had not set it. The product's output is unchanged.

## The gate after the three-state change (2026-12-05)

On `234fcbdb`: clippy exit 0; `GATE_RESULT=pass`; `Summary [ 161.516s] 9945 tests run: 9945 passed, 56 skipped`.

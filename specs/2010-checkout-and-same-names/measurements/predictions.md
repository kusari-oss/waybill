# Predictions, written before the full suite and the corpus run

Each prediction names the evidence it was made from, run on main's binary unless it says otherwise.

## Committed documents and tests

**`fixture-diff.py`** (whole CycloneDX documents, base and head binaries, 685 fixture directories; `fixture-diff.txt`): 14 directories change, read one by one.
- **Not checkouts:** fixture directories are inside waybill's checkout but are not its top level, so none gains C339.
- **#2150, as intended:** in each, two projects or packages with one package URL now list both directories, and `waybill:workspaces-detected` and `waybill:workspace-member` with them. Many are fixture group directories whose sibling fixtures share a name.
  - `pants_go`: several fixture `go.mod` files declare one module path. Their requirements now attach, so 4 `unresolved-indirect-require` orphans gain an edge, and the module's occurrences list each `go.mod`.
  - `dependency_claims`: `cargo-lockless/Cargo.toml` shares a package URL with the other cargo fixtures, and no lock governs it. Its declaration is now C341 `cargo-lock-absent` (D4), which changes C105 and compositions.
  - `cargo_host_reads/cargo-home`: one crate in two registries' source directories, both now listed.
  - `truthful_identities/yarn`: the subject is unchanged, `waybill-fixture-app`. Its local dependency's component now also lists `local-thing`, and `waybill:root-selection-heuristic` moves from `ecosystem-priority` (0.7) to `repo-root-main-module` (0.95).
- **Removed from an earlier head by a fix:** a first head made `dependency_claims/cargo-lock-outside` record a lock entry as a second project. The fix (D4) left it identical to main's, and a test now holds that.

**Committed baselines** that scan a directory above: the suite will show them. Predicted to change: any baseline of `pants_go`, `js_lock_truth`, `yarn_lock`, `produces_binaries`, `truthful_identities`, `project_discovery_haskell`, `gradle_projects_merge`, `dependency_claims` or `cargo_host_reads` that scans one of the changed directories. *Inference: which baselines scan which directories was not traced.*

**Tests that build a checkout in code** (`git_submodule_reader.rs`, `repository_document*`, `listed_binary_ownership` and others using `GitFixture`): a package subject in a checkout now gains C339 and, when clean with a remote, a `vcs` reference and download location. Predicted: those whose baselines are whole documents change. *Inference: not enumerated.*

## Quality corpus

Every checkout is a git checkout scanned with `--root-name`, so every document gains C339. git's own status, run in each:
- `cmake-nlohmann-json` is clean: C339 `clean`, plus the `vcs` reference and download location;
- the other 17 have one untracked file, xtask's `.waybill-quality-ok` marker: C339 `modified`, `untracked: 1`, and no native commit.

#2150: main's binary logs no `deduped same-PURL` warning in any target (`quality-census.txt`). npm's merge branch and Go's dropped arm log nothing, so this census cannot show them. Predicted: no `source-files` change, with that caveat.

## Public corpus

Every path target's checkout is a git checkout scanned with `--root-name` (`harness.rs` 291), so every golden but `image-postgres16` gains C339:
- on CI each run clones fresh, and the harness writes its outputs into the checkout (`<checkout>/emitted/`) only after the scan, so the scan sees a clean checkout. Predicted C339 `clean` with the pinned commit, a `vcs` reference and a download location, for every path target except the two `-no-generated-cabal` variants;
- those two delete `*.cabal` from their worktree: C339 `modified`, with `deleted` counts, and no native commit.

Locally, stale `emitted/` files from earlier runs are untracked in most cached checkouts, so the local corpus diff will show `modified` where CI shows `clean`.

#2150: main's binary logs no `deduped same-PURL` warning in any corpus checkout (`corpus-census.txt`), with the caveat above.

The three nix-closure targets must run in the regen run (`-f nix_closures=always`). This branch changes no Nix or Haskell reader, so a dispatched run would skip them and leave their goldens without C339.

## Observed: the full suite

`Summary [ 291.722s] 11751 tests run: 11735 passed, 16 failed, 63 skipped`. Each failure was read.

- **14 tests compare saved baselines** (54 files). Each was regenerated with its own test's variable and filter, one test file at a time, and every changed line was read:
  - **C339 added** where the test's tree is a checkout's top: `cataloger_inputs` (4 trees: `clean` twice, `unverified` with `git-not-found` and with `git-failed`), `read_only_scan` (5 Go trees, `clean`), and the four "byte-identical to main" controls (`also_detected_via`, `cmake_build_tree`, `cmake_conditional_scope`, `declared_url_credentials`). The controls record `modified`, `untracked`, because their files are written after the fixture's commit. Each commit is fixed by the fixture's pinned dates. None of these trees has a remote, so none names a commit natively.
  - **#2150's fold:** `component_passes` (`pants_go`, 3 modes: the merged module's requirements and occurrences, 4 new edges, and SPDX 3's completeness relationship with them), `cataloger_errors/divergent` (the mirror's directory and its two lockless declarations; `waybill:duplicate-purl-divergent` is unchanged) and `document_facts/archive-members` (source files).
  - **The predictions:** these were predicted as "baselines that scan a changed fixture directory" and "tests that build a checkout", both marked inference. The four controls were not named.
- **2 tests asserted spec 1977's rule**, `repository_document::us1_the_rule_applies_only_where_the_placeholder_would` and `us2_a_project_subject_keeps_its_own_licence_and_a_dirty_tree_none`: no C339 for a project or an operator-named subject. **Not predicted.** They now assert the new rule (FR-001, D1): C339 `clean`, with no `licence-files`.

## Observed: the local corpus diff

`scripts/corpus-diff-local.sh origin/main` at `fe79dc171`: 19 targets differ, in 57 files. Each CycloneDX document was compared whole, and each differs only in `waybill:source-checkout`. Components, dependencies, compositions and the subject are unchanged, so #2150 does not reach the corpus.
- **Locally,** every state is `modified`: `untracked` 3 to 6, from earlier runs' `emitted/` files (predicted). The two `-no-generated-cabal` variants have `deleted` counts (predicted).
- **Not predicted correctly:** the five `nix-closure-*` targets are unchanged. They scan with `--nix-closure`, which the repository rule does not consider. The prediction said every path target gains C339.
- **Not covered locally,** as always: three hpack targets and three nix closures. The regen run still uses `-f nix_closures=always`, so a stale golden cannot remain.

## Observed: the regen run

Run 51836353427, with `nix_closures=always`, changed 66 golden files, 22 targets in three formats. Each CycloneDX document differs only in `waybill:source-checkout` and the subject's new `vcs` reference:
- 19 path targets: C339 `clean`, with the pinned commit, and `git+https://github.com/<owner>/<repo>.git@<commit>` (predicted);
- the three `-no-generated-cabal` variants: `modified`, `deleted` 7, 8 and 24, with no native commit (predicted);
- unchanged: `image-postgres16` (predicted) and the five `nix-closure-*` targets (the local run's correction).

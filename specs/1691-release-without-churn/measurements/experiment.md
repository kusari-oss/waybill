# Experiments (spec 1691)

**Base commit:** `main` `58db3028` (0.20.1). **Date:** 2026-12-04/05. One macOS arm64 development machine.

## Decision from the spike (T031, FR-015a): watch the checked-out ref and the tags, not every commit

**Question:** if the build script re-runs on every commit but decides the same version, does cargo recompile the tool?

**Method:** a scratch edit to `waybill-cli/build.rs` (restored afterwards with `cp`, confirmed with `cmp`) adding `cargo:rerun-if-changed=../.git/logs/HEAD`, which changes on every commit. Build; make an empty commit on a scratch branch; `cargo build -p waybill -v`.

| Variant | Commit 1 | Commit 2 | Binary rewritten |
|---|---|---|---|
| Version file rewritten on every run (today's code) | `Dirty … Compiling waybill`, 12.5 s | 12.1 s | yes |
| Version file written only when its content changes | `Dirty … Compiling waybill`, 11.8 s | 11.9 s | yes |
| No re-run trigger (control: build twice, no commit) | `Fresh`, 0.3 s | | no |

`cargo build --timings` for one such build: the build script's run took 0.0 s; the `waybill` binary target took 11.4 s. So cargo recompiles the crate whenever its build script re-runs, whatever the script writes.

**Decision:** the version rule does not watch commits. It watches `HEAD` (the file: it changes on a branch switch or a detached checkout, not on a commit to the current branch), `packed-refs` and `refs/tags`.

**Consequence, to be stated in RELEASING.md:** a developer who builds on a branch whose tip is a release tag, then commits on that branch, keeps a binary that reports the release until something else re-runs the build script (a branch switch, a tag fetch, a `build.rs` change, `cargo clean`). Release and nightly binaries do not depend on this: the release workflow passes the version explicitly (see the release inputs record).

## The two-version experiment (T008, FR-004): the goldens do not depend on the version

**Method:** with `version::stated()` feeding the three document-facing sites and the four golden harnesses setting the switch, regenerate the goldens (the six test files that honour the update variables) twice: once at `Cargo.toml`'s version (0.20.1), once with `WAYBILL_VERSION=9.8.7`. Each run is a script step that fails on any error; each reported 6 test binaries `ok`, and `waybill --version` printed `waybill 9.8.7` after the second.

| Check | Result |
|---|---|
| Fixtures changed against `HEAD` after the first run | 34: 11 CycloneDX, 11 SPDX 2.3, 11 SPDX 3, 1 alias-binding |
| Files compared between the two runs (`golden/` and `pkg_alias_binding/`) | 48 |
| Differing between 0.20.1 and 9.8.7 | **0** |
| Fixtures naming either real version (`waybill-0.20.1`, `waybill-9.8.7`) | 0 |
| Fixtures stating `0.0.0-placeholder` | 34 |

**The first attempt at this experiment did not run.** Both regeneration commands exited 127: the command line was held in a shell variable that the shell did not split. It printed "0 differing" all the same. It was re-run as a script with `set -e`, and the counts above come from that run.

## The one-time regeneration changed only the version (T009, spec A3)

`compare_goldens.py <base-commit fixtures> <regenerated fixtures> 0.20.1`: version strings and the placeholder become one token, every identifier hashed from the version is masked, arrays are sorted.

```
files 47, byte-different 34, different after normalising 0, in one side only 0
```

**Control:** with one component's name changed in a copy of the regenerated set, the script reports that file and exits 1.

## A release build ignores the placeholder switch (T013, FR-008)

`cargo build --release -p waybill`, then one scan of a one-file directory with `WAYBILL_PLACEHOLDER_VERSION=1`, by the release binary and by the debug binary:

| Binary | `--version` | `0.0.0-placeholder` in the CycloneDX document |
|---|---|---|
| `target/release/waybill` | `waybill 0.20.1-dev` | 0 occurrences; states `"version": "0.20.1-dev"` |
| `target/debug/waybill` | `waybill 0.20.1-dev` | 1 occurrence |

`release.yml`'s smoke step runs the same check on the released Linux binary.

## Hand checks of the version rule (T018)

Scratch clones of this working tree, one shared target directory. Tags were created in the clones only.

| Case | `waybill --version` |
|---|---|
| (a) this branch, no tag at `HEAD` | `0.20.1-dev` |
| (b) clone, tag `v0.20.0` at `HEAD`, clean | `0.20.0` |
| (b2) the same with a tracked file modified | `0.20.1-dev` |
| (c) clone, only `v0.20.1-nightly.20261205` at `HEAD` | `0.20.1-nightly.20261205` |
| (e) clone, `v0.99.0` at `HEAD` | build fails, exit 101: "HEAD is at the release tag v0.99.0, but Cargo.toml's version is 0.20.0. …" |
| (e2) the same with `WAYBILL_VERSION=0.99.0` | `0.99.0` |
| (d) `git archive HEAD` unpacked, no git metadata | `0.20.0` |
| (g) that archive inside another repository tagged `v9.9.9` | `0.20.0` |

Cases (b) to (e) each followed a tag change with no other edit, so they also show the build script re-runs when a tag appears or goes.

**(f) A commit on the current branch does not recompile (FR-015).** Build; `git commit --allow-empty` on this branch; `cargo build -p waybill -v`: `Fresh waybill v0.20.0`, 0.31 s. The commit was then removed with `git reset --soft` and the build was `Fresh` again. A first attempt at this check made the commit on a new scratch branch and saw a rebuild; that was the branch switch changing `HEAD`, which is meant to rebuild.

## The bump itself (T016, SC-002)

`./scripts/release-bump.sh 0.20.0` on this branch (from 0.20.1): `git diff --stat` lists `Cargo.toml`, `Cargo.lock`, `waybill-ebpf/Cargo.lock`, 4 insertions and 4 deletions, and no fixture.

## Corpus goldens are unchanged (T029, spec A4)

`public-corpus.yml` dispatched on this branch with `regen_goldens=true` (run 47457382844): `scanned commit: 9093cf6c…`, the branch head; `test result: ok. 38 passed; 0 failed`. The 87 regenerated documents were downloaded and compared with the committed ones by `cmp`: 87 compared, 0 differing, 0 missing. The lane builds `--release`, so this is also a release build producing unchanged documents.

## Gate (T026)

`9914 tests run: 9914 passed, 56 skipped`; `>>> all pre-PR checks passed.` The first gate run failed on one test, `format_dispatch::default_invocation_emits_single_cdx_file_matching_pinned_golden`: a fifth harness reading a CycloneDX golden (see `version-sites.md`).

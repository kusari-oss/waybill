# Research: spec 1691 (releases without golden churn)

Read from the code at `main` `58db3028` (0.20.1) on 2026-12-04. Items marked **to measure** are FR-001 to FR-004 tasks.

## R1. Where the version comes from today

- `waybill-cli/build.rs` writes `$OUT_DIR/waybill_version.rs` holding `pub const VERSION`: the `WAYBILL_VERSION` environment variable when set (validated as SemVer, the build fails on an invalid one), otherwise `CARGO_PKG_VERSION`.
- `src/version.rs` includes that file. `config::TOOL_VERSION` aliases it.
- No workflow, script or Dockerfile sets `WAYBILL_VERSION` (`grep -rn` over `.github`, `scripts`, `Dockerfile*`: 0 hits). **To measure (FR-002):** what a published nightly binary prints for `--version`.

## R2. Where the version reaches an output

| Consumer | Reads |
|---|---|
| SPDX 2.3 (annotator, document namespace hash), SPDX 3 (tool name, identifier hash), OpenVEX (author, id hash) | `OutputConfig.mikebom_version`, set once at `cli/scan_cmd.rs:6642` |
| CycloneDX `metadata.tools` | `crate::version::VERSION` at `generate/cyclonedx/metadata.rs:348` |
| Split manifest and sub-documents | `generate/split.rs::env_pkg_version` |
| Attestation builder | `config::TOOL_VERSION` |
| `sbom edit` (annotator, derivation record) | `env!("CARGO_PKG_VERSION")` directly, two sites |
| Report | `env!("CARGO_PKG_VERSION")` directly |
| `--version` | `crate::version::VERSION` (clap) |
| User-agent strings (ClearlyDefined, Go proxy, OCI registry, fingerprint fetch) | `crate::version::VERSION` |

**To measure (FR-001):** confirm the table is complete (`grep` for `VERSION`, `TOOL_VERSION`, `CARGO_PKG_VERSION`, `mikebom_version`), and which rows the 34 fixtures depend on (expected: the first three).

## R3. One function for the version a document states

```rust
// src/version.rs
pub const VERSION: &str = …;                 // what the build is (unchanged)
pub const PLACEHOLDER: &str = "0.0.0-placeholder";
pub fn stated() -> &'static str               // what an output says
```

- `stated()` returns `PLACEHOLDER` when the build has debug assertions **and** `WAYBILL_PLACEHOLDER_VERSION` is set; otherwise `VERSION`.
- **The variable is a switch, not a value.** A debug build can be told to write the placeholder; no build can be told to write an arbitrary version. (The build-time `WAYBILL_VERSION` is different: it is fixed when the binary is compiled and is what `--version` prints.)
- **Every document-facing consumer in R2 calls `stated()`**: the three emitter inputs, the attestation builder, `sbom edit` and the report. The last three also stop ignoring the build-time override (spec FR-006).
- **Not changed:** `--version` and the user-agent strings report `VERSION`. They are not documents, and a test that sets the switch should still identify itself truthfully to a registry.
- **Hashes:** the SPDX and OpenVEX identifiers hash `cfg.mikebom_version`, which is set from `stated()`, so the placeholder applies before they are computed (spec FR-005).

**Alternatives rejected:**
- *Mask the version in the comparison.* The identifiers are hashes of it; masking would mean recomputing them in the test.
- *A value-carrying variable* (`WAYBILL_FIXED_VERSION=1.2.3`). It lets a debug build state any version, for no gain.
- *Honour it in release builds* (clarified: no).

## R4. Which tests set the switch

`tests/common/normalize.rs::apply_fake_home_env` already pins the timestamp for byte-identity tests. **Decision:** the switch is set by an explicit helper beside it (`apply_placeholder_version`), called by the harnesses whose fixtures carry the version: `cdx_regression`, `spdx_regression`, `spdx3_regression`, `pkg_alias_binding_us1`, and any other FR-003 finds. Not inside `apply_fake_home_env`: 60-odd test files call that, and some assert the real version.

**To measure (FR-003, FR-004):** the list of tests asserting the real version; and the experiment (regenerate at two versions through `WAYBILL_VERSION`, with the switch on: 0 fixtures differ).

**Release-profile tests.** `cfg!(debug_assertions)` is false under `--release`, so a golden test run in a release profile would see the real version and fail. Two workflow lines run tests with `--release`, both in `public-corpus.yml`: `--test public_corpus` and `--test ghc_boot_libraries_db`. Neither is a harness whose fixtures carry the version (the corpus goldens do not, spec A4), so no golden test runs in a release profile today. A comment at the helper says a golden harness must not be moved to a release profile.

## R5. The development version

`build.rs`, when `WAYBILL_VERSION` is unset:

1. If the source tree has no git metadata of its own: `CARGO_PKG_VERSION` (spec FR-013). "Its own" means `git rev-parse --show-toplevel` succeeds **and** names the workspace root. A copy vendored inside another repository, or an archive unpacked under some checkout, fails the second test and is treated as having none.
2. If `HEAD` is exactly a tag `v<version>` and the tree is clean: that tag's version (spec FR-011). This also makes a nightly build, which `release.yml` builds at its `v<X.Y.Z>-nightly.<date>` tag, report the nightly's version with no workflow change (spec FR-014, SC-006).
3. Otherwise: `<major>.<minor>.<patch + 1>-dev` from `CARGO_PKG_VERSION` (spec FR-012).

- **Tag lookup:** `git describe --tags --exact-match --match 'v[0-9]*' HEAD`. If several tags point at `HEAD`, the one equal to `v<CARGO_PKG_VERSION>` wins, then any stable tag, then a pre-release tag.
- **A stable tag that disagrees with `Cargo.toml` fails the build** (tag `v0.21.0`, `Cargo.toml` `0.20.0`): that is a mis-tagged release, and failing is better than shipping it under either name.
- **Clean means** `git status --porcelain --untracked-files=no` is empty.
- **When the script re-runs (spec FR-015, FR-015a): decided by a spike before the rule is built.** The preferred design watches the git directory's `HEAD`, `packed-refs` and `refs/tags` (through `git rev-parse --git-dir`; a worktree's `.git` is a file), so the version is re-decided on every commit, and relies on cargo not recompiling the crate when the script re-runs with identical output and an unrewritten generated file. **That reliance is not known to hold.** The spike adds only the watch lines to `build.rs`, makes an empty commit, and reads `cargo build -v`.
  - **If the crate stays fresh:** the preferred design.
  - **If it recompiles:** watch only `packed-refs` and `refs/tags`. The version is then re-decided when a tag is created, deleted or fetched, and by any other event that already re-runs the script. Consequence, to be stated in RELEASING.md: a developer who builds at a release tag and then commits keeps a binary reporting the release until something else re-runs the script. Release and nightly binaries are built from fresh checkouts, where it cannot arise.
- **Known limit:** editing a tracked file after building at a clean tag does not re-run the script, so that binary still reports the release until the script next re-runs. Release binaries are built by the workflow from a fresh checkout, where it cannot arise.
- **A dirty tree in the release workflow.** If a build step modifies a tracked file before compiling, the tag rule gives `-dev` and the workflow's version assertion fails the release. That is the right outcome and the wrong moment, so the first nightly after merge is used to prove the path (spec SC-010).
- **Shallow clones** (CI's default): the tag must be present for step 2. `release.yml` checks out the tag ref, which fetches it; **to measure** in the release workflow's own smoke step (it already runs `waybill --version`).
- **The container image.** **To measure (FR-002):** whether the image copies the binary the workflow already built, or compiles inside a container build where `.git` may be absent. In the second case step 1 would make a nightly image report the last release, so the workflow passes the version in through `WAYBILL_VERSION` (the tag, without its `v`), which the build already validates.
- **The gate as a pure function.** `stated()` is `choose(cfg!(debug_assertions), switch_set)`; `choose` is unit-tested for all four combinations on every change (spec FR-008).

**Alternatives rejected:**
- *Build metadata* (`0.20.0+dev`): equal to the release in SemVer ordering (clarified).
- *The commit in the version:* changes every commit and recompiles the tool each time (clarified).
- *Leave it to `WAYBILL_VERSION` in the workflows:* a developer's `cargo build` on `main` would report the release's version.

## R6. Transition

`Cargo.toml` is `0.20.1` (the development bump that landed as #1840). Under R5 a `main` build would report `0.20.2-dev`, a patch ahead of where it should be.

**Decision:** this feature sets `Cargo.toml` (and the two lockfiles) back to `0.20.0`, the last released version. A `main` build then reports `0.20.1-dev`, and a build at the `v0.20.0` tag is unaffected (it is an old commit).

- Nightlies take their base from stable tags (#1263), not `Cargo.toml`, so their tags are unaffected; their binaries start reporting their tag (R5 step 2).
- `scripts/check-release-version.py` compares `Cargo.toml` with the changelog's first released section. With both at `0.20.0` it re-judges the last release (a minor bump from 0.19.0) and passes, on every run, until the next release PR. **To measure:** run it in that state.
- `tests/ebpf_lockfile_version.rs` compares the eBPF lockfile with `CARGO_PKG_VERSION`; both move together.

## R7. The release flow afterwards

1. Release PR: `scripts/release-bump.sh <X.Y.Z>` sets the version and updates the two lockfiles (workspace crates only). The changelog's `[Unreleased]` becomes `[X.Y.Z]`.
2. Merge; tag `vX.Y.Z` by hand; `release.yml` builds at the tag.

Removed or reduced:
- `.github/workflows/post-release.yml`: removed.
- `scripts/release-bump.sh`: no golden regeneration, no version-only check.
- `scripts/check-version-bump.py`: removed. Its job was to prove 34 fixtures changed only by the version; no fixture changes now. Its `INPUT_FIXTURES` note (the `sbom_edit` documents are inputs) moves to that directory's README, which already explains it.
- `scripts/regen-goldens.sh`: stays, for reader changes. It is no longer part of a release.
- RELEASING.md §2 steps 3 to 6 and 10, and the pull-request template, CONTRIBUTING.md, `ci.yml` and `tests/release_gates.rs` references: updated. **To measure:** each reference found by `grep` (17 non-spec files name one of these today).
- The five `release/begin-*` remote branches: deleted after merge (the maintainer's, or mine on request; deleting a remote branch is not in a PR).

## R8. The changelog check

A test in `tests/release_gates.rs`: within `[Unreleased]`, no `### <heading>` appears twice. Control: a temporary copy with a duplicated heading fails.

## R9. Unchanged

No new dependency (`git` is already a build-time assumption: `build.rs` clones the fixture repository). No emitted document changes for a build at a release tag.

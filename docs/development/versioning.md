# The version a build reports, and the version a document states

Contract: [`specs/1691-release-without-churn/contracts/version.md`](../../specs/1691-release-without-churn/contracts/version.md). Release procedure: [`RELEASING.md`](../../RELEASING.md).

## What a build reports

`waybill-version/build.rs` decides the version at build time and writes it to `$OUT_DIR/waybill_version.rs`. The rule itself is the pure code in `waybill-version/build_version.rs`, which `tests/version_development.rs` includes by path.

| Build | `waybill --version` |
|---|---|
| `WAYBILL_VERSION` set (the release workflow sets it to the tag) | that value, which must be SemVer |
| Not a git checkout of its own (a source archive, or a tree inside some other repository) | `Cargo.toml`'s version |
| A git checkout, at any commit | the next patch after `Cargo.toml`'s, with `-dev` |

`Cargo.toml` holds the last released version. Nothing bumps it after a release.

The `-dev` suffix goes on the *next* patch because SemVer orders `X.Y.Z-dev` before `X.Y.Z`. The order is `0.20.0` < `0.20.1-dev` < `0.20.1-nightly.<date>` < `0.20.1`.

**Only the release workflow makes a release.** A checkout of a release tag built by hand reports `-dev` like any other checkout; `release.yml` names the version it is building (stables and nightlies alike), checks every binary and both image architectures against the tag, and for a stable tag checks that `Cargo.toml` states the same version.

The rule reads no git state: not the commit, not tags, not whether the tree is clean. The build script only looks for `<workspace>/.git`. It did read tags until 2026-12-05 (a clean checkout exactly at a `v<V>` tag reported `<V>`), and that could not be kept correct: cargo re-runs a build script only when a watched file changes, a commit on a branch changes none of the files worth watching, and watching more costs a recompile of the crate per commit (measured 12 s, `specs/1691-release-without-churn/measurements/experiment.md`). A build made at a nightly's tag kept reporting the nightly after later commits, and the test of this rule failed on it.

## What a document states

`version::stated()` is the one function every document-writing path calls: `sbom scan` in all formats, `sbom edit`, `repo report`, attestations and the split manifest. It returns the build's version.

`--version` and user-agent strings use `version::VERSION` directly.

## The placeholder, for tests only

Golden documents state `0.0.0-placeholder`, so a version bump changes no fixture. A harness whose fixtures state the tool version calls `common::normalize::apply_placeholder_version(&mut cmd)`, which sets `WAYBILL_PLACEHOLDER_VERSION`.

- Only a build with debug assertions honours the switch. A release build ignores it, so a released waybill cannot be made to misstate the tool that wrote a document. The gate is a pure function tested for all four combinations (`waybill-version/src/lib.rs`), and `release.yml` checks the released binary end to end.
- The switch carries no value. No setting makes a build state an arbitrary version at run time.
- A golden harness must therefore run in a debug profile.
- `tests/version_placeholder.rs` fails if any committed fixture states the build's version. `tests/fixtures/sbom_edit/` is exempt: those documents are test inputs and name the build that once emitted them.

# The version a build reports, and the version a document states

Contract: [`specs/1691-release-without-churn/contracts/version.md`](../../specs/1691-release-without-churn/contracts/version.md). Release procedure: [`RELEASING.md`](../../RELEASING.md).

## What a build reports

`waybill-cli/build.rs` decides the version at build time and writes it to `$OUT_DIR/waybill_version.rs`. The rule itself is the pure code in `waybill-cli/build_version.rs`, which `tests/version_development.rs` includes by path.

| Build | `waybill --version` |
|---|---|
| `WAYBILL_VERSION` set (the release workflow sets it to the tag) | that value, which must be SemVer |
| No git metadata of its own (a source archive, or a tree inside some other repository) | `Cargo.toml`'s version |
| `HEAD` exactly at a clean `v<V>` tag | `<V>`; a stable tag that differs from `Cargo.toml` fails the build |
| Anything else | the next patch after `Cargo.toml`'s, with `-dev` |

`Cargo.toml` holds the last released version. Nothing bumps it after a release.

The `-dev` suffix goes on the *next* patch because SemVer orders `X.Y.Z-dev` before `X.Y.Z`. The order is `0.20.0` < `0.20.1-dev` < `0.20.1-nightly.<date>` < `0.20.1`.

The build script re-runs when `HEAD`, `packed-refs` or `refs/tags` changes, not on every commit: cargo recompiles the crate whenever a build script re-runs, whatever it writes. A binary built exactly at a release tag therefore keeps reporting the release after a commit on the same branch, until the checkout moves. Measurements: `specs/1691-release-without-churn/measurements/experiment.md`.

## What a document states

`version::stated()` is the one function every document-writing path calls: `sbom scan` in all formats, `sbom edit`, `repo report`, attestations and the split manifest. It returns the build's version.

`--version` and user-agent strings use `version::VERSION` directly.

## The placeholder, for tests only

Golden documents state `0.0.0-placeholder`, so a version bump changes no fixture. A harness whose fixtures state the tool version calls `common::normalize::apply_placeholder_version(&mut cmd)`, which sets `WAYBILL_PLACEHOLDER_VERSION`.

- Only a build with debug assertions honours the switch. A release build ignores it, so a released waybill cannot be made to misstate the tool that wrote a document. The gate is a pure function tested for all four combinations (`src/version.rs`), and `release.yml` checks the released binary end to end.
- The switch carries no value. No setting makes a build state an arbitrary version at run time.
- A golden harness must therefore run in a debug profile.
- `tests/version_placeholder.rs` fails if any committed fixture states the build's version. `tests/fixtures/sbom_edit/` is exempt: those documents are test inputs and name the build that once emitted them.

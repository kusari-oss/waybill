# Contract: the version a build reports and a document states (spec 1691)

## What a build reports (`waybill --version`)

- **A release build** (the workflow, at tag `vX.Y.Z`): `X.Y.Z`.
- **A nightly build** (the workflow, at tag `vX.Y.Z-nightly.<date>`): `X.Y.Z-nightly.<date>`.
- **Any build from a git checkout** that the release workflow did not make, at any commit, a release tag's included: the next patch after `Cargo.toml`'s version, with `-dev`.
- **A build from a source archive** (no git metadata): `Cargo.toml`'s version.
- **A build with `WAYBILL_VERSION` set:** that value.

## What a document states

The same version, in every format and every command (`sbom scan`, `sbom edit`, the report, attestations).

**One exception, for tests:** a build with debug assertions, run with `WAYBILL_PLACEHOLDER_VERSION` set, states `0.0.0-placeholder`. A release build ignores the variable. No setting makes any build state an arbitrary version at run time.

## For maintainers

- A version bump is `scripts/release-bump.sh <X.Y.Z>`: three files. No golden changes.
- Nothing is bumped after a release.
- A stable tag whose version differs from `Cargo.toml` fails the release workflow.

## Amended 2026-12-05

The original contract had one more case: a clean checkout exactly at a `v<V>` tag reported `<V>`. It is removed. The build cannot track git state between builds (see `docs/development/versioning.md`), so that answer went stale; a release is named by the workflow, never inferred from the checkout.

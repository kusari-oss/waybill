# What the release tooling reads (spec 1691, FR-002)

**Read and measured at `main` `58db3028` (0.20.1), 2026-12-04.**

## A published nightly reports `Cargo.toml`'s version, not its tag's

`v0.19.1-nightly.20261204` (the latest nightly), `waybill-…-aarch64-apple-darwin.tar.gz`, downloaded into a new empty directory:

```
$ waybill --version
waybill 0.19.1
```

`Cargo.toml` at that tag is `0.19.1`. No workflow, script or Dockerfile sets `WAYBILL_VERSION` (`grep -rn` over `.github`, `scripts`, `Dockerfile*`: 0 hits), so the build-time override that milestone 229 added for nightlies has never been used by the pipeline.

## How each published artifact is built (`.github/workflows/release.yml`)

| Artifact | Built by | Git metadata at build time |
|---|---|---|
| Linux x86_64 and aarch64 archives | `cross build --release` (two jobs) | The build script runs **inside the cross container**. Whether `git` exists there, and whether it accepts a repository owned by another user, was not tested; neither can be relied on. |
| macOS archive | `cargo build --release` on `macos-15` | yes |
| Windows archive | `cargo build --release` on `windows-latest` | yes |
| Container image | `docker/build-push-action` with `context: ./image-context`: the Dockerfile **copies** the Linux binaries the earlier jobs built | not applicable: nothing is compiled |

Every job checks out with `ref: ${{ env.TAG_NAME }}` and the default depth.

**Consequence for the design:** the release workflow must not depend on the build script finding the tag. It passes the version explicitly, `WAYBILL_VERSION=<tag without v>`, to every build job (for `cross`, through a `Cross.toml` `[build.env] passthrough`; there is no `Cross.toml` today). The build script's own tag rule then serves developer builds. The image needs no change: it carries the binaries already built, so asserting the archive binary's version covers it; the workflow's smoke step asserts it once more on the extracted Linux binary.

## What reads the version

| File | Reads | Does |
|---|---|---|
| `release.yml` | the tag (`TAG_NAME`) for names; the binary's own `--version` in a smoke step, printed and not compared | builds, signs, publishes |
| `nightly.yml` + `scripts/nightly-baseline.sh` | stable tags (`git tag -l 'v*'`), not `Cargo.toml` (#1263) | tags `v<next patch>-nightly.<date>`, dispatches `release.yml` |
| `post-release.yml` | `Cargo.toml`; runs `scripts/release-bump.sh <next patch>` | prepares `release/begin-v<next patch>` |
| `scripts/release-bump.sh` | `Cargo.toml` | sets the version, updates two lockfiles, runs `regen-goldens.sh` and `check-version-bump.py` |
| `scripts/check-version-bump.py` | the diff against `HEAD` | fails unless only version strings (and hashes of them) changed in fixtures |
| `scripts/check-release-version.py` | `Cargo.toml` and `CHANGELOG.md`, no git | refuses a patch release with a non-empty `### Added` |
| `scripts/regen-goldens.sh` | nothing | runs the workspace tests with the three update variables |
| `ci.yml` | references `release-bump`/`check-version-bump` in a path filter or comment | (updated in T021) |

## `check-release-version.py` with `Cargo.toml` at the last release (research R6)

```
$ python3 -I -B scripts/check-release-version.py            # Cargo.toml 0.20.1 (today)
NOT A RELEASE: Cargo.toml is at 0.20.1, the changelog's latest released section is 0.20.0. …
$ python3 -I -B scripts/check-release-version.py CHANGELOG.md <copy with version = "0.20.0">
OK: 0.20.0 is a minor bump from 0.19.0, with 6 `### Added` entries.
```

With `Cargo.toml` equal to the newest released section the check re-judges that release and passes. It keeps working between releases with no change to its logic.

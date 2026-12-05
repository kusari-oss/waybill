# Releasing waybill

This document is the release-cutting reference for maintainers with push
access to `kusari-oss/waybill`. Consumers picking a release channel to
integrate against should read
[`docs/design/2026-08-05-release-flow-survey.md`](docs/design/2026-08-05-release-flow-survey.md)
first for the design rationale + channel-picker guidance.

Feature 229 (this document's introducer) is the implementation of the
228 two-channel release-flow recommendation. Q1/Q2/Q3 clarifications
from 229's clarify session codified: **30-day nightly retention**, **all
releases signed** (universal Sigstore keyless), and **bridge pre-releases
always acceptable** (no policy gate).

**Table of contents**:

1. [Two-channel model overview](#1-two-channel-model-overview)
2. [Cutting a stable release](#2-cutting-a-stable-release)
3. [Nightly channel — operational notes](#3-nightly-channel--operational-notes)
4. [Cutting a bridge pre-release](#4-cutting-a-bridge-pre-release)
5. [Retirement of the `alpha.N` sequence](#5-retirement-of-the-alphan-sequence)
6. [Retirement of `auto-tag-release.yml`](#6-retirement-of-auto-tag-releaseyml)

---

## 1. Two-channel model overview

Two release channels + one escape hatch:

| Channel | Cadence | Tag format | Trigger | Signed? |
|---|---|---|---|---|
| **stable** | manual, 1× per 1–4 wk | `v<X>.<Y>.<Z>` (bare SemVer) | maintainer `git push origin <tag>` | YES (Sigstore keyless via m222) |
| **nightly** | 1×/day scheduled, skip-if-unchanged | `v<X>.<Y>.<Z>-nightly.YYYYMMDD` | `.github/workflows/nightly.yml` cron `0 6 * * *` | YES (Sigstore keyless) |
| **bridge** (escape hatch) | ad-hoc, any reason (Q3) | any valid SemVer pre-release (e.g., `v0.2.0-rc.1`, `v0.2.0-preview.20260814`, `v0.1.0-alpha.71`) | maintainer `git push origin <tag>` | YES (Sigstore keyless) |

The full design rationale + comparison with peer OSS projects is in
[`docs/design/2026-08-05-release-flow-survey.md`](docs/design/2026-08-05-release-flow-survey.md) §4.

---

## 2. Cutting a stable release

Full end-to-end procedure. Follow every step in order.

### Step 1 — decide `main` is stable-worthy, and decide the version

Maintainer judgment. No automated gate. Rule of thumb: recent CI green,
no in-flight destabilizing PRs, changelog contains a coherent set of
features/fixes since the last stable.

**First, check whether the public-corpus goldens are current.** If any
reader's or emitter's output changed since the last refresh, refresh them and
land that **before** the release PR, following
`docs/development/refreshing-corpus-goldens.md`. Budget an afternoon, since the
procedure needs several lane runs. A green local gate says nothing either way:
every corpus test is `#[ignore]`d locally and the PR lane does not run them, so
an unrefreshed reader change surfaces as a red nightly after the release rather
than a red check before it.

**Then choose the version.** `Cargo.toml` holds the version of the *last*
release, and nothing proposes the next one (spec 1691). Read `[Unreleased]` and
ask, in this order:

1. **Any new surface?** A subcommand, a flag, an output format. New surface
   is a **minor**, whatever else is in the release.
2. **Anything a consumer can observe change on the wire?** An annotation's
   shape, a relationship type, a document's subject, an identifier that was
   stable and now is not, a schema version. Also a **minor** — *even when
   every one of those items is a bug fix*. SemVer grades observable change,
   not whether the change was justified.
3. **Only fixes no consumer can distinguish from the last release, except
   by the bug being gone?** Then it is a patch.

Why it matters concretely: cargo treats `0.Y.Z` and `0.Y.Z+1` as one
compatibility range, so `^0.Y` resolves a patch release without a thought.
Shipping new surface or a wire change as a patch tells every consumer that
nothing changed for them.

Pre-1.0, the minor is the strongest signal available short of `1.0.0`; there
is no separate major to escalate to, which is why step 2 of the list is not
"wait for a major".

Question 1 is enforced, so you cannot skip it by accident:
`scripts/check-release-version.py` refuses a patch whose changelog section has
a non-empty `### Added`, and it runs in every CI lane via
`waybill-cli/tests/release_gates.rs`. Questions 2 and 3 are yours — no check
can read an entry under *Fixed* and tell whether a consumer can observe it. The
gate is a floor, not a verdict.

Every release, a patch included, has a bump: `Cargo.toml` is at the last
released version until the release PR changes it.

> **Worked example — v0.11.0 (#1219).** It was first cut as `0.10.1`, the
> next-patch placeholder the flow then left in `Cargo.toml`, carrying two new subcommands (`sbom edit`,
> `sbom verify-chain`) and five wire-visible changes, all filed in the
> changelog under *Added* and *Fixed*. The arithmetic was never wrong; this
> step did not exist, so nobody asked whether the placeholder still fit. It
> was caught before the tag only because someone questioned the number.
> Write the consumer-visible changes into a note at the top of the release
> section too — a reader scanning *Fixed* will not expect their pipeline to
> break.

### Step 2 — cut the release PR

One PR per release. Title it `release: bump workspace to v<X>.<Y>.<Z>`.
Nothing parses the title; the format is a convention for readers.

```bash
git checkout -b release/v<X>.<Y>.<Z>
./scripts/release-bump.sh <X>.<Y>.<Z>
```

`scripts/release-bump.sh` changes three files and fails if it changed any other:

- **`Cargo.toml`:** `[workspace.package] version`.
- **`Cargo.lock`:** `cargo update --workspace`, so only waybill's own crates change. A plain `cargo update` would upgrade every dependency as a side effect of a version bump.
- **`waybill-ebpf/Cargo.lock`:** the same, for the kernel crate's own workspace.

No golden changes. Golden documents state a placeholder version
(`0.0.0-placeholder`) instead of the build's, so they do not depend on the
version; `waybill-cli/tests/version_placeholder.rs` fails if a fixture states
the build's version.

Then rename the CHANGELOG's `## [Unreleased]` section to
`## [<X>.<Y>.<Z>] - <date>`, add a new empty `## [Unreleased]` above it, and
write the consumer-visible summary at the top of the section. `[Unreleased]`
is kept with each heading once (`release_gates.rs` checks), so this is a
rename, not a restructuring.

### Step 3 — run the gate, open the PR, merge

Run the local gate as for any PR. The four changed files invalidate no
golden; the version change does recompile waybill's own crates.

```bash
git add Cargo.toml Cargo.lock waybill-ebpf/Cargo.lock CHANGELOG.md
git commit -m "release: bump workspace to v<X>.<Y>.<Z>"
git push -u origin release/v<X>.<Y>.<Z>
gh pr create --title "release: bump workspace to v<X>.<Y>.<Z>" --body "..."
# wait for CI green; merge to main
```

### Step 4 — push the tag by hand

Per memory `reference_release_process`. Manual because `auto-tag-release.yml`
was retired in feature 229 (see §6):

```bash
git checkout main && git pull
git tag -a v<X>.<Y>.<Z> -m "Release v<X>.<Y>.<Z>"
git push origin v<X>.<Y>.<Z>
```

The tag must be on a commit whose `Cargo.toml` states `<X>.<Y>.<Z>`.
`release.yml` builds every binary with that version given explicitly, checks
that each binary and both architectures of the image report it, and fails
otherwise. A local build at a stable tag that disagrees with `Cargo.toml`
fails with a message naming both.

### Step 5 — verify

`release.yml` fires on the tag push. Wait for completion (~10 min):

```bash
gh release view v<X>.<Y>.<Z> --json isPrerelease,assets
# expect: isPrerelease: false; assets includes 4 platform archives +
# SHA256SUMS + waybill-source.cdx.json + waybill-source.cdx.json.sig.bundle.json
# (also published as waybill-source.cdx.json.bundle, its pre-v0.10.1 name)

# Download the SBOM + Sigstore bundle from the release, then verify.
# If your cosign install has a stale TUF cache (last used against
# Rekor v1), refresh the trust root first — v0.2.0+ bundles are logged
# to Rekor v2 and need the newer log key:
cosign initialize

# waybill signs this SBOM itself (`sbom scan --sign`); release.yml runs
# the same check before publishing.
cosign verify-blob \
  --certificate-identity "https://github.com/kusari-oss/waybill/.github/workflows/release.yml@refs/tags/v<X>.<Y>.<Z>" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --bundle waybill-source.cdx.json.sig.bundle.json \
  waybill-source.cdx.json
# expect: Verified OK
```

Then check the versions. The released binary reports the release, and a build
of `main` after the release reports the next development version:

```bash
./waybill --version                      # downloaded archive → waybill <X>.<Y>.<Z>
git checkout main && git pull
cargo build -p waybill && target/debug/waybill --version   # → waybill <X>.<Y>.<Z+1>-dev
```

### After the release: nothing

There is no second PR. `Cargo.toml` stays at `<X>.<Y>.<Z>` until the next
release PR, and the build works out what it is (`waybill-cli/build.rs`, rule in
`waybill-cli/build_version.rs`, contract in
`specs/1691-release-without-churn/contracts/version.md`):

| Build | Reports |
|---|---|
| `release.yml` at tag `v<V>` (stable, nightly or bridge) | `<V>`, given explicitly as `WAYBILL_VERSION` |
| A checkout whose `HEAD` is exactly a clean `v<V>` tag | `<V>` |
| Any other checkout | `<X>.<Y>.<Z+1>-dev` |
| A source archive (no git metadata of its own) | `<X>.<Y>.<Z>`, `Cargo.toml`'s |

SemVer orders these `<X>.<Y>.<Z>` < `<X>.<Y>.<Z+1>-dev` <
`<X>.<Y>.<Z+1>-nightly.<date>` < `<X>.<Y>.<Z+1>`, so a build of `main` is
distinguishable from the release it descends from and never looks older than
it. A `-dev` build and a nightly of the same cycle are not ordered by time:
every `-dev` build orders before every nightly.

One limit, chosen deliberately. The build script re-runs when the checkout
moves (`HEAD` changes: a branch switch, a detached checkout) or a tag appears,
not on every commit, because cargo recompiles the crate whenever the script
re-runs (measured: 12 s per commit). So a binary built exactly at a release
tag keeps reporting the release after you commit on that same branch, until
you switch branches, fetch tags or run `cargo clean`. Release builds do not
depend on this, since the workflow names the version.

Before spec 1691 a workflow prepared a second PR after each release that set
`Cargo.toml` to the next patch and regenerated 34 goldens. It was prepared and
never landed after four releases, and went stale when `main` moved. It is
removed, with the script that checked its diff.

---

## 3. Nightly channel — operational notes

### How it works

`.github/workflows/nightly.yml` runs at **06:00 UTC daily** via cron.
Behavior:

1. Checks `main`'s HEAD SHA against the last nightly tag's SHA.
2. If identical → no-op with log line "no new commits since last
   nightly at `<tag>`".
3. If different → tags `v<X>.<Y>.<Z>-nightly.YYYYMMDD` + `gh workflow run
   release.yml` to build + sign artifacts. The binaries report the tag's
   version (`waybill <X>.<Y>.<Z>-nightly.YYYYMMDD`); before spec 1691 they
   reported `Cargo.toml`'s. The baseline is the **latest
   stable tag's patch plus one**, computed by `scripts/nightly-baseline.sh`
   from `git tag -l 'v*'` — not from `Cargo.toml` (#1263). Only bare
   `vX.Y.Z` tags seed it, so neither a prior nightly nor an `-alpha.`
   bridge pre-release can, and the baseline is always at least one patch
   ahead of anything released. That makes `v<released>-nightly.<date>`
   unmintable rather than merely unlikely; the script also asserts its own
   result outranks the latest stable, and is covered by
   `waybill-cli/tests/release_gates.rs`.
4. Cleanup step deletes nightly prereleases + tags older than 30 days
   (Q1 clarification). **Only** nightly tags (regex-anchored) — stables
   and bridge pre-releases are preserved forever.

### How to disable a specific day's nightly

Three options in order of least-invasive to most-invasive:

- **Comment out the cron temporarily** — edit `.github/workflows/nightly.yml`,
  comment out the `schedule.cron` line, commit, then re-enable when
  the concern is resolved.
- **Delete the just-created nightly tag before release.yml completes** —
  `git push --delete origin v<X>.<Y>.<Z>-nightly.YYYYMMDD`. The
  release.yml build may have already finished by the time you notice;
  in that case, additionally run
  `gh release delete v<X>.<Y>.<Z>-nightly.YYYYMMDD --yes`.
- **Force-push a `main` revert** — rare; only for regressions caught
  fast. Reverts the offending commit; the NEXT cron cycle will produce
  a fresh nightly against the reverted state.

### How to reproduce a nightly build locally

Per FR-005, waybill honors a `WAYBILL_VERSION` build-time env override:

```bash
git checkout <the-nightly-commit-SHA>
WAYBILL_VERSION=0.2.0-nightly.20260806 cargo build --release
./target/release/waybill --version    # → waybill 0.2.0-nightly.20260806
```

The override bypasses the `Cargo.toml` version and doesn't invalidate
the full compile cache (only version-string-touching crates recompile).

### Retention

Nightlies older than 30 days are auto-deleted by the cleanup step in
`nightly.yml`. Older-date-pins in downstream CI pipelines will
silently break after the 30-day boundary — this is documented in the
consumer-guide callout at `docs/reference/reading-a-mikebom-sbom.md`
(m227 design-tier docs) + the survey doc.

---

## 4. Cutting a bridge pre-release

Q3 clarification: **always acceptable, no policy gate**. Any reason —
internal-testing, feature-preview, hotfix, CVE, or maintainer whim.

Tag format: valid SemVer with a pre-release suffix. MUST NOT collide
with the nightly regex `^v[0-9]+\.[0-9]+\.[0-9]+-nightly\.[0-9]{8}$`.

Common formats:

- `v0.2.0-rc.1` — release-candidate-like
- `v0.2.0-preview.20260814` — feature-preview
- `v0.1.0-alpha.71` — bridge into retiring model (see §5)
- `v0.3.0-xyz.1` — maintainer-picked-suffix (as long as it's valid
  SemVer + not `-nightly.YYYYMMDD`-shaped)

Procedure is identical to §2's stable-release procedure with these
differences:

- The tag has a pre-release suffix.
- Step 2's `Cargo.toml` bump uses the pre-release version string (e.g.,
  `version = "0.2.0-rc.1"`), or is skipped: a pre-release tag need not match
  `Cargo.toml`, and the binaries report the tag either way.
- Step 5's `gh release view` shows `isPrerelease: true` (dynamic-flag
  step in release.yml catches non-bare-SemVer tags).
- Signing is still mandatory (Q2 clarification — all releases signed).
- Nightlies continue from the bridge's base version: after a `0.10.0-alpha.2`
  bump they are tagged `v0.10.0-nightly.YYYYMMDD`, which SemVer orders after the
  bridge and before the `v0.10.0` stable.

---

## 5. Retirement of the `alpha.N` sequence

`v0.1.0-alpha.70` (released 2026-08-05) was the LAST alpha release
under the retiring `alpha.N` sequential model.

`v0.2.0` (post-229 first stable) is the FIRST release under the new
two-channel model.

Consumer impact:

- **Pinned to `v0.1.0-alpha.70` explicitly** → unaffected; that tag
  persists forever.
- **Pinned to `latest`** → auto-transitions to `v0.2.0` on next fetch.
- **Pinned to a range like `>=v0.1.0-alpha, <v0.1.0`** → still resolves
  to `alpha.70` (no new alpha.N cut post-`v0.2.0` unless bridge invoked).

Bridge alphas via §4's mechanism are still permitted (Q3 always-acceptable)
but discouraged for non-emergency work post-`v0.2.0`.

---

## 6. Retirement of `auto-tag-release.yml`

Prior to feature 229, `.github/workflows/auto-tag-release.yml`
intended to auto-create tags on release-bump PR merge. It consistently
failed on missing `RELEASE_TAG_TOKEN` secret (see memory
`reference_release_process`).

Feature 229 deletes the workflow. Manual `git push origin <tag>` (§2 step 4)
is now the canonical trigger for stables + bridges. Nightlies are
automated via `.github/workflows/nightly.yml` using `GITHUB_TOKEN` (no
`RELEASE_TAG_TOKEN` dependency).

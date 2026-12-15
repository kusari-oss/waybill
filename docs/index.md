# Waybill documentation

**New here?** Read
[Installation](user-guide/installation.md) → [Quickstart](user-guide/quickstart.md).
That's enough to produce your first CycloneDX SBOM on any supported OS.

Two tracks for everyone else. Pick the one that matches what you're
trying to do.

## Track 1 — Use Waybill

Start here if you want to run the tool on a real codebase, container, or build.

- [Installation](user-guide/installation.md) — prereqs, `cargo build`, Dockerfile.dev, Lima VM
- [Quickstart](user-guide/quickstart.md) — stable recipes (source-tree scan, image scan, cache scan, signed-envelope verify) + the experimental trace-mode recipe
- [CLI reference](user-guide/cli-reference.md) — every `waybill <noun> <verb>` with flags and examples
- [Configuration](user-guide/configuration.md) — global flags, environment variables, offline mode
- [Enrichment performance](user-guide/enrichment-performance.md) — batching, concurrency, the deps.dev cache, and how to measure any of it without fooling yourself

**Stability note:** `sbom scan` / `sbom verify` / `policy init` / `sbom enrich`
are stable and run on any OS. `trace capture` / `trace run` are **experimental,
Linux-only** — they add ~2-3× wall-clock overhead and require CAP_BPF +
CAP_PERFMON. For most SBOM use cases, prefer the scan pipeline.

## Track 2 — Understand how Waybill works

Start here if you want to know *why* a particular PURL, license, or CPE came out
the way it did, or contribute to the pipeline.

- [Architecture overview](architecture/overview.md) — the four-stage pipeline
- [Scanning](architecture/scanning.md) — filesystem walk, image extraction, per-ecosystem package DBs
- [Resolution](architecture/resolution.md) — how observations become resolved components
- [Enrichment](architecture/enrichment.md) — deps.dev, ClearlyDefined, lockfile sources
- [Generation](architecture/generation.md) — CycloneDX 1.6 mapping
- [PURLs and CPEs](architecture/purls-and-cpes.md) — canonicalization and multi-candidate CPE emission
- [Licenses](architecture/licenses.md) — declared vs. concluded, SPDX normalization
- [Attestations](architecture/attestations.md) — in-toto Statement v1 + `BuildTracePredicate`
- [Signing](architecture/signing.md) — DSSE envelope signing + verification (feature 006)

## Reference material

- [SBOM scopes](reference/sbom-scopes.md) — what kind of SBOM Waybill
  emits: artifact vs manifest scope, per-component lifecycle tiers, and
  the terminology bridge to other scanners.
- [Archives inside a scanned tree](reference/archives.md) — which archives are reported, which tar archives are opened, and the budget flags (spec 1683)
- [Binary identity](reference/binary-identity.md) — ELF / Mach-O / PE
  identity annotations, Go VCS provenance, cargo-auditable crate
  closures, and embedded-version-string detection.
- [Identifiers](reference/identifiers.md) — the four-layer identity model
  (`repo:` / `git:` / `image:` / `attestation:` / user-defined) and per-flag
  identity behavior.
- [SBOM types](reference/sbom-types.md) — CISA SBOM Type signaling
  (Design / Source / Build / Analyzed / Deployed / Runtime), the
  four-column equivalence table, and the `--sbom-type` flag.
- [Nix evaluation options](reference/nix-evaluation.md) — `--nix-eval`,
  `--nix-eval-system`, `--nix-eval-timeout-secs`. Resolves versions by
  evaluating Nix rather than parsing nixpkgs files. **Executes code**: run
  it sandboxed or against a trusted flake.
- [Cross-tier binding](reference/cross-tier-binding.md) — `--bind-to-source`,
  `verify-binding`, `trace-binding`, and the binding-hash-v1 algorithm.
- [Cross-format SBOM mapping](reference/sbom-format-mapping.md) — per-feature
  carrier matrix across CDX 1.6, SPDX 2.3, and SPDX 3.
- [Reading a Waybill SBOM](reference/reading-a-waybill-sbom.md) — consumer-facing
  guide to Waybill-emitted signals (what they mean, where to find them per
  format, how to use them). Cross-references the
  [SBOM format mapping](reference/sbom-format-mapping.md) catalog for full
  per-row wire-shape detail.
- [Conformance harness guide](reference/conformance-harness-guide.md) —
  per-format envelope-decode rules and the 7 inherent format-spec asymmetries.
- [Ecosystems](ecosystems.md) — per-ecosystem coverage matrix for all nine
  supported ecosystems.
- [Cryptographic inventory](cbom.md) — `sbom scan --cbom`: the algorithms and
  protocols Go source imports and Go binaries link, as CycloneDX
  cryptographic assets, with what each finding establishes.
- [Architecture overview](architecture/overview.md) — architectural decisions at the
  cross-cutting level. Maven layered resolution, source-type markers,
  CycloneDX shape decisions, known limitations.
- [Design surveys](design/) — point-in-time research + decision docs that
  inform follow-up implementation. E.g., the [2026-08-05 release-flow
  survey](design/2026-08-05-release-flow-survey.md) surveys peer OSS
  projects' release-track models and recommends a two-channel
  (nightly + stable) model for waybill.
- [Changelog](../CHANGELOG.md) — what shipped in which release.
- [Research](research/) — one-off investigations (e.g. Go binary scope analysis).

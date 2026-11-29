# Research: GHC compiler identity (spec 1670)

Probe: `measurements/probe.sh`, output `measurements/probe-2026-11-28.txt`
(osv-scanner 2.7.1; run 2026-11-28 local, stamped 2026-11-29 UTC). Corpus
inventory: `measurements/corpus-compilers.md`.

## R1. How the compiler appears in closure documents today (FR-001) — measured

In all five closure goldens, each compiler release the closure built appears as
two components, both `waybill:sbom-tier=build`, with no CPE:

| target | boot library | compiler derivation | bootstrap (C219 only) |
|---|---|---|---|
| moat | `pkg:hackage/ghc@9.10.3` | `pkg:generic/ghc@9.10.3` | `ghc-binary-9.8.4` |
| openai | `pkg:hackage/ghc@9.6.6` | `pkg:generic/ghc@9.6.6` | `ghc-binary-9.2.4` |
| shellcheck | `pkg:hackage/ghc@9.10.3` | `pkg:generic/ghc@9.10.3` (scope excluded) | `ghc-binary-9.8.4` |
| slack-web | `pkg:hackage/ghc@9.10.3` | `pkg:generic/ghc@9.10.3` | `ghc-binary-9.8.4` |
| slacklinker | `pkg:hackage/ghc@9.10.3` | `pkg:generic/ghc@9.10.3` (scope excluded) | `ghc-binary-9.8.4` |

The boot library carries C218 `waybill:boot-library-compiler`. The derivation
carries `waybill:closure-identity=not-in-package-set`. The bootstrap compiler is
not a versioned component. It appears in C219 `waybill:ghc-boot-libraries`
(`compilers` keys) and as an excluded source tarball
(`ghc-9.2.4-x86_64-deb10-linux.tar.xz`, no version).

## R2. OSV's GHC ecosystem (FR-002) — measured

- 3 advisories, all `affected[].package = {ecosystem: GHC, name: ghc}`, no
  `purl`, no `aliases` (so no CVE route).
- The affected ranges are disjoint. **No release is affected by all three**:
  9.2.4 and 9.4.2 → 0007 + 0008; 9.10.1 → 0008; 9.12.1 → 0001.
  9.6.6, 9.8.4, 9.10.3 and 9.12.2 → none.
- **The spec's positive control was wrong.** GHC 9.6.6 is the release that fixes
  HSEC-2024-0008 and is affected by none of the three. The spec now uses
  9.4.2 (affected by two) and 9.12.1 (affected by one) as affected releases,
  and 9.6.6 as the unaffected one.
- A query by ecosystem, name and version works. A query by purl reaches nothing
  in the GHC ecosystem: `pkg:hackage/ghc`, `pkg:generic/ghc`, `pkg:ghc/ghc` and
  `pkg:generic/ghc?ecosystem=GHC` all return `[]` at 9.4.2. The Hackage
  controls still return HSEC-2023-0007 and HSEC-2024-0003.
- One finding the corpus shows: openai's bootstrap compiler `ghc-binary-9.2.4`
  is in an affected range of two advisories. That compiler is the one
  identity-less component, and probably the strongest case for this gap.
  Exposure isn't claimed here, because waybill does not do vulnerability work.

## R3. What a scanner can consume (FR-004)

| consumer | field | finding | kind |
|---|---|---|---|
| OSV API purl mapping | any purl | no purl type maps to `GHC` (R2) | measured |
| osv-scalibr (osv-scanner's purl layer) | purl type table | `purl/purl.go` defines `hackage`, nothing for GHC | measured (source read) |
| osv-scanner 2.7.1 | `pkg:hackage/ghc` | read as Hackage, 0 advisories | measured |
| osv-scanner 2.7.1 | `pkg:generic/ghc` | read with no ecosystem, 0 advisories | measured |
| osv-scanner 2.7.1 | `pkg:ghc/ghc`, or no purl | component not read at all | measured |
| osv-scanner 2.7.1 | CPE | read, no ecosystem, 0 advisories | measured |
| osv-scanner 2.7.1 | CycloneDX property `ecosystem=GHC` | ignored, 0 advisories | measured |
| grype | CPE / purl | grype is not installed. Its data sources are NVD, GHSA and distro feeds, and the three HSEC advisories have no CVE or GHSA alias, so it cannot reach them through any field | **inference** |
| SPDX external refs | `PACKAGE-MANAGER purl` / `SECURITY cpe23Type` | carry the same purl and CPE as above, no further route | inference from R3 rows 1–6 |

The harness was validated first. The `control-base` row reaches
HSEC-2023-0007. An earlier run that named every component `x` returned 0 for
the control too, because osv-scanner queries by component name. That run was
discarded.

**Decision (FR-005/FR-006):** no field qualifies. No probed scanner reads any
field that addresses the GHC ecosystem. FR-010's fallback applies, and no
compiler-identity field is added. The spec's Story 1 and SC-001 are reported
as not met, with this reason.

**Alternatives rejected:**
- `pkg:generic/ghc` plus a CPE on the derivation: measured to reach nothing, so
  it would only add fields to look complete (input point 4).
- Asking OSV or purl-spec for a GHC purl type: this is the real fix, but it's
  upstream and out of scope. It's recorded as a follow-up issue to propose,
  not to file without approval.

## R4. Where the statement goes (FR-010, Principle V)

- **Native constructs considered:** CycloneDX 1.6 `compositions`
  (`aggregate: incomplete`) states inventory completeness, not that an identity
  is unaddressable. SPDX 2.3 and 3 have no construct for "this package's
  advisories are published in a namespace no identifier reaches". Neither
  format can say it natively.
- **Decision:** a new document-scope row C249,
  `waybill:compiler-advisory-identity`, built from the same `ClosureCompilers`
  value as C219. It's emitted under C219's applicability rule plus a non-empty
  `seen`, so a document without a closure, or one with no GHC, is
  byte-identical.
- **Why document-scope, not per-component:** the bootstrap compiler has no
  versioned component (R1), so a per-component annotation could not cover it.
  The spec's edge case requires that each compiler is covered.
- **Why not a new key in C219:** C219 answers "does the boot-library table
  have this compiler". Folding an advisory statement into it would change its
  schema and meaning for every consumer.

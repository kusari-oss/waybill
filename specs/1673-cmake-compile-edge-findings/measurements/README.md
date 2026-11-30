# Spec 1673 measurements: #1734's five findings

Every verdict comes from a fixture built by real CMake. The local fixtures use
CMake 4.4.5 and are rechecked with 3.31.6; the capture probes ran on CMake 4.4.5
on Windows and Linux. The finding numbers follow #1734.

| # | Finding | Verdict | Record |
|---|---|---|---|
| 1 | Stale targets after pairing | **Reproduced, fixed.** A compile edge kept a removed search's PURL: CycloneDX had a dangling `dependsOn`, and both SPDX formats dropped the edge. It now lands on the absorbing component, or is dropped and counted (C246 `compile-edges-dropped`). | [us1-stale-targets.md](us1-stale-targets.md) |
| 2 | A package exported into the build tree | **Reproduced, fixed.** `Sub_DIR=<build>/lib/cmake/Sub` attributed the project's generated `<build>/include` to `Sub`. A build root is never an install prefix (Clarifications option A), and skips are counted (C246 `build-root-prefixes-skipped`). | [us2-build-root-prefix.md](us2-build-root-prefix.md) |
| 3 | Ranking (`.min(1)`) | **Not reproduced.** The tie occurs, but goes to the search, which is right for the include that reaches it, and the output is identical either way (measured). The comment is corrected. Latent PURL-order dependence → #1757. | [us3-ranking.md](us3-ranking.md) |
| 4 | Performance | **Reproduced, fixed.** 51.9 s of a 52.5 s scan at 4,100 units → 0.109 s; about 5,300 s → 1.007 s at 41,000 units (the 'before' is a single run), growing linearly; output unchanged on all three trees. The 10% share criterion is not met (16–17%); the user accepted it. | [us4-performance.md](us4-performance.md) |
| 5 | MSVC detection and flags | **Launcher: not reproduced** (CMake never writes it into the database). **SYSTEM includes: reproduced, fixed:** `cl` writes `-external:I`, clang-cl `-imsvc`; both are now read. | [us5-msvc.md](us5-msvc.md) |

Probes and harnesses:
- `probe/`: US1–US3 build trees (Docker, pinned image).
- `perf/`: US4 tree generator and timing.
- `msvc-probe/`: US5 captures, from workflow run 46471122942; the workflow was
  deleted afterwards.
- `launcher-probe.{sh,md}`: research R5.

SC-004 (checked 2026-11-30): every `c1673-*` source tree was scanned **without**
`--cmake-build-tree` by main's binary (`7be2231d`) and this branch's. SPDX 2.3 and
SPDX 3 are byte-identical, and CycloneDX differs only in its random `serialNumber`.
Spec 1653's `source_only_is_byte_identical_to_main` passes as well.

Corpus goldens are unaffected: no public-corpus target uses `--cmake-build-tree`
(checked 2026-11-30).

## Follow-up: #1757

Filed 2026-11-30. The text below is the proposal.

**CMake compile edges: rank by resolution rule, not by mechanism.** In
`compile_edges`, a fetch and a package search of one name tie at rank 1. The
lower PURL wins, which is right today only because `pkg:generic` sorts before
`pkg:github`. A fetch whose PURL type sorts earlier would take an installed
prefix's include. Rules 1–2 identify a fetch and rule 3 a package search, so the
`Target` could carry that and `by_name` pick by it. That isn't observable while
both candidates have declaration edges from the compiling project (spec 1673 US3).

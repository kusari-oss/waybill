# Feature Specification: C115 names only what is missing, for pypi, deb and opkg (#2157)

**Feature Branch**: `2006-honest-unresolved-deps`
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 12 of the `agent-queue`. One spec, one PR. #2157 alone.

## Measured on the base (`main` at `7450483`)

`measurements/probe.sh <waybill> <dir>`, output in `measurements/base.txt`; `--offline`, an empty `HOME`. Every row is `complete`, because C115 does not count for pypi, deb or opkg today (`UNRESOLVED_COUNTED` is gem and npm).

| Tree | C115 today | Edges today | Truth |
|---|---|---|---|
| `pypi-lock-marker-absent` (pex lock) | `waybill-fixture-old`, `waybill-fixture-win` | to `leaf` | both are behind a marker the resolve excluded; not missing |
| `pypi-lock-missing` | `waybill-fixture-gone` | to `leaf` | missing |
| `pypi-lock-marker-present` | none | to `leaf` | right |
| `pypi-distinfo-marker-absent` (installed) | `waybill-fixture-win` | to `leaf` | behind a marker; not missing. `extra == "dev"` is already left out |
| `pypi-distinfo-missing` | `waybill-fixture-gone` | none | missing |
| `deb-provides` | `waybill-fixture-virtual`, `waybill-fixture-versioned` | none | each is provided by an installed package |
| `deb-alternative` (`cur \| alt`, `cur` installed) | `waybill-fixture-alt` | to `cur` | the group is satisfied |
| `deb-missing` (`gone, gone2 \| gone3`) | 3 names | none | 2 dependencies missing |
| `opkg-provides` | `waybill-fixture-virtual` | none | provided |
| `opkg-alternative` (`alt \| cur`, `cur` installed) | `waybill-fixture-alt` | **none** | satisfied by `cur`; the edge is lost |
| `opkg-missing` | `waybill-fixture-gone` | none | missing |
| `deb-two-providers` | `waybill-fixture-virtual` | none | provided twice: an edge to each (D3) |
| `deb-alt-provided` (`cur \| virtual`, `cur` provides `virtual`) | `waybill-fixture-virtual` | to `cur` | satisfied; one edge to `cur`, not two |
| `opkg-alt-provided` (`virtual \| other`) | `waybill-fixture-virtual` | none | satisfied by the provider |
| `pypi-lock-extra-and-env` | none | to `leaf` | right: an inactive extra gates both, so neither is kept (#1163) |
| `control-deb` | none | to `leaf` | right |

**Corpus goldens** (`tests/fixtures/public_corpus`, read from the committed `cdx.json`): four targets carry C115, all in these ecosystems.
- `image-postgres16`, 13 deb names: `debconf-2.0` (8 packages), `cdebconf`, `locales-all`, `lsb-base`, `perlapi-5.40.0`, `pinentry`.
- `pants-example-python`, 2 pypi names; `pants-example-django`, 7; `pants-clojure-polyglot`, 4: `colorama`, `tomli`, `exceptiongroup`, `importlib-metadata`, `pyyaml-ft`.

Spec 1995 read the pants targets' `python-default.lock` and found `colorama`, `tomli`, `exceptiongroup` and `importlib-metadata` each declared under a marker the resolve excludes (`specs/1995-completeness-claims/spec.md`, #2146 row). `pyyaml-ft`, and each deb name being a virtual name or an alternative, are *inference* until the prediction reads the targets' own inputs.

## Clarifications

### Session 2026-12-24 (with the maintainer)

- Q: pypi, a marker-gated name absent from the lock or the environment → A: record it separately, not as unresolved; markers are not evaluated. Both the pex lock reader and installed `.dist-info`.
- Q: deb/opkg, a name another installed package `Provides` → A: an edge to the provider; an alternative group is satisfied when any member is installed or provided.
- Q: join `UNRESOLVED_COUNTED` → A: yes, pypi, deb and opkg in this spec, each with its own prediction.
- Q: an alternative group with no member installed or provided → A: one C115 entry, the group as written (`gone2 | gone3`), so it counts as one.

### Decided by default (agent), for review in the PR

- **D1, what "marker-gated" means:** a PEP 508 requirement with a marker that is not only `extra == …` (extras keep #1163's rule). If such a name resolves to a component it is an edge, as today; if not, it goes in the new record, never in C115.
- **D2, the new record:** C349 `waybill:marker-excluded-deps`, component scope, beside C115: a JSON array of the requirements as written, marker included (`colorama; platform_system == "Windows"`), sorted. It is not counted by C104: the resolver's environment excluded the name.
- **D3, several providers:** a virtual name provided by more than one installed package gets an edge to each, as dpkg's own state allows any of them to satisfy it. Versions on `Provides` and on `Depends` are not compared, as C115 does not compare them for real packages today.
- **D4, deb keeps its alternative edges:** dpkg's edges to every installed member of a group are unchanged; only the members that do not resolve leave C115. No edge is removed.
- **D5, opkg's chosen alternative:** milestone 169 makes the first member the edge and records the others in `waybill:dep-alternative-alternates`. The edge now goes to the first member that is installed or provided, so a group satisfied by a later member keeps its edge. C116 is unchanged: it records the group as declared, keyed by its first member.

## Requirements

- **FR-001**: A pypi requirement behind a non-extra marker that resolves to no component MUST NOT be in C115, and MUST be in C349 on its declaring component.
- **FR-002**: A deb or opkg dependency on a name an installed package declares in `Provides:` MUST be an edge to that package (each such package, D3) and MUST NOT be in C115.
- **FR-003**: A deb or opkg alternative group with a member installed or provided MUST NOT add any name to C115.
- **FR-004**: An alternative group with no member installed or provided MUST be one C115 entry, written `a | b` with the members' names in declared order.
- **FR-005**: pypi, deb and opkg MUST join `UNRESOLVED_COUNTED`; a document whose remaining C115 names one of them is `partial` (C104 `declared-dependencies-unresolved`), as gem and npm are.
- **FR-006**: C349 MUST be emitted in CycloneDX, SPDX 2.3 and SPDX 3, listed in `docs/reference/sbom-format-mapping.md`, and read by the parity extractors. Principle V audit: CycloneDX 1.6 `dependencies[]` and SPDX 2.3/3.0.1 relationships name only components present in the document, and no format has a field for a declared requirement that an environment excludes, so C349 is a `waybill:` key (KEEP-NO-NATIVE, as C115).
- **FR-007**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe row matches its "Truth" column (`measurements/after.md`); `control-deb` is unchanged.
- **SC-002**: The four `*-missing` rows are `partial`; no other probe row is.
- **SC-003**: Every committed document, corpus golden and quality target changes only as predicted, each ecosystem's prediction stated separately.
- **SC-004**: Each requirement's behaviour fails a test when removed (mutations).

## Assumptions

- The pex lock is the resolver's answer for the resolve's environment; a marker-gated name it omits was excluded by that environment. An installed environment's `.dist-info` set is the same answer for that interpreter.
- dpkg and opkg status databases list only installed packages (`install ok installed`), so a provider in them is present.

## Out of scope

- Evaluating PEP 508 markers.
- C115 in other ecosystems; other pypi readers whose locks are universal (uv, poetry), whose marker-gated names are in the lock and resolve.
- Version checks on `Depends`/`Provides`.

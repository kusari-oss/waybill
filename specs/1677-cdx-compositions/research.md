# Research: CycloneDX compositions cover every ecosystem and agree with graph completeness

Spec: [spec.md](spec.md). This file records the design decisions and the code they rest on. Counts belong to the US1 record (`measurements/`), not here.

## R1 — How compositions are decided today

**Covered ecosystems.** `scan_fs/mod.rs:770-877` builds `complete_ecosystems` from `db_entries`, using one rule per ecosystem:

| Ecosystem | Marked when any entry is… |
|---|---|
| deb | from `dpkg/status` |
| apk | from `apk/db/installed` |
| pypi, npm | `deployed` or `source` tier |
| golang | `analyzed` (binary BuildInfo) or `source` tier |
| cargo, gem, maven | `source` tier |
| rpm | any rpm entry |

No other ecosystem is ever covered. That includes hackage (#1765), composer, dart, cocoapods, hex, nuget, swift, conan, generic and nix.

A first-party main module is a source-tier entry, so it alone marks its ecosystem. A `pyproject.toml` whose two dependencies are design-tier `@unresolved` gets pypi marked complete through its own main module. That is #1766.

**`assemblies`.** `generate/cyclonedx/compositions.rs:249-323`: for each covered ecosystem, one `{aggregate: complete, assemblies: <every component of the ecosystem>}` record. No other signal is read.

**`dependencies`.** `dependency_claims` (`compositions.rs:86`, milestone 866/1069). For each covered ecosystem it is all-or-nothing: `complete` when every component was reached and `degraded_ecosystems` does not name the ecosystem; otherwise the refs go to one trailing `{aggregate: unknown, dependencies}` record. SPDX 3 dependency-claims read the same call (`spdx/v3_document.rs:699`).

**`degraded_ecosystems`** (`compositions.rs:137`) collects the ecosystems named by these reason codes:
- `TransitiveEdgesUnresolvable`;
- `GoTransitiveCoverageDegraded` (golang);
- `ManifestUnread`;
- `ProjectDiscoveryScope`;
- `BootLibraryEdgesIncomplete` (hackage).

**The SPDX carrier of compositions** (catalog row E1, `spdx/annotations.rs:1258`, `spdx/v3_annotations.rs:1206`). A document-level `compositions` annotation `{complete_ecosystems, target_aggregate}`, emitted exactly when CycloneDX emits an `aggregate: complete` record (`has_complete_record`, #1001). The E1 parity extractor is presence-only (`parity/extractors/cdx.rs:1262`).

**Graph completeness.** `generate/graph_completeness/mod.rs:670`, `classify_transitive_edges_unresolvable`, names an ecosystem when one of its components is `design` **or** `analyzed` tier and has no same-package `source`/`deployed`/`build` counterpart.

### Where they can disagree (to be counted by US1)

- **D1**: `assemblies: complete` for an ecosystem that `TransitiveEdgesUnresolvable` names through a design-tier component. This is #1766.
- **D2**: `assemblies: complete` for an ecosystem that `ManifestUnread` or `ProjectDiscoveryScope` names.
- **D3**: components of an ecosystem outside the nine, which are in no composition at all. This is #1765.
- **D4**: the SPDX 2.3 and SPDX 3 E1 annotation lists the same `complete_ecosystems`, so D1 and D2 appear there identically.
- **D5**: `TransitiveEdgesUnresolvable` names golang through an analyzed-tier BuildInfo component, while golang is `assemblies: complete` by the per-ecosystem rule. This is **not** a defect: BuildInfo enumerates every linked module. It shows that the reason code mixes an inventory cause (design tier) with an edges-only cause (analyzed tier); see R3.

`dependencies` cannot disagree with the reason codes for a covered ecosystem; milestone 866 removed that. For an uncovered ecosystem it makes no claim at all, which is D3.

## R2 — Coverage: every ecosystem, file-tier apart

**Decision**: every PURL ecosystem with at least one non-root component is covered. File-tier components (`waybill:component-tier: file`, milestone 133; `pkg:generic/file-tier?...`) are covered as their own group, with `assemblies` and `dependencies` both `unknown`. They are unattributed file inventory, and the graph-completeness classifier already excludes them (`graph_completeness/mod.rs:225`).

**Rationale**: FR-003. A covered list written down ecosystem by ecosystem falls out of date (#892, and #1765 itself), so coverage is computed from the components present.

**Alternative**: add hackage to the nine. Rejected, because composer, dart and the others would stay silent, and the list would fall out of date again with the next reader.

## R3 — The `assemblies` rule

**Decision**: for each covered ecosystem `E`, with the root and first-party main modules (`waybill:component-role: main-module`) set aside as **project** components:

1. If no reason code names `E` as **inventory-degraded**, and either `E` has no components besides project components or `E` has **inventory evidence**, then `complete`.
2. Otherwise, `incomplete` if any non-project component of `E` is **resolved** (tier `source`, `deployed`, `build` or `analyzed`).
3. Otherwise, `unknown`.

**Inventory evidence** keeps today's per-ecosystem rules for the nine, which encode real knowledge: BuildInfo is whole for golang, a JAR scan is not whole for maven, a database is whole for deb, apk and rpm. It gains a default for every other ecosystem: a non-project component of tier `source`, `deployed` or `build`. One change applies to every ecosystem: **a main-module entry is never evidence.** That is #1766's cause, removed at its source.

**Inventory-degraded** reads the reason codes; it does not recompute them (FR-005):
- `TransitiveEdgesUnresolvable`, for the ecosystems it names **through a design-tier component**. The classifier already decides this per component. It will return the design-tier subset alongside the full list, and the wire string is unchanged.
- `ManifestUnread`: an unread manifest is undeclared inventory.
- `ProjectDiscoveryScope`: dropped projects are missing inventory.
- `ClosureDeclarationsUnconsulted` and `ClosureContentsUnread` (decided at the T006 checkpoint): **every** ecosystem in the document. These codes name no ecosystem. An unconsulted declaration or an unread member may hide a package of any ecosystem, so none can be called whole. This is milestone 1278's reasoning for the root claim, applied to `assemblies`. The record measured that without it, the five closure documents would gain 14 `complete` claims.

**Edges only** (these affect `dependencies` through `degraded_ecosystems`, as today, and never `assemblies`):
- `TransitiveEdgesUnresolvable`'s analyzed-tier cause (R1 D5);
- `GoTransitiveCoverageDegraded`;
- `BootLibraryEdgesIncomplete`;
- `EdgeResolutionDegraded`;
- `OrphanedComponentsDetected`;
- the root-selection and workspace codes;

The classification is a `match` with no `_` arm, so adding a reason code fails to compile until it is classified (#892).

**Rationale**: spec FR-004 and FR-005, and the user's "one rule, shared with the signal". `design` is the tier that means "declared, not resolved" (m177, m236). `analyzed` means "found in an artifact" and is whole or not depending on the artifact; the evidence rules already know which.

**Alternatives**:
- *Every ecosystem `TransitiveEdgesUnresolvable` names is not `complete`.* Rejected: it withdraws golang's correct BuildInfo claim (D5), and the probe would show churn with no defect behind it.
- *A tier-only rule with no per-ecosystem evidence.* Rejected: a maven JAR-only scan would become `complete`.

## R4 — `dependencies` over the wider coverage (FR-006, FR-010)

**Decision**: `dependency_claims` iterates every covered ecosystem (R2) instead of `complete_ecosystems`. Its rule: all reached, not in `degraded_ecosystems`, and (decided at the T006 checkpoint) no closure read-gap code in the document. Milestone 1278 kept those codes on the root claim only, because naming one ecosystem for an unread member would be invention. Withholding every ecosystem's claim names none, and it is what the same reasoning gives for `assemblies` (R3). Without it, the record measured 8 new `dependencies: complete` groups in the five closure documents. SPDX 3 reads the same call (clarification Q1, option A).

A covered ecosystem can now have `dependencies: complete` while `assemblies` is not `complete`. For example, a maven JAR scan with every component reached has no inventory evidence but nothing degraded. CycloneDX carries one `aggregate` per record, so the two halves go in separate records (data-model.md).

The root claim (`root_claim_complete`) and the trailing target record are unchanged.

## R5 — The SPDX E1 annotation follows

**Decision**: the E1 `compositions` annotation in SPDX 2.3 and SPDX 3 keeps its payload shape `{complete_ecosystems, target_aggregate}`. `complete_ecosystems` becomes the list of ecosystems whose `assemblies` is `complete` (R3). `has_complete_record` is derived from the same decision object CycloneDX emits from, so E1's presence-only parity holds by construction.

**Rationale**: E1 is the SPDX carrier of compositions. Leaving it on today's list would keep, in SPDX, the claim #1766 removes from CycloneDX, and the two formats would disagree about one scan: the disagreement milestone 1069 and clarification Q1 rule out.

**Scope note**: the description asked that SPDX stay unchanged unless the same disagreement were found there, and in that case be filed separately. R1 D4 is that disagreement, found by reading the code. Fixing CycloneDX without E1 would create a new cross-format disagreement, so a separate issue cannot leave E1 as it is. The spec's FR-008 and SC-004 are amended to name E1 (see the spec). If the user prefers it split out, the alternative is to ship E1 unchanged and file D4. That makes the parity row's presence check the only thing tying them, and it would fail whenever a document's only `complete` record disappears.

## R5b — Where the decision lives

**Decision**: one function in `generate/cyclonedx/compositions.rs`, `ecosystem_coverage(components, inventory_evidence, &GraphCompletenessResult, reachable_set, integrity, closure_read_partial) -> Coverage`. It returns, per covered ecosystem, its `assemblies` aggregate, its `dependencies` claim and its refs, plus the root claim. It is consumed by:
- the CycloneDX builder (`build_compositions`);
- the SPDX 2.3 and SPDX 3 E1 annotations (`has_complete_record` and the list);
- SPDX 3 dependency-claims (today's `dependency_claims` becomes a projection of `Coverage`).

`scan_fs` keeps computing the per-ecosystem **evidence** (it needs `source_path` for deb and apk), excluding main modules. The field is renamed from `complete_ecosystems` to `inventory_evidence`, so its meaning is not misread. The E1 payload key stays `complete_ecosystems`, because that is the wire name.

## R6 — The probe and the invariant

**Probe** (`measurements/compositions.py`, standard library only, `python3 -I -B`). Over every committed corpus golden (`waybill-cli/tests/fixtures/public_corpus/*/cdx.json`, labelled waybill output), per document and per ecosystem, it reports:
- components, `assemblies` aggregate(s) and covered count, `dependencies` aggregate(s) and covered count;
- the ecosystems the graph-completeness reason names, under which code;
- for `TransitiveEdgesUnresolvable`, whether a design-tier component is behind the naming (read from the components' `sbom-tier`);
- the counts for D1 to D3 and D5, and non-root components in no composition.

It also states its prediction for each golden under R3/R4: which records change and how. SC-004 is checked against that prediction. Goldens filtered by #1677 (hpack, `pkg:hackage/*` only) are labelled as such.

**Invariant I15**, `compositions-honesty`, in `tests/corpus_harness_195/invariants/checks/compositions_honesty.rs`, with a catalog row in `docs/reference/sbom-invariants.md`. Two kinds:
- `component-in-no-composition`: a non-root component in no composition's `assemblies`.
- `assemblies-complete-over-unresolved`: an ecosystem `assemblies: complete` while the document's reason names it under `transitive-edges-unresolvable` and a design-tier component of it has no same-package `source`/`deployed`/`build` counterpart, or under `manifest-unread` or `project-discovery-scope`.

It is identified from the document alone (tiers, reason string, roles), never by calling the producer, as I14 is.

## R7 — Fixtures

- **hpack-only**: a `package.yaml` declaring two `waybill-fixture-*` libraries, `--offline`. Its dependencies are design-tier, so hackage is `unknown`, or `incomplete` if any is resolved. Today it is uncovered.
- **hpack plus resolved closure**: the same project with the nix stub (`tests/common/nix_stub.rs`), as the closure tests use it. Hackage is covered, with `complete` or `incomplete` as the fixture's tiers decide; the test states which, and why.
- **pyproject, no lockfile**: two declared dependencies. pypi `assemblies` is `unknown` (nothing resolved besides the main module). Today it is `complete`.
- **Controls**: a `Cargo.lock` project (byte-identical compositions) and a pyproject with no dependencies (pypi `complete`; edge case 1).

Each runs in three formats with `common::parity::assert_parity`, and the CycloneDX output is validated with `common::cdx_schema`.

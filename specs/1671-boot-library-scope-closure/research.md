# Research: scope for GHC boot libraries in closure documents (spec 1671)

Measurement: `measurements/boot-scope.jq` (reads emitted CycloneDX only),
output `measurements/boot-scope-2026-11-29.txt`, on main `4db437cc`.

## R1. Boot libraries on current main (FR-001) — measured

| target | project compiler | bootstrap compiler | with a scope | C203 |
|---|---|---|---|---|
| moat | 34 (ghc-9.10.3) | 13 (ghc-binary-9.8.4) | 0 | absent on all |
| openai | 31 (ghc-9.6.6) | 17 (ghc-binary-9.2.4) | 0 | absent on all |
| shellcheck | 35 (ghc-9.10.3) | 14 (ghc-binary-9.8.4) | 0 | absent on all |
| slack-web | 35 (ghc-9.10.3) | 17 (ghc-binary-9.8.4) | 0 | absent on all |
| slacklinker | 35 (ghc-9.10.3) | 13 (ghc-binary-9.8.4) | 0 | absent on all |

244 boot libraries, 74 of them the bootstrap compiler's, all
`waybill:sbom-tier=build`, none scoped. The counts are higher than #1708's
(76 on two targets at `a9a1393`) because spec 1655 added the boot libraries
present ones reach.

## R1b. SPDX typing and runtime-closure membership (FR-001, T001a) — measured

Scripts `measurements/boot-scope-spdx23.jq` and `boot-scope-spdx3.jq` (emitted
documents only), output `measurements/boot-scope-spdx-2026-11-29.txt`.

- **SPDX 2.3**: every bootstrap boot library on all five targets is mentioned
  only by `DEPENDS_ON` (as subject and object); none by a build relationship.
  Each target has one project boot library that is also the object of a
  `BUILD_DEPENDENCY_OF` (from a build-tooling member); all others are
  `DEPENDS_ON` only.
- **SPDX 3**: no boot library is the `to` of any `LifecycleScopedRelationship`;
  every one has a plain incoming `Relationship`. So all three formats agree
  today: unscoped, i.e. runtime.
- **Runtime closure (spec 1423)**: four targets ran the runtime-closure pass
  (C203 `runtime-closure` on 1,192–2,415 components; moat used
  `reachability-walk`). None of the 244 boot libraries carries any C203 value
  (R1), so none is recorded as a runtime-closure member: they live inside the
  compiler's store path, not as closure members.
- The synthetic fixture is measured with the same scripts once T005 builds it.

## R2. Why boot libraries carry no scope today (FR-002) — read from source

Milestones 1276 and 1277 (#1478) deliberately exempt a compiler-supplied boot
library from every non-runtime scope (`resolve/scope_propagation.rs`
`compiler_supplied`, `resolve/closure_role_scope.rs` FR-006). The recorded
reason: GHC links boot libraries into a static executable from its own store
path, which the executable does not reference, so the runtime closure cannot
see them, yet they are in the artifact. CycloneDX 1.6 defines `excluded` as
"not reachable within a call graph at runtime", which is false of them.
Corpus invariant I9 (`invariants/checks/compiler_supplied_scope.rs`) asserts
no C218 component carries a non-runtime marker.

That reasoning holds for the compiler that builds the project. It does not
hold for the bootstrap compiler: `ghc-binary-*` builds the project's GHC, and
its libraries are never linked into the project's output.

Other closure members are already scoped by the closure tier: on moat,
1,425 of 1,640 components are `excluded`, decided by C203 `reachability-walk`
(1,309 `build-tooling`). Boot libraries are not closure members (they live
inside the compiler's store path), so that pass never sees them.

## R3. Graph reachability of bootstrap libraries — measured

Walking from the document root through components that are not `excluded`:

| target | bootstrap libs reached | not reached |
|---|---|---|
| moat | 8 | 5 |
| openai | 0 | 17 |
| shellcheck | 12 | 2 |
| slack-web | 0 | 17 |
| slacklinker | 0 | 13 |

On moat the path is `pkg:hackage/utf8-string@1.0.2` (C182 `artifact-input`,
unscoped) → `base@4.19.2.0`, the bootstrap compiler's `base`; GHC 9.10.3
ships a different `base`. `utf8-string` is also a dependency of `shake`
(build tooling). **Inference, not verified:** two builds of `utf8-string`
(one with each compiler) share one purl, and the merged component carries the
bootstrap build's edges. If so the reachability is an edge defect, not
runtime presence. Filed as #1751; not fixed here.

**Decision (FR-005):** scope bootstrap boot libraries by compiler role, not by
reachability. Reachability would leave 20 bootstrap libraries `required` on
the strength of an edge R3 suspects is wrong, and would make the result move
when that edge is fixed.

## R4. Carrier (FR-004, FR-007, Principle V)

- **Native:** `ResolvedComponent.artifact_presence = NotInArtifact`, which the
  emitters already map to CycloneDX `scope: "excluded"`, SPDX 2.3
  `BUILD_TOOL_OF` from the member to each root (under the default
  `--spdx2-relationship-compat=full`) and SPDX 3 a `usesTool`
  `LifecycleScopedRelationship` from each root with `scope: build`; and
  `scan_fs::type_artifact_absent_edges` (spec 1654) retypes every incoming
  `DEPENDS_ON` to a build dependency, so SPDX 2.3 shows `BUILD_DEPENDENCY_OF`
  and SPDX 3 `scope: build` on those edges too (R6)
  (catalog B2). Parity of that mapping is already enforced.
- **Provenance:** C203 `waybill:scope-classification-source` gains the value
  `bootstrap-compiler` (new `ScopeEvidence::BootstrapCompiler`). Without it,
  invariant I10's `decided()` would read the member as role-decided, and a
  reader could not tell why a boot library is marked. No new catalog row.
- **Rejected:** `lifecycle_scope = Build` routes through the `--include-dev`
  gate and `--exclude-scope build` could delete the components (the reason
  milestone 1277's research R1 rejected it). `build_inclusion = NotNeeded`
  emits a SPDX annotation rather than native typing.

## R5. Invariants

- **I9** narrows its population to C218 components whose compiler is not a
  bootstrap release. The signal is the C218 label prefix `ghc-binary-`, the
  nixpkgs naming the closure tier's `ghc_name` parser reads; it is
  independent of the C203 value this feature writes, so the invariant and the
  producer do not read one source.
- **I10** maps `bootstrap-compiler` in `decided()` to a decided-not-in-artifact
  state that must carry the mark.
- A new check (or I9's complement) asserts every bootstrap boot library
  carries `excluded`, so SC-001 is enforced on every closure golden.

## R6. Emitter and parity paths (T003, T004) — read from source

- C203 is written by one function, `resolve/closure_role_scope.rs::classification_source`,
  called by all three emitters. It is not gated on C182: it reports
  `scope_evidence` whenever set. `BootstrapCompiler` is added to the arm that
  returns the evidence as itself.
- The native mark is `artifact_presence.is_absent_from_artifact()`, read by
  the CycloneDX builder (`scope: "excluded"`), SPDX 2.3
  `relationships.rs` (`BUILD_TOOL_OF` member → root, under
  `--spdx2-relationship-compat=full`) and SPDX 3 `v3_relationships.rs`
  (`usesTool`, `scope: build`, root → member). None reads the closure role, so
  a boot library with no C182 is carried the same way.
- `scan_fs::type_artifact_absent_edges` (spec 1654, `scan_cmd.rs` after
  `boot_library_edges::apply`) retypes every incoming `DependsOn` /
  `OptionalDependsOn` into a not-in-artifact member as `BuildDependsOn`. The
  new pass runs before it, so incoming edges to bootstrap boot libraries become
  build dependencies. FR-009 / SC-004 "edges do not change" is read as the edge
  set (endpoints): no edge is added or removed among components; types follow
  the scope, as for every other excluded member.
- C203's parity extractors (`parity/extractors/{cdx,spdx2,spdx3}.rs`) read the
  annotation value generically; no allowlist to extend.

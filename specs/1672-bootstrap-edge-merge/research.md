# Research: spec 1672 (#1751)

Measured 2026-11-29 on branch base `77028178`. The probes are in `measurements/`.

## R1 — The two-builds inference holds, but the merge is a union, not a pick

**Closure side.** The measurement used a local **aarch64-darwin** shellcheck closure
(`specs/1423-nix-runtime-scope/measurements/nix-behaviour/q6-out/shellcheck.drv-closure.json`,
1,736 derivations). It is not the corpus pin, which is Linux-only (see the moat note).
It holds `ghc-9.10.3` and `ghc-binary-9.8.4`. Thirteen Haskell `(name, version)`
pairs have one derivation per compiler:

- alex
- base16-bytestring
- clock
- extra
- happy
- happy-lib
- hashable
- hscolour (three derivations)
- primitive
- random
- splitmix
- unordered-containers
- utf8-string

The Linux corpus closures are not re-read here. FR-001 for them is still open (R4).

**waybill side.** Two places merge, and both union:

| Merge | Where | What it does |
|---|---|---|
| Closure graph | `nix/closure/graph.rs::relationships` | Joins every variant's `inputs.drvs` edges onto one purl, in a `BTreeSet` |
| Declared edges | `haskell_packages/closure_identity.rs::emit_declared_edges` | Gives a member built by more than one compiler an edge to **each** compiler's boot-library version. This is milestone 966, research R7, and it is deliberate: "links each one's copy" |

So `utf8-string@1.0.2` carries both `→ base@4.20.2.0` (ghc-9.10.3) and
`→ base@4.19.2.0` (ghc-binary-9.8.4). The issue read the second as the only one.

## R2 — Main already emits clarification Q1's answer

Spec 1671 runs `scan_fs::type_artifact_absent_edges` after
`bootstrap_boot_scope::apply`. That pass retypes every `DependsOn` into an
artifact-absent component as `BuildDependsOn`. Every edge into a bootstrap boot
library, across all five closure goldens (`measurements/spdx-edge-types.py`):

| target | SPDX 2.3 | SPDX 3 |
|---|---|---|
| moat | 72 `BUILD_DEPENDENCY_OF`, 0 `DEPENDS_ON` | 72 `dependsOn`/`build`, 0 unscoped |
| openai | 76 / 0 | 76 / 0 |
| shellcheck | 96 / 0 | 96 / 0 |
| slack-web | 96 / 0 | 96 / 0 |
| slacklinker | 63 / 0 | 63 / 0 |

The same holds for `utf8-string` on moat: `→ base@4.19.2.0` is build-typed and
`→ base@4.20.2.0` is runtime. I12 already rejects any `DEPENDS_ON` or unscoped
`dependsOn` into these libraries, and it passes. **SC-001 is met in both SPDX
formats today.**

CycloneDX 1.6 `dependencies` carry no edge type. There, the only signal is the
target's `scope: excluded`, which 1671 set. #1751's "8 reachable on moat, 12 on
shellcheck" is a CycloneDX path count through non-excluded components, and that
format cannot express it any other way. To make the count 0, the edge would have
to be dropped in CycloneDX only, which breaks three-format parity (SC-002), or
dropped in all three, which is clarification option A, already rejected.

## R3 — Edges into bootstrap libraries, by source (`measurements/bootstrap-edges.py`, CycloneDX goldens)

| target | edges | sources | without a project-compiler twin edge |
|---|---|---|---|
| moat | 39 | 16 | 33 |
| openai | 37 | 12 | 24 |
| shellcheck | 57 | 21 | 21 |
| slack-web | 33 | 13 | 23 |
| slacklinker | 30 | 12 | 23 |

- **Twin edges:** the member was built by both compilers. Every one of these
  sources also has an edge to the project compiler's copy of the same library.
  This is R1's union, and R2 types it correctly in SPDX.
- **No twin:** the member was built by the bootstrap compiler only (shake,
  alex, filepattern, js-*, heaps, cryptohash-sha256, os-string). These edges are
  correct: the bootstrap compiler did build that member. Almost all such sources
  are themselves `excluded`.

## R4 — The one unexplained case: `os-string`

`os-string@2.0.10` is **unscoped** on moat and shellcheck. Its edges go only into
bootstrap libraries: `base`, `bytestring`, `deepseq`, `exceptions` and
`template-haskell` (ghc-binary-9.8.4). So the closure attributes it to the
bootstrap compiler alone, yet something runtime reaches it. Under ghc-9.10.3,
`filepath@1.5.4.0` depends on `os-string`. Inference, not verified:

- (a) `ClosureCompilers.by_member` misattributes the project build's compiler; or
- (b) the project build of `os-string` lives elsewhere (inside GHC, or at another
  version), and the runtime edge into `os-string@2.0.10` is the wrong join.

**Measured 2026-11-29** (`measurements/os-string-builds.md`, Linux captures):
neither hypothesis holds. The only build of `os-string-2.0.10` is the bootstrap
compiler's, and its only consumer is the bootstrap build of `hashable-1.5.1.0`.
GHC 9.10.3 ships its own `os-string` 2.0.7, which is what the project build
uses. The `filepath` edge above was misread: it goes to 2.0.7. The component
reads as runtime because the bootstrap half of the `hashable` twin reaches it,
and it is not a boot library, so spec 1671 does not mark it. Runtime-closure
membership was not measured.

## R5 — How the Linux closures are captured (plan decision)

- **Decision:** a branch-only step in `public-corpus.yml` captures moat,
  shellcheck and openai with the reader's own argv (stub-nix recipe, step 1), plus
  `nix path-info -r --json` over the selected outputs where the store answers it.
  The step is removed before merge.
- **Rationale:** the corpus pins are Linux-only, and their flakes are not evaluated
  locally. The moat capture's sha256 is checked against the recorded control
  `898fcdd3…44ab`, so a drifted capture is caught.
- **Alternatives:** the darwin stand-in from R1 was rejected because it is a
  different closure (1,275 against 1,749 derivations on moat). Reading waybill's
  goldens was rejected by FR-001.
- **Open risk:** path-info may be unable to answer for unbuilt outputs. Runtime
  membership is then recorded as *not measured*. (a) and (b) do not depend on it.

## R6 — What changes, for each hypothesis (plan decision)

| Record shows | Change | Mutation |
|---|---|---|
| (a) `os-string` has a derivation built by ghc-9.10.3, but `by_member` holds only ghc-binary | `ClosureCompilers` reads that derivation's compiler | drop the corrected lookup |
| (b) the project compiler's `os-string` is a boot library of GHC 9.10.3, or another version | the consumer's edge joins the `os-string` built or shipped by **its own** compiler (`graph.rs` or `emit_declared_edges`, whichever FR-002 names) | restore the compiler-blind join |
| (c) only the bootstrap compiler builds `os-string`, and a runtime package uses it | no code change; the finding goes in the record, and I13 declares the cell | n/a; the fixture pins the behaviour |

In every row the decision reads a derivation's compiler, never a name (FR-003).

## R7 — Where the invariant lives (plan decision)

- **Decision:** add a new I13 rather than extending I12.
- **Rationale:** I12's subject is a bootstrap boot library; I13's is a component
  that is not one. One cell carries one pinned kind, so merging them would hide
  which one failed.
- **Alternatives:** extending I12 with a second kind was rejected because I12's
  `KINDS` is single by design (the comment at `bootstrap_boot_scope.rs:26`).

## R8 — The cause, traced (2026-11-30)

The cause is static linking's lift of declared relations. Each relation landed
on every build of the target package, so a project build linked a bootstrap
build of `hashable`, and through it `os-string-2.0.10`. The fix makes each
relation land only on its own compiler's build. See
`measurements/os-string-builds.md`, "Why it read as runtime".

This supersedes R6. R7 holds; I13's shape is "depends on a bootstrap boot
library and on no project-compiler one", not the contract's first draft.

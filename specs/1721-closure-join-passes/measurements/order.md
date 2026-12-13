# Order (FR-008), T012

The admitted order equals the list: `s1720_the_list_is_admitted_in_its_order` pins all 32 passes and the point.

## What admission does with a join pass listed early

`admit` adds an edge only from an **earlier-listed** writer to a later reader. A pass listed before its data predecessor is therefore refused in only two cases:
- the predecessor is the sole writer of something the pass reads (`Unprovided`);
- an anchor contradicts the order (`Cycle`).

Otherwise the earlier pass reads an even earlier writer's value, and the list is admitted as given. There, the list is the data flow, as spec 1704 found. `s1721_a_join_pass_listed_before_its_predecessor` pins each of R6's constraints:

| Pass, listed just before | Outcome | Why |
|---|---|---|
| `closure-identity` before `closure-compilers` | refused: `Unprovided(ClosureCompilers)` | sole writer |
| `closure-identity` before `nixpkgs-haskell` | refused: `Unprovided(NixpkgsHaskellSummary)` | sole writer before the join |
| `closure-merge` before `nixpkgs-haskell-edges` | refused: `Cycle` | the anchor, below |
| `closure-ecosystem-identity` before `closure-merge` | refused: `Unprovided(AppendedIdentities)` | sole writer |
| `closure-identity` before `closure-merge` | admitted as listed | Components and Relationships have earlier writers |
| `closure-twin-merge` before `closure-identity` | admitted as listed | as above |
| `closure-ecosystem-identity` before `closure-twin-merge` | admitted as listed | as above |
| `closure-contents` before `closure-ecosystem-identity` | admitted as listed | as above |
| `closure-backport-identities` before `closure-contents` | admitted as listed | as above |
| `closure-graph-edges` before `closure-backport-identities` | admitted as listed | as above |
| `closure-root-heuristic-warning` before `closure-merge` | admitted as listed | ScanTarget is a starting resource |

**For the seven admitted rows, the list order is the guard,** held by the order test. The measured reasons for that order stay on each pass, moved verbatim from the base:
- the identity pass rewrites 104 of 381 PURLs before the edges are built (milestone 1280);
- the twin merge runs after the identity is final and before the edges (#1046);
- the ecosystem identity and contents passes run before the edges, because edges key on PURL strings (milestones 1366, 1378).

The deferred root warning reads the scan-target kind, which `closure-merge` sets. Listed earlier, it reads the starting kind instead, and the order test catches the change.

## The removed anchors

Spec 1720's four `before: [ClosureJoin]` anchors on `closure-compilers`, `stack-compiler`, `nixpkgs-haskell` and `nixpkgs-haskell-edges` are gone. With the point at the end of the list, after the join's passes, they ordered nothing, so research R3 removed them.

**Correction to R3 and R6 (measured at T007).** Both said data flow replaces these anchors and that no anchor is needed in the join. The table above shows otherwise. Without an anchor, `closure-merge` listed before the Haskell passes is admitted there. That is milestone 1035's measured hazard: 41 `pkg:hackage` PURLs downgraded to `pkg:generic`. So one anchor replaces the four: `closure-merge` has `after: [pass:nixpkgs-haskell-edges]`.
- **With it,** `closure-merge` listed before the Haskell passes is refused (`Cycle`). It is listed first and writes Components, which they read; the anchor says the opposite.
- **The test's control:** the same list with the anchor removed is admitted as listed.

What each removed anchor stood for:

| Pass | Its `before: [ClosureJoin]` stood for | Now |
|---|---|---|
| `closure-compilers` | the join's identity pass reads ClosureCompilers | data: sole writer, `Unprovided` if reordered (row 1) |
| `stack-compiler` | the join reads the components and edges it writes | nothing: the two never both act in one scan (the join acts only on a resolved closure, this pass only without one) |
| `nixpkgs-haskell` | the join edits the components it versions (m1035) | the anchor on `closure-merge` (row 3), through the data flow from `nixpkgs-haskell` to `-edges` |
| `nixpkgs-haskell-edges` | the join reads the edges it writes | the anchor on `closure-merge` (row 3) |

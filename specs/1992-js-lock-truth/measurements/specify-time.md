# Specify time (2026-12-22, main `a24256a45`, macOS arm64)

`js-probe.sh <waybill-main> measurements/trees <out>`, every tree scanned `--offline` with a fresh `HOME`. One row per tree: C104, the components' package URLs, and every non-empty edge list (package URL type prefixes dropped).

```text
exact	C104=partial	components: pkg:npm/waybill-fixture-eq pkg:npm/waybill-fixture-exact pkg:npm/waybill-fixture-range pkg:npm/waybill-fixture-tag pkg:npm/waybill-fixture-x	edges: waybill-fixture-app@1.0.0 -> waybill-fixture-eq,waybill-fixture-exact,waybill-fixture-range,waybill-fixture-tag,waybill-fixture-x
exact-pip	C104=partial	components: pkg:pypi/waybill-fixture-exact@1.4.0 pkg:pypi/waybill-fixture-range	edges: exact-pip@0.0.0 -> waybill-fixture-exact@1.4.0,waybill-fixture-range
order-a	C104=partial	components: pkg:npm/waybill-fixture-dep@2.1.0 pkg:npm/waybill-fixture-legacy@0.1.0 pkg:npm/waybill-fixture-old pkg:npm/waybill-fixture-web@1.0.0	edges: order-a@0.0.0 -> waybill-fixture-legacy@0.1.0,waybill-fixture-web@1.0.0; waybill-fixture-legacy@0.1.0 -> waybill-fixture-old; waybill-fixture-web@1.0.0 -> waybill-fixture-dep@2.1.0
order-b	C104=complete	components:  pkg:npm/waybill-fixture-dep@2.1.0 pkg:npm/waybill-fixture-legacy@0.1.0 pkg:npm/waybill-fixture-web@1.0.0	edges: order-b@0.0.0 -> waybill-fixture-legacy@0.1.0,waybill-fixture-web@1.0.0; waybill-fixture-web@1.0.0 -> waybill-fixture-dep@2.1.0
two-berry	C104=partial	components: pkg:npm/waybill-fixture-a@1.0.0 pkg:npm/waybill-fixture-shared@1.0.0 pkg:npm/waybill-fixture-shared@2.0.0	edges: waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0; waybill-fixture-app@1.0.0 -> waybill-fixture-a@1.0.0,waybill-fixture-shared@2.0.0
two-npm	C104=complete	components: pkg:npm/waybill-fixture-a@1.0.0 pkg:npm/waybill-fixture-shared@1.0.0 pkg:npm/waybill-fixture-shared@2.0.0	edges: waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0; waybill-fixture-app@1.0.0 -> waybill-fixture-a@1.0.0,waybill-fixture-shared@2.0.0
two-pnpm	C104=partial	components: pkg:npm/waybill-fixture-a@1.0.0 pkg:npm/waybill-fixture-shared@1.0.0 pkg:npm/waybill-fixture-shared@2.0.0	edges: waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0; waybill-fixture-app@1.0.0 -> waybill-fixture-a@1.0.0,waybill-fixture-shared@2.0.0
two-pnpm-swap	C104=complete	components: pkg:npm/waybill-fixture-a@1.0.0 pkg:npm/waybill-fixture-shared@1.0.0 pkg:npm/waybill-fixture-shared@2.0.0	edges: waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0; waybill-fixture-app@1.0.0 -> waybill-fixture-a@1.0.0,waybill-fixture-shared@2.0.0
two-yarn1	C104=partial	components: pkg:npm/waybill-fixture-a@1.0.0 pkg:npm/waybill-fixture-shared@1.0.0 pkg:npm/waybill-fixture-shared@2.0.0	edges: waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0; waybill-fixture-app@1.0.0 -> waybill-fixture-a@1.0.0,waybill-fixture-shared@2.0.0
workspace	C104=complete	components:  pkg:npm/waybill-fixture-dep@2.1.0 pkg:npm/waybill-fixture-root@1.0.0	edges: waybill-fixture-member@0.2.0 -> waybill-fixture-dep@2.1.0,waybill-fixture-root@1.0.0; waybill-fixture-root@1.0.0 -> waybill-fixture-dep@2.1.0
```

## The two oddities, explained

- **`workspace`'s member `-> waybill-fixture-root@1.0.0` edge:** the member is promoted to the document's subject, and as the root it reaches the scan's other main module, per spec 1972 FR-008 (#1782, closed as by design).
- **The component with no package URL in `order-b` and `workspace`:** a file-tier component `package.json` (`pkg:generic/file-tier?content-sha256=…`) for a `package.json` with no lockfile beside it: #1875.

## The agents' re-verification (2026-12-22)

Four agents re-checked Batch 2 on `a24256a45`, and their outputs were spot-checked. Their reproductions under `<scratch>/m1992/{2111,1874,1773}` are the source of `trees/`. Code locations they read, to confirm at plan time:

- **#2111:** `npm/walk.rs` about 420, 449; `version_requirement.rs` `exact()` has no npm grammar.
- **#1874:** `npm/mod.rs` about 347, 421, 426; `npm/walk.rs` about 386–398.
- **#1773:** `npm/yarn_lock.rs` about 731 (v1) and 259–267 (Berry); `npm/walk.rs` about 640–667 (root dependencies versioned only from `package-lock.json`); `scan_fs/mod.rs` about 772–830 (`name_to_purl`); `npm/pnpm_lock.rs` about 36–50.

## Added at analyze (2026-12-22)

Two trees for FR-010, scanned with the same base binary (`a24256a45`), CycloneDX:

```text
member-pnpm  C104=partial
  waybill-fixture-member@0.2.0 -> waybill-fixture-shared@2.0.0          (its importer says 1.0.0)
  waybill-fixture-root@1.0.0   -> waybill-fixture-member@0.2.0, waybill-fixture-shared@2.0.0
member-npm   C104=complete
  waybill-fixture-member@0.2.0 -> waybill-fixture-root@1.0.0, waybill-fixture-shared@1.0.0
  waybill-fixture-root@1.0.0   -> waybill-fixture-shared@1.0.0, waybill-fixture-shared@2.0.0   (declares only 2.0.0)
```

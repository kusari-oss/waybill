# After (T026): the probe, base against head, 2026-12-22, macOS arm64

Base: `waybill-base`, main `a24256a45`. Head: the branch's working tree after US1–US3. `js-probe.sh` over `trees/`, all three formats. Raw rows are in `probe-base.tsv` and `probe-head.tsv`.

## Masked whole-document differences

Masking covered serial numbers, document namespaces, SPDX element IDs and the fixed timestamp. The counts are changed lines of the sorted, `jq -S` documents.

| Tree | CycloneDX | SPDX 2.3 | SPDX 3 | C104 base → head | Why |
|---|---|---|---|---|---|
| `exact-pip` (control) | 0 | 0 | 0 | partial → partial | SC-004 |
| `two-npm` (control) | 0 | 0 | 0 | complete → complete | SC-004 |
| `two-pnpm-swap` (control) | 0 | 0 | 0 | complete → complete | SC-004 |
| `order-a` | 0 | 0 | 0 | partial → partial | already the order-independent document |
| `order-b` | 119 | 93 | 204 | **complete → partial** | W2, W4: now `order-a`'s document (test `s1992_us2_read_order_does_not_change_the_document`, all formats) |
| `exact` | 46 | 30 | 256 | partial → partial | W1: `waybill-fixture-exact@1.4.0`, `waybill-fixture-eq@2.0.1`; the other three stay versionless |
| `workspace` | 70 | 58 | 158 | complete → complete | W4: the member's `package.json` file component goes; and the root's `-> dep@2.1.0` edge goes. The root declares nothing; on main the member's declarations were merged into the root (research R6) |
| `two-yarn1`, `two-berry` | 17 | 14 | 46 | **partial → complete** | W5: `a -> shared@1.0.0`; `shared@1.0.0` is reached, so no orphan and no `dead-lockfile-entry` |
| `two-pnpm` | 17 | 14 | 48 | **partial → complete** | W5: the root `-> shared@1.0.0` |
| `member-pnpm` | 74 | 61 | 195 | **partial → complete** | W5: the member `-> shared@1.0.0`; W4 |
| `member-npm` | 71 | 64 | 174 | complete → complete | W5: the root `-> shared@2.0.0` only; W4 |

Every change was checked by hand against W1–W5: the components, the edges and the C104/C105 properties of each document.

## Edges (CycloneDX, head)

```text
two-yarn1    a@1.0.0 -> shared@1.0.0; app@1.0.0 -> a@1.0.0, shared@2.0.0
two-berry    a@1.0.0 -> shared@1.0.0; app@1.0.0 -> a@1.0.0, shared@2.0.0
two-pnpm     a@1.0.0 -> shared@2.0.0; app@1.0.0 -> a@1.0.0, shared@1.0.0
member-pnpm  member@0.2.0 -> shared@1.0.0; root@1.0.0 -> member@0.2.0, shared@2.0.0
member-npm   member@0.2.0 -> root@1.0.0, shared@1.0.0; root@1.0.0 -> shared@2.0.0
```

## Story runs (full suite, `--no-fail-fast`)

| After | Summary | Against the previous run |
|---|---|---|
| T001 (main) | 11947 run, 11947 passed, 63 skipped | — |
| US1 | 11952 run, 11952 passed | exactly the 5 new tests |
| US2 | 11963 run, 11950 passed, **13 failed** | the 7 predicted, and 6 not predicted (`predictions.md`, "Misses") |
| US2 fixes + US3 | 11971 run, 11971 passed | the 13 pass; 8 new tests |

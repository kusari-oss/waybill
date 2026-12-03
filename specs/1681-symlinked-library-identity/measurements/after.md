# Spec 1681 T023: the ROCm SDK after the change

The SDK was measured only in CI.
- **Run:** `measure-full` run 47027100226, branch `cbfc0fd` against main `f7c7c35`, full extract.
- **Join:** `analyze.py` joins it with the census (`census-linkage` run 47019031051).
- **Inputs:** census `linkage.json` sha256 `a4fbda18…5ede2`.

## Success criteria

| Criterion | Main (`f7c7c35`) | Branch (`cbfc0fd`) | Status |
|---|---|---|---|
| SC-001: components existing only through a link to an in-root file | 265 | 0 | Met |
| SC-002: file hashes on more than one component, by cause | 302 extra components (265 through links, 37 same-bytes copies) | 37 (all same-bytes copies at two regular paths, out of scope) | Met |
| SC-003: soname components | 49 | 24, none of which resolves in the tree for any binary it still lists. The 25 fully resolvable ones are gone, and the 12 partial ones list only unresolved binaries. | Met |
| SC-003: binary → library edges between file components (CycloneDX) | 0 | 1,245 = 985 resolved through the standard dirs + 260 through `RUNPATH` (INFO line) | Met |
| SC-006: the three runs and the warm-up | n/a | identical (CycloneDX, without serial number and timestamp) | Met |

The INFO line `binary tier timing` reports `aliases_folded=274`, `sonames_resolved_standard=985`, `sonames_resolved_runpath=260` and `sonames_unresolved=5637`.

**Components:** 3,281 → 2,911. The 370 removed are:
- 265 link-only file components;
- 80 components nested under those, which were duplicate copies of identifications the target still carries;
- 25 fully resolved soname components.

There are no new components.

**Scan time:** median 26.7 s → 22.9 s (ratio 0.857). Links are no longer analysed separately.

## Nothing else lost

- Every versioned component's evidence on main is either still present, or was a link path whose target the component now lists: 0 exceptions.
- Spec 1645's ncurses merge holds: one `ncurses@6.6.20251230`, as on main.

### The first measurement found a regression

Run 47023512038 measured branch `abfca52`, before the `match_binaries` fix.
- **What broke:** 15 `rocm_sysdeps` pkg-config libraries lost their binary, and the ncurses merge came undone (`ncursesw@6.6.20251230` reappeared as a second component).
- **Cause:** spec 1531 matched these renamed libraries only through their development link's name. See `mutations.md`.
- **Fix:** link names are now tried too.
- **Result:** this run shows 0 exceptions.

## Document counts that changed

Each change is a count of binaries examined, which drops because links are no longer analysed separately.

| Property | Field | Main | Branch |
|---|---|---|---|
| `waybill:bundled-source-trees` | `binaries` | 547 | 491 |
| | `components` | 645 | 565 |
| | `excluded` | 29 | 15 |
| `waybill:installed-library-coverage` | `embedded-paths.read` | 1,736 | 1,536 |
| | `embedded-paths.attributed` | 616 | 605 |
| | `embedded-paths.with-paths` | 1,105 | 1,014 |
| | `embedded-paths.no-versioned-match` | 297 | 223 |
| | `embedded-paths.toolchain-only` | 120 | 116 |
| | `embedded-paths.header-only` | 71 | 69 |
| `waybill:cpe-coverage` | `unaddressable` | 3,129 | 2,759 |

One case was checked and is not a loss. `flang@23` loses its C227 entry: on main, the link `lib/llvm/bin/flang` was attributed a second time through embedded paths, beside the real `flang-23`. On the branch, `flang@23` still lists `flang-23` through its exported-target attribution.

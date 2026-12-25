# The probe on the head

`probe.py`, run on main's binary (`base.txt`) and on this branch's (`head.txt`), with git's dates pinned.

- **All 24 trees that lose something record it, under their own reader, and none is `complete`.** On the base none of them recorded anything.
- **The 3 C trees and the 4 controls are unchanged:** the same C104, coverage and component count, and no record.
- **The three silent yocto recipe-body sites are reached:** `yocto-body-bad`, `yocto-include-bad` and `yocto-include-depth` each record their file.
- **`gitsub-badpurl` goes from `complete` to `unknown`, not `partial`.** It has no component, and its record is a C341 item. The other trees with no component (`gitsub-unreadable`, `therock-bad`, `yocto-manifest-bad`) record C255 and say `partial`. Why a C341 item alone gives `unknown` was not traced.

| Tree | Kind | C104, base | C104, head | Head's record |
|---|---|---|---|---|
| `gitsub-nopath` | loss | complete | partial | C255 `git-submodule unreadable-entry .gitmodules` |
| `gitsub-unreadable` | loss | complete | partial | C255 `git-submodule unreadable-entry .gitmodules` |
| `gitsub-unsafe` | loss | complete | partial | C341 `form-not-read "submodule \"a\"" .gitmodules` |
| `gitsub-nogitlink` | C | complete | complete | — |
| `gitsub-norepo` | C | complete | complete | — |
| `gitsub-badpurl` | loss | complete | unknown | C341 `name-not-a-purl "waybill-fixture-a" .gitmodules` |
| `il-unresolved` | loss | complete | partial | C341 `form-not-read "waybill-fixture-a" lib/pkgconfig/waybill-fixture-a.pc` |
| `il-noversion` | loss | complete | partial | C341 `form-not-read "waybill-fixture-a" lib/pkgconfig/waybill-fixture-a.pc` |
| `il-computed` | loss | complete | partial | C341 `form-not-read "WaybillFixtureB" lib/cmake/WaybillFixtureB/WaybillFixtureBConfigVersion.cmake` |
| `il-malformed` | loss | complete | partial | C255 `installed-lib unreadable-entry lib/pkgconfig/waybill-fixture-a.pc` |
| `il-oversize` | loss | complete | partial | C255 `installed-lib limit-reached lib/pkgconfig/waybill-fixture-a.pc` |
| `il-owned-control` | control | complete | complete | — |
| `il-unrecognised` | C | complete | complete | — |
| `ipk-salvaged` | loss | partial | partial | C255 `ipk_file unreadable-entry pkgs/waybill-fixture-a_1.0.0_all.ipk` |
| `ipk-unsalvageable` | loss | partial | partial | C255 `ipk_file unreadable-entry pkgs/waybill-fixture-garbage.ipk` |
| `ipk-control` | control | partial | partial | — |
| `ipk-oversize` | loss | partial | partial | C255 `ipk_file limit-reached pkgs/waybill-fixture-big_1.0.0_all.ipk` |
| `therock-bad` | loss | complete | partial | C255 `therock unreadable-entry share/therock/therock_manifest.json` |
| `therock-pin` | loss | complete | partial | C341 `form-not-read "waybill-fixture-sub main" share/therock/therock_manifest.json` |
| `therock-commit` | loss | complete | partial | C341 `form-not-read "the_rock_commit main" share/therock/therock_manifest.json` |
| `therock-control` | control | complete | complete | — |
| `therock-badpurl` | loss | complete | partial | C341 `name-not-a-purl "waybill-fixture-sub" share/therock/therock_manifest.json` |
| `yocto-manifest-bad` | loss | complete | partial | C255 `yocto_manifest unreadable-entry build/tmp/deploy/images/qemux86-64/core-image-minimal.manifest` |
| `yocto-manifest-line` | loss | complete | partial | C255 `yocto_manifest unreadable-entry build/tmp/deploy/images/qemux86-64/core-image-minimal.manifest` |
| `yocto-recipe-var` | loss | partial | partial | C341 `form-not-read "waybill-fixture-${PN}_1.0.bb" meta-waybill/recipes-x/a/waybill-fixture-${PN}_1.0.bb` |
| `yocto-recipe-git` | loss | partial | partial | C341 `form-not-read "waybill-fixture-a_git.bb" meta-waybill/recipes-x/a/waybill-fixture-a_git.bb` |
| `yocto-layerconf-bad` | loss | partial | partial | C255 `yocto_layers unreadable-entry meta-waybill/conf/layer.conf` |
| `yocto-body-bad` | loss | partial | partial | C255 `yocto_layers unreadable-entry meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb` |
| `yocto-include-bad` | loss | partial | partial | C255 `yocto_layers unreadable-entry meta-waybill/recipes-x/a/waybill-fixture-a.inc` |
| `yocto-include-depth` | loss | partial | partial | C255 `yocto_layers limit-reached meta-waybill/recipes-x/a/waybill-fixture-8.inc` |
| `yocto-control` | control | partial | partial | — |

## Gate

`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` at `e7eb82a2f`:
- `Summary [ 268.386s] 11734 tests run: 11734 passed (1 slow), 63 skipped`;
- three doctest suites `ok`, none failed;
- `>>> all pre-PR checks passed.`, `GATE_EXIT=0`, `GATE_RESULT=pass`.

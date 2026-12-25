# The probe on the head

`probe.py`, run on main's binary (`base.txt`) and on this branch's (`head.txt`).

- **All 7 trees that lose something record it, under their own reader, and none is `complete`.** On the base none recorded anything.
- **The 4 controls are unchanged.**
- **`scala-lock-badpurl` no longer emits `pkg:maven/unknown/unknown@unknown`.** Its one component is the lock's other entry, `pkg:maven/org.waybill.fixture/waybill-fixture-ok_2.13@1.0.0`.

| Tree | Kind | C104, base | C104, head | Head's record |
|---|---|---|---|---|
| `scala-lock-badpurl` | loss | partial | partial | `C341 name-not-a-purl "org.waybill.fixture:waybill-fixture-lib_2.13:1.0.0%ff" build.sbt.lock` |
| `scala-lock-control` | control | partial | partial | — |
| `scala-depsscala-badpurl` | loss | partial | partial | `C341 name-not-a-purl "org.waybill%ff:waybill-fixture-a:1.0.0" project/Dependencies.scala` |
| `scala-buildsbt-badpurl` | loss | partial | partial | `C341 name-not-a-purl "org.waybill%ff:waybill-fixture-a:1.0.0" build.sbt` |
| `scala-design-control` | control | partial | partial | — |
| `cmake-unreadable` | loss | complete | partial | `C255 cmake unreadable-entry sub/CMakeLists.txt` |
| `cmake-unterminated` | loss | partial | partial | `C255 cmake unreadable-entry CMakeLists.txt` |
| `cmake-control` | control | partial | partial | — |
| `opkg-nopackage` | loss | complete | partial | `C255 opkg unreadable-entry var/lib/opkg/status` |
| `opkg-emptypackage` | loss | complete | partial | `C255 opkg unreadable-entry var/lib/opkg/status` |
| `opkg-control` | control | complete | complete | — |

## Gate

`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` at `7f8148519`:
- `Summary [ 315.311s] 11739 tests run: 11739 passed (1 slow), 63 skipped`;
- three doctest suites `ok`, none failed;
- `>>> all pre-PR checks passed.`, `GATE_EXIT=0`, `GATE_RESULT=pass`.

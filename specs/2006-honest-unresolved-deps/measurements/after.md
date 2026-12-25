# Spec 2006: the probe on the head

`probe.sh target/debug/waybill <dir>` on the branch before the suite; full output in `head.txt`, base in `base.txt`.

| Tree | C104 | C115 | C349 | Edges from the declaring package | Truth (spec) met |
|---|---|---|---|---|---|
| `pypi-lock-marker-absent` | complete | none | waybill-fixture-app: ["waybill-fixture-old; python_version < \"3.11\"","waybill-fixture-win; platform_system == \"Windows\""] | waybill-fixture-app -> waybill-fixture-leaf | yes |
| `pypi-lock-missing` | partial (declared-dependencies-unresolved: 1 pypi) | waybill-fixture-app: waybill-fixture-gone | none | waybill-fixture-app -> waybill-fixture-leaf | yes |
| `pypi-lock-marker-present` | complete | none | none | waybill-fixture-app -> waybill-fixture-leaf | yes |
| `pypi-distinfo-marker-absent` | complete | none | waybill-fixture-app: waybill-fixture-win; platform_system == "Windows" | waybill-fixture-app -> waybill-fixture-leaf | yes |
| `pypi-distinfo-missing` | partial (declared-dependencies-unresolved: 1 pypi) | waybill-fixture-app: waybill-fixture-gone | none | none | yes |
| `deb-provides` | complete | none | none | waybill-fixture-app2 -> waybill-fixture-vprov; waybill-fixture-app -> waybill-fixture-provider | yes |
| `deb-alternative` | complete | none | none | waybill-fixture-app -> waybill-fixture-cur | yes |
| `deb-missing` | partial (declared-dependencies-unresolved: 2 deb) | waybill-fixture-app: ["waybill-fixture-gone","waybill-fixture-gone2 \| waybill-fixture-gone3"] | none | none | yes |
| `opkg-provides` | complete | none | none | waybill-fixture-app -> waybill-fixture-provider | yes |
| `opkg-alternative` | complete | none | none | waybill-fixture-app -> waybill-fixture-cur | yes |
| `opkg-missing` | partial (declared-dependencies-unresolved: 1 opkg) | waybill-fixture-app: waybill-fixture-gone | none | none | yes |
| `deb-two-providers` | complete | none | none | waybill-fixture-app -> waybill-fixture-p1, waybill-fixture-p2 | yes |
| `deb-alt-provided` | complete | none | none | waybill-fixture-app -> waybill-fixture-cur | yes |
| `opkg-alt-provided` | complete | none | none | waybill-fixture-app -> waybill-fixture-provider | yes |
| `pypi-lock-extra-and-env` | complete | none | none | waybill-fixture-app -> waybill-fixture-leaf | yes |
| `control-deb` | complete | none | none | waybill-fixture-app -> waybill-fixture-leaf | yes |

## Gate

`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` on the tree of `7e0f2d192`:
- `Summary [ 210.333s] 11710 tests run: 11710 passed, 63 skipped`;
- three doctest suites `ok`, none failed;
- `>>> all pre-PR checks passed.`, `GATE_RESULT=pass`.

After the mutations removed the unobservable de-dup block and fixed the L2 test gap, the gate was run again on the tree committed next:
- `Summary [ 207.722s] 11710 tests run: 11710 passed, 63 skipped`;
- three doctest suites `ok`;
- `>>> all pre-PR checks passed.`, `GATE_RESULT=pass`.

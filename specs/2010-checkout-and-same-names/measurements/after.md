# The probe on the head

`probe.py` on main's binary (`base.txt`) and this branch's (`head.txt`). Commit hashes differ between the two runs only where a tree's own files do.

**#2073:**
- **`pkg-subject-clean`, `pkg-subject-dynamic`:** C339 `clean` with the commit. A `vcs` reference `git+https://github.com/waybill-fixture/waybill-fixture-app.git@<commit>` joins the `repo:` identifier's, and SPDX 2.3's root download location is the same string (FR-001, FR-002). The dynamic subject stays `0.0.0-unknown` (FR-005).
- **`pkg-subject-modified`:** C339 `modified`, `differences: {"modified": 1}`, and no native commit (FR-003).
- **`pkg-subject-not-a-checkout`, `repo-subject-clean`:** unchanged.

**#2150:**

| Tree | `source-files`, base → head | Dependencies, head |
|---|---|---|
| `same-name-npm` | `x/app` → `x/app`, `y/app` | both, as before |
| `same-name-gem` | `x/app` → `x/app`, `y/app` | none (no lock); both Gemfiles in C341, as before |
| `same-name-cargo` | `x/app` → `x/app`, `y/app` | none (no lock); both manifests in C341, `y`'s new |
| `same-name-go` | `x/app/go.mod` → both `go.mod` | `x`'s and `y`'s requirements; `y`'s new |
| `same-name-pip`, `same-name-maven` | both, unchanged | both, unchanged |

## Gate

`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`:
- `Summary [ 210.461s] 11751 tests run: 11751 passed, 63 skipped`;
- three doctest suites `ok`, none failed;
- `>>> all pre-PR checks passed.`, `GATE_EXIT=0`, `GATE_RESULT=pass`.

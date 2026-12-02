# Spec 1678 measurements

Base: `d1c1380e3fb671b9282c7a4aad620aacc3592de3` (main, 2026-12-01). The branch held
only spec documents when these were taken: `git diff d1c1380e HEAD -- waybill-cli` was empty.

Binary: `cargo build -p waybill` at that base, `target/debug/waybill`,
sha256 `2a8b27a7b61c3a1e63737944b2c312c62158aca33aa8af21f497937a2eddf567` (aarch64-darwin).

Every User Story 1 measurement runs against this base. None runs against this branch's later code.

| File | What |
|---|---|
| `consumers.md` | Every consumer of the project compiler, with file:line (T002) |
| `stack-rules.md` | Stack's compiler-selection rules, from its documentation (T003) |
| `probe.py` | Per-golden counts and predictions; `python3 -I -B` (T004) |
| `probe-before.md` | Its output (T005) |
| `eval-cost.md`, `eval_cost.py` | The cost of the evaluation, N ≥ 3, warm and cold (T006) |
| `consumers-raw.txt` | The complete grep output behind `consumers.md` |

# Phase 3a: waybill-javascript (2026-12-29)

`baseline.sh`, on the same 18-core Mac, three runs each, with the one-line edit on npm's walker: `WAYBILL_BASELINE_EDIT=waybill-javascript/src/npm/walk.rs` on the branch, and `waybill-cli/src/scan_fs/package_db/npm/walk.rs` on main (454acfc), measured in a worktree right after the branch. So both columns come from the same hour.

| | main (454acfc) | phase 3a |
|---|---|---|
| Clean build, 3 jobs | 77, 76, 77 s | 77, 77, 77 s |
| Clean build, all cores | 57, 57, 56 s | 54, 54, 54 s |
| Largest rustc, 3 jobs | 5.22, 5.02, 5.16 GB | 4.69, 4.36, 4.47 GB |
| Largest rustc, all cores | 5.53, 6.23, 6.11 GB | 5.43, 5.41, 5.36 GB |
| One-line npm edit | 18, 18, 18 s (recompiles `waybill`) | 22, 20, 20 s (recompiles `waybill-javascript`, then `waybill`) |

**Reading:**
- **The edit is still slower, by 2 to 4 s.** It is slower for the reason phase 2b gave: the binary depends on every reader crate and still holds most of the program.
- **Clean builds no longer lose time.** With 3 jobs they match main. With every core they are 2–3 s faster, as the family crates compile beside one another.
- **The largest compile is about 0.5 GB smaller** than main's with 3 jobs. It is still the binary's unit-test build.

Main measured 78–79 s and 58–61 s at 4ab99a5 earlier in the day (`baseline.md`). The 1–4 s between that and this column is how much a figure moves between hours on this machine. So only a same-hour comparison like this one separates the phases.

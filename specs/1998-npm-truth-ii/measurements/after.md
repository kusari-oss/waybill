# After (T011, T012)

Branch `1998-npm-truth-ii` work tree on main `a1e1f7d`, debug build, macOS arm64, 2026-12-23.

## Probe on the head (`probe.sh`), verbatim

```text
== alias
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-exact@1.4.0 reason=standalone project; no lockfile-resolved version files=["package.json"]
  pkg:npm/waybill-fixture-y@1.0.0 reason=standalone project; no lockfile-resolved version files=["package.json"]
  pkg:npm/waybill-fixture-z reason=standalone project; no lockfile-resolved version files=["package.json"]
  C104=partial  C255=-
== standalone
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-dep reason=standalone project; no lockfile-resolved version files=["package.json"]
  C104=partial  C255=-
== two-locks
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-pad@1.3.0 reason= files=["package-lock.json"]
  C104=partial  C255=[{"cataloger":"npm","file":"yarn.lock","reason":"lockfile-not-read"}]
== yarn-only
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-pad@1.2.0 reason= files=["yarn.lock"]
  C104=complete  C255=-
```

Against `specify-time.md`: `two-locks` gains the C255 entry and C104 `partial`; `standalone` and `alias` read `standalone project; …`; `pkg:npm/waybill-fixture-y@1.0.0`; `yarn-only` unchanged.

## Suite against the predictions (T005)

First full run: `12054 tests run: 12039 passed, 15 failed, 63 skipped`.

| Failed | Predicted? | Outcome |
|---|---|---|
| `cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims`, 10 `post_move_reader_fixes tree_npm_*` | yes | goldens regenerated (`WAYBILL_UPDATE_CATALOGER_ERRORS_BASELINE`, `WAYBILL_UPDATE_POST_MOVE_BASELINE`): 33 files, 45 lines each way, every one the reason string `workspace member` → `standalone project` |
| `cataloger_reachability every_failure_reason_is_in_the_catalog_row` | **no** (missed: the mapping doc's C255 row is gated) | `lockfile-not-read` added to the C255 row |
| `cataloger_errors malformed_cargo_and_npm_manifests_are_unchanged`, `file_owners baselines` (`two-projects-flake`), `root_when_reader_lost a_reproduction_control_with_every_lockfile_readable` | **no** | **a defect in the first implementation**, not a golden change: a `package-lock.json` that yields no entries (empty, or unparsable) left no lockfile "read", and the loop recorded the only lockfile present as passed over. Fixed: lockfiles are recorded only beside one that was read. All three pass unchanged |

Predicted to fail and did not: `unresolved_reason_universal.rs` (it asserts the annotation's presence, not its text).

**Census correction:** `baselines.md` T003 counted "36 committed documents … and the npm-express corpus golden". The 36 are 33 test documents (`cataloger_errors/v1-lockfile.*` and ten `post_move_reader_fixes/npm-*` cases, three formats each) plus npm-express's 3; the regenerated set is exactly the 33.

**Member trees (research R2):** two member trees whose root lockfile lacks the member's dependency (a named root; a nameless `private` root) give the member's dependency as a C115 name on main and on the branch, never a design-tier component. The member string is held by the unit test `m236_npm_walk_design_tier_carries_unresolved_reason`.

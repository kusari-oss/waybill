# Baselines (T001–T004)

Main `4bef438` (the branch's base; its source equals `ce8275e` plus #2153's skill flags), debug build, macOS arm64, 2026-12-23.

## Suite and CI (T001)

- **Main's CI at `4bef438`** (`ci.yml` run 51376502220): in progress when checked (8 success, 1 skipped); checked again before the PR (T031).
- **The full suite on main's source:** `Summary [ 177.375s] 12000 tests run: 12000 passed (1 slow), 63 skipped`. The 12,000 passing names are in `tests-base.txt`.
- **That run recreated the gitignored `waybill.cdx.json`** at the repository root (11:20) and in `waybill-cli/` (11:21): the `--split` fallback tests write into their working directory (FR-010).

## The probe (T002)

`probe.sh` on main gives `specify-time.md`'s rows. Two trees are new:
- **`rpm-wal`** now has a non-empty `-wal`;
- **`rpm-wal-empty`** keeps an empty one.

Both read like `rpm-plain` plus the WAL warning: C104 `complete`, 11 rpm components.

## Committed documents (T003)

| Shape | Committed documents (`waybill-cli/tests/**`) |
|---|---|
| a partly read hpack manifest | none |
| `waybill:scan-ambiguity` | none |
| C255 records | 189 documents, none with a partial loss: no committed input reaches one except a render fallback |
| brew, alpm, opkg, helm or rpm components | 48 files |

Inputs that would record a partial loss, searched in `waybill-cli/tests/fixtures`, `tests/fixtures` and the fixtures cache (`891f6342`):
- no `rpmdb.sqlite-wal` at all;
- no `INSTALL_RECEIPT.json` that is not JSON;
- no pacman `desc` that is not UTF-8;
- one `Chart.lock` (`dependency_claims/flat-chart-lock`), which parses.

Positive controls: the same searches find the probe's `brew-bad`, `alpm-bad` and `rpm-wal` cases.

## Tests that pin the changed behaviour (T004)

- **helm:**
  - `last_four_readers.rs:653` `a_partial_helm_loss_is_not_recorded`;
  - the `helm-chart-render` golden (render fallback, `a_helm_chart_rendered_without_helm_is_unchanged`);
  - `helm_reader.rs` m203 fallbacks (assert the unrendered read only).
- **tier:**
  - `scan_cmd.rs:10009` `apply_tier_filter_source_and_binary_keeps_source_only`;
  - `tests/tier_filter_flag.rs:184`;
  - `tests/closure_tier_filter.rs:107` (build tier dropped; unchanged).
- **split fallback:**
  - `tests/scan_split_basic.rs:669`;
  - `tests/split_modes.rs:216`;
  - `tests/project_discovery_scope.rs:321`.
- **legacy flag:** `tests/last_four_readers.rs` 694-727.
- **haskell `defaults`:**
  - `tests/haskell_1273_closeout.rs` (C104 not `complete`; with and without `--offline` equal);
  - `tests/haskell_hpack_us1.rs` 619-690.

  Both hold after the change.
- **opkg:** `tests/scan_yocto_sysroot.rs` 94-102 (absence on a clean tree).

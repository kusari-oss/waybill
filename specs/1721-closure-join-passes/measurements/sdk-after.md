# Timing (T021, SC-006)

**Method:** `timing.sh` (spec 1720's, adapted) ran two release builds with nothing else running:
- `waybill-base-1721`: `7aa8cc3`'s production code (built at T003, with only the `#[cfg(test)]` probe added);
- `waybill-after-1721`: this branch at `cc84e2b3f`.

**Targets:**
- the ROCm SDK (gfx1150 `7.14.0a20260612`), the local copy specs 1711–1720 used;
- spec 1719's stub closure project with `--nix-closure`. Its closure resolves, so all eight join passes run. The last timed branch scan logged the merge, identity, twin-merge and edge lines.

**Command:** three formats under `/usr/bin/time -p`, 3 rounds per target, alternating order, round 1 starting with the base. Each line names the binary that ran (`timing-set1.txt`).

| Target | Binary | real (s) | median | user (s) |
|---|---|---|---|---|
| SDK | base | 56.44, 51.03, 50.80 | 51.03 | 68.78, 68.06, 68.08 |
| SDK | branch | 51.03, 50.97, 51.05 | 51.03 | 68.48, 68.27, 68.13 |
| closure (stub) | base | 0.63, 0.60, 0.58 | 0.60 | 0.02, 0.02, 0.03 |
| closure (stub) | branch | 0.60, 0.61, 0.61 | 0.61 | 0.03, 0.04, 0.03 |

**Prediction "within noise": held.**
- **SDK:** the medians are equal, and so are the user times. The first base run was the set's first scan, so it ran cold.
- **Stub closure:** the ranges overlap.

The sides did not differ, so no second set was run (T021).

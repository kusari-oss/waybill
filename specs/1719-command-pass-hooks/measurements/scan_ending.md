# Scan-ending cases, base against branch (T014, SC-003)

`scan_ending.sh` ran `target/release/waybill-base-1719` (built at `d94b93ab`) and `target/release/waybill-after-1719` (built at `8f0f511b`) on each case. It compared the stderr lines that are not log lines, the exit status and the files written. **All five identical**, so P6 held.

| Case | Status | Non-log stderr | Files written |
|---|---|---|---|
| `--root-cpe`, no named subject | 1 | `Error: --root-cpe: this scan has no named subject to give a CPE to. Name it with --root-name (and --root-version) or --root-purl` | none |
| `--root-cpe` with `--root-name` (control) | 0 | none | `waybill.cdx.json` |
| `--nix-closure --nix-closure-require-root-contents`, stub `nix`, root absent from the store | 1 | `` Error: --nix-closure-require-root-contents: the closure root `waybill-fixture-app 2.0` could not be read (absent). Its built output must be present in the nix store; build or fetch it first. Nothing was written. `` | none |
| `--nix-closure` without the flag (control) | 0 | none | `waybill.cdx.json` |
| `--split --fail-on-lost-reader`, a version 1 `package-lock.json` beside a crate | 3 | none | `split-manifest.json` and the two subprojects' documents |

**The fatal resolved-phase error** cannot be reached from a scan: the file tier has no error path (T001). `s1719_a_fatal_resolved_phase_error_ends_the_list` covers it with a synthetic resolved-phase cataloger: the cataloger's message, `Fatal`, and no later pass running.

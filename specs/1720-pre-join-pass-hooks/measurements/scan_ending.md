# Scan-ending sites, base against branch (T017, SC-003)

`scan_ending.sh` runs `waybill-base-1720` (built at `9620aa56`) and `waybill-after-1720` (built at the branch after T013) on each site and the control. It compares the stderr lines that are not log lines (the error, its `Caused by:` chain, `warning:` lines), the exit status, the files written, and, for the control, the CycloneDX document without its random `serialNumber`.

| Case | Status | Compared lines | Result |
|---|---|---|---|
| pkg-alias-conflict | 1 | 3 | same |
| bind-to-source-missing | 1 | 6 (chain of 2) | same |
| annotator-interleaving | 1 | 3 | same |
| metadata-file-missing | 1 | 5 (chain of 1) | same |
| metadata-merge-error | 1 | 3 | same |
| supplement-missing | 1 | 6 (chain of 2) | same |
| supplement-merge-error | 1 | 5 (chain of 1) | same |
| nix-eval-system-bad | 1 | 3 | same |
| control (every input valid) | 0 | 6, with both `warning:` lines and the document | same |

No refused scan wrote a file on either binary.

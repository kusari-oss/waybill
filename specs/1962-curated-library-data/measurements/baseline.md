# Spec 1962: scan-time baseline (SC-006)

Measured 2026-12-15 on the base binary (release build at `dbbaf0d13`, no code change yet), macOS arm64.

Command (`time.sh`): `waybill --offline sbom scan --path /opt/homebrew/Cellar --catalogers binary --no-deep-hash --format cyclonedx-json`, 3 runs. `/opt/homebrew/Cellar` is 6.6 GB of Mach-O binaries (OpenSSL, SQLite, curl and others), the largest binary tree available locally. The SDK fixture is measured only through its own `measure` workflow, at implementation.

| Run | Wall (s) | `worker_strings_ms` | `discover_ms` | Components |
|---|---|---|---|---|
| 1 | 24.02 | 1785 | 11529 | 2982 |
| 2 | 21.58 | 1700 | 10055 | 2982 |
| 3 | 28.27 | 2385 | 15526 | 2982 |

- Wall time varies by about ±13% across runs, driven mostly by discovery (file-system walk), so it cannot show a small change in the banner scan.
- `worker_strings_ms` is the binary tier's summed worker time in string scanning, which contains the banner scan. Median 1785 ms. SC-006 is judged on it, alternating base and branch binaries, median of at least 3 each.
- Every run found the same 2982 components; the branch must find the same.

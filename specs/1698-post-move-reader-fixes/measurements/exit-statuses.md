# Exit statuses of `sbom scan` (FR-005)

Measured at the base commit by running the binary.

| Case | Command shape | Status | Document written |
|---|---|---|---|
| clean tree | `sbom scan --path <tree> --output …` | 0 | yes |
| known gap (a version 1 `package-lock.json`) | same | 0 | yes |
| failure (a Helm `Chart.yaml` that does not parse) | same | 0 | yes |
| known gap under `--split --output-dir` | (one project: falls back to a single document) | 0 | yes |
| fatal error (a `Cargo.lock` at an unsupported format version) | same | 1 | no |
| usage error (an unknown flag) | `sbom scan --no-such-flag` | 2 | no |
| `--timeout 1` on a large tree | `--timeout 1 sbom scan …` | 124 | no |

`input-unavailable` cannot be produced without the failure or known gap that causes it, so it has no row of its own.

Statuses 0, 1, 2 and 124 are used; **3 is the lowest unused value**. Read in the code, not run: other subcommands (`verify`, `parity-check`, `fingerprints`) use 1, 2 and 4 with their own meanings; none is a scan.

Found while measuring: `--split` on a tree with one project writes `waybill.cdx.json` into the current directory and nothing into `--output-dir`.

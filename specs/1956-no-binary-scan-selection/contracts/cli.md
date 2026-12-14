# Contract: `--no-binary-scan` after the fold

## The flag

`sbom scan --no-binary-scan=<go|all>`, or `WAYBILL_NO_BINARY_SCAN=<go|all>`, unchanged in syntax.

| Mode | Catalogers that do not run | Recorded as |
|---|---|---|
| `go` | `go_binary` | deselected |
| `all` | `go_binary`, `binary` | deselected; `pass:binary-join` `input-deselected` on `binary` |

**The document records:**
- C153 `waybill:binary-scan-suppressed` = the mode, as before;
- C255 and C256, as `--catalogers` would record the same removals;
- graph completeness `partial`, with reason `cataloger-deselected: <ids>`.

**An exception:** under `--no-package-db`, which already keeps both out, nothing but C153 is recorded.

## With `--catalogers`

| Combination | Result |
|---|---|
| `--no-binary-scan=all --catalogers=+binary`, or a bare list naming `binary` or `go_binary` | refused before the scan, exit 1: `--catalogers: <term> contradicts --no-binary-scan=all` (unchanged) |
| `--no-binary-scan=go --catalogers=+go_binary` | refused: `… contradicts --no-binary-scan=go` (unchanged) |
| `--no-binary-scan=all --catalogers=+evidence:binary` | runs; the tag skips what the flag removes (unchanged) |
| `--no-binary-scan=all --catalogers=-binary` | runs; `binary` recorded as deselected once |

## Exit status

`--fail-on-lost-reader` treats the flag's deselections as choices, not losses: exit 0 when nothing was lost (spec 1703).

## Help text

The flag's help says the skipped catalogers are recorded as deselected, and that the document's graph completeness is then `partial`.

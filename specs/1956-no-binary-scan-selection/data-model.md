# Data model: `--no-binary-scan` is a cataloger deselection

## `FlagState` (`scan_fs/catalog/selection.rs`)

| Method | Before | After |
|---|---|---|
| `keeps_out(id)` | the flag for the closure, the file tier, `--no-package-db`, **and the binary catalogers** under `--no-binary-scan` | the same, **without** the binary catalogers |
| `removes(id)` (new) | none | `Some("--no-binary-scan=all")` for `binary` under `all`; for `go_binary`, `Some("--no-binary-scan=go")` under `go` and `Some("--no-binary-scan=all")` under `all`; else `None` |

The fields `go_binary_off` and `binary_tier_off` stay; they now feed `removes`.

## `Selection`

- **`default`:** every cataloger `keeps_out` does not hold back. Under the flag it now includes the catalogers the flag removes.
- **`selected`:** the operator's terms applied to `default`, then every cataloger `removes` names taken out.
- **`deselected()`** (`default − selected`): now includes the flag's removals, so C255, C256, the verdict and the compositions record them through spec 1703's path.

**Refusals,** unchanged in effect and in message:
- a bare or `+` identifier that `keeps_out` or `removes` names is `Contradicts { term, flag }`;
- tag expansion skips catalogers `keeps_out` names; a removed one a tag adds is taken out by the removals applied last (T014: a check on `removes` there was redundant).

## Records

| Record | Under the flag, before | Under the flag, after |
|---|---|---|
| C153 `waybill:binary-scan-suppressed` | `go` or `all` | unchanged |
| C255 `waybill:cataloger-failures` | none | `deselected` for each removed cataloger; `input-deselected` for its consumers |
| C256 `waybill:catalogers-selected` | absent | present |
| C104/C105 | `complete` | `partial`, `cataloger-deselected: …` |
| compositions | ecosystems as read | the removed catalogers' ecosystems `incomplete` when present |

**Under `--no-package-db`:** nothing changes but C153 (research R4).

## C153's catalog row

The row gains `**Values:** \`go\`, \`all\`.`. A test holds it equal to `BinaryScanMode`'s annotation values.

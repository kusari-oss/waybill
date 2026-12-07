# Loss paths (FR-003, FR-005)

Each prediction was written before the check. The check is a baseline in `tests/nix_closure_cataloger.rs`, through the stub `nix` (no real `nix`).

## The closure

| Path | Predicted | Observed (C190 `reason`, WARN, status, C255) |
|---|---|---|
| not requested | nothing recorded, no `nix` call | as predicted (`no-flags`: 0 calls) |
| `--offline` | `offline-requested`, no `nix` call | as predicted (`offline-closure`: 0 calls, status 0, no C255) |
| no `nix` | a C190 reason, one WARN | `tool-unusable` ("could not determine the host nix system"), one WARN, status 0, no C255 (`closure-no-nix`) |
| evaluation error | a C190 reason with the error as detail | as predicted, `detail` carries the stub's error (`closure-eval-error`) |
| timeout | `budget-exceeded` | as predicted (`closure-timeout`, `--nix-closure-timeout-secs 1`) |
| IFD: `nix` allows it, the scan refuses (default) | a policy mismatch recorded | C190 detail "`nix config show` did not report…" (`closure-ifd-refused`), 2 calls |
| IFD allowed by both | the closure read | as predicted (`closure-ifd-allowed`) |
| a tree with no `flake.nix` | a C190 reason | **mismatch through the stub:** the closure was read (89 calls). The read does not check for a flake; a real `nix` fails, which `closure-eval-error` stands for. Recorded in `span-steps.md` |
| `--nix-closure-require-root-contents`, root output absent | the scan ends with an error | status 1, `Error: --nix-closure-require-root-contents: the closure root … could not be read (absent)…`, no document |

## The evaluation and the Haskell pass (not moved; recorded only)

| Path | Observed |
|---|---|
| `--nix-eval` with no `nix` | C180 `tool-unusable` (`eval-no-nix`) |

## FR-005: how the rows relate

- **Today**, a closure loss is recorded in C190 only, and C255 is never written for it. A degraded closure scan differs from an unflagged scan only by C190 and C217 (measured: `no-flags` against `closure-no-nix`). The compositions and graph completeness are unchanged, and nothing claims anything about the closure that was not read. **No document claim contradicts C190** (T025: checked, nothing filed).
- **The rule** (research R6): a Nix tier's degradation is recorded in its own row only. The closure cataloger returns its degraded result inside its fact and never a `CatalogError`, so C255 never records the same loss again. The operator's choices (`--offline`, not requested, IFD refused by policy) are not failures in any row.

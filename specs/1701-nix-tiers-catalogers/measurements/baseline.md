# Baselines (FR-006)

Written by `waybill-cli/tests/nix_closure_cataloger.rs` at the base source (`WAYBILL_UPDATE_NIX_CLOSURE_BASELINE=1`): 17 of 17 tests passed, then the same again without the switch.
- Each tree is scanned three times and must give identical output, and the three formats must hold the same packages.
- **Each baseline also saves the stub's log of `nix` invocations**, so the branch must make the same calls.

**Masks:** the scan root, the nixpkgs cache and the stub directory, each with and without its leading `/` and longest first; the archive scratch directory; `mask_nondeterministic`'s fields. `metadata.tools` is removed.

**Run conditions:**
- `--no-deep-hash --no-deps-dev --no-clearly-defined`;
- a seeded empty nixpkgs cache, `WAYBILL_HACKAGE_URL=http://127.0.0.1:9`, a temporary `HOME`;
- `RUST_BACKTRACE` cleared;
- `PATH` set to the stub's directory, then `/usr/bin:/bin`.

**Fixtures:** the project is the closure suites' `closure_role_scope/project` (copied); the closure is `nix_closure_members/member_roles.json`. The stub follows `closure_members.rs::stub_script`, with an evaluation answer from `haskell_compiler_without_closure.rs::stub`. One stub serves every tree, including `eval-and-closure`.

| Tree | Flags | What it shows |
|---|---|---|
| `no-flags` | none | no `nix` call |
| `closure-only` | `--nix-closure` | the closure read and emitted (C184) |
| `eval-only` | `--nix-eval` | the evaluation's calls (9) |
| `eval-and-closure` | both | both (98 calls) |
| `closure-ifd-allowed` | `--nix-closure --nix-allow-ifd`, `nix` allows | read |
| `closure-ifd-refused` | `--nix-closure`, `nix` allows | C190 policy mismatch |
| `closure-no-nix` | `--nix-closure`, `nix` exits 127 | C190 `tool-unusable` |
| `closure-eval-error` | `--nix-closure`, `derivation show` fails | C190 with the error |
| `closure-timeout` | `--nix-closure --nix-closure-timeout-secs 1`, `derivation show` hangs | C190 `budget-exceeded` |
| `no-flake` | `--nix-closure`, no `flake.nix` | read through the stub (`span-steps.md`) |
| `eval-no-nix` | `--nix-eval`, no `nix` | C180 `tool-unusable` |
| `offline-closure` | `--offline --nix-closure` | C190 `offline-requested`, no call |
| `flake-in-tar` | `--nix-closure`, the project only inside a tar | the root's closure only; no member ran `nix` (8 calls) |
| `require-root-contents-missing` | `--nix-closure --nix-closure-require-root-contents` | error, status 1 |

**Checks on the documents themselves:**
- `the_closure_trees_show_what_they_should`
- `an_archive_members_scan_runs_no_closure`
- `repo_report_runs_no_closure`

No saved file holds a host path (searched for `/var/folders`, `/private/`, `/Users/`, `/tmp/`, `.tmpXXXXXX`).

## Committed documents with C184 or C190 (T007)

The five `nix-closure-*` corpus targets (Linux-only goldens), and the closure suites' own expectations, which assert on values rather than saving documents. The format goldens hold neither row.

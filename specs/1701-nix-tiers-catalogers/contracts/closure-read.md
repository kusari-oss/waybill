# Contract: the closure read as a cataloger

Internal; no stability promise. It extends spec 1689's and spec 1700's contracts.

## ClosureCataloger

| Declaration | Value |
|---|---|
| `id` | `ReaderId::NIX_CLOSURE` (wire id `nix_closure`) |
| `phase` | `Tree` |
| `registration` | `no_walk` |
| `covers`, `inputs`, `claims`, `reads_claims` | none |
| Listed in | `builtin::SCAN_WIDE_CATALOGERS` only, run by `scan_path` through `dispatch::run_unwalked` on every scan, `--no-package-db` included (amended at implementation, research R3) |

## `finalize`

Runs today's step 2 unchanged, with `ctx.nix_closure`, on `ClosureOptions::project` (the root as the operator gave it):
1. `admission`;
2. the host system;
3. `preflight`;
4. `resolve`;
5. licences.

It returns `CatalogOutput::default().with_fact(&READ, ClosureRead { .. })` when the closure was requested, and an empty output when it was not.

It never returns a `CatalogError`. A degradation is the `Err` inside `ClosureRead.result`, recorded in C190 as today.

## The scan command

- It builds `ClosureOptions` from the flags and passes it in `ScanRequest`.
- It reads `ScanResult.nix_closure` where it called `closure::resolve`.
- It does not call `admission`, `preflight`, `resolve` or `attach_licenses`. `tests/cataloger_reachability.rs` pins this, with a control built from the base commit's calls.

## Archive members

`ScanRequest::for_member` sets `nix_closure.requested = false`. A member's scan never runs `nix`.

## Unchanged

Everything after the read:
- `ClosureCompilers`;
- the stack-compiler and nixpkgs-Haskell passes (the `--nix-eval` evaluation included);
- emission and merge, identity, twin merge, ecosystem identity, store contents, graph;
- the scope passes, patches, summaries;
- `closure_root_contents_verdict`.

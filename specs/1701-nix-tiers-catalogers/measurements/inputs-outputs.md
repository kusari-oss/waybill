# Inputs and outputs (FR-001)

Read at `f61f95c1` (`scan_cmd.rs` line numbers at that commit).

## The closure read (4816–4932)

**Inputs:**

| Input | Where from |
|---|---|
| `--nix-closure` | `closure::admission(args.nix_closure, offline)` |
| `--offline` | `execute`'s `offline` parameter, which comes from the global `--offline`. `main.rs` sets `WAYBILL_OFFLINE` from the same flag (376–386), so the two agree for every invocation through `main`; `ctx.offline` (`context::offline_from_env`) reads the variable |
| `--nix-allow-ifd` | the IFD policy (4816), shared with the `--nix-eval` configuration |
| `--nix-closure-attr`, `--nix-closure-timeout-secs` | `ClosureConfig::from_flags` |
| the host `nix` | `detect_host_system`, `preflight`, `resolve`, `attach_licenses`: subprocesses inheriting the process environment (`PATH` among it) |
| `flake.lock` | `nixpkgs_revision_for_licenses(&root_path)` (`scan_cmd.rs` 11301) |
| the scan root | `root_path` |

**Environment variables:** none are read in production code under `nix/closure/` except `NIX_STORE_DIR` (`contents::store_dir`, used by the store-contents join, which stays in the scan command). The other reads (`WAYBILL_TEST_CLOSURE_JSON` in `classify.rs`, `graph.rs` and `patches.rs`) are in test modules. Under `nix/eval/`, no production code reads one.

**Nothing the scan produced between `scan_path` returning and line 4840 is read:** the block's inputs are `args`, `offline`, `ifd_policy`, `root_path` and the filesystem (`span-steps.md`).

**Outputs** (later uses, by line):

| Local | Used at |
|---|---|
| `nix_closure` | 4936 (compilers), 4957 (stack compiler), 5198 (emission, C190 warning), 5460 (root-contents verdict), 5756, 5806, 5828 (scope passes), 5866 (summary), 5902 (declarations), 6244 (C190), 6308 (graph admission) |
| `closure_policy` | 6263 (C217) |
| `closure_ifd` | 5902 (declarations) |
| `closure_system` | 4940 (compilers) |

The rows these feed: C184, C190, C204, C210, C211, C213, C214, C216, C217, C219, C247 and C249, and through the joins C201, C203 and C215.

**Fact types (T006):** `ClassifiedClosure`, `DegradationReason`, `summary::NixEvaluationPolicy`, `eval::result::IfdPolicyVerified`, and `Option<Result<ClassifiedClosure, DegradationReason>>` are all `Send + Sync + 'static`. A temporary assertion compiled, and was reverted with `cp` and checked with `cmp`. **Not stopped.**

# The span, step by step (FR-002)

Read at `f61f95c1`. Classes are as defined in FR-002:
- **finding**: finds without reading what the scan holds;
- **join**: turns found data into components inside the held set, or finds by reading it;
- **pass**: works over what the scan holds.

| # | Lines | Step | Reads | Writes | Class |
|---|---|---|---|---|---|
| 1 | 4816–4835 | IFD policy; `--nix-eval` configuration | flags | `ifd_policy`, `nix_eval_cfg` | configuration |
| 2 | 4840–4932 | `closure::admission`, `detect_host_system`, `preflight`, `resolve`, `attach_licenses` (with `nixpkgs_revision_for_licenses`) | flags, `offline`, `ifd_policy`, `root_path`, `flake.lock`, host `nix` | `nix_closure`, `closure_policy`, `closure_ifd`, `closure_system` | **finding** |
| 3 | 4934–4955 | `ClosureCompilers::from_closure` | step 2 | `closure_compilers` | derived from step 2 |
| 4 | 4957–4980 | `stack_compiler::apply` (no closure only), `apply_renames` | components, root, network | components, relationships | pass |
| 5 | 4982–5182 | `nhp::enrich`: overlay pins, nixpkgs versions, the `--nix-eval` evaluation (asks `nix` about the Haskell components in hand, `haskell_packages/mod.rs` ~996), closure edges; renames; logs | components, step 1, step 3, network, cache | components, relationships, `nixpkgs_haskell_summary` | **pass** |
| 6 | 5198–5207 | C190's warning | step 2 | log | — |
| 7 | 5208–5442 | `emit::components` and `merge_closure_components`; scan-target kind; package set; boot set; `closure_identity::reclassify`; `twin_merge::merge`; ecosystem identity; `run_closure_contents` (reads the members' outputs in the store and attaches them to held components); backport identities; `closure::graph::relationships` | step 2, components, relationships, network, the store | components, relationships, `closure_*` summaries | **join** |
| 8 | 5443–5513 | `warn_if_root_heuristic_outranked`; `closure_root_contents_verdict` (can end the scan); CPE passes | | | pass |
| 9 | 5514–5865 | scope propagation, closure role scope, retier, boot-library edges, bootstrap scope, patches | | | pass |
| 10 | 5866–5977 | closure summary; nixpkgs security declarations | | | pass and copy |

**Research R2 holds:** the evaluation reads the components in hand, so it is a pass. **Research R3 holds:** step 2 reads only flags, `offline`, the root, `flake.lock` and the host's `nix`. Nothing the scan computes after `scan_path` returns reaches it. **Not stopped.**

**Found while reading:** the closure read does not check for a `flake.nix` before calling `nix`. A tree without a flake degrades only through `nix`'s own error, which baseline `closure-eval-error` stands for. Through a stub that answers anyway (baseline `no-flake`), the closure is read. Recorded, not changed.

## On the branch (T022)

Step 2 is gone from the scan command. `nix::closure::read`, behind `ClosureCataloger` in `builtin::SCAN_WIDE_CATALOGERS`, runs it inside `scan_path` after the package readers, under `--no-package-db` too. The scan command destructures `ScanResult::nix_closure` into the same four locals at the point where step 2 was (`scan_cmd.rs` 4863). Steps 3 to 10 are unchanged and in the same order. `tests/cataloger_reachability.rs::the_nix_passes_and_joins_keep_their_order` checks the order of the evaluation and the join against the base commit's, and `the_closure_read_is_not_called_around_the_interface` checks that nothing outside `nix/closure/` calls the read.

**Found during the change** (neither changes a document):
- **The root's spelling.** The scan's own root is canonical. The closure has always been handed the root as the operator gave it (on macOS, `/var/folders/…`, not `/private/var/folders/…`). `ClosureOptions::project` carries the given spelling, and the baselines' masks tell the two apart (`<root>` against `<root-real>`), so the call logs would show a change.
- **`--no-package-db`.** The package readers' dispatcher does not run under it, but the closure always has (baseline `no-package-db-closure`, saved at the base source: 10 components, 89 calls). So the read is not in `SCAN_CATALOGERS`, and runs from its own list.

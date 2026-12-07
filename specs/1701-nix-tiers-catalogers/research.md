# Research: the Nix tiers behind the cataloger interface

Read at `f61f95c1` (`scan_cmd.rs` line numbers at that commit). "Read" means read in the code; phase 1 measures each point before any code.

## R1. The span, step by step (FR-002, first draft)

| # | Lines | Step | Reads | Writes | Class (draft) |
|---|---|---|---|---|---|
| 1 | 4816–4835 | IFD policy from `--nix-allow-ifd`; `--nix-eval` configuration (`TierConfig::from_flags`, `--nix-eval-system`, its timeout) | flags | `ifd_policy`, `nix_eval_cfg` | configuration |
| 2 | 4840–4932 | **closure read**: `closure::admission`, `detect_host_system`, `closure::preflight`, `closure::resolve` (the `nix` subprocess), `attach_licenses` (a second evaluation, licences from the pinned nixpkgs), and the policy, IFD verdict and system | flags, `--offline`, root, host `nix`, `flake.lock` | `nix_closure: Option<Result<ClassifiedClosure, Reason>>`, `closure_policy`, `closure_ifd`, `closure_system` | **finding** (reads no component) |
| 3 | 4934–4955 | `ClosureCompilers::from_closure` | the closure | `closure_compilers` | derived from 2 |
| 4 | 4957–4980 | `stack_compiler::apply` (only without a closure) and `apply_renames` | components, root, network | components, relationships | pass |
| 5 | 4982–5182 | `nhp::enrich`: nixpkgs Haskell versions, overlay pins, **the `--nix-eval` evaluation**, closure edges; renames | components, the closure's compilers, flags, network, cache | components, relationships, `nixpkgs_haskell_summary` (C169, C172–C178, C180) | **pass** (R2) |
| 6 | 5184–5208 | C190's warning when the closure degraded | step 2 | log | — |
| 7 | 5208–5442 | the closure's **join**: `emit::components` and `merge_closure_components` into the held set; scan-target kind becomes `NixClosure`; package-set load; boot set; `closure_identity::reclassify`; `twin_merge`; ecosystem identity (deps.dev); store contents (`contents::read`, deps.dev); backport identities; `closure::graph::relationships` | the closure, components, relationships, network | components, relationships, `closure_*` summaries | join and passes (R5) |
| 8 | 5443–5513 | `warn_if_root_heuristic_outranked`; `closure_root_contents_verdict` (may end the scan); CPE passes | | | passes |
| 9 | 5514–5865 | scope propagation, closure role scope, retier, boot-library edges, bootstrap scope, patches | | | passes |
| 10 | 5866–5977 | closure summary; nixpkgs security declarations | | | passes and copies |

**Only step 2 finds something without reading the components in hand.** Everything that turns the closure into components (step 7) edits the held set at a fixed point after steps 4 and 5.

## R2. The evaluation is a pass

`nhp::enrich` (`haskell_packages/mod.rs` ~996) builds the names it asks `nix` about from the Haskell components in hand (`components.iter().filter(is_haskell && !is_main_module)`). Its query depends on the closure's compilers (`opts.compilers`). Its result supersedes versions of existing components (`apply_evaluated_versions`). It adds no component.

So by the spec's own classification (FR-002) it is a pass that calls an external tool, not a finder.

**Decision**: the evaluation does not move. This slice is narrowed to the closure (FR-016), and the spec says so. The evaluation belongs with the passes that #1483's item 5 (passes as hooks) addresses, and its baselines still guard this slice.

**Alternative considered**: making the evaluation a resolved-phase cataloger at step 5's position. Rejected: the resolved phase's output is components and facts that add to the scan, while the evaluation edits components other readers produced, which a cataloger cannot do (spec 1699's reasoning for joins).

## R3. The closure read is a tree-phase cataloger

**Decision**: `nix::closure::ClosureCataloger` runs steps 2 and 3's input: admission, host system, preflight, resolve and licences.
- **Placement**: it is in `SCAN_CATALOGERS` after the binary tier, and not in `BUILTIN_CATALOGERS` (so `repo report` is unchanged).
- **Declarations**: no walk, no claims, no inputs, `covers()` empty.
- **Output**: no entries. It returns one internal fact, `closure::READ` (`ClosureRead { result, policy, ifd, system }`). `scan_path` takes the fact into a new `ScanResult.nix_closure`, and the scan command reads it where it now calls `closure::resolve`. `ClosureCompilers` and everything after it stay in the scan command, unchanged.

**Why the tree phase:**
- The read needs nothing another cataloger produced, and nothing the scan command's passes produce.
- It is the closure's equivalent of a reader: it reads the tree (and a tool) and returns what it found.
- Running it earlier changes only when the `nix` subprocess runs, and the order of log lines. No step between `scan_path` and today's call is read by it (phase 1 checks this, T004).

**Why not the resolved phase:** the resolved phase is for catalogers that report what the scan has not accounted for, and that return components. The closure read returns neither.

**Amended at implementation (T017, T018), from two findings:**
- **Not in `SCAN_CATALOGERS`.** The package readers' dispatcher does not run under `--no-package-db`, and the closure always has (baseline `no-package-db-closure`, saved at the base source). So the read is the one entry of `builtin::SCAN_WIDE_CATALOGERS`, which `scan_path` runs with `dispatch::run_unwalked` after its readers, whether or not they ran.
- **The root's spelling.** The scan's root is canonical, and the closure has always been handed the root as the operator gave it. `ClosureOptions::project` carries the given spelling.

**Alternatives considered:**
- Emitting the closure's components from the cataloger. Rejected: they would join the held set before steps 4 and 5, and the passes would see them (FR-008).
- A new phase between the tree phase and the passes. Rejected: nothing reads anything at that point that the tree phase lacks.

## R4. The closure's options, and archive members

The read takes:
- `--nix-closure` (requested);
- `--offline`;
- `ClosureConfig::from_flags(--nix-closure-attr, --nix-closure-timeout-secs, IFD policy)`.

**Decision**: `ClosureOptions { requested, offline, config }`.
- It is built once in the scan command from the flags and the scan's `offline` parameter, not from `WAYBILL_OFFLINE`, which `main.rs` sets from the same flag; phase 1 checks that they agree.
- It is carried in `ScanRequest` and in `CatalogContext.nix_closure`.

**Archive members.** Today the closure runs once, for the scan. A tree-phase cataloger would also run inside every archive member's scan (`scan_member` runs `scan_path`). `ScanRequest::for_member` therefore sets `requested: false`, a third member difference, kept in that one method, so a member never runs `nix`. A test checks that a tar holding a flake runs the closure once. `ScanResult.nix_closure` gets a merge rule: the parent's is kept, and a member's is asserted `None`.

`nixpkgs_revision_for_licenses` (`scan_cmd.rs` 11301) moves with the read into `nix::closure`.

## R5. What stays in the scan command

The closure's joins and passes stay at their positions: steps 3 to 10 of R1. Each either edits components and relationships other readers produced, or reads the closure together with them. They are listed in the FR-014 list as the closure's join, the same class as spec 1699's binary-tier joins.

`closure_root_contents_verdict`, which can end the scan, stays where it is: it reads the closure's result and the requirement flag, and the ordering of its error relative to the other errors is kept.

## R6. Losses (FR-005, FR-011)

| Reason (C190, `closure::Reason`) | How it ends today | Record today | Under this plan |
|---|---|---|---|
| not requested | `admission` → `Err(None)` | nothing | nothing |
| `--offline` | `admission` → `Err(Some(..))` before any `nix` process | C190 | unchanged (an operator choice, not a failure) |
| no `nix`, preflight failure, IFD refused, timeout, evaluation error, non-flake tree | `resolve` / `preflight` → `Err(reason)` | C190 with `reason` and `detail`; one WARN | unchanged |

**Decision**: a Nix tier's degradation is recorded in its own row only (C190 for the closure; C180 and C173 stay with the evaluation and the Haskell pass, which do not move). The cataloger returns `Ok` with the degraded result inside its fact. It never returns a `CatalogError` for a degradation reason, so C255 does not record the same loss again.

**Why:**
- C190's closed vocabulary already names each reason with detail, and consumers read it.
- A second record in C255 would describe one loss twice.

**What phase 1 checks:** how graph completeness and compositions treat a requested closure that degraded. If the document claims something C190 contradicts, that is found and filed, not changed here.

## R7. Baselines and timing

**Baselines:** trees and stub `nix` behaviours from `tests/common/nix_stub.rs` and the existing closure suites (phase 1 lists the reusable ones):
- each flag combination;
- IFD allowed and refused;
- each closure degradation the stub can produce;
- a tree with no flake;
- a tar holding a flake.

Byte-identical in three formats, warnings and exit status.

**Timing:** a full `--nix-closure` scan through the stub, with a captured corpus closure. Five alternating runs each, base and branch, judged within one run.

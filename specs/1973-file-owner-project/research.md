# Research: Which project a file belongs to

All measurements 2026-12-17, main `0269ec120` (branch base `2a6ca5c2a`). Scripts are in `measurements/`.

## R1. A flake input's edges name the exact target (#2027)

**Decision:** the flake reader writes each input's dependencies as the target node's package URL, not its bare name.

**Rationale:**
- The scan's edge pass already resolves a dependency written as an emitted package URL exactly, before any name lookup (`scan_fs/mod.rs`, `resolve_exact_purl_dep`, called first in the per-dependency loop). Its unit test uses a `pkg:github/...@<rev>` string.
- A package URL names one revision, so it is exact across locks and within one lock.

**Measured** (`measurements/flake_edges.py`: each lock's node graph with `follows` resolved, against the document's `dependencies`):
- caliptra-sw: 17 edges, 11 right, 6 wrong, none missing (`measurements/fetch_locks.sh` fetches every lock measured here at its pinned commit).
- The 7 corpus targets with flakes, each lock fetched at its pinned commit: every edge right (slacklinker 5, slack-web 5, openai 1, hsec 1, hls 1; moat and shellcheck have no node-to-node edges).
- nix-closure-slacklinker pins two `flake-compat` repositories (`nixos` and `mercurytechnologies`) under one name. Its one node edge to `flake-compat` (from `pre-commit-hooks`) is right only because of the order components were indexed.

**Prediction:** caliptra-sw 17 of 17 right. No committed document or corpus golden's node edges change.

**Alternative rejected:** making `flake.lock` a lock scope (spec 1676). Names would still collide within one lock that pins two repositories under one name, as slacklinker's does.

## R2. One owner rule, and where it runs (#2026)

**Decision:**
- **Owner lookup:** `declared_attach::OwnerIndex` decides a flake's owners. A new query returns every main module of the nearest directory, from the flake's own up to the scan root, that holds an owner candidate. If that directory holds only a git submodule, it returns the submodule. If no directory up to the root holds a candidate, it returns nothing.
- **Pass placement:** `pass:nix-flake-inputs` stays where it is in the component passes. It builds its own index (it now reads the submodule directories, the root and the scan mode).
- **Lone flakes:** the pass records the root inputs of a flake with no owner as flake root anchors, which `pass:root-anchors` adds to the document's anchors.

**Rationale:**
- **One rule:** requirements files and CMake fetches already use the index, so flakes gain cargo, Go, CMake and every other main module as owners. The source-type test goes.
- **Requirements vs flakes:** a requirements file keeps going to the single best-ranked candidate (spec 1537). A flake keeps going to every project in its directory, as today (spec FR-002).
- **Why compute anchors in this pass:** it runs before de-duplication, when each flake input still has one lock path. After de-duplication, an input pinned by two locks is one component, and which lock it was a root input of is lost.
- **Why keep the pass's position:** the relationship list is appended at the same point, so documents whose owners do not change keep their bytes.

**Measured:**
- 31 committed CycloneDX documents (corpus goldens included) hold flake components, with 34 project-to-input edges.
- Every one of those edges is a Haskell main module in the flake's own directory.
- No document uses the dropped "one project below the flake" case.
- **Above, too** (tasks session): #961 ruled that a project above a flake never owns it. The one rule reverses that, decided in the tasks session. Corrected at T016: the claim that no committed document has a project above a flake was wrong. `ctl-golden`'s `nix/flake.lock` sits below a CMake project at the scan root, which this check missed because CMake projects emit no `waybill:component-role` (`measurements/goldens.md`). No corpus golden and none of caliptra-sw's four has one.

## R3. A project's own directory

**Decision:** one function gives a main module's directory, for `OwnerIndex` and for `root_selector::own_directory` alike:
1. a component merged out of an opened archive: its rewritten path (`<archive>!/…`), as today;
2. otherwise the reader's internal directory hint (`waybill:manifest-dir`: cargo since spec 1695, Erlang since spec 1698);
3. otherwise the first source path that names a directory in the tree (spec 1642);
4. otherwise the first source path.

The result goes through `workspace_root::derive_workspace_root`, as both do today.

**Rationale:**
- Two definitions of a project's directory are this spec's defect. `OwnerIndex` read no hint, so every crate of a workspace with one shared `Cargo.lock` sat at the lock's directory (spec Context, the probe). `own_directory` read the hint but not spec 1642's directory preference.
- The hint is set only where a reader records something other than its project's directory.

**Changes:**
- **`OwnerIndex`:**
  - cargo crates sharing a lock move to their own directories;
  - Erlang projects move from `<p>/src` to `<p>`.
- **`own_directory`:** it gains the directory preference. It changes only for a main module whose first source path is a file and a later one a directory. Root containment (spec 1695) is its only caller.

**Measured:**
- Committed documents with a main module whose directory can move (a cargo crate whose first source path is a `Cargo.lock`, an Erlang `.app.src` project, or a merged main module with several paths) *and* any owner-attached file (pip requirements, `flake.lock`, CMake): 6.
- Two of these (spec 1972's `subject_and_reach` flake trees) change only through R5. In the other four, no directory moves:
  - the three `cataloger_selection` baselines: their crate's lock is in its own directory (`rs/`);
  - `document_facts/archive-members`: its CMake project's paths name the scan root's directory either way.
- Documents with requirements files and two or more crates sharing a `Cargo.lock`: 0.

**Prediction:** R3 changes no committed document by itself.

## R4. The requirements-file test (#2028, requirements half)

**Decision:** `declared_attach` calls the pip reader's test, `pip::requirements_txt::is_requirements_file(rel, None)`. Its own copy goes.

**Rationale:**
- That function is the authority on which files the pip reader reads.
- Its listed-directory rule takes a root-relative path when given no root, as `ci_scope.rs` already calls it (`listed_ancestor_class(rel, Path::new(""))`).

**Measured:**
- Committed documents and corpus goldens with a pip component from a requirements file not named `requirements*.txt`: 0.
- The census `/usr/lib`: 15, all from urllib3's `dev-requirements.txt`.

**Prediction:**
- No committed document changes.
- In the census, the 15 become dependencies of `urllib3` with the file's scope (`dev`, from spec 1615's name rule).

## R5. A flake with no project above it (clarification 1)

**Decision:** its root inputs become anchors of the document's subject. They also go on the non-runtime anchor list.

**Rationale:**
- **Spec 1642's anchors:** only anchors from runtime requirements files may shield what they anchor from transitive non-runtime scope, and a flake's inputs are build inputs. Corrected at T021 (mutation m10, equivalent): listing them changes nothing today, because `anchor_seeds` already drops a candidate whose own scope is non-runtime and every flake input carries build scope. The entry states the rule and is kept.
- **The root edge's type:** the emitters type a root edge by its target's scope (`generate/spdx/document.rs`), so SPDX 2.3 writes `BUILD_DEPENDENCY_OF` and SPDX 3 a build-scoped edge, as for a dev-scoped requirements anchor.

**Prediction, committed documents:** the six with a flake that no project owns:
- `declared_url_credentials/ctl-golden` (`nix/flake.lock`, no project);
- `subject_and_reach/flake-unreferenced/none`;
- `subject_and_reach/projects/{none,root-name,root-purl}` (`infra/flake.lock`, projects in `crate/` and `gomod/`);
- the corpus `haskell-security-advisories` (root `flake.lock`, its Haskell packages in subdirectories).

In each:
- the root gains an edge to each root input;
- every input reachable through a root input loses its orphan reason;
- `flake-unreferenced`'s unreferenced node keeps `unreferenced-lock-node`.

**Prediction, caliptra-sw** (locks from `measurements/fetch_locks.sh`):
- `fpga-boss`'s crate owns its flake (3 root inputs) and `github-runner`'s Go module owns its (2);
- the root and `host-runner` flakes go to the subject, which gains 6 edges (73 → 79 root targets);
- all 12 flake components are reachable.

## R6. Spec 1972's flake label after this spec

**Decision:** the classifier's flake arm stays as it is. Spec 1972's suite changes its flake expectations to match.

**Rationale:**
- After this spec a root input is always reached: through its owner (every main module is reached, spec 1972), through a submodule, or through the subject. So a node any reachable node references is reached too.
- An unreachable referenced node remains only when every node referencing it is itself unreachable, a subgraph hanging off an unreferenced node. That is inference: `nix` writes a lock from its root, so such nodes come from hand-edited locks.
- `unreferenced-lock-node` keeps its meaning.

**Changes to spec 1972's suite:** `us4_a_referenced_flake_input` and the `flake-unreferenced` baseline. Their referenced inputs are now reachable with no reason.

## R7. Prediction method

Same shape as spec 1972 (`measurements/check_diff.py`): predictions per component before regeneration, then a masked diff with controls. `measurements/predict.py` writes, per document:
- root edges added (flake root anchors);
- orphan reasons removed (newly reachable);
- flake node edges retargeted (none in committed documents).

Every other difference fails the check.

# Where the project compiler and the boot set are consumed (T002)

Base `d1c1380e`. Each symbol was grepped over `waybill-cli/src` with `grep -rnF <symbol> waybill-cli/src`, never truncated. The counts include test modules and doc comments. The full output is committed beside this file as `consumers-raw.txt` (239 lines). The table below classifies every **production** hit.

| Symbol | Hits |
|---|---|
| `compilers` | 135 |
| `ClosureCompilers` | 37 |
| `project_in_table` | 6 |
| `boot_set(` | 16 (13 are a test helper of the same name in `scope_propagation.rs`) |
| `candidate_series` | 6 |
| `boot_table::table` | 14 |
| `ANN_GHC_BOOT_LIBRARIES` | 4 |
| `ANN_BOOT_LIBRARY_COMPILER` | 20 |
| `apply_compiler_version` | 3 |
| `members_in_table` | 4 |
| `is_boot_library` | 14 |

## The project compiler: where it is made

| Site | What |
|---|---|
| `cli/scan_cmd.rs:4820-4836` | `ClosureCompilers::from_closure`, only when `--nix-closure` produced a closure. This is the **only producer**. |
| `scan_fs/package_db/nix/haskell_packages/mod.rs:521` | `ResolveOptions::compilers` carries it into `enrich`. |

## Consumers

| Site | Needs | Closure-only after spec 1678? |
|---|---|---|
| `mod.rs:1117-1128` (`enrich`): `project_in_table` → `boot_table::names` narrows `boot`; `compiler_version` → `version_of(release, name, system)` | release, system | **No: the hook** |
| `mod.rs:1175` → `apply_compiler_version` on a declared versionless component | release | **No** |
| `mod.rs:1316` → `apply_compiler_version` on a component the m985 transitive walk adds | release | **No**: the same closure-less walk |
| `mod.rs:1150`: disagreement loop skips `boot` names | the boot set | follows `boot` |
| `mod.rs:1294`: m985 walk, `is_boot` stops the walk at boot names | the boot set | follows `boot`, see **Side effects** |
| `mod.rs:298` (`classify`): a boot name → `CompilerSupplied` | the boot set | follows `boot` |
| `mod.rs:1534`: `summary.boot_libraries = Some(boot)` → `scan_cmd.rs:5459` → `scope_propagation::withdraw_compiler_supplied_scope` and the milestone 1276 exemption | the boot set | follows `boot`, see **Side effects** |
| `scan_cmd.rs:5125-5142`: `exact_boot` for `closure_identity::reclassify` | release | Yes (closure tier) |
| `closure_identity.rs:1193, 1211, 1213, 1269` | per-member releases | Yes |
| `resolve/boot_library_edges.rs:87-215` (`apply`, gated `nix_closure == Some(Ok)` at `scan_cmd.rs:5649`) | releases, store paths (spec 1674) | Yes |
| `resolve/bootstrap_boot_scope.rs:36` (same gate, `scan_cmd.rs:5670`) | bootstrap releases | Yes |
| `resolve/closure_role_scope.rs:252, 425, 463`: `compiler_supplied(component, boot_libraries)` | the boot set | closure tier only |
| `scan_cmd.rs:6197-6211`: C219 / C249 from `ClosureCompilers` | everything | C219 gains a non-closure branch; C249 unchanged |
| `generate/{cyclonedx/metadata.rs:509, spdx/annotations.rs:657, spdx/v3_annotations.rs:670}`: C219 rendering | a string | unchanged |
| `mod.rs:2129` `boot_set` / `mod.rs:2181` `candidate_series`: the union over textual series | series | unchanged (fallback) |

## Side effects of narrowing the boot set (not in research R1)

When an evaluated compiler narrows `boot` from the union to one release's set, every reader of `boot` sees the smaller set, exactly as under the closure today. A name that leaves the set (e.g. `file-io`, a boot library only of another series):
1. is classified like any package and takes the package set's version (FR-003, intended);
2. is walked into by the m985 transitive pass (`mod.rs:1294`), so **its own dependencies can appear as new components**;
3. loses milestone 1276's compiler-supplied scope exemption, so the dev-scope propagation may mark it.

All three effects occur only on the eval path. The Stack source never narrows `boot`: it versions the components it governs and leaves the nixpkgs pass's set alone. The eval path does not run on the offline corpus (research R10), so no golden shows these effects. The probe does not try to predict (2) or (3), because that would mean re-implementing the m985 walk and the m1276 propagation, which is the reader-modelling `feedback_never_model_the_reader` warns against. Instead, T044's local `--nix-eval` scan of `haskell-security-advisories` reports the binary's own answer for them, diffed against base `d1c1380e` on the same flags, and every added or re-scoped component is listed and explained there.

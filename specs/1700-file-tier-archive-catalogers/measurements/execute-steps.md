# What the scan command still does (FR-016)

This file is written from `scan_cmd::execute` on this branch. It covers every step, in order, from `scan_fs::scan` returning to the documents being written. Line numbers are at commit `24235088`, and each call named was found by searching for it.

It is the starting point for #1484. After this spec nothing that finds things is called by hand. What remains is passes, and the resolved phase.

**Classes:**
- **copy**: values moved from the result into locals.
- **pass**: a step over the whole component or relationship list.
- **enrich**: a pass that consults an external source.
- **tier**: the Nix evaluation and closure, which find components and are not behind the interface.
- **resolved**: the resolved-phase run.
- **emit**: building and writing documents.

| # | Lines | Step | Class |
|---|---|---|---|
| 1 | 4076 | `ScanResult` destructured into about 40 locals | copy |
| 2 | 4115 | `root_selector::mark_uncontained` (spec 1695) | pass |
| 3 | 4117 | C252 rendered from `archive_findings` | copy |
| 4 | 4126–4160 | `--exclude-path` snapshot guard for the emitters | other |
| 5 | 4163–4215 | enrichment configuration; deps.dev client | other |
| 6 | 4216–4262 | deps.dev licence enrichment; ClearlyDefined | enrich |
| 7 | 4263–4299 | `deps_dev_graph::enrich_dep_graph`, then `deduplicator::deduplicate` | enrich, pass |
| 8 | 4300–4375 | `reconciler::reconcile_design_source_tiers` (milestone 191) | pass |
| 9 | 4376 | `apply_tier_filter` (`--tier`) | pass |
| 10 | 4382–4450 | package aliases; `--bind-to-source` context | other |
| 11 | 4451–4620 | trace integrity, identifiers, user metadata, supplement guard | other |
| 12 | 4622–4703 | `supplement::install_reader_root_anchors`; `tag_components_with_layer_digest`; `tag_components_with_workspace_member` | pass |
| 13 | 4704–4786 | `project_discovery::filter::apply_scope_filter`; `apply_operator_asserted_conclusions` | pass |
| 14 | 4787–4815 | `--conclude-licenses` | pass |
| 15 | 4816–4933 | Nix evaluation and closure: `closure::admission`, `preflight`, `resolve`, `attach_licenses` | tier |
| 16 | 4934–5182 | compilers from the closure; `stack_compiler::apply`; `apply_renames`; `nhp::enrich`; overlay pins (spec 1675) | tier, pass |
| 17 | 5184–5442 | closure components: `closure::emit::components`, `nhp::closure_identity::reclassify`, `nhp::twin_merge::merge`, backport identities, `closure::graph::relationships` | tier, pass |
| 18 | 5443–5513 | `closure_root_contents_verdict`; `fill_missing_cpes`; `apply_root_cpes`; `record_closure_cpe_sources` | pass |
| 19 | 5514–5865 | `select_root` (for seeds only); `scope_propagation::{withdraw_compiler_supplied_scope, added_seeds, anchor_seeds, propagate_non_runtime_scope_seeded}`; `apply_lifecycle_scope_to_edges`; `closure_role_scope::{assign_role_scope, withdraw_scope_runtime_evidence_contradicts}`; `closure_resolved_tier::retier`; `boot_library_edges::apply`; `bootstrap_boot_scope::apply`; `type_artifact_absent_edges`; `closure::patches::attribute` | pass |
| 20 | 5866–5977 | Nix closure summary; nixpkgs security declarations | tier, pass |
| 21 | 5978–6005 | **the resolved phase**: `dispatch::run_resolved(RESOLVED_CATALOGERS)` (the file tier) over the post-pass components; counters, failures and components taken | resolved |
| 22 | 6006 | `lost_reader_status` (spec 1698), after the resolved phase | copy |
| 23 | 6014–6029 | `ci_scope::apply`; `test_scope::apply` (spec 1533) | pass |
| 24 | 6030–6089 | collisions summary from the divergence records | copy |
| 25 | 6090–6097 | `apply_tier_filter` again; `apply_exclude_scope_filter` (`--exclude-scope`) | pass |
| 26 | 6098–6158 | Nix closure summary counts after filtering | copy |
| 27 | 6159–6201 | root override; `orphan_reason::classify_orphans_pre_emit` | pass |
| 28 | 6202–6341 | about 20 document-scope values rendered (Nix, GHC, CPE coverage) | copy |
| 29 | 6342–6548 | `ScanArtifacts` built | emit |
| 30 | 6549–6604 | output configuration; `--split` (`split::emit_split`), which returns early with the status | emit |
| 31 | 6605–end | signing setup; one `serializer.serialize` per format, written, signed | emit |

## What this says for #1484

- **The tiers still outside the interface are the Nix evaluation and closure** (steps 15 to 20). They find components, as a reader does, but are called by hand, between the passes, with their own flags and policy. They are the next candidates for the interface, as a phase of their own or as catalogers fed by the evaluated set.
- **The scan's passes are interleaved with them.** Steps 7, 8, 12, 13, 18, 19 and 23 to 27 are the cross-reader and ecosystem passes #1484 is about. The resolved phase (step 21) is a fixed point among them: it must stay after propagation (step 19) and before the scope passes (step 23).
- **Root selection happens twice before the documents.** Step 19 selects for seeding, and the builders select again. Spec 1695's mark (step 2) is read by both, which is why a resolved-phase failure is kept out of it (research R5).

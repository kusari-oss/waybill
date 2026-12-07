# What the scan command still does (FR-014)

This replaces `specs/1700-file-tier-archive-catalogers/measurements/execute-steps.md`. It is written from `scan_cmd::execute` on this branch, from `scan_fs::scan` returning (4062) to the documents being written. Line numbers are at commit `081badab`, and each call named was found by searching for it.

**Classes:**
- **copy**: values moved from the result into locals.
- **pass**: works over the whole component or relationship list.
- **enrich**: a pass that consults an external source.
- **join**: turns found data into components inside the held set, or finds by reading it (FR-002).
- **resolved**: the resolved-phase run.
- **emit**: builds and writes documents.

| # | Lines | Step | Class |
|---|---|---|---|
| 1 | 4094 | `ScanResult` destructured (now with `nix_closure`) | copy |
| 2 | 4134 | `root_selector::mark_uncontained` | pass |
| 3 | 4136 | C252 rendered | copy |
| 4 | ~4145–4230 | `--exclude-path` guard; enrichment configuration | other |
| 5 | ~4230–4370 | deps.dev licences, ClearlyDefined; `enrich_dep_graph` (4285); `deduplicate` | enrich, pass |
| 6 | 4375 | `reconcile_design_source_tiers` | pass |
| 7 | ~4395–4670 | `apply_tier_filter`; package aliases; binding context; identifiers; user metadata; supplement guard | pass, other |
| 8 | 4674–4740 | `install_reader_root_anchors`, layer digests, workspace members; `apply_scope_filter` (4740); operator-asserted conclusions; `--conclude-licenses` | pass |
| 9 | 4830–4862 | IFD note; `--nix-eval` configuration (4847) | configuration |
| 10 | 4863 | **the closure read's result** taken from `ScanResult::nix_closure` | copy |
| 11 | 4877 | `ClosureCompilers::from_closure` | derived |
| 12 | 4902 | `stack_compiler::apply` (no closure only) | pass |
| 13 | 4924 | `nhp::enrich`: Haskell versions, overlay pins, the `--nix-eval` evaluation, closure edges | pass (calls `nix`) |
| 14 | ~5130–5360 | the closure's join: `emit::components` (5151) and merge, identity, twin merge, ecosystem identity, store contents, backport identities, `closure::graph::relationships` (5355) | join |
| 15 | 5396–5450 | `closure_root_contents_verdict` (can end the scan); `fill_missing_cpes` (5425); root CPEs | pass |
| 16 | ~5450–5800 | scope propagation (5613), closure role scope, retier, boot-library edges, bootstrap scope | pass |
| 17 | 5805–5925 | closure summary, `closure::patches::attribute`; nixpkgs security declarations | pass, copy |
| 18 | 5930 | **the resolved phase** (the file tier) | resolved |
| 19 | 5945 | `lost_reader_status` | copy |
| 20 | 5962 | CI and test scope | pass |
| 21 | ~5970–6127 | collisions; `apply_tier_filter` again; `apply_exclude_scope_filter`; closure counts | pass, copy |
| 22 | 6128 | `classify_orphans_pre_emit` | pass |
| 23 | ~6140–6280 | document-scope values rendered | copy |
| 24 | 6281 | `ScanArtifacts` | emit |
| 25 | 6504 | `--split` (`emit_split`) | emit |
| 26 | 6587 | one `serializer.serialize` per format; written, signed | emit |

## What this says for #1483 item 5

- **The scan command calls no step that finds without reading what the scan holds.** What remains is passes, joins and copies.
- **The two joins are the binary tier's** (in `scan_path`, spec 1699's list) **and the closure's** (step 14). Each edits components other readers produced at a fixed point, which is why neither is a cataloger.
- **The `--nix-eval` evaluation is a pass that calls `nix`** (step 13), inside the Haskell pass. Passes as hooks would carry it with its pass.
- **The fixed points are:**
  - the resolved phase (step 18), between the propagation (16) and the scope passes (20);
  - the closure's join (14), after the Haskell pass (13).

  A pass hook interface has to name these positions, not reorder them.

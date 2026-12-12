# The group before the closure join, at `9620aa56` (T001)

All lines are in `waybill-cli/src/cli/scan_cmd.rs`. Research R1's table of 24 passes holds as written (lines, reads, writes); this file records what was checked against the code, and the corrections.

## Steps that stay in `execute` (R2), confirmed

| Lines | Step | Why it stays |
|---|---|---|
| 4161–4197 | the scan result's destructure | unpacking |
| 4204, 4206 | `archives_not_opened`, `licence_coverage.wire()` | summaries of the scan result |
| 4215–4221 | `--exclude-path` guard | configuration; edits no list (R7) |
| 4229–4247 | "scan complete" INFO lines | read only lengths, which pass 1 does not change |
| 4268–4283 | `resolve_enrich_sources`, the `--no-deps-dev` INFO line | configuration |
| 4291–4304 | the deps.dev client and source | configuration; taken back after the list (the join uses the source) |
| 4546–4572 | `TraceIntegrity` | a constant |
| 4601 | `assemble_manual_identifiers(&args)` | pure, cannot fail |
| 4939–4944 | the closure read's destructure | unpacking |
| 5026–5029 | `non_closure_compilers` | computed after the list from two written values; pass 24 changes neither |

## Confirmations

1. **No step can fail and let the scan continue (FR-010).** The group's only error paths are the eight `?` sites below. Every other fallible call degrades in place: the enrichments return degradation records; `nhp::enrich` returns `Option` with `degraded_reason`; project discovery's zero-root case WARNs and falls back. No pass is `may_fail`.
2. **`_extracted` is held, not read, after the group** (`extracted-uses.txt`, 3 lines). It is declared at 3934, read at 4588 (pass 12) and 4764 (pass 16), and dropped when `execute` returns. Its `TempDir` must outlive the resolved phase, so the state takes it and `execute` takes it back.
3. **Pass 16 needs the layer map only, but pass 12 needs the whole image** (`image_auto_identifier(_extracted.as_ref(), ..)`). Both read the `ExtractedImage` resource, so there is no `LayerPaths` and 27 new `Resource` variants.

## The eight scan-ending sites

Probed on the base debug binary (scratchpad `probe_sites.sh`, re-run in T002). Every case exits 1 and writes nothing.

| Site | Lines | Invocation (beyond `sbom scan --path <cargo tree>`) | Top line | Cause chain |
|---|---|---|---|---|
| alias conflict | 4477 | `--pkg-alias pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-b@1 --pkg-alias pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-c@1` | `--pkg-alias LHS '…' declared twice with conflicting RHS values: …` | no |
| source SBOM | 4502 | `--bind-to-source <missing>` | `failed to load --bind-to-source SBOM at <path>` | yes, 2 |
| interleaving | 4619 | `--annotator Tool:A --annotation-comment x --annotator Tool:B` | `expected --annotation-comment to immediately follow --annotator at position N; …` | no |
| metadata file | 4624 | `--metadata-file <missing>` | `failed to read --metadata-file <path>: No such file or directory (os error 2)` | **yes**, 1 |
| metadata merge | 4637 | `--creator Bot:rogue` | `creator value "Bot:rogue" has invalid type prefix "Bot"; …` | no |
| supplement load | 4681 | `--supplement-cdx <missing>` | ``loading supplement file `<path>` (see --supplement-cdx)`` | yes, 2 |
| supplement merge | 4688 | `--supplement-cdx` with a component and a `dependsOn` naming an undeclared PURL | ``merging supplement file `<path>` into scanner output`` | yes, 1 |
| `--nix-eval-system` | 4926 | `--nix-eval --nix-eval-system bogus` | ``--nix-eval-system: a nix system must be `<arch>-<os>`, got "bogus"`` | no |

**Corrections.**
- **Four sites carry a chain, not three.** `--metadata-file`'s `anyhow!(e)` keeps the I/O error as its source. The spec is corrected; `fatal_from` covers it either way.
- **The interleaving check pre-empts a lone `--annotator`.** That invocation reaches 4619, not the merge; `--creator Bot:rogue` reaches 4637.

## Suites that exercise each pass (R10)

Found by `find_suites.sh`. Each pass's list of files is saved in `sites/pass-NN-<id>.txt`.

| # | Pass | Files | # | Pass | Files |
|---|---|---|---|---|---|
| 1 | mark-uncontained | 4 | 13 | user-metadata | 2 |
| 2 | root-heuristic-warning | 1 | 14 | supplement | 6 |
| 3 | deps-dev-licences | 0 | 15 | reader-root-anchors | 2 |
| 4 | clearly-defined | 0 | 16 | layer-digest | 0 |
| 5 | deps-dev-graph | 0 | 17 | workspace-member | 2 |
| 6 | enriched-dedup | 1 | 18 | project-discovery | 5 |
| 7 | deps-dev-licences-post-graph | 0 | 19 | conclude-licenses | 2 |
| 8 | enriched-design-source-reconcile | 1 | 20 | nix-eval-config | 7 |
| 9 | early-tier-filter | 5 | 21 | closure-compilers | 2 |
| 10 | pkg-alias | 2 | 22 | stack-compiler | 12 |
| 11 | bind-to-source | 4 | 23 | nixpkgs-haskell | 4 |
| 12 | identifiers | 8 | 24 | nixpkgs-haskell-edges | 1 |

**These are a starting set, not a proof.** A search by name misses suites that pin a pass's output through committed golden documents. For example, `waybill:workspace-member` appears in many goldens. T018 adds the format and golden suites to each subset.

**Gaps found:**
- **Passes 3, 4, 5 and 7 have no binary-level test.** Every committed scan disables deps.dev or runs offline. T016's mock-server tests are their coverage.
- **Pass 16 has unit tests of its helper** (`scan_fs/mod.rs:3855–3881`) but no local scan test. The only document carrying `waybill:layer-digest` is the CI-only `image-postgres16` corpus golden. T002 adds a synthetic-image case to pin it, and the image branch of passes 11 and 12.
- **Passes 6 and 8 are found only by `cataloger_reachability.rs`,** a search of the source. Their real coverage is any golden whose components dedup or reconcile; T018 settles it.

## `PassError` and `run_passes` sites

- `passerror-sites.txt`: 50 lines. Constructions: `command_passes.rs` (3 fatal), `entry_passes.rs:370` (1 recoverable test), and the `passes.rs` tests. The derives matter at `passes.rs:824` (`assert_eq!` on a `Result`) and at `package_db/mod.rs:325` (`#[from]`, which needs `Debug` and `Error`). Nothing clones a `PassError`.
- `run-passes-sites.txt`: 18 lines, unchanged by this spec except the new `run_passes_async` call in `execute`.

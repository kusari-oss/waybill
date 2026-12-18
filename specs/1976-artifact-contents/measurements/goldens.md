# Committed documents: prediction (T002) and result (T024)

## Which documents can change

The changes are:
- **(a)** a member edge whose declared section is dev or build;
- **(b)** a cargo component's scope, where the derivation from members' typed edges differs from the reader's closure;
- **(c)** a proc-macro with evidence;
- **(d)** a `--split` document's cargo scopes, or its components and edges where a node merges two lockfiles.

**Census** (main `786364723`): 1,274 committed SBOM documents, 129 of them with `pkg:cargo` components (`waybill-cli/tests/fixtures`, gitignored `*.actual.json` excluded). Per document's tree:

| Documents | Tree | Prediction |
|---|---|---|
| `golden/{cyclonedx,spdx-2.3,spdx-3}/cargo` | `cargo/lockfile-v3` in the fixture repository (pin `891f6342`): a `Cargo.lock` with no manifest | **unchanged.** No manifest means no sections and no proc-macro evidence. The derivation from the lockfile's roots gives the reader's scopes. |
| `nix_closure_overlapping_edges` | `app` with `[dependencies] lib`, `[dev-dependencies] devlib` (#2020 case A) | **unchanged** (already right) |
| the other in-repo suites with cargo components (`file_owners`, `subject_and_reach`, `cataloger_errors`, `cataloger_selection`, `root_when_reader_lost`, `document_facts`, `component_passes`, `read_only_scan`, `pre_join_passes`, `bsi_sha512_deployable_hash`, `binary_hashes_version_files`, `binary_tier_cataloger`, `installed_tree_licences`, `pkg_alias_binding`) | written by test code; no test that commits a baseline writes `[dev-dependencies]`, `[build-dependencies]` or `proc-macro` (`grep` over `waybill-cli/tests/*.rs`: only suites without committed baselines do) | **unchanged**, unless a tree pins one package in two lockfiles and the suite writes `--split` documents. Those are checked one by one in T024. |
| corpus `rust-ripgrep` | ripgrep's members declare `[dev-dependencies]` and `[build-dependencies]` (7 manifests) | **may change**: (a) and (b). It is scanned `--offline`, so there is no metadata, hence no (c) and no below-member build kinds. |
| corpus `hpack-hs-temporal-sdk` | carries `pkg:cargo` components; its tree is not cached locally | **may change**; checked from the corpus artifact |
| corpus `nix-closure-slacklinker` | its `pkg:cargo` components come from the Nix closure tier, not the cargo reader | **unchanged** (no cargo members) |

**The check (T024):**
- every document outside "may change" is byte-identical;
- a document that changes differs only in cargo components' `scope`, C42, C62, C60 and C61, and in cargo relationship types;
- each change is traced to its tree's declarations.

## R5's inference, checked on caliptra-sw (whole document, online scan, root lockfile only)

Against `cargo tree --workspace --target all` (default features) from the root workspace:

| Today | cargo `-e normal` | build only | neither |
|---|---|---|---|
| `required` | 302 | 40 | 30 |
| `excluded` | **107** | 8 | 11 |

- **The leak is confirmed:** 30 `required` crates are reached through no member's normal or build edges, e.g. `cfg-if@0.1.10`, `ciborium`, `cms`, `coset`, `der_derive`.
- **The reverse is also present, and larger.** 107 crates are excluded (103 `development`, 4 `build`) although members reach them through normal edges. For example, `aws-lc-rs` comes through `xtask → caliptra-bitstream-downloader (git) → google-cloud-* → rustls`.
  - **Cause:** inference, from the code map's description of `cargo_bfs_closure`. The reader's name-based closure stops at nodes it cannot follow, here through a git dependency.
  - **Effect:** under-reporting what ships, which is the dangerous direction (spec 1269's guard).
  - **Fix:** the derivation walks the emitted edges, which resolve these names.

## Result (T024)

- **Regeneration:** every `WAYBILL_UPDATE_*` variable but `WAYBILL_UPDATE_C249_BASELINE` (54), full suite. `git status` afterwards: no committed document changed, as predicted for the in-repo suites.
- **Two test expectations changed**, neither a document:
  - `scan_fs::component_passes`'s pinned pass order gains `pass:cargo-scopes`;
  - `transitive_parity_cargo` counts 321 `DEPENDS_ON` edges, not 322. `clap → automod` is now `DEV_DEPENDENCY_OF`, as clap's manifest declares; the one SPDX difference between main and the branch on that fixture is exactly that edge.
- **Corpus goldens** (`rust-ripgrep`, `hpack-hs-temporal-sdk`) are checked from the corpus run with the PR.

## Corpus goldens (T027)

`public-corpus.yml` with `regen_goldens`, run 50230151724, scanned `5052d702`:
- **Prediction met:** 3 goldens changed, all `rust-ripgrep` (cdx, spdx-2.3, spdx-3). `hpack-hs-temporal-sdk` did not change.
- **`nix-closure-slacklinker`** failed in the harness's own setup (class `corpus-infra`, invariant `nix-realise`): `nix build` of the pinned output timed out after 600 s building `refinery-cli`, before waybill scanned anything. That is the same failure as PR #2048's first final run, and it is predicted unchanged (no cargo members).

**`check.py`** on ripgrep's three regenerated documents: 0 differences outside the cargo scope fields and cargo edge types, and the same dependency pairs. Its controls report all three damages.

The changes, traced to ripgrep's manifests at `0e8390a6`:
- **13 member edges** `DEPENDS_ON` → `DEV_DEPENDENCY_OF`. Each matches a `[dev-dependencies]` entry:

  | Member | Dev dependencies |
  |---|---|
  | root `Cargo.toml` | `serde`, `serde_derive`, `walkdir` |
  | `globset` | `glob`, `serde_json` |
  | `grep` | `termcolor`, `walkdir` |
  | `ignore` | `bstr`, `crossbeam-channel` |
  | `grep-matcher` | `regex` |
  | `grep-printer` | `grep-regex` |
  | `grep-searcher` | `grep-regex`, `regex` |

- **3 components** go from runtime to development: `crossbeam-channel`, `glob`, `regex`. In `Cargo.lock` only `ignore`, `globset`, `grep-matcher` and `grep-searcher` list them, each of which declares them only under `[dev-dependencies]`. They were runtime through the reader's closure leak (R5).
- **Cargo could not check this:** `cargo tree --workspace` offline failed on this clone, "no matching package named `pcre2`", because the local cache is cold for the `pcre2` feature. That is `cache-incomplete`.

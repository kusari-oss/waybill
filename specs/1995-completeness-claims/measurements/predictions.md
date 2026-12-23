# Predictions (T005), written before any source change

From main `7168698`, the census in `baselines.md` and research R1–R4.

## The suite

| Test or golden | Predicted | Resolution |
|---|---|---|
| `golden/*/gem.*` (`cdx_regression` and the format-golden tests) | C104 `complete` → `partial`, C105 gains `declared-dependencies-unresolved: 2 gem`; gem's `complete` compositions go | regenerated, checked against `contracts/wire.md` |
| `sbom_edit/full.cdx.json` and its tests | `complete` → `partial`, C105 gains `file-components-unattached: 2` | regenerated |
| the seven `partial` documents in (b) | C105 gains `file-components-unattached: <n>`; C104 unchanged | regenerated |
| `scan_vcpkg_conan_cross.rs`, `scan_vcpkg.rs`, `scan_conan.rs` | pass if their trees hold no other ecosystem's project; a cross tree with one gains an edge | per failure |
| every other test | unchanged | — |

## Corpus goldens

Change: `rust-ripgrep` (`partial`, the new code) and the eight `partial` targets in (b) (the new code). Unchanged: every other target, the pants goldens included (D1 is gem only). `nix-closure-slack-web` and `nix-closure-slacklinker` are not scanned locally; CI's regeneration decides them.

## Quality and bench

- **Quality:** the 12 targets with file-tier components gain the code; `rust-ripgrep` and `rust-zizmor` go `complete` → `partial`. Edges, depth and component counts are unchanged everywhere, and the harness gates on none of C104/C105.
- **Bench:** the `gem`, `vcpkg`, `conan` and `conan_vcpkg_cross` documents may change (D1, D3); every other fixture unchanged.

## Result (T009, T012, T015)

Full suite with all four stories: `Summary [ 206.358s] 12037 tests run: 12026 passed, 11 failed, 63 skipped`. The 11 are exactly the predicted documents' tests: the gem regression goldens in three formats (`cdx_regression_gem`, `spdx_regression`/`spdx3_regression` `gem_byte_identity`) and the seven `partial` documents of the census (`cataloger_errors`, 4 `cataloger_selection`, 2 `declared_document_rows`, `document_facts`). No test outside the predictions failed.

Regenerated with each test's own variable, for those tests only: 24 files.
- **The seven `partial` documents (21 files):** one line each, the C105 value gaining `file-components-unattached: <n>` (e.g. `declarations-unread: 1 cargo` → `file-components-unattached: 2; declarations-unread: 1 cargo`). C104 unchanged.
- **Gem (3 files):** C104 `complete` → `partial`; C105 `declared-dependencies-unresolved: 2 gem`; the gem `assemblies` record and the gems' own dependency claims lose `complete`. In SPDX 3 the gems with no dependencies now carry a `dependsOn` to `NoAssertionElement` with `completeness: noAssertion` instead of a `complete` empty list (9 relationships), and the E1 `compositions` annotation's `complete_ecosystems` goes from `["gem"]` to `[]`. That is what an uncounted ecosystem loses (spec 1992's npm case), and what `contracts/wire.md` states.

**Mispredicted:** `sbom_edit/full.cdx.json` is an input fixture the edit tests read, not a scan's output, so it does not change.

**Mispredicted at T019 (corpus):** `hpack-ogmios`, `hpack-ogmios-no-generated-cabal` and `pants-example-javascript` gain `file-components-unattached` too. The census read the corpus goldens, and these three targets' goldens are filtered to one ecosystem (`js_filter.rs`), which drops file-tier components; the emitted documents hold them (`corpus-local.md`).

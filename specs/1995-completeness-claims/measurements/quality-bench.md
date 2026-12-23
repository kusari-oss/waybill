# Quality corpus and bench (T019)

macOS arm64, 2026-12-23. Base: main `7168698`'s source (spec 1994's head scan of today, the same tree). Head: this branch. Prediction: `predictions.md`.

## Quality corpus

18 cached targets, scanned as the harness does (offline, CycloneDX, an empty `HOME`, `GOPATH` and `GOMODCACHE`). Each document was compared whole after `jq -S`, with the serial number, timestamps and waybill version masked.

| Result | Targets |
|---|---|
| **C105 gains `file-components-unattached: <n>`, C104 already `partial`** (1 changed line) | cmake-nlohmann-json, cpp-mongo, go-kubernetes, gradle-bitwarden-android, maven-guice, npm-express, pants-backend-ai, python-ansible, python-pytorch, ruby-rails |
| **C104 `complete` → `partial`**, and C105 appears with `file-components-unattached: <n>` | rust-ripgrep (7), rust-zizmor (1) |
| **Identical** | go-cobra, gradle-apache-solr, pnpm-vue-core, python-flask, uv-meilisearch-python, yarn-guac-visualizer |

- **Edges are unchanged in all 18.** The harness records C104 and gates on none of it (`xtask/src/quality/analyze.rs`: "Recorded, never gated").
- **The 12 changed targets are exactly the 12 whose file-tier components have no edge.** `gradle-apache-solr` (79 file-tier) and `uv-meilisearch-python` (1) have file-tier components, but all with edges, and are unchanged.

## Bench

The fixtures that reach changed code, scanned offline with base and head and compared whole:

| Fixture | Result |
|---|---|
| `gem` | changed as predicted: C104 `complete` → `partial`, C105 `declared-dependencies-unresolved: 2 gem`, gem's `complete` compositions go |
| `vcpkg`, `conan`, `conan_vcpkg_cross`, `cmake`, `cmake_findpackage_only`, `polyglot-monorepo` | identical (none puts a native manifest beside another ecosystem's project) |

Timing was not measured. *Inference:* the added work is one pass over the components and relationships per document.

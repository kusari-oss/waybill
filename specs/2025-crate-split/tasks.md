# Tasks: split waybill-cli into crates

## Phase 1: Principle VI (this PR)

- [x] T001 Constitution 5.0.0: Principle VI, "Crates by Responsibility", with its Sync Impact Report (FR-008)
- [x] T002 `docs/architecture/crates.md`: the layers, today's crates, where to change what, and the table the test reads (FR-001)
- [x] T003 `waybill-cli/tests/crate_layers.rs`, with its `mod` line in `it.rs` (FR-007)
- [x] T004 `measurements/mutations/mutations.py`
- [x] T005 Every other statement of the three-crate rule: CONTRIBUTING.md's principle summary, `docs/user-guide/installation.md`, `waybill-cli/Cargo.toml`'s comment
- [x] T006 `research.md`, `docs/development/spec-notes.md`

## Phase 2: prototype the OS package family

- [x] T007 Baseline on main, per FR-003, in `measurements/baseline.md` (`baseline.sh`)
- [x] T008 `waybill-catalog`: the interface items the family needs, re-exported at their old paths; `CatalogContext`'s per-reader settings and `SharedWalker`'s census call inverted (2a)
- [x] T009 The OS package family crate; its table line in `docs/architecture/crates.md` (2b)
- [x] T010 The same measurements on the branch, in `measurements/phase-2a.md` and `phase-2b.md`; the maintainer decided (2026-12-29) to continue to the thin binary

## Phases 3 to 5

- [x] T011 The cataloger interface crate (`waybill-catalog`, landed with phase 2 in #2238)
- [ ] T012 The remaining families, one per PR
  - [x] JavaScript (`waybill-javascript`, phase 3a)
  - [x] JVM (`waybill-jvm`, phase 3b)
  - [x] Go (`waybill-go`, phase 3c; `waybill-version` first)
  - [x] Nix and Haskell (`waybill-nix`, phase 3d)
  - [x] Python and Pants (`waybill-python`, phase 3e)
  - [x] CMake (`waybill-cmake`, phase 3f)
  - [x] Cargo (`waybill-cargo`, phase 3g)
  - [x] NuGet (`waybill-dotnet`, phase 3h)
  - [x] RubyGems (`waybill-ruby`, phase 3i)
  - [x] Erlang and Elixir (`waybill-beam`, phase 3j)
  - [x] Helm (`waybill-helm`, phase 3k, 1 of 7)
  - [x] Composer (`waybill-php`, phase 3k, 2 of 7)
  - [x] CocoaPods (`waybill-cocoapods`, phase 3k, 3 of 7)
  - [x] Dart (`waybill-dart`, phase 3k, 4 of 7)
  - [x] Swift Package Manager (`waybill-swift`, phase 3k, 5 of 7)
  - [x] Conan (`waybill-conan`, phase 3k, 6 of 7)
  - [x] vcpkg (`waybill-vcpkg`, phase 3k, 7 of 7)
- [ ] T013 The scanner, the document writers, the features; `waybill-cli` keeps the command line only
  - [x] The OCI registry image pull (`waybill-oci`, phase 4a)
  - [x] The definitions the scanner named in the layers above it, moved down (phase 4b); the stages it runs from `generate` move with it
  - [x] The scanner's crate, `waybill-scan`, started with the binary tier and what it names (phase 4c); it is filled a step at a time, and each step's measurement decides whether a part becomes a crate of its own
  - [x] Resolution joins `waybill-scan` (phase 4d)
  - [x] `waybill-oci` folds into `waybill-scan`, behind its `oci-registry` feature (phase 4e)
  - [x] The scan itself joins `waybill-scan`, with root selection and cross-ecosystem edges, which it runs (phase 4f)
  - [x] The document layer's crate, `waybill-sbom`, started with the cross-tier binding and the format-parity extractors, which the writers use (phase 4g)
  - [x] The document writers (`generate`) join `waybill-sbom`, with what they read from the layers above: the operator supplement, the deps.dev outcome annotation and the image source (phase 4h)
  - [ ] The features (enrichment, attestation, tracing, editing) leave `waybill-cli`, one PR each, each grouping asked first

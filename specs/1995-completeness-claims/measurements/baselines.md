# Baselines (T001–T004)

Main `7168698` (the branch's base), debug build, macOS arm64, 2026-12-23.

## Suite and CI (T001)

- Main's CI at `7168698` (`ci.yml` run 51409248165): success.
- The full suite on main's source: `Summary [ 172.467s] 12024 tests run: 12024 passed (1 slow), 63 skipped`; passing names in `tests-base.txt`.

## The probe (T002)

`probe.sh` on main gives `specify-time.md`'s rows (that file is this run's output).

## Census (T003)

Over the 448 committed CycloneDX documents under `waybill-cli/tests/**` (corpus goldens included) and the 18 quality targets scanned today.

| Shape | Where |
|---|---|
| (a) gem C115 under `complete` | `golden/cyclonedx/gem.cdx.json` (2 names). None in the corpus or quality |
| (b) file-tier components with no edge | **under `complete`:** `public_corpus/rust-ripgrep` (7), `sbom_edit/full.cdx.json` (2). **Under `partial`:** `cataloger_errors/divergent` (2); `cataloger_selection/baseline-default` (1), `baseline-no-binary-scan-all` (2), `baseline-no-binary-scan-go` (1); `declared_document_rows/archive-members` (1), `go-signals` (1); `document_facts/archive-members` (1); corpus `go-opentelemetry` (1), `haskell-aeson` (2), `haskell-language-server` (29), `maven-guice` (9), `nix-closure-slack-web` (3), `nix-closure-slacklinker` (7), `npm-express` (1), `pants-example-golang` (2). **Quality:** 12 of 18 targets, `complete` only in `rust-ripgrep` (7) and `rust-zizmor` (1) |
| (c) a vcpkg or Conan component beside another ecosystem's project | none in any committed document (no committed document holds a `pkg:vcpkg` or `pkg:conan` component); the tests `scan_vcpkg.rs`, `scan_conan.rs`, `scan_vcpkg_conan_cross.rs` scan such trees and assert on the result |
| (d) C105 `declarations-unread` naming `pip` | none |
| Bench fixtures | `gem` (the gem golden's source family), `vcpkg`, `conan`, `conan_vcpkg_cross`, `cmake*`: their documents are compared at T019 |

Counted with real edges: named in another component's `dependsOn`, or a non-empty `dependsOn` of its own. Positive control: the same count finds the probe's `cargo-scripts` (2).

## Tests that pin the changed behaviour (T004)

- **Gem:** `cdx_regression.rs` and the format goldens for the `gem` case (`golden/{cyclonedx,spdx-2.3,spdx-3}/gem.*`).
- **File-tier:** the tests owning the documents in (b): `cataloger_errors.rs`, `cataloger_selection.rs`, `declared_document_rows.rs`, `catalog_facts_byte_identity.rs`/`document_facts`, `sbom_edit.rs`.
- **vcpkg/Conan:** `scan_vcpkg.rs`, `scan_conan.rs`, `scan_vcpkg_conan_cross.rs`; `orphan_reason.rs` unit tests asserting `foreign-build-system` on synthetic components (unchanged: they build components directly).

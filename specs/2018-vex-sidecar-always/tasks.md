# Tasks: spec 2018, VEX statements always go to the OpenVEX sidecar

Verification is linear (`docs/development/verify.md`): this list holds the spec's own work only. `make verify-local` and `make verify-pr` run on the committed head, and their results go in the PR body.

## Phase 1: Tests first (fail on main)

- [X] T001 [US1] Tests for a CycloneDX-only scan with statements: no `vulnerabilities` key, a sidecar written, one `exploitability-statement` reference resolving to it with its SHA-256; `--output openvex=` accepted with CycloneDX only; no reference and no sidecar without statements. In `waybill-cli/tests/nix_closure_backport_vex.rs` (the Nix stub) and `cli/scan_cmd.rs` unit tests.
- [X] T002 [US2] The claim-equality test: head sidecar claims equal main's CycloneDX claims for the backport and declaration fixtures (`nix_closure_backport_vex.rs`, `nixpkgs_declarations.rs`).

## Phase 2: Implementation

- [X] T003 [US1] D1, D8: remove `vulnerabilities` and its mapping from `generate/cyclonedx/{builder.rs,vex.rs,mod.rs}`; move the claim tests to `generate/openvex`.
- [X] T004 [US1] D2: `cyclonedx-json` in `OPENVEX_EMITTING_FORMATS` after the SPDX ids; `--output openvex=` with any format; CycloneDX's serializer returns the sidecar artifact (`cli/scan_cmd.rs`, `generate/cyclonedx/mod.rs`).
- [X] T005 [US1] D3: the reference, from `openvex::sidecar_reference` and the sidecar bytes (its SHA-256 kept under `--no-hashes`, as SPDX 2.3's); `--split` per group.
- [X] T006 [US3] D5: `remove_openvex_references` for CycloneDX (`edit/cdx.rs`), with tests.
- [X] T007 D6: `f1_cdx` reads the reference (`parity/extractors/cdx.rs`).
- [X] T008 D7: the corpus harness's `openvex.json` golden (`tests/corpus_harness_195/{harness.rs,layer2_golden.rs}`), masking D3's hash, with a masking test.
- [X] T009 Retarget the existing tests that read CycloneDX `vulnerabilities` from scan output (`closure_vex_subject.rs`, `closure_runtime_scope.rs`, `nix_allow_ifd.rs`, `common/endpoints.rs`, `builder.rs` top-level test).

## Phase 3: Goldens, docs, record

- [X] T010 Predictions in `measurements/predictions.md`, then remove the empty key from the committed goldens and run the suite; every other failure is checked against the predictions.
- [X] T011 Docs: mapping doc F1 and C193 rows; `docs/architecture/enrichment.md`; `docs/reference/nix-evaluation.md` "Where the VEX appears"; `docs/user-guide/cli-reference.md` (sidecar, backports); `docs/user-guide/sbom-edit.md`; CHANGELOG (Changed, breaking for CycloneDX consumers of `vulnerabilities[]`); spec-notes; spec 1068 marked as reversed by this spec at FR-001.
- [X] T012 Mutations: `measurements/mutations/mutations.py` at the decision points.
- [X] T013 Follow-up issue: `sbom enrich --vex-overrides` still writes CycloneDX `vulnerabilities[]` (`agent-queue`).
- [X] T014 `measurements/after.md`, `head.txt`; commit.

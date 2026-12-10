# Baseline changes (spec 1712)

## US1 (T007–T012): SHA-512 on file components

### Found at implementation: two more sites that hash a component's own file

Research R1 listed five sites; there are seven. Both extra classes are covered by FR-001 as written ("every component that is a file waybill hashes itself"):

- **R13, pants shell scripts** (`pants_shell/component_emit.rs`): `pkg:generic/<script>@<sha256 prefix>`, tier `source`.
  - They gain the SHA-512 from the same read.
  - They get **no BSI placement**: a script in a source tree is not a deployable file.
  - None occurs in any committed baseline, corpus golden or the SDK, so this changes no expected output.
- **R14, the artifact walker** (`scan_fs/walker.rs`, milestone 003): a `.whl`, `.deb`, `.jar`, `.tgz` and so on, identified as a package (`pkg:pypi/…`, `pkg:npm/…`).
  - Its SHA-256 is that artifact file's, which is the TR's own "package distributed as an archive file". It gains the SHA-512 from the same read.
  - It is marked with the internal, never-emitted `waybill:deployable-artifact`, so the profile can place it (`generate::bsi`).
  - Trace mode shares the walker. It reads only `HashedArtifact.hash`, so trace output is unchanged.
  - Measured: 0 such components on the SDK and in the corpus. A positive control (a `.whl` on disk) produced one.

### T011, before any regeneration

`cargo nextest run --workspace --no-fail-fast` with no update variable: 10,739 tests run, 149 failed attempts (nextest retries each failure once).
- **Expected:** all failures are in suites whose baselines `baselines-predicted.tsv` lists, plus this spec's own baseline tests, except the two below.
- **Not predicted, both by design (R13, R14):**
  - `scan_fs::tests::scan_picks_up_cargo_crate_filenames` asserted one hash on an artifact component; it now checks SHA-256 and SHA-512 and the internal marker.
  - `pants_shell_reader::us1_glob_sources_expands_to_3_components` counted every hash value as a SHA-256; it now counts SHA-256s.
  - Plus `pants_shell::component_emit::tests::script_happy_path_shell_source`, updated with the code (R13).

### T012, after regenerating

Nineteen suites were regenerated, each through its own variable:
- the 12 from spec 1711, without `pkg_alias_binding` (its normalizer strips hashes);
- `catalog_facts_byte_identity` and `gradle_options_context` (`WAYBILL_UPDATE_CATALOG_FACTS_BASELINE`);
- `cataloger_errors`, `five_readers`, `last_four_readers`, `nix_closure_cataloger`, `post_move_reader_fixes`;
- `binary_hashes_version_files`.

Each passes again without the variable.

`check_sha512_churn.py df5ecc20 baselines-predicted.tsv` over the 413 changed JSON baselines (`churn-us1.txt`):
- **410 of 410 predicted files changed**, each by exactly its predicted number of SHA-512 entries, with everything else equal.
- **3 more changed, not predicted:** `last_four_readers/helm-chart-subcharts.{cdx,spdx,spdx3}.json`, one SHA-512 each, everything else equal. The component is `pkg:npm/waybill-fixture-packed@0.2.0` from `charts/waybill-fixture-packed-0.2.0.tgz`: the artifact walker's (R14), which `predict_sha512.py` could not recognise at the base. Its internal marker is not emitted (0 occurrences).
- **Predicted unchanged and unchanged:** the 6 files in `baselines-predicted-unchanged.tsv` (normalizers strip hashes; `sbom edit` inputs).
- **Digest baseline** `os_readers_on_trait/rpm.sha256`: changed, as predicted. Its documents were dumped at the base (a worktree at `df5ecc20`) and on the branch, with a temporary patch to `case_with` (restored with `cp`, `cmp` clean). Each format gained exactly 1 SHA-512, everything else equal and the warnings identical. `go-binary-real.sha256`: unchanged, as predicted.

## US2 (T013–T018): the BSI placement under `--profile bsi-tr-03183`

This spec's own baselines were regenerated after US2 and compared with the base-state copies saved before any production change:
- **Without the profile:** each document differs from its base only by SHA-512 entries, exactly as predicted. Per format: `files_all_kinds` 8, `files_copies` 1, `files_odd_paths` 3, `lockfile_sha512` 0, `no_file_components` 0. Everything else is equal.
- **With the profile:** status 0 and no `error:` line for all five trees, where the base had `error: unexpected argument '--profile' found`, status 2. Each profile document equals the same tree's no-profile document once the placement and C262 are removed:
  - CycloneDX: `distribution` references carrying a SHA-512, and `bsi:component:filename`;
  - SPDX 3: `hasDistributionArtifact` relationships and their files;
  - C262 everywhere.
  - Checking `lockfile_sha512` first reported a difference. It came from my comparator: the npm component already carries the lockfile's own `distribution` reference (its registry URL), unchanged by the profile, and the first comparator removed every `distribution`. Removing only references with a SHA-512, as the profile writes them, gives equality.
- **Placement counts,** pinned by `s1712_us2_profile_places_each_file_components_hash`:
  - `files_all_kinds`: 8 CycloneDX references, 7 SPDX 3 files (the file-tier file gets none);
  - `files_copies`: 1 reference, with `url` `opt/waybill-fixture/lib/libwaybill-fixture-c-copy.so.1`;
  - `files_odd_paths`: 3 references, with `url`s `…/with%20space/libwaybill-fixture-p%2541ct.so.1`, `…/waybill-fixture-bundle.tar` and `…/waybill-fixture-bundle.tar!/inner/libwaybill-fixture-inner.so.1`.

  All as predicted.
- **Schema validation:** profile output validates against CycloneDX 1.6 and 1.7 and passes `spdx3-validate` (the validator is installed; the skip marker did not print).
- **Manual check** on a mixed tree (a library, a static library, a `.whl` and a file-tier file): the artifact walker's `pkg:pypi` component is placed as a package (R14). Its SPDX 3 file is named by the wheel, and its CycloneDX `url` is `dist/waybill_fixture-1.0.0-py3-none-any.whl`.

## Corpus (T021, SC-004, SC-005)

Run `48422149207` (`public-corpus.yml`, `regen_goldens=true`), `scanned commit: c43139eddffe0ea69db1c39dfb570e53456f2007`, the branch head. Artifact `corpus-goldens-regen`: 88 files (28 targets × 3 formats, 2 `recall-truth.json`, 1 README).

- **49 files byte-identical:** the 15 targets without file components (45 documents), the two `recall-truth.json` and the README.
- **39 files changed:** the 13 predicted targets × 3 formats. With every SHA-512 removed, each equals the committed golden, and each gained exactly the predicted count: `image-postgres16` 119, `haskell-language-server` 29, `maven-guice` 13, `nix-closure-slacklinker` 7, `rust-ripgrep` 7, `nix-closure-slack-web` 3, `haskell-aeson` 2, `pants-example-golang` 2, and 1 each for `go-opentelemetry`, `npm-express`, `pants-example-django`, `pants-example-jvm` and `pants-example-python`. 187 per format. 0 mismatches.
- The 39 were committed. The I17 golden matrix then passes on `image-postgres16` (`corpus_harness_self_tests`: 179 of 179).

**Schema validation.** `public-corpus.yml` does not validate schemas, so this was done by hand:
- **CycloneDX:** the 13 changed goldens were checked against the official CycloneDX 1.6 schema, with the real `spdx.schema.json`. 12 are valid. `image-postgres16` fails 5 `licenses` `oneOf` checks, because it uses the license ids `SMAIL-GPL` and `Artistic-dist`, which are absent from CycloneDX 1.6's bundled SPDX license list (1.7's has them). **This predates the spec:** the golden at the base `df5ecc20` fails the same 5. The test suite's validator (`tests/common/cdx_schema.rs`) stubs `spdx.schema.json`, so it cannot see this. Not fixed here; reported.
- **SPDX 3:** the committed goldens are masked (`<masked>` inside IRIs and `creationInfo`), so `spdx3-validate` 0.0.5 rejects them as stored, at the base as on the branch. Replacing `<masked>` with a token still leaves masked fields that violate the schema (`creationInfo: 'MASKED' does not match '^_:.+'`). Each of the 13 was therefore validated both at the base (`df5ecc20`) and on the branch after the same substitution. The validator's output, with file names normalised and lines sorted, is **identical for 13 of 13**: the SHA-512 entries add no violation. The unmasked SDK documents validate cleanly (`sdk-after.md`), and this spec's test validates profile output with `spdx3-validate`.

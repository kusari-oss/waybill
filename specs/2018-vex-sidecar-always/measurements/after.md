# After: spec 2018, measured

`base.txt` is main (`cff375610`); `head.txt` is this branch, the same commands with the head binary. The checks the scripts run (`make verify-local`, `make verify-pr`) are reported in the PR body, not here: a file committed after them would be a new head they did not check (`docs/development/verify.md`).

## Without statements (`base.txt`, `head.txt`)

| | main | head |
|---|---|---|
| A CycloneDX-only scan | `"vulnerabilities": []`, 9 top-level keys | no `vulnerabilities`, 8 keys |
| `--output openvex=` with CycloneDX only | exit 1 | exit 0; no sidecar, since there are no statements |
| All three formats | no sidecar | no sidecar |

## With statements (the Nix-stub tests, no `nix` needed)

- **SC-002, main against head:** the ignored control `nix_closure_backport_vex::mains_cyclonedx_claims_are_the_heads_sidecar_claims`, run with `WAYBILL_VEX_SIDECAR_MAIN_BIN` set to main's binary, passes for the backport closure and the same closure with a nixpkgs declaration. Main's CycloneDX `vulnerabilities[]` claims, as (component, CVE, status), equal the head's CycloneDX-only sidecar claims. Its controls: main carried claims, and wrote no sidecar.
  `PASS [   0.907s] (1/1) waybill::it nix_closure_backport_vex::mains_cyclonedx_claims_are_the_heads_sidecar_claims`
- **US1, US2:**
  - A CycloneDX-only scan writes `app.openvex.json` beside `app.cdx.json`, holding the statements a three-format scan writes.
  - The document's one `exploitability-statement` reference resolves to it and carries its SHA-256.
  - `--output openvex=vex/w.openvex.json` moves it, and the reference follows (`vex/w.openvex.json`).
- **The real-Nix test** (`nixpkgs_declarations::every_sidecar_statement_is_a_graded_vex_statement`, `nix` on this Mac): the CycloneDX-only scan writes no `vulnerabilities` and a sidecar whose statements each carry an evidence grade.
- **Near tests:**
  - 193 unit tests: `cyclonedx::vex`, `openvex`, `edit::`, `scan_cmd` sidecar, `parity`, builder;
  - 123 integration tests: the VEX files;
  - 205 corpus-harness tests, including the two masking tests.

  All passed.

## Against the predictions (`predictions.md`)

- **Census corrected before any golden changed:** 428 committed goldens carry `"vulnerabilities": []`, not 440. The first census walked the working tree and counted 12 git-ignored `*.actual.json` leftovers. The key was removed from the 428 as text: all 428 were written `,\n  "vulnerabilities": []`.
- **Not predicted (build):** `DocumentGraph::retained_main_module_purls` was read only by the removed CycloneDX VEX code. The compiler's dead-field warning found it, and it was removed.
- **Not predicted (the first two `make verify-local` runs, each fixed in its own commit):**
  - `scan_cmd::tests::default_format_is_cyclonedx_when_no_flag_given` expected an empty override map. A default CycloneDX run now plans the sidecar's path (`waybill.openvex.json`), which is written only when there are statements. My earlier run of the `scan_cmd` tests filtered on `openvex|sidecar` and missed it.
  - `os_readers_on_trait`'s two `*.sha256` baselines (`rpm`, `go-binary-real`) hold each document's hash, not its JSON, so the text edit could not reach them. Regenerated with `WAYBILL_UPDATE_OS_READERS_BASELINE=1` for those two tests only; only their `cdx.json` line changed.
  - `mapping_doc_bidirectional::reverse_every_universal_parity_row_has_at_least_one_emitted_value` requires each all-formats row to be emitted by its 9 ecosystem fixtures. F1 passed on main only because every document carried an empty `vulnerabilities`. The maintainer decided (2026-12-26) to skip F1 by name, with the reason in the test.
- **Not predicted (after the regeneration run's goldens were installed):** `cdx_validity::s1968_every_committed_cyclonedx_document_validates` validates the committed corpus goldens against the CycloneDX schema. The reference's masked hash, `"<masked>"`, is not a valid hash. The test now turns it into a valid one before validating, as it already did for a masked `timestamp`, for `exploitability-statement` references only.
- **Found by the signed review (not predicted):**
  - I had changed the corpus drift message from `N of 3 formats drifted for <target>` to `N of the documents drifted`.
  - `docs/development/refreshing-corpus-goldens.md` step 10 tells maintainers to expect the old text, and `public-corpus.yml`'s summary parses it with `[0-9]+ of 3 formats drifted for …`.
  - The message is now `N of M formats drifted for <target>`, with M 3, or 4 for a target with a sidecar.
  - The workflow regex accepts 3 or 4, and the doc notes that the component-rename mutation reports `3 of 4` on the Nix-closure targets.
- **Corpus regeneration run 52042829308** (on `22f0d98a2`, Linux, real Nix):
  - It changed exactly the predicted files: the 5 Nix-closure `cdx.json`, and a new `openvex.json` for each.
  - Each sidecar holds as many statements as main's CycloneDX entries: 15, 22, 15, 18, 21.
  - Each `cdx.json` equals main's once the key and the reference are removed.
  - No other golden changed. Installed in `9a1b3cfa2`.
- **The corpus, on this Mac (`scripts/corpus-diff-local.sh` against main):**
  - Every covered target's `cdx.json` equals main's once main's `vulnerabilities` and the head's `exploitability-statement` reference are removed.
  - Its SPDX goldens are identical.
  - The two Nix-closure targets this Mac scans (`moat`, `shellcheck`; the darwin closure, so not the Linux goldens' counts) wrote `openvex.json` with 20 statements each, as many as main's CycloneDX entries (20 each).
- **The quality corpus and the fixtures:**
  - The 18 quality documents equal main's apart from `serialNumber` and `metadata.timestamp`, which change every run.
  - The fixture diff reports `keys ['vulnerabilities']` and nothing else for all 685 directories.
- **Not predicted (scope):**
  - Keyless signing and `sbom edit` already write top-level CycloneDX `externalReferences` (`attestation`, `bom`), so the reference is appended to them, and the edit's removal keeps them.
  - Parity F1 for CycloneDX dropped its "C193 alone" clause. Both formats now write a reference under the same condition (D6, amended).

# Committed documents (T023)

## Test baselines

The full suite (`cargo nextest run --workspace`, 11,685 passed, 0 failed) needed no baseline regenerated. The only tests changed by design are the Go unit tests in `golang/legacy.rs` (T015, research R6):

- `detect_license_priority_license_beats_license_md` → `detect_license_two_plain_named_files_give_none`;
- `detect_license_returns_empty_when_no_spdx_header` → `detect_license_text_without_header_is_a_licence_ref`;
- `detect_license_returns_empty_for_unparseable_header` → `detect_license_unparseable_header_is_a_licence_ref`;
- `detect_license_caps_read_at_4kb`: now a `LicenseRef`;
- `build_main_module_entry_populates_license_when_license_file_has_spdx_header` → `attach_module_licence_sets_licence_and_its_file`, since the caller now attaches.

Nine Go document tests failed once, when the suite shared one deps.dev cache. That came from the test set-up, not from a changed document (`deps_dev_writers.md`).

## Corpus goldens, locally

`scripts/corpus-diff-local.sh` (working tree against the merge base `370828c7b`, macOS) lists exactly the predicted files: `go-cobra`, `go-opentelemetry` and `pants-example-golang`, each `cdx.json`, `spdx-2.3.json` and `spdx-3.json`. Not covered here (CI checks them): the three hpack and three Nix closure targets.

`check.py`'s comparison, run on the two local outputs, passes all 9: nothing differs outside the root module's licence fields, and each module gained a declared licence.

| Target | Root module's licence file | Declared licence |
|---|---|---|
| go-opentelemetry | `LICENSE` | `Apache-2.0` (exact text), `url` `LICENSE` |
| pants-example-golang | `LICENSE` | `Apache-2.0` (exact text), `url` `LICENSE` |
| go-cobra | `LICENSE.txt` | `LicenseRef-LY2ABOJ3XMEZ5A7F` with the file's text, `url` `LICENSE.txt` |

go-cobra's file is the Apache-2.0 terms without the closing `END OF TERMS AND CONDITIONS` line and appendix. Spec 1977's identification accepts only a known licence's exact body, so the file is a `LicenseRef` carrying its text, as the rule says (FR-008). Recognising a truncated body would be a change to spec 1977's matcher, not part of this spec.

## Corpus goldens, regenerated (T027)

`public-corpus.yml` with `regen_goldens` on the branch head `02ff8cdd1` (run 50422750083, Linux) produced 87 goldens, the same set as committed. Exactly the 9 predicted files differ; they are committed. `check.py --controls` reports all three damages and passes the undamaged copy. `check.py` reports 9 changed files, 0 with unpredicted differences, 0 predicted but unchanged. The licences match the local run: go-opentelemetry and pants-example-golang `Apache-2.0`, go-cobra `LicenseRef-LY2ABOJ3XMEZ5A7F`, each with its file as `url`.

The quality corpus on the same head (run 50422753478): 18 of 18 in band, go-cobra 7.30, go-kubernetes 6.74, as `after.md` predicted.

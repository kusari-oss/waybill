# Predictions (spec 1713, written before any production change)

Baselines were saved at the base `2fce5c36` with only the test file added (`tests/fixtures/installed_tree_licences/`, 13 scans × 5 files; copy kept outside the repository for comparison).

`LicenseRef-<X>` below means `LicenseRef-` plus 16 base32 characters of SHA-256 of the file's bytes (R5). Identical bytes give the same reference.

**A change found while writing these.** A licence directory whose single matching package already has a licence (FR-008) is reported in C264 with the new reason `already-licensed`, not left out. FR-009 and the data model are updated to match (T006).

## This spec's trees

| Scan | Predicted change from base |
|---|---|
| `doc_text` | `waybill-fixture-a`: `LicenseRef-<A>` and `LicenseRef-<N>` (its `LICENSE` and `NOTICE`, path order). `-b`: `LicenseRef-<B>`. `-e`: `LicenseRef-<A>` (same text as a's `LICENSE`, so one reference). CycloneDX: each with `name`, `text`, `url`, `declared`. SPDX 2.3: 3 `hasExtractedLicensingInfos` carrying the texts; `licenseDeclared` for a = `LicenseRef-<A> AND LicenseRef-<N>`. SPDX 3: 3 `CustomLicense`s with the texts. C263 on all three. C264 `{"attached":3,"unattributed":[]}`. |
| `doc_text.concluded` | As `doc_text`, plus each added licence copied to concluded with `waybill:license-concluded-source = operator-asserted` (existing behaviour). |
| `doc_text.bsi` | As `doc_text`, plus the existing C262 `bsi-tr-03183`. **No** concluded licence (clarification 2). |
| `doc_ids` | `-h`: `MIT` (an `id`, with `url`). `-d`: `Apache-2.0` (DEP-5). `-x`: `LicenseRef-<X>` (invalid header, so text). C264 `attached` 3. |
| `doc_unmatched` | No component changes. C264 `{"attached":0,"unattributed":[…]}` with 5 entries, sorted by path: `share/doc/NOTICES.txt` `not-in-a-package-directory`; `share/doc/waybill-fixture-big/LICENSE` `over-size-limit`; `share/doc/waybill-fixture-dup/LICENSE` `several-components`; `share/doc/waybill-fixture-proj/LICENSE` `no-component`; `share/doc/waybill-fixture-u/LICENSE` `not-utf8`. |
| `doc_prefix` | `pkg:generic/waybill-fixture-z@2.0.0` (pkg-config, `lib/sysdeps`): `LicenseRef-<B>`. `pkg:pypi/waybill-fixture-z@1.0.0`: unchanged. `pkg:generic/waybill-fixture-c@1.0.0`: `LicenseRef-<A>` from `share/doc/Waybill-Fixture-C/LICENSE` (letter case only). C264 `attached` 2. |
| `doc_already` | `waybill-fixture-pkg` keeps `MIT`, gains no C263. C264 `{"attached":0,"unattributed":[{"path":"share/doc/waybill-fixture-pkg/LICENSE","reason":"already-licensed"}]}`. |
| `doc_dpkg` | **Byte-identical.** Both `copyright` files are claimed: one as found, one after resolving the symlinked directory. No licence file is found, so there is no C264. (Corrected at T026: the walker reports the linked directory's file under its real path, so both are claimed as found; `base.md`.) |
| `brew_forms` | `-string` `MIT`; `-anyof` `LGPL-3.0-or-later OR GPL-2.0-or-later`; `-allof` `MIT AND BSD-3-Clause`; `-nested` `(GPL-2.0-or-later OR LGPL-3.0-or-later) AND BSD-2-Clause AND (CC0-1.0 OR MIT)`; `-with` `GPL-3.0-or-later WITH GCC-exception-3.1`; `-enum` `HPND-export2-US`. `-symbol`, `-block`: none. `-none`: none. `-norb` (no `.brew`): its entry byte-identical. C264 `{"attached":0,"homebrew":{"absent":1,"read":9,"unread":[{"formula":"waybill-fixture-block","reason":"unsupported-form"},{"formula":"waybill-fixture-symbol","reason":"unsupported-form"}]},"unattributed":[]}`. The CycloneDX 1.6 document is expected to be **invalid** because of `HPND-export2-US` (#1928). That is recorded, not asserted valid. |
| `therock_root` | Root `pkg:generic/rocm@9.9.0a20260101` (name `rocm`), `{"confidence":0.95,"heuristic":"therock-release"}`. A `vcs` reference `git+https://github.com/ROCm/TheRock@1111…`. A dependency `rocm` → `therock@1111…`. The placeholder root `waybill-fixture-root@0.0.0` is gone. No other component changes. |
| `therock_root.named` | Root from `--root-name waybill-fixture-root`, as at base. `rocm@9.9.0a20260101` is present as a library with `waybill:demoted-from-main-module`, a `vcs` reference and its dependency on TheRock. |
| `therock_nested` | **Byte-identical**: the manifest is below the scan root. |
| `no_inputs` | **Byte-identical.** |

## Repository-wide

- **Committed baselines:** 0 change outside this spec's directory (R11: no fixture has a `share/doc` file, a `.brew/*.rb` or a TheRock manifest at its scan root). Spec 1705's `rocm_versions_graph` and `llvm_runtime_ownership` are unchanged.
  - **Failed (T028): 51 files in 19 scans changed outside this spec.** The new reader reads OS claims, so it is listed wherever the readers of claims are: C255 and the graph-completeness reason when a claiming reader is lost, and C256's `ran` list under a selection. I did not predict this. `goldens.md` has the list and the check.
- **Corpus:** 0 goldens change. `image-postgres16`'s 142 `usr/share/doc` licence files are all claimed after resolving symlinks (`base.md` T003). No other target has these inputs, and every target names its root.

## SDK (`attribution_predicted.txt`)

- **35 package components gain licences:** 36 licence entries. 35 are text (`LicenseRef-`), and 1 is `MIT` from a header (`rocshmem`). `mpfr` gets 2 entries (`COPYING`, `COPYING.LESSER`).
- **C264 `attached` 35.** `unattributed` has 21 file entries: 20 `no-component` (the files of the 19 project-name directories) and 1 `not-in-a-package-directory` (`share/doc/NOTICES.txt`).
- **Root** `pkg:generic/rocm@7.14.0a20260612`, with a `vcs` reference to TheRock `4230b2b5…` and a dependency on it.
- **No other component changes** (checked in T023 by removing the added licences, C263, C264 and the root change).
- **Sizes** are measured, not predicted (SC-006). Rough expectation: about +110 KB of text per format at most (`base.md`: 109,182 bytes in the attached and unattached directories together; only attached text is carried).

## Homebrew host

On `/opt/homebrew/Cellar`, the reader's per-form results equal `homebrew_census.txt`: 136 single-string, 17 + 13 list forms, 3 `with:`, 5 absent. 0 are `unsupported-form`.

**Result (T015): failed on one count.** 174 read, 5 absent, 168 licensed, and **1** `unsupported-form`: `fontconfig`, whose multi-line `all_of` list holds `:public_domain`. The census classified stanzas by their first line only. The reader's answer is the contract's (`homebrew_host.txt`).

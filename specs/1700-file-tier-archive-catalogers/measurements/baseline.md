# Baselines (FR-006)

Written by `waybill-cli/tests/file_tier_archive_catalogers.rs` at the base source (`WAYBILL_UPDATE_FILE_TIER_BASELINE=1`), then re-run without the switch (25 of 25 passed). `tar-top-orphan`, `no-binary-scan-all-tar-top` and `no-scratch` were added and saved the same way, still at the base source, and the rest of the file's tests were added later. Each tree is scanned three times and must give identical output, and the three formats must hold the same packages.

**Masks**: the scan root (real and given spelling), the archive scratch directory (`waybill-archives-…`), and the fields `mask_nondeterministic` masks; `metadata.tools` is removed. **Run conditions**: `--offline`, `--no-deep-hash`, a temporary `HOME`, `PATH` set to an empty directory, a fixed timestamp, the placeholder version, `--root-name waybill-fixture-root`. None of the 113 saved files (22 scanned trees × 5, the `repo report` output, the invalid-flag error and status) holds a host path (searched for `/var/folders`, `/private/`, `/Users/`, `/tmp/`, `waybill-archives-`).

| Tree | Flags | What it shows |
|---|---|---|
| `inventory-off` | `--file-inventory off` | no file-tier component |
| `inventory-orphan` | `orphan` | the unclaimed script; not the binary the binary tier reports; not `build/` or `node_modules/` |
| `inventory-full` | `full` | the binary too (no de-duplication) |
| `inventory-source-tree` | `source-tree` | the `.py` and `.rs` files |
| `inventory-source-tree-restricted` | `source-tree`, shapes `py` | the `.py` file only; C156 |
| `tar-members` | `off` | the member's manifest and binary, merged with `<archive>!/` paths |
| `tar-members-orphan` | `orphan` | also the member's script, from the member's file tier (D6) |
| `tar-members-full` | `full` | the member's binary from both tiers |
| `tar-over-bytes`, `tar-over-members`, `tar-budget-zero` | budgets | C252 `over-budget` |
| `tar-nested` | default | a tar in a tar, both opened |
| `tar-nested-too-deep` | `--archive-max-depth 1` | C252 `nesting-depth` for the inner tar |
| `tar-top-orphan` | `orphan` | the tar outside `dist/`, opened |
| `test-inputs-orphan` | `orphan` | the test-input binary skipped (C223), not reported by the file tier |
| `test-inputs-full` | `full` | the same binary reported by the file tier |
| `root-excluded-orphan` | `--exclude-path <root>` | no file-tier component |
| `rootfs-orphan` | `--image` of a `docker save` tarball | `build/` inventoried (`skip_build_dirs` false) |
| `no-binary-scan-all-tar` | `--no-binary-scan=all` | no archive found, no C252; the tar under `dist/` not walked |
| `no-binary-scan-all-tar-top` | `--no-binary-scan=all` | the file tier reports the tar itself |
| `no-package-db-tar` | `--no-package-db` | no archive found, no C252 |
| `tar-members.repo-report.txt` | `repo report` | unchanged by construction |
| `invalid-flag-pair.{stderr,status}.txt` | `orphan` with shapes `py` | the error text and status 1 |

Two tests check what the trees show on the documents themselves: `the_modes_report_what_they_should` and `an_archive_members_file_tier_runs_against_the_members_own_components`.

No scan printed a warning. Every exit status is 0, except the invalid flag pair (1).

## Committed documents that exercise either part (FR-005 / T007)

Outside this spec's directory:
- 39 committed documents carry file-tier components (C91): `public_corpus` 13, `os_readers_on_trait` 8, `catalog_facts` 6, `binary_tier_cataloger` 6, `five_readers` 2, `sbom_edit` 1, `post_move_reader_fixes` 1, `golden` 1, `cataloger_errors` 1.
- 19 carry C252: `os_readers_on_trait` 15, `public_corpus` 3, `cataloger_errors` 1.

The default `--file-inventory` is `orphan`, so every scan in the test suite runs the file tier. Each of these is predicted unchanged.

Reusable trees: spec 1683's archive builders are `tests/common/archives.rs` (`tar`, `gzip`, `file`), and the `--image` builder is `tests/common/synthetic_image.rs`. Both are used here.

## `no-scratch`

`losses.md` showed that `TMPDIR` set to a read-only directory leaves exactly one warning, the descent's. Its baseline is added beside the others.

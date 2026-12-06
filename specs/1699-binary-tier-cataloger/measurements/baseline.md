# Baselines (FR-005, FR-006)

Saved at the base commit by `WAYBILL_UPDATE_BINARY_TIER_BASELINE=1 cargo nextest run -p waybill --test binary_tier_cataloger`, then re-run without the variable: 19 tests, 19 passed. Each tree is scanned three times with identical results; the three formats hold the same packages. A baseline is five files: three masked documents, the WARN lines as a sorted set, and the exit status.

| Tree | Shows |
|---|---|
| `elf` | a program that needs a library, and the library, unowned: two file components, a linkage component |
| `elf-dpkg-owned` | the same with a dpkg database owning a third binary: no file component for the owned one |
| `hard-linked-owned` | a second name (hard link) for the owned binary: owned by file identity, the same components as `elf-dpkg-owned` |
| `go-binary` | BuildInfo modules |
| `rust-binary` | an embedded dependency list: two crates and the file |
| `python-record-owned` | a native library a `RECORD` lists: nested under its package, C230 `{"analysed":1,"identified":0}` |
| `installed-c-library` | a pkg-config record and CMake version file joined to the library's binary |
| `tar-with-binary` | the archive's component and the binary inside it |
| `symlinked-binary` | a link to a library beside it (spec 1681): one component for the file |
| `test-input-dir`, `test-input-dir-included` | a binary under a test-input directory, skipped (row `…skipped-test-inputs=1`) and, with `--include-test-binaries`, reported |
| `no-binary-scan-go`, `no-binary-scan-all` | the two modes |
| `no-package-db` | the readers switched off |
| `no-binary` | no compiled file |
| `lost-claimer`, `lost-claimer-no-binary`, `lost-claimer-no-binary-scan-all` | a dpkg database that cannot be read, beside binaries, beside none, and with `--no-binary-scan=all` |
| `elf.repo-report.txt` | `repo report` on the `elf` tree, without its volatile fields |

Masks: the scan root is `<root>`; an archive scratch directory is `<archives>`.

## Committed documents with binary-tier components

Every tree above except `no-binary`, `no-package-db` and the two `…-all` trees. Earlier specs' baselines and format goldens with binary-tier components are covered by their own tests, all of which run in the gate; none is predicted to change except those below.

## Committed documents that record a reader as having run without an input

Each gains an entry for the binary tier (`predictions.md`).

| Files | Lost reader | Recorded today |
|---|---|---|
| `os_readers_on_trait/unreadable-dpkg-after`, `-alone-after`, `-project-after` | dpkg | go_binary, maven |
| `os_readers_on_trait/unreadable-dpkg-no-go-after` (`--no-binary-scan=go`) | dpkg | maven |
| `os_readers_on_trait/unreadable-apk-after`, `-opkg-after` | apk, opkg | go_binary, maven |
| `os_readers_on_trait/unreadable-rpm-after`, `berkeley-rpm-after` | rpm | go_binary, maven |
| format goldens `golden/{cyclonedx,spdx-2.3,spdx-3}/rpm.*` (a Berkeley DB rpm database) | rpm | go_binary, maven |
| this spec's `lost-claimer`, `lost-claimer-no-binary` | dpkg | go_binary, maven |
| this spec's `lost-claimer-no-binary-scan-all` | dpkg | maven only: **not predicted to change** |

Each of the 8 `os_readers_on_trait` trees is three documents; with the three format goldens and this spec's two trees, 33 documents.

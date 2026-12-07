# Producer → consumer edges (FR-002)

Measured at `8c850bf8`. Declarations are read from the code by a throwaway test (reverted). Consequences are measured with a throwaway build that skips named catalogers at registration (`PROBE1703_SKIP`, reverted): the same mechanism `--no-binary-scan` uses.

## Predictions (written before the runs)

- P1. Skipping `pip` gives `input-unavailable` entries for `go_binary` and `binary` (they read `pip-record-owners`), and graph completeness `unknown`.
- P2. Skipping `dpkg` gives `input-unavailable` for `go_binary`, `maven` and `binary` (claims readers), and `unknown`.
- P3. Skipping `git-submodule` gives `input-unavailable` for `cmake`, and `unknown`.
- P4. Skipping `installed-lib` gives `input-unavailable` for `binary`, and `unknown`.
- P5. Skipping `npm` (no consumer) records nothing: the npm components are absent, and the verdict is unchanged apart from that.
- P6. Skipping `binary`, `file` or `nix_closure` records nothing.
- P7 (T006). Skipping a pinned cataloger (`cargo`) leaves every other cataloger's components identical.

## The edges

| Producer | Consumer | Kind | Without it today |
|---|---|---|---|
| `pip` | `go_binary`, `binary` | input `pip-record-owners` | `input-unavailable`, `unknown` (P1, measured) |
| `installed-lib` | `binary` | input `installed-lib-records` | `input-unavailable`, `unknown` (P4, measured) |
| `git-submodule` | `cmake` | input `git-submodule-dirs` | `input-unavailable`, `unknown` (P3, measured) |
| `dpkg`, `apk`, `alpm`, `opkg`, `rpm` | `go_binary`, `maven`, `binary` | OS path claims | `input-unavailable` for each reader, `unknown` (P2, measured for `dpkg`; the others share the code path) |
| `ipk_file` | `go_binary`, `maven`, `binary` | other path claims | as above (read) |

**Facts read by later steps** (`read_all`, `scan_path`, `scan_cmd`). Each is read with `unwrap_or_default` or as an `Option`, so without its producer the step behaves as it does when the producer found nothing. None of these is recorded today.

| Fact | Producer | Read by |
|---|---|---|
| `opkg::SCAN_AMBIGUITY` | `opkg` | a diagnostic |
| `pants::RESOLVE_PART` | `pants` | the resolve summary merge (`pants_jvm`'s part too) |
| `pants_go::BUILD_FILES` | `pants_go` | `pants_go::enrich` (edits golang entries) |
| `pip::RECORD_OWNERS` | `pip` | also the binary tier's join (`owned::attach`) |
| `binary::{OWNED, ARCHIVES, EMBEDDED_FINDINGS, TEST_INPUTS}` | `binary` | the joins in `scan_path`, C252, C223 |
| `golang::SIGNALS`, `go_binary::MAIN_MODULES` | `golang`, `go_binary` | the Go filters |
| `helm::EXTRACTION_MODE`, `cargo::DIVERGENCES`, `haskell::PARSE_SUMMARY`, `gradle::SCAN_SUMMARY` | as named | document diagnostics |
| `maven::SCAN_TARGET_COORD` | `maven` | root selection |
| `cmake_download::DECLARED_DOWNLOADS`, `cmake::FETCHES` | `cmake` | C229, the CMake merge |
| `git_submodule::{COVERAGE, DIRS}` | `git-submodule` | C222, the CMake merge |
| `installed_lib::RECORDS` | `installed-lib` | the installed-library resolution |
| `file_tier::WALKER_STATS` | `file` | C93–C95, C168 |
| `nix::closure::READ` | `nix_closure` | the closure join |

## Results

Tree: `waybill-fixture-*` npm project (lockfile v3), `requirements.txt`, cargo crate with lockfile, a dpkg database with `os-release`. Offline. Baseline (nothing skipped): 6 components, `complete`, root a synthetic placeholder (two projects at different paths).

| Run | Held? | Observed |
|---|---|---|
| P1 `pip` | held | `binary`, `go_binary` `input-unavailable: pip`; `unknown`. Also: `requirements.txt` becomes a `file` component (the file tier reports a manifest no reader claimed). |
| P2 `dpkg` | held | `binary`, `go_binary`, `maven` `input-unavailable: dpkg`; `unknown` |
| P3 `git-submodule` | held | `cmake` `input-unavailable`; `unknown` |
| P4 `installed-lib` | held | `binary` `input-unavailable`; `unknown` |
| P5 `npm` | **partly** | No C255 entry, as predicted. But the verdict became `partial` (`multi-ecosystem-partial-root: deb`): with npm gone, the cargo crate is the only main module and becomes the root by the existing rules. |
| P6 `binary`, `file`, `nix_closure` | held | nothing recorded, documents as the baseline |
| P7 `cargo` | **partly** (T006) | The other catalogers' components are identical. As in P5, the root moves (to the npm project) and the verdict follows it. |

## Conclusions

- **Research R1 confirmed:** an unregistered producer makes each consumer `input-unavailable` and the scan `unknown`, and a cataloger with no consumer records nothing at all.
- **A deselection changes the root by the existing rules.** The document is the one a tree without the deselected projects would give. This is what R2 intends ("the root is inferred from what ran"), and the test in T025 pins it as equal to a scan of the tree with those files removed.
- **The file tier reports a deselected reader's manifests as files.** This is truthful (a file nobody inventoried), but it means `-pip` changes more than the pypi components. Recorded for the user guide; not changed.
- **T006, pinned positions:** skipping the pinned `cargo` leaves every other cataloger's components identical. Research R3's assumption holds.

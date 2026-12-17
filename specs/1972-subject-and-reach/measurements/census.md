# Census (T034, SC-001)

Fixture repository `kusari-sandbox/waybill-fixture-therock-sdk`, workflow `census-1963` (all jobs), scanning each root with waybill at a given ref:

- main `a5235dbcf`: run 50069242387;
- branch, first (before the installed-records decision) `15bf155a8`: run 50069174072;
- branch, final `6edbc1008`: run 50082465458.

Counts from each run's CycloneDX documents (`check_caliptra.read`: reachability by `dependencies` and containment to a fixed point, as the classifier reaches; "unexplained" is invariant I7's sense).

## main → branch (final)

| Root | Subject (main → branch) | Components | Root targets | Unreachable | Unexplained |
|---|---|---|---|---|---|
| alpine-3.12 | `pkg:generic/alpine-3.12@0.0.0` | 52 | 49 | 0 | 0 |
| alpine-3.16 | `pkg:generic/alpine-3.16@0.0.0` | 52 | 47 | 0 | 0 |
| alpine-3.18 | `pkg:generic/alpine-3.18@0.0.0` | 54 | 48 | 0 | 0 |
| alpine-3.20 | `pkg:generic/alpine-3.20@0.0.0` | 53 | 47 | 0 | 0 |
| alpine-3.22 | `pkg:generic/alpine-3.22@0.0.0` | 55 | 48 | 0 | 0 |
| boringssl | `pkg:generic/boringssl@0.0.0` | 5 | 5 | 0 | 0 |
| bullseye | `pkg:generic/bullseye@0.0.0` | 952 | 891 | 0 | 0 |
| postgres16 | `pkg:generic/postgres16@0.0.0` | 1312 | 1198 | 0 | 0 |
| sdk | `pkg:generic/rocm@7.14.0a20260612` | 3353 | 102 → 297 | 2550 → 995 | 271 → 0 |
| static | `pkg:generic/static@0.0.0` | 11 | 11 | 0 | 0 |
| usr-bin | `pkg:generic/bin@0.0.0` | 2370 | 2369 | 0 | 0 |
| usr-lib | `pkg:generic/lib@0.0.0` | 5263 | 4971 → 149 | 0 → 4992 | 0 → 15 |
| brew-cellar | `pkg:maven/org.apache.commons/commons-compress@1.28.0 → pkg:generic/Cellar@0.0.0` | 4494 → 4501 | 0 → 215 | 4494 → 3204 | 3486 → 1 |
| git | `pkg:generic/Git@0.0.0` | 896 | 896 | 0 | 0 |
| openssl | `pkg:generic/OpenSSL@0.0.0` | 446 | 446 | 0 | 0 |
| strawberry | `pkg:generic/Strawberry@0.0.0` | 1674 | 1663 → 67 | 0 → 1597 | 0 |
| system32-dlls | `pkg:generic/system32-dlls@0.0.0` | 4442 → 4441 | 4442 → 4441 | 0 | 0 |

## Findings

- **SC-001 (#2022):** the Homebrew Cellar's subject is `pkg:generic/Cellar@0.0.0`, no longer `pkg:maven/org.apache.commons/commons-compress@1.28.0`. The 7 JARs the rules removed are back: 391 → 398 `pkg:maven` components, including `gradle-daemon-main`, `gradle-gradle-cli-main` and `jansi`. At main the subject's reference had no `dependencies` entry (#1980), so nothing in the document was reachable.
- **ROCm SDK:** root targets 102 → 297 (every main module, and installed records), unreachable 2,550 → 995, unexplained 271 → 0.
- **Images and installed-database trees** (Alpine, Debian, `postgres:16`, `/usr/bin`, Git for Windows, OpenSSL, `system32`): unchanged. `system32`'s one component fewer in the final run is `mlx5ui.dll`, present on the first two runs' runners and not on the third's.
- **Installed trees holding incidental projects** (`/usr/lib`: Python packages vendored in google-cloud-sdk, a Bundler template; Strawberry Perl: CMake's own module test projects; the Cellar: git's contrib crates, aws-sam templates): scans with projects, as decided. Their unowned binaries are `unowned-binary` orphans, and their installed-library records are reached.
- **Not explained (16):** 15 in `/usr/lib`, all from `google-cloud-sdk/platform/gsutil/third_party/urllib3/dev-requirements.txt`, and `pkg:maven/junit/junit@4.13.1` from an aws-sam project template's `pom.xml` in the Cellar. Each is a dependency an embedded project declares and waybill does not connect to that project. The orphan vocabulary forbids a reason for those, so they are reported rather than labelled: a follow-up issue.

## The first branch run, and a measurement defect

The first run showed `/usr/lib`, Strawberry and the Cellar becoming scans with projects, with 22, 26 and 173 unexplained components, nearly all installed-library records. That led to the installed-records decision.

Counting the final run first showed 28, 0, 1 and SDK 3 unexplained. 13 of `/usr/lib`'s and the SDK's 3 were binaries a nested component depends on: the scripts followed containment but not a nested component's own edges, which the classifier does. Fixed in `check_diff.py`, `check_caliptra.py` and `predict.py`, and in the two Rust helpers (`cdx_validity.rs`, `subject_and_reach.rs`), which had the same gap. The table above uses the fixed traversal.

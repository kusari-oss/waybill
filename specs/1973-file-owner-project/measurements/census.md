# Census (T020, SC-003)

Fixture repository `kusari-sandbox/waybill-fixture-therock-sdk`, workflow `census-1963` (all jobs):
- before: spec 1972's final run 50082465458 (waybill `6edbc1008`, the tree merged as `0269ec120`);
- after: run 50123056582 at the PR head `6d387baf8`.

`census_compare.py` counts with spec 1972's `check_caliptra.read` (reachability by edges and containment to a fixed point; "unexplained" is invariant I7's sense).

| root | subject | root targets | components | unreachable | unexplained |
|---|---|---|---|---|---|
| linux/alpine-3.12 | pkg:generic/alpine-3.12@0.0.0 | 49 | 52 | 0 | 0 |
| linux/alpine-3.16 | pkg:generic/alpine-3.16@0.0.0 | 47 | 52 | 0 | 0 |
| linux/alpine-3.18 | pkg:generic/alpine-3.18@0.0.0 | 48 | 54 | 0 | 0 |
| linux/alpine-3.20 | pkg:generic/alpine-3.20@0.0.0 | 47 | 53 | 0 | 0 |
| linux/alpine-3.22 | pkg:generic/alpine-3.22@0.0.0 | 48 | 55 | 0 | 0 |
| linux/boringssl | pkg:generic/boringssl@0.0.0 | 5 | 5 | 0 | 0 |
| linux/bullseye | pkg:generic/bullseye@0.0.0 | 891 | 952 | 0 | 0 |
| linux/postgres16 | pkg:generic/postgres16@0.0.0 | 1198 | 1312 | 0 | 0 |
| linux/sdk | pkg:generic/rocm@7.14.0a20260612 | 297 | 3353 | 995 | 0 |
| linux/static | pkg:generic/static@0.0.0 | 11 | 11 | 0 | 0 |
| linux/usr-bin | pkg:generic/bin@0.0.0 | 2369 | 2370 | 0 | 0 |
| linux/usr-lib | pkg:generic/lib@0.0.0 | 149 → 154 | 5263 | 4992 → 4972 | 15 → 0 |
| macos/brew-cellar | pkg:generic/Cellar@0.0.0 | 215 | 4501 → 4502 | 3204 → 3205 | 1 |
| windows/git | pkg:generic/Git@0.0.0 | 896 | 896 | 0 | 0 |
| windows/openssl | pkg:generic/OpenSSL@0.0.0 | 446 | 446 | 0 | 0 |
| windows/strawberry | pkg:generic/Strawberry@0.0.0 | 67 | 1674 | 1597 | 0 |
| windows/system32-dlls | pkg:generic/system32-dlls@0.0.0 | 4441 → 4442 | 4441 → 4442 | 0 | 0 |

## Findings

- **SC-003, `/usr/lib`:** unexplained 15 → 0. The 15 packages from the vendored urllib3's `dev-requirements.txt` are dependencies of `urllib3` (the owner index reads the pip reader's file names now).
- **`/usr/lib`, 5 more root targets:** `futures`, `mox`, `nose`, `sphinx-rtd-theme`, `testtools`, from `test-requirements.txt` files of vendored `fasteners` and `gcs-oauth2-boto-plugin`, in directories with no project up to the scan root: the subject's, by FR-005/FR-006. They were unreachable before (20 fewer unreachable components: these 5 and the 15).
- **The Homebrew Cellar:** still 1 unexplained (`junit`, #2028's other half). Every other difference is the runner's Homebrew updating between the runs: each of the 6 root-target changes is a version change of one package (curl 8.23.0 → 8.24.0, sqlite3, libgcrypt, ksba, mypy, types-setuptools), and the component changes are those packages' files.
- **`system32`:** `mlx5ui.dll` is present again; it was on the runners of spec 1972's first two census runs and not its third.
- Everything else (images, installed-database trees, the ROCm SDK, Strawberry Perl, Git for Windows, OpenSSL) is unchanged.

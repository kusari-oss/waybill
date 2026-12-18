# caliptra-sw before this feature (research R0)

**Tree:** public `chipsalliance/caliptra-sw`, `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with its two submodules (`hw/1.0/rtl` at `7c95351`, `hw/latest/rtl` at `5f85fb4`, both `chipsalliance/caliptra-rtl`). No tags were fetched.

**Binary:** waybill at main `54bee123b` (debug build).

**Scan:** online, defaults:

```
waybill sbom scan --path <caliptra-sw> --format cyclonedx-json,spdx-2.3-json,spdx-3-json --output …
```

`git status --porcelain` printed nothing both before and after the scan.

## Profile (`caliptra_profile.py`)

```
subject: pkg:generic/src@0.0.0 src
components: 810 nested: 0
eco            n   ver   lic  hash   cpe  supl  excl  main  orph  tiers
cargo        638   635   549   550   638   550    90    68     0  {'source': 638}
golang        94    94    90    90    94    91    37     2     8  {'source': 94}
generic       41     0     0    39     0     0     0     1    40  {'analyzed': 40, 'source': 1}
file          22     0     0    22     0     0     0     0     0  {'None': 22}
github        15    15     0     0     0     0    12     0     0  {'source': 15}
orphan reasons: {'unowned-archive': 1, 'unowned-binary': 38, 'test-data-binary': 1, 'stale-go-sum-entry': 3, 'unresolved-indirect-require': 5}
waybill:graph-completeness = partial
waybill:graph-completeness-reason = orphaned-components-detected: 48 component(s) not reachable from root; transitive-edges-unresolvable: generic
waybill:root-selection-heuristic = {"confidence":0.3,"heuristic":"synthetic-placeholder"}
```

The scan directory was named `src`, so the subject is `pkg:generic/src@0.0.0`. CycloneDX's `metadata.component` carries one `vcs` reference, `https://github.com/chipsalliance/caliptra-sw` ("auto-detected from git remote `origin`"). SPDX 2.3's root package has `downloadLocation: NOASSERTION` and `licenseDeclared: NOASSERTION`.

## #2015: files inside the submodules

- **Binaries:** 38 `unowned-binary` orphans:
  - 37 file components (38 files; the test bench `src/ecc/tb/ecdsa_secp384r1.exe` is in both submodules), every file listed by its submodule's pinned tree (`git ls-tree -r --name-only HEAD` in each submodule, 5,158 paths in all);
  - `pkg:generic/libc.so.6`, the stand-in for a library the test bench links and the tree does not ship. No submodule lists it.
- **Archive:** `Caliptra_TestPlan.xlsx`, one `unowned-archive` component holding both submodules' copies, also listed by the pinned trees.
- **Scripts:** the document has 22 `file`-type components: 21 file-tier scripts plus the spreadsheet. 11 of the scripts are under the submodules (8 `uvm_tb/{vcs,ius}_run_{32,64}` and 3 under `test_suites/infinite_loop/`). No dependency edge points at any file-tier component, and none carries an orphan reason; graph completeness does not count them.
- **The submodule components:** both are `pkg:github/chipsalliance/caliptra-rtl@<pin>`, with no children. SPDX 2.3 gives both `downloadLocation: NOASSERTION`.

The remaining orphans are outside the submodules: `builder/src/testdata/example.elf` (`test-data-binary`) and 8 Go module entries.

## #2023: the git crates

19 `pkg:cargo/…?vcs_url=git+…` components come from 6 repositories at 8 commits, and none carries a licence. On this host, cargo's checkout cache (`~/.cargo/git/checkouts/`) holds all 8 commits. Each checkout's `.git/HEAD` names a branch whose ref is the full pinned commit.

`cargo metadata --no-deps --offline` was run in each checkout. It is cargo's own reading, and it resolves workspace inheritance. Ten of the 19 crates declare a licence:

| Crates | Commit | Licence |
|---|---|---|
| `caliptra-dpe`, `-crypto`, `-platform`, `-response-buffer` | `5a00cae` | `Apache-2.0` (all `license.workspace = true`) |
| `openssl` / `openssl-sys` / `openssl-macros` | `4ada1c1` (fork `clundin25/rust-openssl`) | `Apache-2.0` / `MIT` / `MIT OR Apache-2.0` |
| `ufmt`, `ufmt-write`, `ufmt-macros` | `1d0743c` (fork `korran/ufmt`) | `MIT OR Apache-2.0` |

Nine declare nothing: `caliptra-cfi-*` (4, at two commits), `dpe`/`crypto`/`platform` at `e63241c`, `caliptra-bitstream-downloader` and `caliptra-ocp-eat`.

Both forks' manifests set `repository` to their upstream (`sfackler/rust-openssl`, `japaric/ufmt`), not to the fork the lockfile fetched.

## #2051: `ci-tools/`

The table counts components by where their manifests or lockfiles are, as recorded in `waybill:source-files`:

| Ecosystem | Only under `ci-tools/` | Under `ci-tools/` and elsewhere |
|---|---|---|
| cargo | 136 runtime | 42 runtime, 1 excluded |
| golang | 47 runtime, 8 excluded | 2 runtime, 3 excluded |

With `--exclude-path ci-tools` the document has 608 components instead of 810. It also gains 2 `dead-lockfile-entry` orphans.

## Go main modules at `v0.0.0-unknown`

The remote has 862 tags, all release tags (`release_v…`, `rom-…`, `fw-…`, `rt-…`, `fmc-…`). None has the `<module dir>/vX.Y.Z` form Go gives a nested module, so fetching the tags could not give `ci-tools/github-runner` or `test/dpe_verification` a version. That makes it no defect of this batch. Go itself names such a module by a pseudo-version, which the milestone 053 ladder does not compute.

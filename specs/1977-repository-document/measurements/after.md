# caliptra-sw after this feature (T038)

Same tree and scan as `caliptra.md`, with the branch binary (debug build).

## Profile (`caliptra_profile.py`)

```
subject: pkg:github/chipsalliance/caliptra-sw@8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7 caliptra-sw
components: 813 nested: 52
eco            n   ver   lic  hash   cpe  supl  excl  main  orph  tiers
cargo        638   635   559   550   638   550    90    68     0  {'source': 638}
golang        94    94    90    90    94    91    37     2     8  {'source': 94}
generic       41     0     0    39     0     0     0     1     2  {'analyzed': 40, 'source': 1}
file          25     0     0    25     0     0     0     0     0  {'None': 25}
github        15    15     0     0     0     0    12     0     0  {'source': 15}
orphan reasons: {'test-data-binary': 1, 'unowned-binary': 1, 'stale-go-sum-entry': 3, 'unresolved-indirect-require': 5}
waybill:graph-completeness = partial
waybill:graph-completeness-reason = orphaned-components-detected: 10 component(s) not reachable from root; transitive-edges-unresolvable: generic
waybill:root-selection-heuristic = {"confidence":0.9,"heuristic":"repository-checkout"}
```

## Against the success criteria

| | Before (`caliptra.md`) | After |
|---|---|---|
| SC-001 subject (clean) | `pkg:generic/src@0.0.0` | `pkg:github/chipsalliance/caliptra-sw@8a529ebc…` in all three formats; SPDX 2.3 `downloadLocation` `git+https://github.com/chipsalliance/caliptra-sw.git@8a529ebc…`; C339 `{"commit":"8a529ebc…","licence-files":[{"licence":"Apache-2.0","path":"LICENSE"}],"state":"clean"}` |
| SC-001 subject (one tracked file changed) | — | `pkg:generic/src@0.0.0`, C339 `{"commit":"8a529ebc…","differences":{"modified":1},…,"state":"modified"}` |
| SC-002 licence | none | declared `Apache-2.0` (CycloneDX `license.url` `LICENSE`, SPDX 2.3 `licenseDeclared`); crates with a licence: 549 → 559, all ten the git crates of SC-005 |
| SC-003 submodule files | 37 binary file components + 1 archive `unowned-*`, 11 scripts unreachable | `submodule files contained contained=48 copies=4`: the 37 binaries and 11 scripts, 4 of them copied under the second submodule; none carries an orphan reason |
| SC-004 spreadsheet | 1 `file` component, 2 C252 entries | no component, no C252; the compositions no longer cap at `incomplete` for it (cargo `assemblies` `complete`) |
| SC-005 git crates | 0 of 19 licensed | `git crate licences read from the host's checkout cache gained=10`, each with C340 |
| SC-007 tree unchanged | — | `git status --porcelain` empty before and after every scan |

**Orphans:** 48 → 10. Left:
- 8 Go module entries (unchanged);
- `builder/src/testdata/example.elf` (`test-data-binary`, outside the submodules);
- `pkg:generic/libc.so.6`, the stand-in for a library the test bench links that the tree does not ship. It was the 38th `unowned-binary` before too: no submodule lists it, and no dependency edge reaches it (0 `dependsOn` entries name it). Found, not changed.

**Components:** 810 → 813: the spreadsheet is gone (−1), and 4 contained files are copied under their second submodule (+4).

## Cost of the clean check

Offline scans, base and branch alternating, three each:

| run | base (s) | branch (s) | branch's check |
|---|---|---|---|
| 1 | 3.16 | 3.55 | 6,056 files hashed, 535 ms |
| 2 | 3.15 | 3.39 | 531 ms |
| 3 | 3.16 | 3.40 | 527 ms |

A first branch build measured 4.77–4.85 s, with the check at 1,690 ms. The bounded runner waited a flat 50 ms per subprocess check, and the check makes about 25 git calls. The runner now waits 1 ms, doubling up to 50 ms (`nix/eval/invoke.rs`), which also shortens the submodule reader's own git calls.

## Installed-tree licences (T039)

`sdk.md`: on the ROCm SDK, 24 of 35 file-sourced licences become identifiers (23 MIT, 1 Apache-2.0); the probe agrees on every file.

# Before: main `21bf784` (T001, 2026-12-21)

The base binary is main at `21bf784` (`waybill 0.22.1-dev`). Its documents are saved in the scratch directory's `base/` for T029. Every scan is offline with an empty `HOME` unless noted.

| Input | Result |
|---|---|
| `claims-probe.sh` | as in `specify-time.md` and `clarify-time.md` (swift URL fixed) |
| `lockfile-probe.sh` | as in `clarify-time.md` |
| `maven_resolution_rules/online-bom` | `waybill-fixture-starter-a`: C151 `no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback` |
| the #2117 tree, without `--maven-host-repository` | `waybill-fixture-hashed`: no hashes, no C345 |
| the same, with the flag (`HOME` holds only the host repository) | SHA-1 and SHA-256, no C345 |
| quality corpus `maven-guice` (`b0e1d0fab016`, the harness's flags) | 57 components (nested included), 62 edges; 47 refs in `complete` dependencies records, 11 in `unknown`; C104 `partial`, `orphaned-components-detected: 2` |
| quality corpus `python-flask` (`80be49be88b5`) | 108 components, 216 edges; 109 refs in `complete` records, 0 in `unknown`; C104 `complete` |

- `census.sh` + `census-diff.py` (T003): 130 committed trees; two base runs: 0 differences.

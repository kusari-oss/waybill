# Quality corpus and bench, base against head (T031)

macOS arm64, 2026-12-23. Base: main `24eb73c` (`$S/m1993/waybill-main`); head: this branch's working tree after US1–US4 (`$S/m1993/waybill-head`); both debug builds. (The harness records `waybill_sha` from the repository's `HEAD` commit, `24eb73c` for both runs, since the branch's changes are not committed yet.)

## Quality corpus

`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate --output <json>`, every target with each binary. Both runs: 18 targets, **0 band violations**, 0 configuration errors.

| Target | Change | Predicted (`predictions.md`) |
|---|---|---|
| ruby-rails | `pkgs` 752 → 720; `edges` 1373 → 1357; `nodes_with_out_edges` 414 → 402; `sbom_bytes` 1,271,465 → 1,226,495; sbomqs 6.472 → 6.471 | `pkgs` 720, `edges` about 1357: as predicted (the 8 gems' 40 components fold into 8; their 23 out-edges become 7) |
| pants-backend-ai | `pkgs` 270 → 267; `sbom_bytes` 771,769 → 767,230; sbomqs 7.237 → 7.243 | 267: as predicted (3 PEP 503 twins merge) |
| cpp-mongo | `pkgs` 421 → 420; `sbom_bytes` 1,250,324 → 1,248,301 | **predicted unchanged: a miss** (below) |
| python-pytorch | unchanged counts and bytes (`sphinxcontrib.katex` → `sphinxcontrib-katex` keeps its length) | as predicted |
| the other 14 | identical | as predicted |

**The cpp-mongo miss.** `src/third_party/wiredtiger/test/3rdparty/testtools-2.7.1/pyproject.toml` declares the extra `Twisted`; a `poetry.lock` elsewhere in the repository locks `twisted` 24.3.0. On main the raw-name coverage check (`covered_names`) did not see `Twisted` as covered by `twisted`, so the scan emitted `pkg:pypi/twisted@unresolved` beside `pkg:pypi/twisted@24.3.0`. Coverage is by PEP 503 name now, and is scan-wide by design (milestone 670: a name declared in several projects surfaces once), so the twin is gone. It is FR-006's rule. The census missed it because it grouped by package-URL name, which was already lower-cased: `twisted@unresolved` and `twisted@24.3.0` shared one, so they were not counted as twins of different spellings.

## Bench fixtures

The 14 fixtures of `benchmark/manifest.json` (fixtures `891f6342`), scanned with each binary as in `baselines.md` (`--offline`, CycloneDX, an empty `HOME`; `debian-slim` with `--image`): every document is identical, base against head, with the serial number and timestamps masked. As predicted. Wall time is left to CI's `bench.yml` on the branch, against `docs/perf/baseline.json`; the local harness runs `target/release/waybill`, and the two debug builds here would not measure it.

# After (T011, T012)

Branch `1999-pip-truth-ii` work tree on main `a1e1f7d`, debug build, macOS arm64, 2026-12-23.

## Probe on the head (`probe.sh`), verbatim

```text
== vcs (exit 0)
  pkg:generic/vcs@0.0.0 scope=- 
  pkg:github/example/waybill-fixture-gitpkg@v1.0 scope=- source-files=["requirements.txt"] requirement-ranges=["git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0"] sbom-tier=design unresolved-reason=distribution name not in the requirement
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: github
  edge vcs@0.0.0 -> pkg:github/example/waybill-fixture-gitpkg@v1.0
== vcs-two (exit 0)
  pkg:generic/vcs-two@0.0.0 scope=- 
  pkg:github/example/waybill-fixture-gitpkg@v1.0 scope=- source-files=["requirements-dev.txt","requirements.txt"] requirement-ranges=["git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0"] sbom-tier=design unresolved-reason=distribution name not in the requirement
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: github
  edge vcs-two@0.0.0 -> pkg:github/example/waybill-fixture-gitpkg@v1.0
== editable/root (exit 0)
  pkg:generic/root@0.0.0 scope=- 
  pkg:pypi/waybill-fixture-exact@1.4.0 scope=- source-files=["requirements.txt"] requirement-ranges=["waybill-fixture-exact==1.4.0"] sbom-tier=source
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi; declarations-unread: 2 pip
  unnamed-declarations=[{"declaration":"../outside-a","file":"requirements.txt","reason":"path-outside-scan-root"},{"declaration":"../outside-b","file":"requirements.txt","reason":"path-outside-scan-root"}]
  edge root@0.0.0 -> pkg:pypi/waybill-fixture-exact@1.4.0
== editable-in (exit 0)
  pkg:pypi/waybill-fixture-app@0.1.0 scope=- sbom-tier=source source-files=["."]
  pkg:pypi/waybill-fixture-sub@0.1.0 scope=- source-files=["sub"] sbom-tier=source
  graph-completeness=partial
  graph-completeness-reason=declarations-unread: 1 pip
  unnamed-declarations=[{"declaration":"../elsewhere","file":"requirements.txt","reason":"path-outside-scan-root"}]
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-sub@0.1.0
== cmake (exit 0)
  pkg:generic/openssl@1.1.0 scope=- source-files=["CMakeLists.txt"] requirement-ranges=[">=1.1.0"] sbom-tier=source
  pkg:generic/waybill_fixture_app scope=- sbom-tier=source source-files=["CMakeLists.txt"]
  graph-completeness=complete
  edge pkg:generic/waybill_fixture_app -> pkg:generic/openssl@1.1.0
== cmake-alone (exit 0)
  pkg:generic/openssl scope=- source-files=["CMakeLists.txt"] requirement-ranges=[">=1.1.0"] sbom-tier=design unresolved-reason=find_package() states a requirement; the version found at build time is not in source
  pkg:generic/waybill_fixture_app scope=- sbom-tier=source source-files=["CMakeLists.txt"]
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: generic
  edge pkg:generic/waybill_fixture_app -> pkg:generic/openssl
== pip-recon (exit 0)
  pkg:pypi/waybill-fixture-app@0.1.0 scope=- sbom-tier=source source-files=[".","uv.lock"]
  pkg:pypi/waybill-fixture-pad@1.2.0 scope=- source-files=["requirements.txt","uv.lock"] sbom-tier=source requirement-ranges=["waybill-fixture-pad>=1.0"]
  graph-completeness=complete
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-pad@1.2.0
```

Against `specify-time.md`:
- `vcs` and `vcs-two` are design tier.
- `editable/root` lists `../outside-a` and counts `declarations-unread: 2 pip`.
- `editable-in` records `../elsewhere`. `-e .` gives nothing, `-e ./sub` the edge it had, and `-e git+…` stays unread.
- `cmake` and `pip-recon` carry their ranges.

## Suite against the predictions (T005)

Full run after every source change, before the new tests: `12048 tests run: 12047 passed (4 slow), 1 failed, 63 skipped`.

- **Failed, not predicted:** `repo_report_census the_report_makes_no_network_request_m924`. It's a timing assertion, 5.88 s against an expected ~0.04 s, in a run with four slow tests (218 s against the gate's usual ~165 s). Run alone it passed 3 of 3, at 1.44, 1.37 and 1.36 s. Not dismissed: the gate re-runs it (`after.md` records the gate's result).
- **Predicted to fail, passed:** `truthful_identities` asserts the unnamed VCS component's PURL and C151, never its tier. So nothing in the suite pinned #2103's tier, and `tests/pip_truth_ii.rs` now does. No CMake suite failed either: none pairs a versioned search into a fetch.

## The reconciler census was wrong

`baselines.md` reported 0 reconciler matches in all 18 quality targets. ANSI colour codes in the log sat between `design_purl` and `=`, so the census pattern matched nothing. The positive control grepped only the message text, so it passed and didn't catch this. Recounted from the same main-binary logs with the codes stripped:

| Target | Matched design hits (main) |
|---|---|
| pants-backend-ai | 119 |
| python-pytorch | 1 |
| gradle-apache-solr | 1 (its hit carries no range; unchanged) |

`quality-bench.md` has what changed.

## Gate (T016)

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`: `GATE_RESULT=pass`, `Summary [ 146.674s] 12054 tests run: 12054 passed, 63 skipped`, `the_report_makes_no_network_request_m924` among them.

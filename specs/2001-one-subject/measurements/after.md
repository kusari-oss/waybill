# After (T011, T012)

Branch `2001-one-subject`, debug, macOS arm64, 2026-12-24.

## Probe on the head, verbatim (ANSI codes stripped)

```text
== cmake-zlib (exit 0)
  cdx=pkg:generic/cmake-zlib@0.0.0
  spdx2.3 describes=pkg:generic/cmake-zlib@0.0.0 name=Waybill source scan (identity unavailable)
  spdx3 root=pkg:generic/cmake-zlib@0.0.0 name=Waybill source scan (identity unavailable)
  heuristic=-
== dpkg (exit 0)
  cdx=pkg:generic/dpkg@0.0.0
  spdx2.3 describes=pkg:generic/dpkg@0.0.0 name=Waybill source scan (identity unavailable)
  spdx3 root=pkg:generic/dpkg@0.0.0 name=Waybill source scan (identity unavailable)
  heuristic=-
== repo (exit 0)
  cdx=pkg:github/example/waybill-fixture-repo@b2fe1ac18c58de85311967288f94bd1a7bc11bc2
  spdx2.3 describes=pkg:github/example/waybill-fixture-repo@b2fe1ac18c58de85311967288f94bd1a7bc11bc2 name=example/waybill-fixture-repo b2fe1ac18c58de85311967288f94bd1a7bc11bc2
  spdx3 root=pkg:github/example/waybill-fixture-repo@b2fe1ac18c58de85311967288f94bd1a7bc11bc2 name=example/waybill-fixture-repo b2fe1ac18c58de85311967288f94bd1a7bc11bc2
  heuristic={"confidence":0.9,"heuristic":"repository-checkout"}
== image (exit 0)
  cdx=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0
  spdx2.3 describes=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0 name=image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138
  spdx3 root=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0 name=image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138
  heuristic=-
```

Against `specify-time.md`:
- `repo`: both SPDX names carry the commit, and the probe's own scan shows no heuristic warning. The probe's grep for warnings missed them on the base, because ANSI codes sit inside the log lines; the base's two warnings are quoted in `research.md`.
- `image`: unchanged. It is a local tarball, which keeps its manifest's hash (D4); the registry case is `image-postgres16` (`quality-bench.md`).
- The `zlib` tree, where SPDX diverged, is `tests/one_subject.rs::a_component_named_after_the_target_is_not_the_subject`.

## Suite against the predictions (T005)

First full run: `11660 tests run: 11658 passed, 2 failed`.
- `s1719_the_built_in_list_is_admitted_in_its_order`: the command-pass registry. The new `pass:repository-root-warning` was not in `predictions.md`'s test list, a miss; it is now registered, and the pass count is 27.
- `spdx::document::tests::s1654_lone_component_named_after_the_target_is_the_root`: spec 1654's control held the very divergence #1634 and #1507 describe. Its research R8 said CycloneDX matched by name too; `cyclonedx/metadata.rs` does not. Inverted as `s2001_a_component_named_after_the_target_is_not_the_root` (D1).

After the new tests, the full suite passed: `11664 tests run: 11664 passed, 63 skipped`. No committed document changed, as predicted.

## Gate (T016)

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`: `GATE_RESULT=pass`, `Summary [ 170.767s] 11664 tests run: 11664 passed, 63 skipped`.

With the SPDX 3 validator required (`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/pre-pr.sh`, CONTRIBUTING.md; `spdx3-validate` 0.0.5 in `.venv/spdx3-validate`) on `a70fdcc`: `GATE_RESULT=pass`, `Summary [ 166.333s] 11664 tests run: 11664 passed, 63 skipped`. The validator was installed for the run above as well; the variable makes its absence a failure.

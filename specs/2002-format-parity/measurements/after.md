# After (T011, T012)

```text
== hs-versionless: not-checked=344 pass=24
== cargo-alone: not-checked=344 pass=24
== no-licence: fail=1 not-checked=340 pass=27
  A7 license — declared cdx=2 spdx23=2 spdx3=2
== cmake-data: not-checked=334 pass=34
```

`cmake-data`'s five failing rows (A1, A2, A6, B1, B2) pass. `no-licence`'s A7 is #1788, which this spec doesn't take.

## Suite against the predictions (T005)

First full run: `11664 tests run: 11661 passed, 3 failed`.
- `pre_join_passes::s1720_every_operator_input_valid`: predicted. The baseline gains the one `waybill:service-endpoints` annotation, and its log the graph count 39 → 40. Regenerated with `WAYBILL_UPDATE_PRE_JOIN_PASSES`.
- `declared_url_credentials::d02_cmake_dataset_download` and `c_ctl_clean_urls_are_byte_identical_to_main`: spec 1640's workaround for #1653, which dropped CycloneDX `data` components from the A1 comparison against SPDX 3, now disagreed with an SPDX 3 that counts them. `predictions.md` had assumed such tests "already exclude data components, or skip parity", and didn't see that the exclusion itself would fail. The workaround is removed, and the rows compare all three formats.

## Gate (T016)

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`: `GATE_RESULT=pass`, `Summary [ 176.002s] 11667 tests run: 11667 passed, 63 skipped`.

With the SPDX 3 validator required (`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/pre-pr.sh`, CONTRIBUTING.md; `spdx3-validate` 0.0.5 in `.venv/spdx3-validate`) on `a7f501c`: `GATE_RESULT=pass`, `Summary [ 162.684s] 11667 tests run: 11667 passed, 63 skipped`. The validator was installed for the run above as well; the variable makes its absence a failure.

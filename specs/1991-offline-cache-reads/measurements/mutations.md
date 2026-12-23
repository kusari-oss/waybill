# T023: mutations

`mutations/run.py OUT` (spec 1990's runner, unchanged) applies each mutation in `mutations/mutations.py`, plan.md's decision points.
- **Tests run:** `offline_cache_reads`, `truthful_licences`, `cargo_host_reads`, `repository_document` and `go_cargo_host_reads`, with the `s1991`, `host_cache_facts`, `depsdev_source`, `golang::scratch` and `deps_dev_disk_cache` unit tests.
- **Revert:** by copying the saved file back.
- **Positive control first:** the filter alone, on the unmutated tree, passes 140 tests, including all 9 of `offline_cache_reads` and 6 `s1991` unit tests. All 19 anchors are unique.

**19 of 19 killed** (`mutations/results.tsv`). Afterwards the tree is clean, apart from the new mutation files.

| Decision point | Mutations | Killed by |
|---|---|---|
| **The deps.dev gate** | D01 always on offline; D02 the flag ignored; D03 `--enrich-no-cache` no longer wins | `s1991_the_deps_dev_disk_cache_decision`; the US1 integration tests (the seeded-cache, image, flag and `--enrich-no-cache` cases); `truthful_licences` (D02) |
| **The record** | R01 missing; R02 the scan's time instead of the entry's; R03 `licenses` missing from `fields`; R04 the second pass loses the fetch time; R05 online hits recorded; R06 C340 an object again; R07 the latest `fetched` kept | `s1991_an_offline_disk_answer_is_recorded` (R01–R06, both passes and online); `us1_with_the_flag_each_cached_answer_is_recorded`; `host_cache_facts`' unit tests (R06, R07) |
| **Go's environment** | G01 `GOCACHE` not set; G02 an offline `go list` keeps the user's `HOME`; G03 an online one loses it; G04 telemetry not switched off; G05 the `go version` probes not isolated; G06 `go env` without the gate; G07 isolation under the gate; G08 `XDG_CONFIG_HOME` not set | `s1991_the_build_cache_and_home_follow_the_gate`; the US3 tests (an empty `HOME` offline, no build cache online, the logging fake `go`); `go_cargo_host_reads` (G07) |
| **Test hygiene** | H01 the guard in `main` removed | `us4_repo_report_leaves_no_scratch_directory` |

Every mutation has a killing test. R04 and R05 are killed only by the unit test, since the integration tests cannot tell the two enrichment passes apart and do not scan online.

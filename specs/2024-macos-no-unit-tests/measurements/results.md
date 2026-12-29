# Spec 2024 measurements

## CI: `macos-latest`, run 52529818445 (PR #2234, closed)

`macos-compile-experiment.yml`, main's rust-cache (deps cached, our three crates compiled), 3 CPUs, 7 GB.

| Variant | Compile | Peak swap used | Pageouts during the build |
|---|---|---|---|
| today: `cargo test --workspace --no-run` | 717 s, 759 s | 696 MB, 752 MB | 1,069; 1,016 |
| one-job: `-j 1` | 659 s, 922 s | 0 MB | 5,388; 4,500 |
| no-unit-tests: `--lib --test '*'` | 283 s, 276 s | 0 MB | 371; 465 |

## Local: 18-core Mac, `-j 3`, one run each

`local-variants.sh` with `rss-wrap.sh`. Peak memory of each `rustc` over 1 GB (`local-rss.txt`):

| Variant | Build | Big rustc processes |
|---|---|---|
| today | 59 s | waybill bin unit tests 5.75 GB, waybill bin 3.72 GB, `it` 2.68 GB |
| `debug=line-tables-only` | 49 s | 5.20, 3.24, 2.54 GB |
| `--lib --test '*'` | 37 s | bin 3.85 GB, `it` 2.96 GB |
| both | 32 s | bin 3.44 GB, `it` 2.60 GB |

## History

The 200 failed `ci.yml` runs GitHub kept, 2026-07-13 to 2026-12-29: the macOS-only failures of a unit test were `t007b_hanging_entry_costs_about_one_timeout` (main and two unrelated branches), `t014_budget_stops_new_requests` (main) and `batch_chunks_after_the_first_run_concurrently` (main), all timing. Neither real macOS-only catch, `artifact_contents` (branch 1976) and `release_gates::pre_pr_skips_…` (#2230), was a unit test.

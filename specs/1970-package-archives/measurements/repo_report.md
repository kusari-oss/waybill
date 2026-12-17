# Repo report, main against the branch (T020)

## Prediction (written before running)

Tree: `vendor/x/y.rb`, `.idea/workspace.xml`, `build/out.txt`, `vendor/cache/waybill-fixture-gem-1.2.3.gem`, `src/app.rb`.

- **main:** the shared walker skips `vendor/` and `.idea/`, so neither appears in `directories`. `build/` is entered for `go_binary` (its `descend_into`), so `build/out.txt` is walked as on the branch.
- **branch:** `vendor`, `vendor/x`, `vendor/cache` and `.idea` appear in `directories`.
  - `vendor/cache/waybill-fixture-gem-1.2.3.gem` is claimed by `gem_file`.
  - `vendor/x/y.rb` and `.idea/workspace.xml` are walked and unclaimed.
  - `readers` gains `gem_file` with `files_matched: 1`.
  - Nothing about `build/` or `src/` changes.
- **Committed baselines:** the two `*.repo-report.txt` baselines and `five_readers/package-files.census.json` hold no `vendor/`, dot-directory, `.gem` or `.crate`, so they are unchanged.

## Observed (release builds: main `e7f94d85`, the branch)

| | main | branch |
|---|---|---|
| directories walked | 6 | 7 |
| directories recorded | `.` | `.`, `vendor/cache` (claimed by `gem_file`) |
| files walked / claimed / unclaimed | 4 / 0 / 4 | 5 / 1 / 4 |
| `readers` | none | `gem_file`, `files_matched: 1` |

The prediction was partly wrong. On main, `repo report` already walked `vendor/x/y.rb` and `.idea/workspace.xml` (two of its 4 unclaimed files), so the wider reach adds only `vendor/cache`, whose gem `gem_file` claims. The unclaimed count is unchanged.

**Committed baselines:** unchanged, as predicted. `five_readers`, `repo_report_census`, `repo_report_ambiguity`, `repo_report_ecosystems`, `repo_report_schema` and `nix_repo_report_census` pass without regeneration (42 tests). The two `*.repo-report.txt` baselines were not rewritten when their suites ran with their update variables (T024).

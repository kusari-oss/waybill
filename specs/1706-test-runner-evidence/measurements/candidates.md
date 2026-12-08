# T004/T005: the candidate census

Stage `candidates` of `census-1706.yml`. The file indexes searched are Ubuntu noble `Contents-amd64` and Debian trixie `main` and `contrib` `Contents-amd64`, at snapshot `20261201T000000Z`. A package is a candidate if it ships files under `/installed-tests/` or is named `*-tests`.

From the ranked list, the first 80 Ubuntu candidates are downloaded with `apt-get download`, extracted with `dpkg-deb -x` (no package database), and every ELF file is run through `test_runners.py evidence`.

## Predictions (written before the run; guesses, labelled as such)

| | prediction |
|---|---|
| candidate packages (both distributions) | 100–300 |
| sampled packages carrying any runner evidence | ≥ 20 of 80 |
| dominant framework | GLib's test framework (GNOME's installed-tests convention) |
| packages with googletest evidence | 1–5 |
| packages with Google Benchmark evidence | 0–2 |
| packages with Catch2, doctest, Boost.Test, cmocka, Unity, Check or CppUnit evidence | a few in total |
| distinct non-ROCm projects with programs carrying evidence | ≥ 10 |
| a real product with a self-test mode found | unknown; this stage does not look for one |

## Measured

(run ID, counts, held or failed)

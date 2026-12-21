# Nightly quality corpus and bench on the branch (T026, 2026-12-21)

Both dispatched on `1984-ranges-and-unread` at `b4d8c7c` (the full change, before this record).

## Quality corpus: `quality-corpus.yml`, run 50716478157

- **Result:** success. "No violations. Every measured value is inside its authored range." 18 targets measured; no band re-authored.
- **Against main's last nightly** (run 50576975708, at `be28cfd`, before specs 1982 and 1983 landed), four targets differ outside timing:

  | Target | Main `be28cfd` (sbomqs, pkgs, files, edges) | Branch `b4d8c7c` |
  |---|---|---|
  | `cpp-mongo` | 6.15, 418, 308, 499 | 6.15, 418, 308, 501 |
  | `gradle-apache-solr` | 6.74, 1127, 79, 1389 | 6.68, 1163, 79, 1523 |
  | `maven-guice` | 6.27, 48, 13, 62 | 6.32, 48, 9, 62 |
  | `python-pytorch` | 5.86, 313, 63, 305 | 5.86, 317, 63, 312 |

- **Attribution:** none of the four is this spec's. The local harness (`cargo run -q -p xtask -- quality --filter <target> --waybill-bin <bin> --no-gate`, macOS) gives identical non-timing columns for main `383eecb`'s binary and the head's on all four: cpp-mongo 418/308/501, pytorch 317/63/312, guice 48/9/62, solr 1163/79/1523. The movement is specs 1982 and 1983, already on main and inside their bands. The other 14 targets are identical between `be28cfd` and the branch.
- **Against the prediction:** cpp-mongo's counts are unchanged, as predicted. Two of its package URLs change (`after.md`), where the prediction said one; neither moves a count.

## Bench: `bench.yml`, run 50716480873

- **Result:** success. Regression diff against `docs/perf/baseline.json` (threshold 25%): "none — threshold not breached in the worse direction."
- **Outputs:** all 53 rows (fixture × mode) exit `success` in the run and the baseline, and none differs from its baseline row in `component_count` or `output_bytes`. No row's output changed, so `baseline.json` is not touched (predicted: the bench is unchanged).

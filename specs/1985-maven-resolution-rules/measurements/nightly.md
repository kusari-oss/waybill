# Quality corpus and bench on the branch (T027, 2026-12-21)

Dispatched on `693b346b0`: `quality-corpus.yml` (full) and `bench.yml`.

## Bench prediction (research R4)

The bench scans with `--offline` and the runner's own `HOME`. Locally, `maven-multi-module-medium` at the committed fixture pin (`891f634`), offline, with an empty `HOME`, scanned three times by each binary:

| Binary | Top-level components | Output bytes | Edges |
|---|---|---|---|
| main `2bf8432` | 52 | 127,261 | 66 |
| head `693b346b0` | 52 | 127,261 | 66 |

The two documents are identical apart from serial number, timestamp and tool version. The committed row (`docs/perf/baseline.json`, `743cc95`) is 52 components and 127,261 bytes, the same, so the runner's `~/.m2` did not feed it. Predicted: the bench row is unchanged.

## Bench (run 50750305049, `693b346b0`)

53 rows, all `success`. Regression diff against the baseline `743cc95` at a 25% threshold: none. No row's component count or output bytes differ from `docs/perf/baseline.json`. `maven-multi-module-medium` has 52 components in all four modes, with 127,261 bytes in one format and 604,277 in three, as predicted. The baseline is untouched.

## Quality corpus (run 50750301371, scanned `693b346b0`, the branch head)

18 targets, no violations, no configuration errors. Against spec 1984's branch run (50716478157, `b4d8c7c`, whose `waybill-cli/src` differs from main `2bf8432` by three added lines), one target differs:

| `maven-guice` | Spec 1984 | Branch | Band |
|---|---|---|---|
| pkgs, files, edges, max depth | 48, 9, 62, 2 | 48, 9, 62, 2 | — |
| `sbom_bytes` | 114,847 | 114,888 | — |
| sbomqs | 6.3206 | 6.6603 | 6.06–7.06 |

- **The plan predicted:** no band moves, and maven-guice's counts unchanged. Both hold. The sbomqs rise was not predicted.
- **The rise is from the document's differences:** the local corpus diff's maven-guice goldens are the regenerated ones (`corpus-local.md`), 41 bytes longer (111,755 → 111,796). They differ in the three redirected edges, the orphan count, and Maven's dependency claim in `compositions[]` (46 Maven components `unknown` → `complete`). sbomqs scores them 5.6120 and 5.9517, +0.34, the same as CI's +0.34. Local sbomqs is v2.1.1 and CI pins v2.0.6, so only the difference compares. Which of the three sbomqs rewards was not separated. No band is re-authored.
- **Main's last nightly** (50722996477, `383eecb`, before spec 1984) differs also in `cpp-mongo`'s sbomqs (6.1477 → 6.1466): spec 1984's, which its PR recorded; this run matches spec 1984's on cpp-mongo.

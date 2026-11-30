# US4: compile-edge resolution at scale *(measured, 2026-11-30)*

**Verdict: reproduced, and fixed.** Compile-edge cost was 2.1 s at 410 units and
51.9 s at 4,100 units (95.8% and 99.0% of scan time), well over R4's
threshold (fixed before measuring: over 10% of scan time or over 2 s). A
profile put it in rule 3 comparing every include with every package's
prefixes. After the fix it is 0.018 s, 0.109 s and 1.007 s on the three rungs,
grows linearly with units, and the output is unchanged.

**On the threshold:** the 2 s limit now passes on every rung. The 10% share
criterion does not (16–17% on every rung). **The user accepted this on
2026-11-30** (see "Threshold decision").

## Setup

- **Host:** Apple M2 Max, 12 cores, 32 GB, macOS 26 (Darwin 25.6.0).
- **Binaries (release):**
  - before: `231edac0`, which has the same compile-edge path as `main` plus
    US1–US2's checks;
  - fixes: `582569c8` (memo + rule-3 index) and the final change (each include
    processed once per build directory; names carried in the index).
- **Trees:** `measurements/perf/run.sh` (generator `generate.py`), configured by
  CMake 4.4.5 from PyPI, Unix Makefiles, with a file-API query; packages are
  installed outside the source tree.
- **Sizing baseline (T018):** the TheRock census tree, from spec 1653 run
  45418947072's existing artifact: 41 units, 7 distinct include directories, 39
  `<Name>_DIR` entries. It isn't timed: it's a 41-unit subset, and scanning it
  needs a TheRock source checkout.
- **Timing:** `measurements/perf/time.sh`, 5 runs per condition after one untimed
  warm-up run. "Without" moves `compile_commands.json` and the file-API reply
  aside (no copy). Cost = median(with) − median(without).

| Rung | Targets × units | Units | Packages | Includes per unit | Configure (CMake) |
|---|---|---|---|---|---|
| 10× | 41 × 10 | 410 | 390 | 4 | 145 s |
| 100× | 410 × 10 | 4,100 | 1,000 | 4 | 699 s |
| 1,000× | 410 × 100 | 41,000 | 1,000 | 4 (each unit's command carries its target's union, up to ~400) | 661 s |

## Results (medians of 5)

| Rung | Before | Memo only | Memo + index (`582569c8`) | **Final** | Share of scan time (final) |
|---|---|---|---|---|---|
| 10× | 2.122 s | 0.290 s | 0.022 s | **0.018 s** | 16.1% |
| 100× | 51.934 s | 4.381 s | 0.170 s | **0.109 s** | 17.0% |
| 1,000× | ≈5,303 s (single run†) | not run | 5.477 s | **1.007 s** | 16.5% |

Scan time without compile evidence: 0.094 s, 0.531 s and 5.112 s respectively.

† One run of the pre-fix binary (`231edac0`) on the 1,000× tree: 5,308.5 s wall time,
13:11–14:39. That's a single run, not a median of 5: at this cost, five runs would
take about 7 hours. Its last ~7 minutes overlapped two pre-PR runs (14:17–14:25), so
it is slightly high. Cost ≈ 5,308.5 − 5.112 (the without-median above) ≈ 5,303 s.

Raw times (seconds):

```text
r10.times: with 2.227 with 2.215 with 2.207 with 2.238 with 2.189 without 0.096 without 0.090 without 0.095 without 0.093 without 0.090 
r10.after.times: with 0.380 with 0.384 with 0.388 with 0.382 with 0.386 without 0.090 without 0.094 without 0.094 without 0.093 without 0.095 
r10.index.times: with 0.117 with 0.115 with 0.115 with 0.118 with 0.117 without 0.095 without 0.094 without 0.096 without 0.095 without 0.091 
r10.final.times: with 0.110 with 0.112 with 0.115 with 0.110 with 0.117 without 0.095 without 0.091 without 0.094 without 0.093 without 0.094 
r100.times: with 51.577 with 51.457 with 52.475 with 53.144 with 52.719 without 0.537 without 0.531 without 0.541 without 0.579 without 0.568 
r100.after.times: with 4.929 with 4.963 with 4.906 with 4.901 with 4.853 without 0.520 without 0.525 without 0.526 without 0.525 without 0.525 
r100.index.times: with 0.700 with 0.697 with 0.720 with 0.697 with 0.703 without 0.529 without 0.536 without 0.530 without 0.530 without 0.535 
r100.final.times: with 0.632 with 0.640 with 0.643 with 0.647 with 0.623 without 0.529 without 0.531 without 0.525 without 0.543 without 0.555 
r1000.index.times: with 10.694 with 10.549 with 11.475 with 10.856 with 10.921 without 5.544 without 5.640 without 5.302 without 5.379 without 5.165 
r1000.final.times: with 6.118 with 6.119 with 6.110 with 6.281 with 6.653 without 5.462 without 5.183 without 5.107 without 5.093 without 5.112 
```

(An earlier version of `time.sh` took `perf_counter()` in two separate Python
processes and read about 0 s for every run. It was discarded; `perf_counter`'s
zero point is per-process. Those runs are not used above.)

## Where the time went (macOS `sample`)

1. **Before:** on the 100× tree, the main thread was in `Resolver::resolve_noting`
   → `Path::starts_with` → `Components::next`. Rule 3 walked every package's
   three prefixes for every include of every unit.
2. **Memo + index:** on the 1,000× tree, the top of the stack was
   `std::path::compare_components` (BTreeSet inserts of
   `(owner_file.clone(), purl)`, once per include occurrence), `Path` hashing (the
   memo key), and a fresh `Vec` of all 1,000 package names built on every
   `resolve_noting` call. 41,000 units × up to ~400 includes is about 16 million
   occurrences, of about 1,000 distinct directories.
3. **Final:** what remains is about one `realpath` per unit source file
   (`canonical_lenient`) and reading the build tree.

## The fix

- `Resolver::new` indexes every candidate `<prefix>/include` once (prefix → package
  index, name, walk position, prefix). Rule 3 looks up the path's ancestors (its
  depth) instead of scanning all packages, with identical semantics: per package,
  the deepest enclosing prefix, skipping build roots and continuing; across
  packages, the deepest; a tie is unresolved.
- `compile_edges` processes each distinct include spelling once per build
  directory. The owner is fixed per build directory and every effect is a set
  insert, so a repeat changes nothing.

## Output unchanged (FR-007)

- CycloneDX from the before binary and the final binary, compared as parsed JSON
  without `serialNumber` (a random UUID per run): **identical** on the 10× and
  100× trees, and on the 1,000× tree (the pre-fix single run against the final
  binary's output; C246 `compile-edges: 1000` in both).
- All 31 spec 1653 and 5 spec 1673 integration tests, and all 215 CMake unit
  tests (including the rule-order, tie, and build-root resolver tests), pass on
  each version.
- No mutation applies: the change is output-neutral by design, so no output test
  can distinguish it. The guard is the identity checks above.

## Threshold decision (accepted by the user, 2026-11-30)

R4's share criterion (10%) fails at 16–17% on every rung, while the absolute
criterion (2 s) passes. The user accepted the result as it stands, for these
reasons. The share is constant across a 100× range of units, so
the compile path now grows at the same rate as the rest of the scan. These
generated sources are only C files, so the scan base is small. Further reduction
would mean caching `canonical_lenient` per directory, which changes what a
symlinked source file resolves to. That isn't done.

## Prediction (not measured)

None needed for the verdict.

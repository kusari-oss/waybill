# Contract: probe and record

## Probe

`specs/1674-whole-boot-set/measurements/whole_set.py`: Python 3 stdlib only, run as `python3 -I -B`.

```
whole_set.py --libs <ghc_boot_libraries.tsv> --deps <ghc_boot_dependencies.tsv> \
  --corpus <public_corpus dir> [--captures <dir with <target>.path-info.json, <target>.nm.txt>] \
  [--osv]  # network; omitted = offline, advisory fields "not-queried"
```

- It reads the tables and goldens, plus captures when they're given. It never runs waybill.
- It prints one table per target (the CompilerSet × LibraryRow of data-model.md), then a cross-target summary of distinct `neither` purls, then the Run block.
- It exits non-zero when `--osv` is given and the positive control returned nothing.

## Record

`specs/1674-whole-boot-set/measurements/whole-set.md`:
- the run date, input sha256s, CI run id for the captures, and the exact argv;
- the raw probe output, verbatim;
- the outcome line, `Outcome: A|B|C|undecided`, followed by the deciding rows.

## If B or C: emitted shape (US2)

For every library in the C219 project compiler's set that isn't already a component, C218 = that compiler, and one of three shapes by evidence:

| evidence | CycloneDX | SPDX 2.3 | SPDX 3 | C203 | confidence |
|---|---|---|---|---|---|
| compiler output not in the runtime closure (B) | `scope: excluded` | `BUILD_TOOL_OF`, no `DEPENDS_ON` into it | `usesTool`, no runtime `dependsOn` | `compiler-ships-unused` | — |
| in the closure and linked (C) | `scope: required` | `DEPENDENCY_OF` | `dependsOn`, `scope: runtime` | `compiler-output-linked` | high (`methods[].confidence` 0.9+) |
| in the closure, no link evidence (C) | `scope: optional` | `OPTIONAL_DEPENDENCY_OF` | `dependsOn`, `scope: runtime`, optional | `compiler-output-present` | low (≤ 0.3) |

C203 values are provisional; the probe's per-library evidence row decides which applies. The new invariant I14 checks the scope matches the evidence in all three formats. Existing components are untouched (FR-006).

Per-library evidence fields added to the probe record: `needed_by` (files outside the compiler output listing its `.so`), `imported_by` (undefined-symbol matches), `defined_in` (static, from the `nostrip` capture).

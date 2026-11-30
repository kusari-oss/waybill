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

## Outcome C: emitted shape (US2)

Revised 2026-11-30: the CycloneDX 1.6 schema scopes an installed component `required`, and `evidence.identity` is confidence in the identification, so neither carries "not shown to be linked".

| project compiler's closure member | added | CycloneDX | SPDX 2.3 | SPDX 3 | C203 |
|---|---|---|---|---|---|
| ships (no absent mark; runtime closure, static linking or walk) | every library of its set no component holds, C218 = that compiler | no `scope` (`required`) | no non-runtime relationship | no `usesTool`, no non-runtime `scope` | `compiler-output-present` |
| does not ship, or decided by the role rule only | nothing | — | — | — | — |

The member is joined to the compiler by store path: the derivation whose output is the path the builds name in `nativeBuildInputs` (`ClosureCompilers.project_members`). Invariant I14 checks completeness against the committed tables and the shape in all three formats. Existing components are untouched (FR-006).

Per-library evidence fields added to the probe record: `needed_by` (files outside the compiler output listing its `.so`), `imported_by` (undefined-symbol matches), `defined_in` (static, from the `nostrip` capture).

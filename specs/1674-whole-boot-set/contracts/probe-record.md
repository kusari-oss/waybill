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

## If B: emitted shape (US2)

For every library in the C219 project compiler's set that isn't already a component:
- CycloneDX: a component with `scope: excluded`, C218 = that compiler, C203 = `compiler-ships-unused`;
- SPDX 2.3: a package with `BUILD_TOOL_OF` → the document subject, no `DEPENDS_ON` into it;
- SPDX 3: `usesTool` from the subject, no runtime-scoped `dependsOn` into it.

The new invariant I14 checks all three per added library. Existing components are untouched (FR-006).

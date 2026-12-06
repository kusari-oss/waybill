# Contract: the three fixes

## npm, version 1 lockfile

1. A project whose `package-lock.json` has `lockfileVersion` 1 contributes exactly what the same project contributes with that file removed.
2. Every other npm project of the scan contributes what it contributes when the version 1 project's lockfile is removed.
3. The document has one C255 entry per skipped lockfile: `{"cataloger":"npm","reason":"unsupported-lockfile-version","file":"<path relative to the scan root>"}`, in the row's existing order.
4. npm is not stated complete: reason code `cataloger-input-unsupported` names npm, and no format states npm's inventory or dependencies complete.
5. One warning per skipped lockfile.
6. A tree with no version 1 lockfile produces the same bytes as before.

## `--fail-on-lost-reader`

1. Accepted by `sbom scan` only. `WAYBILL_FAIL_ON_LOST_READER=1` or `=true` is the same as giving it.
2. With it: exit 3 if the scan's final list of lost readers holds a failure or a known gap; otherwise 0. Every document is written first.
3. Without it: every exit status is what it was.
4. A scan that fails before writing a document exits 1 with or without it.
5. Under `--split`: one status for the scan.
6. `repo report` and every other command are unchanged.

## Erlang project directory

1. For root inference, the directory of a main module read from `<p>/src/<name>.app.src` is `<p>`.
2. The main module's recorded source file is unchanged.
3. No document of a tree without a lost reader changes.

## Interface

`CatalogOutput::with_known_gap(gap, file)`: the output is kept; one C255 entry is recorded; consumers of this cataloger's facts see them as present. `gap` is a `KnownGap`, whose only values are constants for known-gap reasons, so a failure reason does not compile.

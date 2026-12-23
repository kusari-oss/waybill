# Quickstart: offline cache reads

```sh
S=<scratch dir>
bash specs/1991-offline-cache-reads/measurements/cache-probe.sh target/debug/waybill "$S/head"
```

The probe needs the corpus clones and corpus caches under `~/.cache/waybill`. Its deps.dev arms need the network once, for their warm-up scans, and must be compared within an hour of it (research R1).

## US1: deps.dev

- **Without the flag:** each `depsdev-*-warm` document equals its `-cold-1` (`check.py --pair`, all three formats).
- **With `--deps-dev-offline-cache`** added to the warm scan, the components the warm cache changed on main each carry C340 `{"cache":"deps-dev",…,"fetched":…}`, and no other component does. Strip C340 and the document equals main's warm document.

## US2: Stack and nixpkgs

`stack-*` and `nixpkgs-moat-*`: head equals main, cold and warm.

## US3: Go's home writes

Scan spec 1990's probe tree, `go-cobra` and `go-opentelemetry` with an empty `HOME`:
- **`--offline`:** `find $HOME -type f` is empty afterwards;
- **online:** there is no `Library/Caches/go-build` (or `~/.cache/go-build` on Linux) under it.

Both documents equal main's.

## US4: test hygiene

```sh
ls -d $TMPDIR/waybill-scratch-* | sort > before
cargo nextest run --workspace
ls -d $TMPDIR/waybill-scratch-* | sort > after
comm -13 before after   # empty
```

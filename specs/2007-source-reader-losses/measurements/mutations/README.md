# Spec 2007: mutations (T013)

`python3 run.py <this dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `results.tsv`. The tests run are `--lib --bins --test it`, filtered to `source_reader_losses`, `losses::`, the `attach` unit tests and the two malformed byte-identity baselines. Decision points only. `results.tsv` keeps every run, in order.

**First run (27):** 25 KILLED. Two SURVIVED, each because a second site recorded the same file in the test's tree:
- **P6, pants's own record for a lockfile that is neither Pex nor uv.** For a JSON lockfile, pip's uv parser records the file first, and D3 re-records it as `pants`'s. A test now uses an empty lockfile, which the uv parser reads as TOML of no version and does not record. The rerun KILLED it.
- **V1, the overlay port's manifest.** A broken overlay `vcpkg.json` is also read as a project manifest, which records the same file. A test now puts the overlay under `ports/`, which is not read as a project. The rerun KILLED it.

**Result:** 27 of 27 KILLED.

**Not mutated, and no test reaches them:**
- maven's two 1 GB caps (2866, 2967), which would need a JAR declaring an entry over 1 GB;
- pants_shell's empty basename, which needs a non-UTF-8 file name.

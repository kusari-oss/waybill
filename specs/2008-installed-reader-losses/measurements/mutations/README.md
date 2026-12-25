# Spec 2008: mutations (T014)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to `installed_reader_losses`, `losses::`, the `attach` unit tests and `binary_hashes_version_files`. Decision points only, one per recorded site, plus:
- installed-lib's reason choices (I3, limit or not; I4, a counts-only reason that would record);
- the post-pass's own sink (I5, I6, I7);
- ipk's limit choice (P2).

**Result:** 26 of 26 KILLED, on the first run.

**Not mutated:** the unreachable sites `spec.md` D7 lists, which record nothing.

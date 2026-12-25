# Mutations (T014)

`python3 -I run.py OUT_DIR`, macOS arm64, 2026-12-24. One mutation per tested class per reader, and one per decision in `attach`, each reverted by copying the saved file back. **18 of 18 killed** (`results.tsv`). In the first run A3 failed to build: the mutation left `seen` unused, so its type could not be inferred. It was rewritten to keep the set in use and never skip a duplicate, and killed on its own rerun.

| Id | Decision | Killed by |
|---|---|---|
| A1 | `attach` records a lost file | `reader_partial_losses::*`, `s2005_attach_records_what_was_skipped`, the two byte-identity baselines |
| A2 | not for a cataloger whose output was lost | `s2005_attach_records_what_was_skipped` |
| A3 | each file once per reader | the same |
| A4 | an unnamed declaration joins C341 | the same, and `reader_partial_losses`' N tests |
| S1 | npm: `bun.lock` that does not parse | `reader_partial_losses::npm_lockfiles_that_do_not_parse_are_named` |
| S2 | pip: `uv.lock` that does not parse | `reader_partial_losses::pip_inputs_and_entries_not_read_are_named` |
| S3 | pip: a `uv.lock` entry with no name | the same |
| S4 | pip: a dynamic requirements file not there | the same |
| S5 | gradle: a lockfile line with no `=` | `reader_partial_losses::gradle_lockfile_lines_not_read_are_named` |
| S6 | nuget: `packages.lock.json` that does not parse | `reader_partial_losses::nuget_inputs_not_read_and_references_not_named_are_recorded` |
| S7 | nuget: `.deps.json` that does not parse | the same |
| S8 | nuget: a `<PackageReference>` with no `Include` (C341) | the same |
| S9 | composer: `composer.json` that does not parse | `reader_partial_losses::composer_inputs_not_read_and_entries_not_named_are_recorded`, `catalog_facts_byte_identity::malformed_…` |
| S10 | composer: a lock entry with no name (C341) | `reader_partial_losses::composer_…` |
| S11 | cocoapods: `Podfile.lock` that does not parse | `reader_partial_losses::cocoapods_inputs_and_entries_not_read_are_named` |
| S12 | cocoapods: a malformed `PODS` entry | the same |
| S13 | dart: `pubspec.yaml` that does not parse | `reader_partial_losses::dart_inputs_not_read_and_dependencies_not_named_are_recorded`, `catalog_facts_byte_identity::malformed_…` |
| S14 | dart: a manifest dependency with no name (C341) | `reader_partial_losses::dart_…` |

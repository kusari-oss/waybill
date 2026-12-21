# Quickstart: verifying spec 1986

`S` is the session scratchpad and `BASE` is main's binary at `21bf784` (`$S/m1985/waybill-main`). `HEAD` is `target/debug/waybill` on the branch.

## Probes, base against head

```sh
M=specs/1986-dependency-claims/measurements
for b in base head; do
  BIN=$([ $b = base ] && echo "$BASE" || echo "$HEAD")
  $M/claims-probe.sh "$BIN" "$S/m1986/$b-claims"   > "$S/m1986/$b-claims.tsv"
  $M/lockfile-probe.sh "$BIN" "$S/m1986/$b-locks"  > "$S/m1986/$b-locks.tsv"
done
diff "$S/m1986/base-claims.tsv" "$S/m1986/head-claims.tsv"
diff "$S/m1986/base-locks.tsv"  "$S/m1986/head-locks.tsv"
```

Expected (SC-001, SC-004):
- **Change from `complete` to `unknown`, with C104 `partial` and `transitive-edges-unresolvable: <eco>`:** the maven, pip-requirements, pip-pyproject, nuget and bazel rows, and every `flat-*` lockfile row.
- **Unchanged:** every `graph-*` row and every `ctl-*` row.
- **C341 and C105:** the cargo, gem and swift trees gain one C341 record each and `declarations-unread: 1 <reader>`. In the cargo and gem trees, the project and the root leave every `complete` record. The probes print the dependency's row only, so check the root with `jq '.compositions'` on `$S/m1986/head-claims/{cargo,gem}.cdx.json`.

## User stories 3 and 4

- **#2116:** `waybill --offline sbom scan --path waybill-cli/tests/fixtures/maven_resolution_rules/online-bom …`, then read `waybill-fixture-starter-a`'s `waybill:unresolved-reason`. Expected: the BOM text with `deps.dev was not asked` (contract §4).
- **#2117:** a tree declaring a dependency whose POM, JAR and `.jar.sha1` exist only under `$HOME/.m2/repository`, scanned with an empty `HOME` that holds just that repository, with and without `--maven-host-repository`. Expected (contract §5):
  - with the flag: both hashes, plus the C345 element with `decided: ["hashes"]`, in all three formats;
  - without the flag: no hashes and no C345.

## Whole-document checks

- **Committed baselines:** run the full `cargo nextest run --workspace` once per story. Every changed baseline is diffed in all three formats with content-addressed IDs masked and sorted; each change must be one of the predicted kinds (research R8), alongside a control that does not change.
- **Corpus:** `scripts/corpus-diff-local.sh 21bf784`. Expected changes: maven-guice and go-opentelemetry only, both whole-document. Also diff the `FAILED` test lists in head.log and base.log.
- **Quality corpus and bench:** run the local harness base against head, then dispatch `quality-corpus.yml` and `bench.yml` on the branch before the PR.

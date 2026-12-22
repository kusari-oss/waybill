# Plan-time measurements (main `09ebaea`, 2026-12-22)

main has not moved since `specify-time.md` (`git log 09ebaea..origin/main` is empty), so the probe's output stands as recorded there.

## Committed test documents (a search, not a prediction)

Every `waybill-cli/tests/**/*.json` except `schemas/` (1,545 files), read as CycloneDX (components, recursively) and SPDX 2.3 (`packages[]` with a `pkg:` external ref). The full-suite run at implement time is the census; these counts only size it.

- **A gem, npm, pypi or nuget component whose supplier names a person:** 0 of 1,474 supplier values. All are a registry name or an npm `@scope`:

```text
 684 npmjs.com
 544 PyPI
  72 @babel
  50 RubyGems
  46 @esbuild
  28 @jest
  24 @types
  10 @jridgewell
   4 @sinonjs
   4 @istanbuljs
   2 @sinclair
   2 @bcoe
   2 @ampproject
   2 @acme
```

- **An own package (`main-module` role, or `waybill:demoted-from-main-module`) with a registry supplier,** CycloneDX files only: 59 components in 44 files, 41 `npmjs.com` and 18 `PyPI`. By file:

```text
   1 waybill-cli/tests/fixtures/bsi_sha512_deployable_hash/lockfile_sha512.bsi.cdx.json
   1 waybill-cli/tests/fixtures/bsi_sha512_deployable_hash/lockfile_sha512.cdx.json
   1 waybill-cli/tests/fixtures/cataloger_errors/archive-unsupported-cargo-lock.cdx.json
   1 waybill-cli/tests/fixtures/cataloger_errors/good.cdx.json
   2 waybill-cli/tests/fixtures/cataloger_errors/v1-lockfile.cdx.json
   1 waybill-cli/tests/fixtures/cataloger_selection/baseline-default.cdx.json
   1 waybill-cli/tests/fixtures/cataloger_selection/baseline-no-binary-scan-all.cdx.json
   1 waybill-cli/tests/fixtures/cataloger_selection/baseline-no-binary-scan-go.cdx.json
   1 waybill-cli/tests/fixtures/command_passes/filters-with-file-tier.cdx.json
   1 waybill-cli/tests/fixtures/component_passes/no_build_files.default.cdx.json
   2 waybill-cli/tests/fixtures/component_passes/npm_workspace.default.cdx.json
   2 waybill-cli/tests/fixtures/component_passes/npm_workspace.no-binary-scan-all.cdx.json
   1 waybill-cli/tests/fixtures/file_owners/py-dev-reqs/o.cdx.json
   1 waybill-cli/tests/fixtures/file_owners/two-projects-flake/o.cdx.json
   1 waybill-cli/tests/fixtures/golden/cyclonedx/npm.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-two-v1-removed.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-two-v1.cdx.json
   1 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-alone-removed.cdx.json
   1 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-alone.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-then-v3-removed.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-then-v3.cdx.json
   1 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-with-yarn-removed.cdx.json
   1 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-with-yarn.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-workspace-removed.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v1-workspace.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v3-then-v1-removed.cdx.json
   2 waybill-cli/tests/fixtures/post_move_reader_fixes/npm-v3-then-v1.cdx.json
   1 waybill-cli/tests/fixtures/propagation_seeds/ctl-golden/cdx.json
   1 waybill-cli/tests/fixtures/public_corpus/npm-express/cdx.json
   1 waybill-cli/tests/fixtures/public_corpus/pants-example-javascript/cdx.json
   4 waybill-cli/tests/fixtures/public_corpus/python-flask/cdx.json
   2 waybill-cli/tests/fixtures/requirements_owner/b1-golden/cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/a-control.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/b-control.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/b-lost.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/c-stray-at-root.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/d-stray-one-down.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/e-stray-beside-manifest.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/g-ecosystem-control.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/g-ecosystem-lost.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/g-repo-root-control.cdx.json
   1 waybill-cli/tests/fixtures/root_when_reader_lost/g-repo-root-lost.cdx.json
   1 waybill-cli/tests/fixtures/sbom_edit/full.cdx.json
   1 waybill-cli/tests/fixtures/wildcard_pins_note_os/pins_pyproject.cdx.json
```

## Bench fixtures in scope (fixtures pin `891f634`, `benchmark/source-tier`)

main's binary, `--offline`, CycloneDX, this machine's `HOME`:

| Fixture | Bytes | gem/npm/pypi/nuget suppliers | Own packages with a registry supplier |
|---|---|---|---|
| `gem-bundler-small` (70 gemspecs) | 59,682 | 35 `RubyGems` | 0 |
| `npm-monorepo-medium` (`node_modules/`) | 102,101 | 33 `npmjs.com`, 10 `@waybill-fixture-npm-scope` | 3 (`npmjs.com`) |
| `pip-poetry-medium` (36 dist-infos) | 87,023 | 36 `waybill <noreply@kusari.dev>`, 1 `PyPI` | 1 (`PyPI`) |
| `nuget-solution-medium` (4 csproj) | 85,671 | 37 `nuget.org` | 0 |

The other 8 bench fixtures hold no `node_modules/`, dist-info, gemspec, `package.json`, `pyproject.toml` or csproj.

## Where an own package's `waybill:source-files` points (the probe's documents)

| Tree | `waybill:source-files` |
|---|---|
| npm, pypi, gem | `["."]` |
| nuget | `["WaybillFixture.App.csproj"]` |
| cargo | `["Cargo.lock"]` |

So the manifest is not recoverable from the entry after the fact; each reader's main-module builder reads the authors from the manifest it already parsed (research R4).

## The nuget own package's registry link

The probe's `main-nuget` own package carries `externalReferences` `[{"type":"website","url":"https://www.nuget.org/packages/WaybillFixture.App/1.2.0"}]`. The npm, pypi, gem and cargo own packages carry none. Not a supplier; recorded for a follow-up (research R9).

## The corpus own packages' manifests (this machine's cached clones, at the corpus pins)

| Own package | What its manifest declares |
|---|---|
| `express@5.1.0` | `"author": "TJ Holowaychuk <tj@vision-media.ca>"`, 7 `contributors` |
| `demo@0.0.1` (`pants-example-javascript`) | no `author` |
| `flask@3.1.2`, `flaskr@1.0.0`, `js-example@1.1.0` | `maintainers = [{name = "Pallets", email = "contact@palletsprojects.com"}]`, no `authors` |
| `flask-example-celery@1.0.0` | neither |

The cached `npm-express` clone also holds an untracked `node_modules/` (305 entries; `git ls-files node_modules` gives 0). The committed golden shows no installed package's author as a supplier, so CI's clone does not hold it.

## npm with and without `node_modules/`: what else differs (analyze I1)

The probe's `npm` and `npm-no-node-modules` CycloneDX documents, base binary, with `serialNumber`, `metadata.timestamp`, every `supplier` and the tree path masked (`jq -S`, `diff | wc -l` gives 5): the only difference is the document property `{"name": "waybill:file-inventory-skipped-build-dirs", "value": "1"}`, present with `node_modules/`. No component differs in licence, evidence or properties.

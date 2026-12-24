# Feature Specification: what a scan passes over (#2040, #2077, #2164)

**Feature Branch**: `2004-passed-over-inputs`
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 10 of the `agent-queue`. One spec, one PR, landed before spec 2005 starts.

## Measured on the base (`main` at `9c6ea86`)

`measurements/probe.sh <waybill> <dir>`, output in `measurements/base.txt`. Each tree is scanned with `--offline` and an empty `HOME`.

| Issue | Tree | Today |
|---|---|---|
| #2040 | an npm project at `build/app/`; a pip project at `dist/app/` and at `target/app/`; a crate at `build/x/` | 0 components and `complete`; only C168 (`file-inventory-skipped-build-dirs: 1`), which names nothing. The crate is skipped too, so the skip is above each reader's own list |
| #2040 control | the npm project at `tools/app/` | read: `pkg:npm/is-number@7.0.0` |
| #2077 | `deno.json` + `deno.lock`; a `setup.py` only; a `Pipfile` only; `configure.ac` + `Makefile.am` + `main.c`; a `docker-compose.yml` | 0 components, `complete`, nothing recorded |
| #2077 | `environment.yml` (conda `numpy`) beside `requirements.txt` | `requests` only; `partial` for an unrelated reason (`transitive-edges-unresolvable: pypi`); the conda file is not mentioned |
| #2164 | `-e git+https://…/waybill-fixture-vcs.git#egg=waybill-fixture-vcs` in `requirements.txt` | no `waybill-fixture-vcs`; the same line without `-e` gives `pkg:pypi/waybill-fixture-vcs?vcs_url=…` |
| #2156 | a Helm chart whose template is unreadable | **already recorded**: C255 `unreadable-entry` for `templates/pod.yaml`, C104 `partial` (`cataloger-input-partial: helm`). Not in this spec |

**Census** (`measurements/census.txt`, by file name over the public-corpus and quality-corpus clones; which files exist, not what waybill does with them):
- A manifest or lockfile under `build/`, `dist/`, `target/` or `out/`: only `cpp-mongo` (quality), 29, all in vendored `src/third_party/*/dist/`.
- Inputs with no reader:
  - compose files in four public targets (`hpack-ogmios`, `hpack-ogmios-no-generated-cabal`, `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`) and in `gradle-apache-solr`, `pants-backend-ai` and `ruby-rails` (quality; rails' are under `.devcontainer/`, one of the dot-directories the manifest readers enter);
  - `setup.py` in `python-pytorch`, `python-ansible`, `pants-backend-ai`, `uv-meilisearch-python` and `cpp-mongo`;
  - a `Pipfile` in `uv-meilisearch-python`, which also has a `Pipfile.lock`.
- Of those `setup.py` files, pytorch's root one imports nothing from setuptools (a shim; its build is in `pyproject.toml`), and ansible's `lib/ansible/modules/setup.py` is an Ansible module, not a packaging file.
- No `-e`/`--editable` VCS or URL line in any requirements file.

## Clarifications

### Session 2026-12-24 (with the maintainer)

- Q: #2040 — how far? → A: **record and count** only. The skip rule is unchanged, so no document gains components from it.
- Q: #2164 — read or record? → A: **read `-e <vcs|url>` as the plain line.**
- Q: #2162 (a second npm lockfile) → A: stays recorded, not read. Not in this spec.
- Q: split → A: this spec covers #2040, #2077 and #2164; spec 2005 covers partial losses inside readers (#2156, #2157).

### Decided by default (agent), for review in the PR

- **D1 (#2040):** the record covers the four names whose contents are ambiguous: `build`, `dist`, `target`, `out`. The rest of the skip set (`node_modules`, `vendor`, `venv`, `__pycache__`, `coverage`, dot-directories) holds installed or generated content by convention. Recording it would list every installed package's manifest as an unread project.
- **D2 (#2040):** a skipped file is a C255 entry, `{"cataloger": <the reader that reads that file>, "file": …, "reason": "directory-skipped"}`, because C255 already says what a reader's results lack. A file that a component's `waybill:source-files` names was read, and is never listed.
- **D3 (#2077):** an input with no reader has no cataloger to name, so it gets one new document-scope key, `waybill:inputs-without-reader`. It holds a JSON array of `{"file": …, "kind": …}`, sorted by kind, then file. The kinds:
  - `deno`: `deno.json`, `deno.jsonc`, `deno.lock`;
  - `python-pipenv`: a `Pipfile` with no `Pipfile.lock` beside it (the lock is read);
  - `python-conda`: `environment.yml` or `environment.yaml` with a top-level `dependencies:`;
  - `python-setuptools`: a `setup.py` that imports setuptools or distutils;
  - `autotools`: `configure.ac`, `configure.in`;
  - `compose`: `docker-compose*.yml`/`.yaml`, `compose.yml`/`.yaml`;
  - the rest of `repo report`'s no-reader table, by its names (`python-pixi`, `zig`, `crystal`, `julia`, `nim`, `ocaml`).

  Kind names follow that table, so `repo report` and the scan name an ecosystem the same way.

  Nix is not a kind: waybill has Nix readers. A plain `Makefile` is not a kind: it is beside every kind of project and declares no dependency a reader could take.
- **D4 (#2077):** both records lower C104, with their own C105 codes: `inputs-in-skipped-directories: <catalogers>` (as the other C255 codes name catalogers) and `inputs-without-reader: <kinds>`. Neither gap is an unsupported format or a partial read, so neither existing code fits. A document with no other components is `unknown`, not `partial`, as for unread declarations (spec 1981): nothing read is no part of a graph. The new loss class withdraws no subject (spec 1695's withdrawal is for a reader that lost a project it read) and is not a lost reader for `--fail-on-lost-reader`. A C348 item also withdraws the root's own dependency claim (CycloneDX `compositions[]`, SPDX 3), and lowers the ecosystem its kind's packages are named in: `deno` npm, the `python-*` kinds pypi, `compose` docker.
- **D5:** one WARN for each kind, and one for the skipped directories, naming a count and up to three files. A kind with a tracking issue names it: `deno` #2075, `python-setuptools` #2076, `python-pipenv` #2125, `python-conda` #419.
- **D6:** both records are for `--path` scans. An image scan does not apply the skip set, and holds installed packages, not project inputs.
- **D7 (found implementing):** a skipped directory with a `CMakeCache.txt` (a CMake build tree) or a `CACHEDIR.TAG` (the cache-directory tag cargo writes in `target/`) at its top is build output, and is not looked into. Without it, the `cmake_build_tree` fixtures' generated `_deps/*-subbuild/CMakeLists.txt`, and any CMake or cargo project scanned after a local build, would list generated files as unread projects. The skip rule itself is unchanged.
- **D8 (found implementing):** the files are collected in the shared walk, as spec 664 FR-008 requires of a scan-tree walk, by a registration that is not a cataloger: as a cataloger, every `--catalogers` selection would deselect it and record it in C255, changing unrelated documents. Its result reaches the pass through the catalog, as a cataloger's facts do: an internal fact, `passed-over-found`, added by `CatalogOutputs::add_walk_output` under the registration's id, which has no status, so no C255 record, per-cataloger document or selection names it. The pilot's output stays the catalog alone (`cataloger_reachability::the_pilot_output_has_one_field`, unchanged). (First built as a separate walk, which the walker audit refused; then with a second pilot field, which loosened that guard. The maintainer chose the shared walk and the catalog channel, 2026-12-24.)
- **D9 (maintainer, 2026-12-24):** `repo report` does not count the registration's matches as claims (`report/census.rs`), as it does not count the catch-all content probes: it collects names to say they were not read. D7's build-output marks are kept.

## Requirements

- **FR-001**: A file a reader recognises, under a `build`, `dist`, `target` or `out` directory the scan did not enter, MUST be a C255 `directory-skipped` entry naming its reader, unless a component lists it as a source file.
- **FR-002**: An input of a kind in D3 MUST be listed in `waybill:inputs-without-reader`, unless it is under a directory the scan did not enter or was excluded by `--exclude-path`.
- **FR-003**: Either record MUST make C104 `partial`, or `unknown` when the document has no other component, with its C105 code (D4).
- **FR-004**: `-e`/`--editable` followed by a VCS or URL reference MUST give the component the same line gives without it.
- **FR-005**: `waybill:inputs-without-reader` is one new key, emitted in all three formats. Principle V audit: CycloneDX 1.6 (`metadata`, `formulation`, `components[].evidence`), SPDX 2.3 (document fields and relationships) and SPDX 3.0.1 (the Core and Software profiles) have no field for a file the producer saw and could not read. A component's evidence describes a component, and these files make none. So the key has no native construct to duplicate. C255's new reason is a value of an existing key; the same audit holds for it (C255's row).
- **FR-006**: No other document MAY change, except as predicted in `measurements/predictions.md`, written before the suite and the corpus runs: the four public compose targets; among the quality targets, `cpp-mongo`, `gradle-apache-solr`, `pants-backend-ai`, `python-ansible`, `python-pytorch`, `ruby-rails` and `uv-meilisearch-python`.

## Success Criteria

- **SC-001**: Each row of the probe gives the head's value in `measurements/after.md`: the skipped and no-reader trees name their files and are no longer `complete`; the controls are unchanged; `-e` gives the plain line's component.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each decision point fails a test when mutated.

## Out of scope

- Reading any of these inputs (#2075 Deno, #2076 `setup.py`, #2125 Pipfile, #419 Conda; compose has no issue), and narrowing or opting out of the skip set (#2040's other two suggestions).
- A measure of native code with no package manager (#2077's last item, left open by the issue).
- Partial losses inside readers (#2156) and C115's false unresolved names (#2157): spec 2005.

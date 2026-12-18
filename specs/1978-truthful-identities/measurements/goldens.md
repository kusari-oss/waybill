# Committed documents (T036)

**Regenerated:** `declared_url_credentials/ctl-golden/{cdx,spdx-2.3,spdx-3}.json`, through its own switch with the branch binary:

```
WAYBILL_DECLARED_URL_BIN=target/debug/waybill WAYBILL_UPDATE_DECLARED_URL_GOLDENS=1 \
  cargo nextest run -p waybill --test declared_url_credentials -E 'test(c_ctl)'
```

**Found at the gate (T040), not predicted:** `catalog_facts/{gradle,merged-archive}.{cdx.json,rows.txt}`, spec 1690's byte-identity baselines (`WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1`). Their `build.gradle` writes `dependencies { implementation '…:1.2.3' }` on one line, which US3 now reads.
- **Probe** (`oneline_block.sh <base> <branch> <dir>`): the branch's document for the one-line block equals the base's for the same block on several lines, and the branch's own. Only the root directory's name differs. Control: the base's one-line document differs.
  ```
  branch one-line == base multi-line:   True
  branch one-line == branch multi-line: True
  control, base one-line == base multi-line (expect False): False
  ```
- **What changes:** the declared `pkg:maven/dev.waybill.fixture/waybill-fixture-lib@1.2.3` merges with its lockfile entry. The static tier adds its fields (the project directory in `waybill:source-files`, `waybill:gradle-subproject-tier` `static`, C151), and C69's tier row goes `lockfile-only` → `static` in all three formats. `waybill:workspaces-detected` gains `.`. In `merged-archive`, the component's `foreign-build-system` orphan reason goes.
- **Pre-existing, not changed:** the merged component is `source` tier and carries C151 (`declared in build.gradle; US2 cache reader had no matching seed`), which the mapping doc says appears only on `design` components. The base does the same for a multi-line block, so the deduplicator rule is outside this spec.

**Found by the first read-only corpus run (run 50364808870, on `89afaf52b`), not predicted:** `public_corpus/hpack-ogmios/cdx.json` and `hpack-ogmios-no-generated-cabal/cdx.json`.
- **What:** ogmios's `package-lock.json` takes `json-schema-to-typescript` from a fork by git (`github.com/CardanoSolutions/json-schema-to-typescript` at `09cdb4c5`). Main named it `pkg:npm/json-schema-to-typescript@10.1.5`, the registry package, a different one. The branch names it `pkg:npm/json-schema-to-typescript@10.1.5?vcs_url=git+https://github.com/CardanoSolutions/json-schema-to-typescript.git@09cdb4c5…`: #2037's npm case, in a real tree.
- **Change:** the golden is a reduced, masked view, in which only that package URL changes, twice (a composition's `assemblies` and `dependencies`). With the new URL replaced by the old, each emitted document equals its golden (checked on the run's `corpus-emitted-sboms` artifact). The SPDX goldens do not change.
- **Why the prediction missed it:** R9 searched the documents for the five defects' visible shapes. In a document, this one looks exactly like a registry package; only the lockfile's `resolved` URL shows otherwise.
- **Regenerated** through `public-corpus.yml` `regen_goldens` (run 50370593533, on `331497005`). Its artifact holds all 87 golden files, as committed, and exactly these two differ byte-wise. `check.py` requires the replacement rule above, with a control: 7 changed files, 0 unpredicted, 6 controls reported.

No other committed document changed (`git diff --diff-filter=M b0999a0da -- waybill-cli/tests/fixtures` lists these five JSON files and the two `rows.txt` files).

**`check.py`** (with `--controls`): 5 changed files, 0 with unpredicted differences. Each of the 5 damage controls is reported: another component's supplier, its purl, a removed component, a composition naming no predicted component, and another document row in a one-line document.

**What changed, as predicted (research R9):**
- `waybill-fixture-cred @ https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz` became `pkg:pypi/waybill-fixture-cred@1.0.0?download_url=https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz`: version from the sdist file name, the URL its download location, no `PyPI` supplier.
- The Dart git package became `pkg:pub/waybill_fixture_lib@0.1.0?vcs_url=git+https://git.example/org/waybill-fixture-lib.git@eb39649a…#plugins/waybill_fixture_lib`. Before, it was `@eb39649a…?vcs_url=…`, the commit as the version.

**Found at regeneration, not predicted by R9:** three document rows follow from the pip component now having a version. `check.py` requires these exact values, not just "changed":
- **C209 `waybill:cpe-coverage`:** `with_candidates` 3 → 4 and `addressable_without_cpe` 1 → 0, because a versioned component gets CPE candidates.
- **C104's reason:** `transitive-edges-unresolvable: generic, pypi` → `… generic`. The only pypi component is no longer design tier.
- **Compositions:** pypi joins `complete_ecosystems`, and its CycloneDX composition goes from `incomplete` to `complete`. SPDX 3 dependency claims carry the same completeness, so they are compared without it.

The relationship order in SPDX 3 follows derived IDs. The masked packages' new IDs shift positions, so `check.py` compares relationships as a multiset, without their own IDs.

# Research: CycloneDX validity fixes (#2007, #1928)

Measured 2026-12-16 at main `daf77d68` (v0.22.0).

## R1. Where the Gradle readers name a Maven component, and what reads the name

**Decision**: the three Gradle ladder readers name a Maven component by its artifact (the package URL's name):
- `gradle/static_parser.rs:325` (design tier, `build.gradle`/`.kts`);
- `gradle/cache_reader.rs:374` (the Gradle module cache);
- `gradle/subprocess.rs:387` (`./gradlew dependencies`).

Their dependency lists keep `group:artifact` (`cache_reader.rs:451`, `subprocess.rs:485`).

**Measured**:
- **Every other Maven reader already uses the artifact:** the pom reader (`maven.rs:2046`, `:2731`, from `artifact_id`) and the `gradle.lockfile` reader (`gradle/lockfile.rs:177`).
- **The edge index keys every Maven entry under two names** (`scan_fs/mod.rs` around 838 and 870, the flat insert after 885; milestone 085, spec 1669): `e.name` and `<purl namespace>:<e.name>`.
  - Today a Gradle component named `group:artifact` is indexed under `group:artifact` (its name) and under `group:group:artifact`, which nothing looks up.
  - Named by artifact, it is indexed under `artifact` and `group:artifact`. So the `group:artifact` dependency names the Gradle readers write still resolve, through the second key, as the pom reader's always have.
- **Nothing else matches on the name:** no Gradle code splits a component name on `:`. The subprocess reader's comment says its `group:artifact` dependency names resolve "against the per-scan name→purl index", which the second key keeps true.
- **Two groups, one artifact name** (the spec's edge case). Every Maven reader that writes dependency names writes `group:artifact`, never a bare artifact:
  - the pom reader (`maven.rs:4526`);
  - Pants JVM (`pants_jvm/lockfile.rs:387` and its top-level coordinates, `:73`);
  - the Gradle cache and subprocess readers (above).

  Each such name resolves through the `<group>:<name>` key, which is unique per group. The bare `artifact` key is the one two groups share, and the last inserted wins. Pom components have always been indexed under it. After this change Gradle components are too, which is the same exposure, with no Maven reader looking a dependency up by it. The one path that could is `--cross-ecosystem-edges` (milestone 218, opt-in), which falls back to other ecosystems' keys, as it already could reach pom components. T009 pins the two-group case with a test.

- **The name also feeds CPE synthesis** (found at T012). `generate/cpe.rs` takes the product from the component's name. So a Gradle component named `com.example.waybillfixture:direct` carried `cpe:2.3:a:com.example.waybillfixture:com.example.waybillfixture\:direct:1.0.0:…`, with the group inside the product, plus three `waybill:cpe-candidates` built the same way. Named by artifact, the product is `direct`, as the pom reader's component of the same package already gets. Each of the 17 components' CPE and candidates change with its name.

**Alternatives**: merging in the deduplicator by package URL alone (clarification Q1 chose naming); keeping `group:artifact` and adding it to the pom reader (would rename every Maven component waybill emits).

## R2. Merging the two records, and which tier the component keeps

**Decision**:
- With the names equal, the deduplicator's key (ecosystem, name, version, parent, Pants namespace, content hash) puts the two records in one group, and they merge.
- **A new Maven rule** mirrors the existing Go rule (`deduplicator.rs`, about line 381: `analyzed` winner, `source` other → `source`): when the winner's tier is `design` and a merged copy's is `source`, the component takes `source`.

**Measured**:
- **Which record wins:** the winner is the highest confidence, then reader order. The Gradle cataloger is listed before the pom reader (`catalog/builtin.rs`: `gradle` at 64, `maven` at 106), and both are at 0.85, so the Gradle record wins. Its tier is `design`; the pom's is `source` (`maven.rs` module doc: build-authoritative). Without the rule, the merged component would say `design` though a pom pinned it.
- **Scope:** the rule is scoped to Maven, as the Go rule is to Go, so no other ecosystem's merge changes.

**Alternatives**: a global `source` over `design` rule (could move components in other ecosystems with no measurement behind them); leaving the winner's tier (loses the pom's authority).

## R3. A deterministic order

**Decision**: the output sort (`deduplicator.rs::total_order`: package URL, parent, content hash, first source path) gains two final tie-breakers: the name, then the component's canonical serialisation (`serde_json`). With those, two different components can never compare equal. Groups are also iterated in sorted-key order, not `HashMap` order. That part is defensive and fixes less than it seems:
- within a group, records arrive in input (reader) order whatever the map type;
- the map's order is seen only before the final sort and by `fold_declared_not_cached`.

The tie-breakers are what fix #2007's flip. A mutation restoring the `HashMap` may change nothing observable.

**Measured**:
- The two copies of #2007 tie on all four keys, since both list the same source files first. In all three reproduction documents both carry the same `waybill:source-files` value (`["gradle/HelloWorldFunction","maven/HelloWorldFunction/pom.xml"]`, milestone 148's union). So their relative order was the `HashMap`'s, and the third reproduction scan swapped them.
- Spec 1542 made the order total for nested copies, with different parents and source paths. Copies sharing one package URL and one first source path were still a tie.

**Cost**: the serialisation runs only on a tie past the first five keys, which after this fix needs two components with the same package URL, parent, hash, first source path and name. None is expected; it is a guarantee, not a hot path.

## R4. Which consumers read `license.name` (clarification Q2)

**Decision**: an identifier the version's list lacks goes to `license.name`.

**Measured** (`measurements/consumer_probe.sh`, sbomqs v2.1.1, the quality tool the project already runs in milestone 770): four CycloneDX 1.6 documents differing only in one concluded license.

| License | valid | SPDX-listed | not restrictive |
|---|---|---|---|
| `SMAIL-GPL` in `id` | 5 | 5 | 5 |
| `SMAIL-GPL` in `name` | 5 | 5 | 5 |
| `MIT` in `id` (listed control) | 5 | 5 | 10 |
| prose in `name` (negative control) | 0 | 0 | 10 |

The consumer reads an SPDX identifier in `license.name` as it does in `license.id`, and the prose control shows the check discriminates. A first run without `acknowledgement` scored every case alike: that probe was blind, and the recorded one sets `concluded`, as waybill does.

waybill already writes `license.name` for every identifier not on the SPDX list (`LicenseRef-`, prose), so the form is not new to consumers of its documents.

## R5. The CycloneDX versions' license lists

**Decision**: embed each version's `spdx.schema.json`, as published in CycloneDX/specification's `schema/` on the `1.6` and `1.7` branches, and read its `enum` once.
- **Location:** `waybill-cli/src/generate/cyclonedx/` (`spdx-1.6.schema.json`, `spdx-1.7.schema.json`). The test validator serves the same files, so there is one copy.
- **The gate:** `license.id` takes an identifier only if the version being written lists it.

**Measured** (`measurements/license_lists.py`, `license_lists.txt`):
- **The spdx crate** (0.10.9, SPDX License List 3.27.0): 706 license ids.
- **CycloneDX 1.6's enum** has 704 entries (licenses and exceptions; last changed `4017ce48`, 2024-04-09) and lacks **69** of the crate's license ids.
- **CycloneDX 1.7's enum** has 778 (`f33fae5e`, 2025-09-08) and lacks **7**: the six `GFDL-1.x-invariants`/`-no-invariants` and `NOASSERTION`.

These reproduce #1928's numbers.

**Alternatives**: a generated text list per version (a second representation of data the schema file already is); taking the list from the vendored `cyclonedx-1.6.json` (it references `spdx.schema.json`, it does not contain it).

## R6. Which committed documents change

**Measured** (`measurements/unlisted_ids.py`, `unlisted_ids.txt`): 417 committed CycloneDX documents (414 at 1.6, 3 at 1.7). Two carry a `license.id` their version's list lacks:
- `public_corpus/image-postgres16/cdx.json`: `Artistic-dist` ×8, `SMAIL-GPL` ×2 (#1928's case; a corpus golden, refreshed through `public-corpus.yml`);
- `installed_tree_licences/brew_forms.cdx.json`: `HPND-export2-US` ×1 (spec 1713's fixture, added after #1928 was filed).

For #2007 (`measurements/maven_colon_names.tsv`): 17 Maven components named `group:artifact`, all in six `catalog_facts/gradle_options/*.cdx.json` baselines (spec 1690). No SPDX document and no corpus golden holds one. Their `bom-ref`s are their package URLs and do not change.

## R7. The test validator

**Decision**: `tests/common/cdx_schema.rs`'s retriever serves the real `spdx.schema.json` for the validator's own version. One retriever per version, because both schemas reference `spdx.schema.json` by the same relative name.

**Measured**: today one `CdxRefRetriever` serves `{"type": "string"}` for both, which is why `image-postgres16` passed every suite. A control document carrying an unlisted `license.id` must fail each validator (FR-007).

## R9. #1633: the subject main module, held back whatever the count

**Decision**: `build_components` holds back the component whose package URL is the document graph's `subject_main_module`, in any ecosystem. This generalises spec 1618's CMake-only clause; the count rule stays for the cases it already handled.

**Measured** (built at the branch before the change; trees under the scratchpad, `measurements/bom_ref_unique.py`):

| Tree | Flags | `metadata.component` | In `components[]` too | Repeated `bom-ref` |
|---|---|---|---|---|
| one crate | none | the crate | no | 0 |
| one crate | `--root-name` | synthetic | the crate (as a sibling) | 0 |
| root crate + 2 members | none | root crate | **yes** | **1** |
| root crate + 2 members | `--root-name` | synthetic | the root crate (as a sibling) | 0 |

- **What `metadata.rs` promotes:** for a `ResolvedRootSubject::MainModule` subject, `metadata.rs` promotes exactly that component. `document.rs` computes the same subject's package URL as `subject_main_module`.
- **Why the old rule missed it:** the builder's rule counted main modules, and held one back only when it was the only one.
- **When nothing more is held back:** under an override or an explicit image, `subject_main_module` is `None`, so the new clause holds back nothing beyond the count rule.
- **After the change:** spec 1654's "no twin" path applies to these roots, so `metadata.component` gains the properties `components[]` would have carried.
- **What spec 1654 did not carry** (found by the gate, clarification 4):
  - **The subject's evidence.** `metadata.rs` wrote `evidence` only when the main module had occurrences (milestone 133). The removed twin had carried the root's identity evidence in 3 of the 9 documents. Measured over committed documents: 18 had a main-module subject without `evidence`, the 3 plus 15 single-root documents (npm, pip, Maven and uv roots recorded as `.`). Now built as the `components[]` entry's is: `build_evidence` with the derived closure identity, then the CPE (only when the subject's CPE is its own), identity-source and symbol evidence.
  - **The subject's role.** `metadata.rs` hardcoded `waybill:component-role` `main-module`. A synthesized Gradle or uv workspace root made the subject is `workspace-root`, which only its twin said. Now the component's own role. The parity walker `walk_cdx_components_and_main_module` admitted `metadata.component` only for `main-module`, so it now admits `workspace-root` too; a synthetic placeholder has no role and stays out (found by `requirements_owner` `o6`, whose A1 parity check lost the uv workspace root).
  - **Tests that encoded the duplicate.** 19 tests found the root by searching `components[]` alone, and two said so outright (`closure_subject`: "is also listed in `components[]`; that is today's shape"; `m1376_a_duplicated_root_is_not_counted_twice`). Each now looks at `metadata.component` too, and keeps its assertion. C209's counting rule in `sbom-format-mapping.md` no longer exempts a root elected from several main modules: it is absent from `components[]` and counts once. In `closure_binary_contents`, the subject's comparison across two machines now sets aside C214 and C215, which record what each machine read of the subject and which its twin used to carry.

## R8. Every path that writes `license.id` (T014)

**Decision**: the check applies where waybill chooses the slot. Both such writers are in `generate/cyclonedx/licenses.rs`, and every license waybill finds reaches one of them.

**Measured** (read from the code at `6a97ce88f`):
- **`array_entry`**: an identifier, a `LicenseRef-` or prose, one entry per value. Gated.
- **`license_entry_for_token`**: each operand of an `AND` split into entries. Gated.
- **Two callers reach both**, through `render_licenses`:
  - `builder.rs` for `components[]`;
  - `metadata.rs::build_metadata_component_licenses` for `metadata.component`.
- **Licenses from other sources reach the same writers.** A supplement's declared licenses are projected into the component's typed licenses first (`supplement::conflict::resolve_component`, per `metadata.rs`'s comment). deps.dev and ClearlyDefined enrichment also fill typed licenses.
- **A supplement's raw license objects are not written to `licenses`.** They are kept as the `waybill:supplement-licenses` property (C317), whose value is a string. The schema does not check it against any list.
- **The document's own data license** is `{"license": {"id": "CC0-1.0"}}` (`metadata.rs:1337`), and `CC0-1.0` is on both lists.
- **Operator-supplied patches** go through `sbom enrich`'s RFC 6902 patches (`sbom/mutator.rs`), which apply operator JSON as given. Not gated: waybill writes what the operator wrote.
- **`sbom edit`** (`edit/cdx.rs`) writes no license.

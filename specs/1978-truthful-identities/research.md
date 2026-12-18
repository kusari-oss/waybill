# Research: truthful identities (spec 1978)

Measured on main `b0999a0d` (2026-12-18) with the debug binary, `--offline`. Real trees were scanned the quality corpus's way, with an empty `HOME`, `GOMODCACHE` and `GOPATH`. Probes and their outputs are in `measurements/` (`before.md` has the numbers). `fetch_trees.sh` fetches every real tree below at its full commit.

## R0. What is wrong today, on real trees

`measurements/real_trees.sh` scans each tree and `count_defects.py` counts each defect.

| Tree | Components | Defect today |
|---|---|---|
| OctoPrint (`7ec56f4`; root `requirements.txt` is `-i …` plus `.`) | 81 | 1 `pkg:pypi/unknown`, with a PyPI supplier |
| Kotlin-Coroutines-and-Flow-UseCases-on-Android (`1432722`) | 36 | 13 Maven components versioned `$<variable>` |
| flutter_pokedex (`7e2b6d4`) | 142 | 1 SDK purl at `@0.0.0` beside version `0.3.3` (`_macros`) |
| tauri (`acbafd4`) | 2,066 | 3 placeholder names: `pkg:cocoapods/{{app.name}}_iOS` (main module), `pkg:cocoapods/{{this.name}}`, `pkg:npm/tauri-plugin-{{ plugin_name }}-api@0.1.0` (main module) |
| rustwasm/wasm-pack-template (`a6a6658`) | 2 | 1 placeholder name, the subject `pkg:cargo/{{project-name}}@0.1.0` |
| oven-sh/bun root `bun.lock` (`9749a871`) | 45 | none: its one non-registry entry today is a `workspace:` member |
| apache/solr (quality target pin) | 1,207 | none |
| bitwarden/android (quality target pin) | 344 | none |
| vuejs/core, guac-visualizer (quality targets) | 658, 902 | none |

**JavaScript lockfiles written by the tools themselves** (`measurements/js_lockfiles_probe.sh`). One `package.json` has a registry dependency, a git dependency (`github:sindresorhus/escape-string-regexp#ba9a4473…`) and a `file:` dependency. Each lockfile was written by npm 10.9.8, yarn 1.22.22, pnpm 12.23.0 or bun 1.4.4, then scanned:

| Manager | What the lock records for the git dependency | waybill today |
|---|---|---|
| npm (`package-lock.json` v3) | `version 5.0.0`, `resolved git+ssh://git@github.com/…#<sha>` | `pkg:npm/escape-string-regexp@5.0.0`, registry URL and supplier |
| yarn 1 | `version "5.0.0"`, `resolved https://codeload.github.com/…/tar.gz/<sha>` | the same as npm |
| pnpm | `version: 5.0.0`, `resolution: {gitHosted: true, tarball: codeload…}`; key `name@https://codeload…` | the codeload URL is the version |
| bun | `["escape-string-regexp@github:…#ba9a447", {}, "…-ba9a447", "sha512-…"]`, no version | the specifier is the version |

pnpm and bun also emit the `file:` dependency twice: once as its main module, and once as `@file:local-thing` with a registry URL. npm and yarn 1 emit it once, correctly.

**yarn Berry protocols** (the committed fixture `tests/fixtures/yarn_lock/dev_scope_protocols`):
- **Local:** `link:`, `portal:` and `workspace:` entries are versioned with yarn's `0.0.0-use.local` placeholder and given a registry URL.
- **Workspace members:** the workspace member also appears again as its main module.
- **`patch:`:** an entry's purl carries the protocol (`@patch:waybill-fixture-patched@1.0.0`).
- **`file:…tgz`:** an entry gets a registry URL.

**Gradle:** the Android tree's 13 come from two definition forms:
- 12 from Groovy local variables, `def lifecycle_version = "2.8.6"` inside the app's build file. The spec did not list this form, and it is the commonest here.
- 1 from `buildscript { ext.kotlin_version = '…' }` in the root.

No one-line `dependencies { … }` block with a declaration appears in solr's 98 build files, bitwarden's 12, the Android tree's 4 or tauri's 9.

**Pip named direct references** (clarify Q1). Measured on a synthetic file:
- `name @ git+https://…@<sha>` gives `pkg:pypi/name@<sha>`, with a CPE from the commit and a PyPI supplier.
- `git+…#egg=name` gives `pkg:pypi/name`, versionless, PyPI supplier.
- `name @ <wheel URL>` gives `pkg:pypi/name`, versionless, PyPI supplier, though the filename holds the version.

**Committed documents:**
- **The five patterns:** 0 of 1,531 committed JSON files carry any of them.
- **Placeholder markers:** 0 of 42,344 component and package names in 1,269 committed documents contain any marker (`{{`, `}}`, `<%`, `%>`, `${`, or their percent-encoded forms). The same search finds every template fixture's names, which is the positive control.
- **Pip direct references:** 1 fixture set carries one, `declared_url_credentials/ctl-golden` (3 documents; `waybill-fixture-cred @ https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz`).
- **JavaScript:** 0 committed documents carry `0.0.0-use.local`. The only committed lockfile with non-registry protocols is the yarn Berry fixture above, used by unit tests in `yarn_lock.rs`.
- **Corpus trees:** no lockfile in the cached corpus trees has a git dependency.
- **Python quality targets:** no requirements file in the four (flask, ansible, pytorch, pants-backend-ai) has a path, URL or VCS line. The search finds OctoPrint's `.`, which is the control.

## R1. A path requirement is named from its target's own manifest

**Decision:** the line's target directory is resolved from the requirements file's directory, and must lie under the scan root.
- **Has a `pyproject.toml`:** the entry is named and versioned by the function the pip reader already uses for main modules, `pip::build_pip_main_module_entry`. The identity is then the target's main-module purl, and the deduplicator merges the two into one component. The owner-edge pass (spec 1973, `declared_attach`) gives the requirements file's owner its edge to it. So FR-001's "an edge, no separate component" falls out of FR-002.
- **The owner's own project:** the nearest directory at or above the requirements file holding a `pyproject.toml` (OctoPrint's `.`; `..` from `requirements/base.txt`). The line is dropped, so there is no self-edge.
- **Outside the scan root:** never read, so a document depends on the tree alone (as R4 rules for Gradle). The line goes to C341 `path-outside-scan-root`.
- **Merged with a scanned project:** the component is that project's main module, and keeps its fields, including today's `PyPI` supplier on pip main modules. That claim about a scanned project is left to its own issue (spec Out of Scope); FR-004b and FR-013 are worded accordingly.
- **No pyproject, unreadable, or outside the root:** the line goes to the unnamed-declaration record.

**Rationale:**
- **No second rule:** one naming rule for every path line. A scanned project gets the same identity from both routes, so nothing special is needed for "is this a scanned project".
- **What pip reads:** `build_pip_main_module_entry` reads only `pyproject.toml`. `setup.cfg` is read for entry points only, and `setup.py` not at all. FR-002 is amended to say so.

**Alternatives:**
- an explicit "is this target a main module" lookup in a later pass: a second rule, and the pass runs after entries are converted;
- parsing `setup.py`: executable code, rejected by spec 677's posture.

**Changed at implementation (T014, T015):** no merge. pip's main-module synthesis merges a main module *into* an entry already read, and keeps that entry's fields: the first run gave the project `source-type: local` and the requirements mechanism. So a path line naming a project the scan reads emits no entry. Instead, its target's name is added to the requirements file's own project's dependencies (`pip::link_path_requirements`). The edge pass links the two main modules (FR-001's edge), and neither one's fields change. A file with no owning project (a scan root with no `pyproject.toml`) adds nothing: the target is a main module, attached to the root as every graph top is.

## R2. Archive URLs: name and version from the filename, URL as a qualifier

**Decision:** a wheel filename (PEP 427: `{name}-{version}(-{build})?-{python}-{abi}-{platform}.whl`) or an sdist (`{name}-{version}.tar.gz` / `.zip`) gives the version, and the name when the line names none (PEP 503 normalised).
- **The identity:** `pkg:pypi/<name>@<version>?download_url=<sanitised URL>`, with the URL also the component's download location.
- **Query string and fragment:** ignored for the filename.
- **A URL whose basename fits neither form:** named lines keep their name, versionless. Unnamed ones go to the unnamed-declaration record.

**Rationale:**
- **What the filename is:** both formats encode name and version by specification, so this reads, not guesses.
- **Why the qualifier:** `download_url` is purl's standard qualifier for "this exact artifact URL", and it keeps the registry gate (R5) false.

**Alternatives:**
- a bare `pkg:pypi/name@version`: claims PyPI, which may publish a different artifact under that version;
- `pkg:generic`: loses the ecosystem.

## R3. VCS requirements

**Decision:**
- **Unnamed** (no `#egg=`): `git_submodule::identity::identity(url, None, path, ref)` gives the repository identity: `pkg:github/<owner>/<repo>@<ref>` on a forge, `pkg:generic/<repo>?vcs_url=…` elsewhere, versionless without a ref. It carries `waybill:unresolved-reason` = `distribution name not in the requirement`.
- **Named** (`#egg=` or `name @ git+…`): `pkg:pypi/<name>?vcs_url=git+<sanitised url>@<ref>`, with no version.
- **Edge cases:** `subdirectory=` does not change the identity. `hg+`/`svn+`/`bzr+` keep their scheme in `vcs_url`.

**Rationale:**
- **Q1's rule:** a ref is never a version, so a versionless purl with the ref in `vcs_url` is the only truthful `pkg:pypi` form.
- **Shared identity:** the forge rule is shared with submodules (spec 1530), so a submodule and a requirement of the same repository at the same ref are one component.

**Alternative:** use the ref as the version, as today. Rejected at clarify.

## R4. Gradle variables: one resolver for both build-file readers

**Decision:** a new module `gradle/variables.rs`, used by `gradle/static_parser.rs` (Groovy) and `kotlin_dsl/build_script.rs` (Kotlin DSL).
- **Definitions read,** literal right-hand sides only (single- or double-quoted string, or bare number):
  - `def x = "…"`, `ext.x = "…"`, `ext { x = "…" }`, `ext["x"] = "…"`, `project.ext.x = "…"`;
  - Kotlin `val x = "…"`, `extra["x"] = "…"`, `val x by extra("…")`;
  - `buildscript { ext.x = … }`;
  - `gradle.properties` `x=…` / `x: …`.
- **References resolved:** `$x`, `${x}`, `${rootProject.x}`, `${rootProject.ext.x}`, `${project.x}`, `${property("x")}`, `${findProperty("x")}`, `${project.property("x")}`.
- **Order,** nearest first: the declaring file (last literal assignment in it), that project's `gradle.properties`, the root's `gradle.properties`, the root project's build files (`build.gradle`/`.kts`). The root is the directory holding `settings.gradle[.kts]` at or above the project, within the scan root. *Corrected at implementation (T042): this said the root build files came before the root's `gradle.properties`. Gradle 8.10.2 gives a subproject the root's `gradle.properties` first, because it sets them on every project (`measurements/gradle_order_probe.sh`).*
- **Never read:** the host's `~/.gradle/gradle.properties`, nor `-P` arguments.
- **One-line blocks:** the coordinate regexes accept a declaration after `{` or `;` on the same line (`(?m)(?:^|[{;])\s*(implementation|…)`), so `dependencies { implementation "g:a:1.0" }` is read (FR-010).
- **Unresolved version:** a versionless component, `waybill:unresolved-reason` = `Gradle variable <name> has no literal definition`.
- **Unresolved group or artifact:** no component, an unnamed-declaration record item with reason `gradle-variable-unresolved`.

**Rationale:**
- **Coverage:** the Android tree's 13 are all covered (12 `def`, 1 `buildscript ext`).
- **Simplicity:** literal values only keeps it static (no Groovy or Kotlin evaluation, Principle I's spirit and FR-021).
- **The order:** it is the order Gradle's own lookup reaches for these forms when nothing overrides them. A wrong guess is recorded, never emitted: an expression leaves the variable unresolved.

**Alternatives:**
- running Gradle: already exists as the opt-in `--gradle-resolve` tier (milestone 235), out of scope;
- per-reader resolvers: two copies would drift.

## R5. One registry gate for cargo, npm and pypi

**Decision:** generalise spec 1971's `cargo::from_crates_io` to `scan_fs::registry::from_public_registry(purl, source_type)`. It is true only when:
- the purl's ecosystem has a public registry the scan would claim (cargo, npm, pypi, pub);
- the purl has no `vcs_url`, `download_url` or `repository_url` qualifier;
- C1 `source_type` is not a non-registry kind (`git`, `url`, `local`, `path`, `workspace`, `file`, `link`, `portal`).

Every registry claim asks it: `supplier_from_purl`, `external_refs_from_purl`'s registry `website`/`distribution` arms, deps.dev key planning (C191 `not-queried:source-not-indexed`, online only, as 1971), and the ClearlyDefined coordinate. `from_crates_io` becomes a thin wrapper, so spec 1971's callers keep their meaning.

**Rationale:**
- **#2037's defect** is exactly 1971's defect in another ecosystem: the registry is claimed for an artifact that did not come from it.
- **One gate:** it is the only way the four claim sites agree.

**CPE:** unchanged. A CPE names a product and version, not a source. A git dependency at the lock's version names the same product. A versionless one gets no CPE, as today.

## R6. JavaScript non-registry dependencies, lockfile by lockfile

**Decision:** each lock reader classifies an entry's source and names it by one shared helper, `npm::source::Source`, with variants `Registry`, `Git { url, commit }`, `Local { target }`, `Tarball { url }` and `Patched { base }`. The classification per lockfile:

| Lockfile | Git | Local | Tarball | Patch |
|---|---|---|---|---|
| `package-lock.json` | `resolved` starts `git+`/`git:`/`github:` | `link: true`, or `resolved` a relative path | `resolved` an `https` tarball outside the registry | n/a |
| yarn 1 | `resolved` codeload or `git+…` | `file:` key | `https` tarball outside the registry | n/a |
| yarn Berry | resolution `@git+…`, `@https://github…#commit=`, `@github:` | `file:`, `link:`, `portal:`, `workspace:` | an `@https:` resolution | `patch:` wraps a descriptor |
| pnpm | `resolution.type: git`, or `gitHosted: true` with a codeload tarball | an importer or package `version: link:`/`file:` | `resolution.tarball` outside the registry | `patchedDependencies` keeps the base |
| bun | spec `@github:`/`@git+`/`@git:` | `@file:`/`@link:`/`@workspace:` | `@https:` | n/a |

Identity by variant:
- **Git:** `pkg:npm/<name>[@<lock version>]?vcs_url=git+<sanitised url>@<commit>`. The lock version comes from npm, yarn 1 and pnpm; bun has none, so its purl is versionless. A short commit (bun's `ba9a447`) is kept as written.
- **Local:** the target directory under the scan root holds a `package.json`, so its name and version form the identity, which equals that project's main module, and the two merge (as R1). Otherwise the lock's name, versionless. `0.0.0-use.local` is never a version.
- **Tarball:** `pkg:npm/<name>@<lock version>?download_url=<sanitised url>`.
- **Patched:** the wrapped descriptor's `name@version`, as a registry package. A patch file is local and changes nothing about which package it is. This is recorded as "found, not changed" for any provenance of the patch itself.

**Rationale:**
- **Where to decide:** the lock records the source in a different field in each format, so classification must be per reader.
- **One naming rule:** naming is shared, so the five readers cannot disagree.
- **Measured:** the two `file:` duplicates (pnpm, bun) disappear by merging, with no new edge code.

## R7. Templates: one check, one pass, one record

**Decision:**
- **The marker test:** `name_validation::template_marker(s) -> Option<&'static str>` is true when a name or namespace contains `{{` and `}}`, or `<%` and `%>`.
- **The pass:** a new entry pass, `pass:template-manifests`, first in `ENTRY_PASSES` (`package_db/entry_passes.rs`), runs over every reader's entries.
  - It finds the template manifests: the `source_path` of every entry whose name or namespace has a marker. A directory `source_path`, as the npm main module records, stands for its manifest.
  - It drops every entry whose source paths all lie in a template manifest, a template directory, or a same-ecosystem lockfile in a template directory (`lock_scope::is_lockfile`).
  - It keeps a lockfile any non-template main module also reads.
- **pip:** pip's own PEP 508 rejection (spec 677) drops a templated `pyproject.toml` before any entry exists. It reports the manifest through the internal fact `name_validation::REJECTED_TEMPLATES` when the rejected name has a marker, so the record is complete.
- **Not counted:**
  - `${`: it means an unresolved variable, which each reader handles (R4);
  - markers in versions: none measured, and a real name with a templated version is a different claim.
- **The record:** C342 `waybill:template-manifests`, a document-level `DocumentFact`, root-relative, sorted. A WARN names each file.

**Rationale:**
- **One place:** every reader's entries pass through the entry passes.
- **Before the root is chosen:** dropping there keeps a template from ever being chosen as the subject.
- **Safe markers:** they are measured safe (0 of 42,344 real names).

**Alternative:** check inside each reader. Rejected at clarify: five readers measured, and more would need it.

## R8. The unnamed-declaration record

**Decision:** C341 `waybill:unnamed-declarations`, a document-level `DocumentFact` built in `read_all` from an internal fact (`UNNAMED_DECLARATIONS`) that readers return.
- **Items:** `{"file", "declaration", "reason"}`, sorted and de-duplicated, absent when empty.
- **Reasons:** a closed vocabulary: `path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution`, `gradle-variable-unresolved`.
- **Archive members:** merged with `Across::Union` and a `Rebase` that writes `<archive>!/<path>`, as spec 1723's facts do.

**Rationale:** clarify Q2 chose one shared record. The fact channel (spec 1690) and `DocumentFact` (spec 1722) carry exactly this kind of record.

## R9a. Dart: the lock's version in SDK and git purls

**Decision:**
- **SDK entries:** a `source: sdk` purl carries the lock's version (`pkg:pub/_macros@0.3.3`). `flutter@0.0.0` is unchanged.
- **Git entries:** `pkg:pub/<name>@<lock version>?vcs_url=git+<url>@<resolved-ref>`. Today's form, `pkg:pub/<name>@<resolved-ref>?vcs_url=git+<url>`, puts the commit in the version.

**Rationale:**
- **SDK:** `dart.rs` writes a literal `0.0.0` (measured mismatch on flutter_pokedex).
- **Git:** this is a plan-time scope addition. It applies clarify Q1 and Q2's rule ("a commit or ref is never the version") to the one other reader in this batch whose purl does that. CocoaPods and spec 1971's cargo already follow the rule.
- **Not changed, found:** elixir's git sources are `pkg:generic/<name>@<sha>?vcs_url=…`. A generic purl claims no registry, so they are out of scope.

## R9. Predictions

- **Committed documents:**
  - only `declared_url_credentials/ctl-golden/{cdx,spdx-2.3,spdx-3}.json`, two components each:
    - `waybill-fixture-cred` becomes `pkg:pypi/waybill-fixture-cred@1.0.0?download_url=https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz`, with version `1.0.0`, a download location, and no `PyPI` supplier (R2);
    - the Dart git package `pkg:pub/waybill_fixture_lib@<ref>?vcs_url=git+…#plugins/waybill_fixture_lib` takes the lock's version, with the ref in `vcs_url` (R9a).
  - A second search found no other committed npm, pypi or pub component carrying a non-registry C1 or a `vcs_url`/`download_url`/`repository_url` qualifier. So the registry gate changes nothing else.
  - **Found at T036, not predicted:** three document rows follow from the pip component gaining a version (`goldens.md`). C209 counts one more component with CPE candidates; C104's reason no longer names pypi as unresolvable; pypi's composition becomes `complete`. `check.py` requires exactly these values.
  - **Found by the first read-only corpus run, not predicted:** ogmios's git dependency on a fork of `json-schema-to-typescript`, named as the registry package on main. In a document it shows no defect pattern, so the search above could not find it (`goldens.md`).
  - **Found at the gate (T040), not predicted:** spec 1690's `catalog_facts` baselines (`gradle`, `merged-archive`) write a one-line `dependencies { … }` block. US3 now reads it, so they change. `oneline_block.sh` shows the result equals the base's for the same block on several lines (`goldens.md`).
  - Everything else is byte-identical (0 carry any other changed pattern, R0).
  - `measurements/check.py`, after spec 1973's, masks exactly that component, and checks every other byte. Controls: a changed supplier elsewhere, a changed purl elsewhere.
- **Unit tests:** the yarn Berry protocol fixture's assertions in `yarn_lock.rs` change wherever they assert today's protocol identities. Each is predicted per entry in `contracts/js-non-registry.md`.
- **Corpus goldens:** unchanged (R0: no corpus tree has a changed pattern).
- **Quality corpus:** all 18 bands unchanged. The Gradle targets have no variables and no one-line blocks; the JavaScript targets have no specifier versions or duplicates; the Python targets have no direct references. The branch dispatch is the check.

## R10. Credentials in the new qualifiers

**Decision:** every URL put into a `vcs_url` or `download_url` qualifier, or a download location, passes `identifiers::sanitize::sanitize_declared_url` first, as `waybill:direct-url-source` already does (spec 1640, D17). `tests/declared_url_credentials.rs` gains the pip VCS, pip archive and npm git cases. It already fails on any credential text in any emitted field.

**Rationale:** these are new places a declared URL reaches the document, and spec 1640's rule is that none may carry credentials.

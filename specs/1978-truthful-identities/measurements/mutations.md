# Mutations on the decision points (T042)

`mutations.py` breaks one decision point at a time, runs the unit tests and `truthful_identities` it names, and restores the file. It was run after the PR opened.

**First run: 18 of 22 killed.**

| Area | Mutations | Result |
|---|---|---|
| The registry check: qualifiers, the npm/pypi/pub arm | g1, g2 | killed |
| pip: archive URLs, wheel names, a named VCS line's ref, the forge rule | p1–p4 | killed |
| pip: a line naming its own project | p5 | **survived** |
| pip: the path line's edge | p6 | killed |
| Gradle: the build file before its `gradle.properties` | v1 | **survived** |
| Gradle: the unresolved version (Groovy), an unresolved group, the one-line block | v2, v4, v5 | killed |
| Gradle: the unresolved version (Kotlin DSL) | v3 | **survived** |
| Dart: the SDK and git versions | d1, d2 | killed |
| npm: `github:` specs, specifiers as versions, git `vcs_url`, local duplicates | n1–n4 | killed |
| Templates: the `{{` marker, the lockfile taken along | t1, t2 | killed |
| Templates: a real main module sharing the template's directory | t3 | **survived** |

**Survivors, each followed up:**
- **p5** (the own-project drop removed): a named `pyproject.toml` is also skipped by the edge's own-name check, so the existing test could not tell the rules apart. They differ when the `pyproject.toml` names nothing. Added `us1_a_line_naming_its_own_nameless_project_gives_nothing`. **Killed.**
- **v1** (`gradle.properties` before the build file): no test defined one name in both. Before writing one, `gradle_order_probe.sh` measured Gradle 8.10.2's own order. The build file wins, as the rule says, but the probe found a **bug** in the next step. For a subproject, Gradle gives the root's `gradle.properties` before the root build file's `ext`: it sets those properties on every project. The rule had them the other way round. Fixed (spec FR-007, the contract and research corrected), and added `us3_the_order_is_gradles`, which covers both orders. v1 **killed**, plus the new v6 (the root order reversed) **killed**.
- **v3** (the Kotlin DSL's unresolved fallback removed): only the Groovy case was tested. Added `us3_an_undefined_kotlin_version_is_versionless_with_its_reason`. **Killed.**
- **t3** (`pure` always true): the test put a real project and a template of different ecosystems in one directory, where the rule never applies. A same-ecosystem case needs two gemspecs in one directory, and building one found a **bug**. The gem reader records the directory as a main module's source, so the directory match took the real gemspec as well. Main keeps it; the branch dropped it. Fixed as the code's comment and the contract intended: in a directory a real main module of the ecosystem shares, only marked entries go. A second fix came with it: `manifest_in` took the first gemspec in sort order, so C342 could name the real one, and it now takes the gemspec holding the marker. Added `us4_a_real_gemspec_beside_a_template_gemspec_is_kept`. The reworded t3 is **killed**, as are the new t4 (the first gemspec, not the marked one) and t5 (a marked entry not always removed). t1 and t2 were rerun against the new code: **killed**.

**Second run** (p5, v1, v3, v6, t1–t5): 9 of 9 killed. In total 25 mutations, all killed.

**Real trees:** all ten documents (`real_trees.sh`) are identical before and after the two fixes. No real tree measured here defines one name in both of a root's files, or puts a template gemspec beside a real one.

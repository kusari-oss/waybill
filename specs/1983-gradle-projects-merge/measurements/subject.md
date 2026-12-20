# A Gradle project component is no subject candidate (decided at implement time, 2026-12-20)

Analyze G1 gave each Gradle project component the role `main-module`, which
makes it a candidate for the document's subject (`generate/root_selector.rs`).
Measured at the US1 checkpoint on two real trees, that role made the root
project the subject and lost what the previous subject had reached. Mike chose
to keep the project components and their edges, with no role.

## Measurement

Offline, `HOME` empty, `--no-deep-hash`, no root override. `reach.py` counts
the components the subject does not reach. "Unexplained" uses the orphan
classifier's own definition: no `waybill:orphan-reason` and no C151
(`already_explained`, `generate/orphan_reason.rs`). The quality corpus passes
`--root-name`, which overrides the subject, so it cannot show this.

| Tree | Binary | Subject | Components | Unreachable | No orphan reason | `foreign-build-system` | Unexplained (Gradle) |
|---|---|---|---|---|---|---|---|
| solr `6c6c48a` | main `543f447` | `pkg:generic/solr@0.0.0` (placeholder) | 1206 | 0 | 0 | 0 | 0 (0) |
| solr | head, `main-module` | `pkg:generic/solr-root` | 1241 | 1195 | 99 | 758 | 79 (0) |
| solr | head, no role | `pkg:generic/solr@0.0.0` (placeholder) | 1242 | 0 | 0 | 0 | 0 (0) |
| operatorfabric-core `b5f9068` | main | `pkg:github/opfab/operatorfabric-core@b5f9068…` (repository) | 1751 | 626 | 121 | 0 | 79 (0) |
| operatorfabric-core | head, `main-module` | `pkg:generic/operator-fabric` | 1772 | 585 | 80 | 0 | 79 (0) |
| operatorfabric-core | head, no role | repository, unchanged | 1773 | 648 | 121 | 22 | 79 (0) |

The head rows include the implicit-parent fix (below). Before that fix, solr
with no role left 12 components unreachable.

## Why `main-module` failed on solr

solr's `build.gradle` files declare through the version catalog (`libs.…`),
which the static tier does not read, so its 778 Maven components come from the
`gradle.lockfile` pins alone. The placeholder subject depends on every
component nothing else reaches, the pins included. A project subject depends
only on its edges, and no edge reaches a pin. With no Maven component
reachable, the classifier then calls the 758 pins `foreign-build-system`,
although they belong to the subject's own build. The 79 unexplained are script
files (`test.sh` and the like) that only the placeholder had reached, and the
20 pins of the Kotlin DSL subproject `solr/ui`, which has no project component.

The same happens on the fixtures `mixed-dsl` (a Groovy root with a Kotlin DSL
subproject's declaration, `applib`) and `lock-transitive` (a lockfile pin the
build file does not declare): reached on main, an orphan with no reason under
`main-module`, reached again with no role. Both are now tests.

## The implicit-parent fix

`include "solr:api"` includes `:solr` implicitly. The first version linked a
project only to the paths `settings.gradle` names, so nothing linked the root
to `solr`; `solr`, `packaging` and their subprojects formed a cycle nothing
reached (12 components). Each prefix of an include path now hangs off the
nearest one before it that has a component (`solr:modules` has no build file,
so `solr:modules:clustering` hangs off `solr`). Test:
`us1_an_implicitly_included_parent_hangs_off_the_root` (fixture
`implicit-parent`, with an npm subject so that only the include edges can link
the projects).

## What follows

- No document's subject changes. The predicted subject changes (research R8,
  `gradle_options/none.cdx.json`; the `malformed` placeholder,
  `baselines.md`) no longer happen.
- A Gradle root project under another subject (the npm case, opfab's
  repository) is an orphan with `foreign-build-system` (A3); its declarations
  hang off it and carry C151, which the classifier counts as their explanation,
  as on main.
- Follow-up (to file with the PR): "a Gradle root project as the subject".
  It first needs each project to own the pins of its `gradle.lockfile`, and a
  Kotlin DSL subproject that a Groovy `settings.gradle` includes to get a
  project component.

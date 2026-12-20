# Real trees, before and after (T016, SC-004)

2026-12-20. Offline, a fresh `HOME` per scan (no local repository), `--no-deep-hash`, all three formats.

- **Base:** `waybill-base`, main's reader code (`ce6aa7f`, the same as `743cc95`).
- **Head:** `waybill-head`, this branch after T014.

| Tree | Commit |
|---|---|
| powsybl/powsybl-core | `c2a3c5e0ca8624cef9b7bd8bd0bfdf0356411397` (spec 1981's clone) |
| google/guice | `b0e1d0fab0167cd555ab8d262333c1a32db7d492` (the corpus pin) |

## powsybl-core

| Measure | Base | Head | Predicted (research M3) |
|---|---|---|---|
| Maven components | 185 | 151 | — |
| `@unknown` | 89 | **0** | 7 |
| `com.powsybl` `@unknown` | 35 | 0 | 0 |
| A name with more than one Maven purl | 34 `com.powsybl` modules | none | none |
| `excluded` | 43 | 17 | — |
| `excluded` `com.powsybl` names | 19 | 9 | 9 |

### Every `@unknown` resolves: the prediction of 7 was wrong in its cause

The census behind M3 counted only versionless declarations whose coordinate an in-tree POM manages (82), and called the other 7 managed outside the tree. Checked one by one with `xmllint` XPath, none of the 7 is:
- **2 are managed in the root `pom.xml`** (`net.java.dev.stax-utils:stax-utils`, `org.ow2.sirocco:sirocco-text-table-formatter`). Both entries have `<exclusions>`, and the census flattened each managed entry and matched its group and artifact greedily, so it read the exclusion's coordinates instead.
- **5 declare a `${…}` version that the root's `<properties>` define:**
  - `auto-service-annotations` (`${autoservice.version}`);
  - `maven-core`, `maven-compat`, `maven-plugin-annotations` and `maven-plugin-testing-harness` (`${maven.core.version}` and others).

  A placeholder version is also `@unknown`, and the broken chain hid the root's properties as well as its managed versions.

So R1 accounts for all 89. The head's 34 fewer components are the 34 `com.powsybl` modules that each appeared twice, now merged.

### The 10 `excluded` modules that become runtime match the prediction

`powsybl-action-ial-util`, `-cgmes-conformity`, `-commons-test`, `-iidm-impl`, `-iidm-test`, `-loadflow-results-completion`, `-loadflow-validation`, `-powerfactory-db`, `-powerfactory-dgs`, `-triple-store-impl-rdf4j`. Each has a compile or scope-less declaration somewhere; none was newly excluded.

### The 9 that stay `excluded`: SC-004's wording is narrower than the rule

SC-004 says each one "is declared only at test scope". Measured, none has a compile, runtime or scope-less declaration. But seven also have a `provided` declaration, all from `distribution-core/pom.xml`, and test merged with provided is build (`merge_lifecycle_scope`):

| Module | Declarations | Base lifecycle | Head lifecycle |
|---|---|---|---|
| `powsybl-cgmes-model-alternatives` | 1 test | test | test |
| `powsybl-cgmes-model-test` | 1 provided, 5 test | test | build |
| `powsybl-config-test` | 1 provided, 45 test | test (twice) | build |
| `powsybl-iidm-tck` | 1 provided, 1 test | build | build |
| `powsybl-itools-packager-maven-plugin` | 1 provided | build | build |
| `powsybl-psse-model-test` | 1 provided, 2 test | build | build |
| `powsybl-scripting-test` | 1 provided, 2 test | build | build |
| `powsybl-tools-test` | 1 provided, 13 test | test (twice) | build |
| `powsybl-triple-store-test` | 1 provided | build | build |

On main, three of these were `test` or `build` by which file was read first. All nine are still excluded from the runtime view.

### Test libraries: the prediction of 4 staying `excluded` was wrong

| Library | Declarations | Base | Head |
|---|---|---|---|
| `assertj-core` | 13 test, 3 scope-less (managed `test`) | excluded | excluded |
| `junit-jupiter` | 71 test, 1 scope-less, **5 compile** | excluded | runtime |
| `mockito-core` | 34 test, 1 scope-less, **2 compile** | excluded | runtime |
| `slf4j-simple` | 59 test, 3 scope-less, **1 runtime** | excluded | runtime |

The compile and runtime declarations are explicit:
- **junit-jupiter:** in the published test-support modules `commons-test`, `computation-local-test`, `tools-test`, `scripting-test` and `cgmes/cgmes-model-test`;
- **mockito-core:** in `tools-test` and `scripting-test`;
- **slf4j-simple:** in `cim-anonymiser`, a tool.

A coordinate any module needs at runtime is runtime (A4), so the head is right by the spec. The census counted an explicit `compile` under "scoped" together with `test`, so the prediction missed these. The managed scope does what R2 says: every scope-less declaration here takes `test`, and `assertj-core`, which no module declares at compile, stays `excluded`. Merging without R2 would have made it runtime.

## guice

Components and purls are identical, and so are all edges. Two scopes change, after the decision below:

| Component | Base | Head | Predicted |
|---|---|---|---|
| `com.google.truth:truth` | excluded, test | runtime | yes (M4) |
| `com.google.errorprone:error_prone_annotations` | excluded, optional, C122 `maven-optional-element` | runtime | **no** |
| `org.ow2.asm:asm` | excluded, optional, C122 `maven-optional-element` | unchanged | after the decision |

- **error_prone_annotations:** `core` declares it `<optional>true</optional>`, while `extensions/assistedinject` and `extensions/throwingproviders` declare it plainly. Merged, it is runtime. On main it was optional because `core/pom.xml` is read first. Research M4 looked only at managed scopes, and never ran the mixed-declaration check on guice.
- **asm:** `core` declares it `<optional>true</optional>` (compile scope), and `extensions/pom.xml` at `test`. `merge_lifecycle_scope` ranks optional below test, so the merge is test. That rule fits pip, where spec 1613's optional is a CI or docs requirements file. In Maven, `<optional>` restricts transitivity, not scope: core needs asm at compile and run time. Raised with Mike before the PR. **Decided:** in the Maven reader's merge, optional ranks just below runtime (spec, implement session). `asm` stays optional, with C122 `maven-optional-element`; test `us2_an_optional_declaration_outranks_a_test_one`. Rescanned: powsybl-core has no optional component before or after, so its figures above are unchanged.

`junit` and `truth-java8-extension` stay `excluded`, as predicted.

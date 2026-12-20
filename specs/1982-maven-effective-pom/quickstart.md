# Quickstart: verifying the Maven effective POM (spec 1982)

## The measured fixtures

`measurements/fixtures/` holds the reproductions. `measurements/scan.sh DIR` scans one offline with a fresh `HOME`, and prints each component's purl, scope, lifecycle scope, C122 derivation, tier, source files and unresolved reason, then every edge.

```sh
cargo build -p waybill
for f in chain chain-explicit chain-group-only scope scope-swapped plugin profile-mgmt optional; do
  echo "== $f"; specs/1982-maven-effective-pom/measurements/scan.sh specs/1982-maven-effective-pom/measurements/fixtures/$f
done
```

| Fixture | Today (main `743cc95`) | After |
|---|---|---|
| `chain` | `waybill-fixture-core@unknown` beside `@7.6.0-SNAPSHOT` | one `waybill-fixture-core@7.6.0-SNAPSHOT`, citing its directory and the leaf's `pom.xml` |
| `chain-explicit`, `chain-group-only` | one `waybill-fixture-core@7.6.0-SNAPSHOT` | unchanged |
| `scope` | testlib runtime; shared `excluded` (test) | testlib `excluded` (test); shared runtime |
| `scope-swapped` | shared runtime | shared runtime |
| `plugin` | runtime, plugin-dep, managed-plugin-dep, profile-dep: all runtime, each with an edge from the app | runtime unchanged; plugin-dep and managed-plugin-dep absent; profile-dep `excluded`, lifecycle `optional`, C122 `maven-profile`, edge kept |
| `profile-mgmt` | `waybill-fixture-managed@9.9.9` | `waybill-fixture-managed@unknown`, design |
| `optional` | `excluded`, lifecycle `optional`, C122 `maven-optional-element` | unchanged |

## Shapes the fixtures do not cover, as tests

- **A four-level chain:** the version still resolves (US1 scenario 2).
- **A chain whose top parent is outside the tree:** `@unknown`, with the reason naming that parent (FR-003).
- **A managed scope two parents up, and one from an imported BOM** (US2 scenario 3).
- **A declaration's own `<scope>compile</scope>` under a managed `test`:** compile wins (US2 scenario 2).
- **An active-by-default profile:** its dependency is runtime; its managed version and its property apply, and its property overrides the project's (US3 scenario 4).
- **A parent's active-by-default profile:** a child takes the version it manages.
- **An optional declaration merged with a plain one:** runtime, with no C122.
- **An upstream POM's non-default profile dependency:** not followed by the transitive walk.

## Real trees

- **powsybl-core** (`c2a3c5e`, the clone spec 1981 measured), offline with a fresh `HOME`.
  - **Before:** 185 Maven components; 89 `@unknown` (35 `com.powsybl`); 43 `excluded` (28 `com.powsybl`, 19 names).
  - **Predicted after:** 7 `@unknown`, each managed only outside the tree. No `com.powsybl` module twice. 10 of the 19 `excluded` names become runtime. `junit-jupiter`, `assertj-core`, `mockito-core` and `slf4j-simple` stay `excluded`.
- **guice** (`b0e1d0fa`, the corpus pin):
  - `truth` becomes runtime;
  - `junit` and `truth-java8-extension` stay `excluded`;
  - nothing else changes.

## Corpus and nightly

- `scripts/corpus-diff-local.sh` before the PR: only `maven-guice` is predicted to change, `truth`'s scope in its three documents.
- `quality-corpus.yml` dispatched on the branch: `maven-guice`'s band (packages, files, edges) is predicted unchanged.
- The bench: `maven-multi-module-medium` is predicted unchanged (research M2).

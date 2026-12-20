# Quickstart: verifying truthful identities II

## The measured fixtures

`measurements/fixtures/` holds the reproductions; `measurements/scan.sh DIR` scans one offline with a fresh `HOME` and prints each component's purl, version, tier, source files, role, unresolved reason and ranges, plus graph completeness.

```sh
cargo build -p waybill
for f in maven maven-dedup vcpkg conan gradle pants uvgit; do
  echo "== $f"; specs/1981-truthful-identities-2/measurements/scan.sh specs/1981-truthful-identities-2/measurements/fixtures/$f
done
```

| Fixture | Today (main `37f369e`) | After |
|---|---|---|
| `maven` | `pkg:maven/${project.groupId}/waybill-fixture-core@1.4.0-SNAPSHOT` | `pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT` |
| `maven-dedup` | 1 `waybill-fixture-common` (alpha) | 2: alpha and beta |
| `vcpkg` | zlib `@1.3`, png `@1.6.43` | zlib versionless, design, ranges `>=1.3`; png `@1.6.43` |
| `conan` | ranged `@[>=1.2 <2]`; no transitive; `complete` | ranged `@1.3.1?rrev=…`; transitive `@0.2.0?rrev=…`; lock cited |
| `conan` without its lock | as above | ranged versionless, ranges `[>=1.2 <2]`; all design; `partial` |
| `gradle` | 1 Maven component | 4 Maven components; web at `3.2.1` |
| `pants` | 4 Python components | 2: `pkg:pypi/waybill-fixture-ranged@1.2.0` and `pkg:pypi/waybill-fixture-gitpkg@0.4.0?vcs_url=…`, each citing both files |
| `uvgit` | git package twice (`pkg:generic` and `pkg:pypi?vcs_url`) | once, `pkg:pypi/waybill-fixture-gitpkg@0.4.0?vcs_url=…` |

## An unread declaration

Add `implementation 'com.example:x:' + rootProject.v` to `fixtures/gradle/svc/build.gradle`. Then:
- C341 holds `{"file": "svc/build.gradle", "declaration": "'com.example:x:' + rootProject.v", "reason": "gradle-notation-unread"}`;
- C105 includes `declarations-unread: 1 gradle`;
- C104 is `partial`;
- the log names `--gradle-resolve`.

## Corpus, before the PR

```sh
scripts/corpus-diff-local.sh
```

Expected (research R8):
- `pants-example-django`: 12 components removed, 12 gain `requirements.txt`.
- `haskell-language-server`: the reason text on 4 components.
- Everything else unchanged.

Any other difference, especially in `image-postgres16` from the dedup key, is explained before the PR. Six Nix targets are NOT COVERED locally; CI checks them.

## Real trees (SC-005)

Before and after, with the same binary pair, `--offline`:

| Tree | Measure |
|---|---|
| powsybl/powsybl-core | Purls containing `${`, and deps.dev lookups naming `${` (online run, warnings counted). |
| opfab/operatorfabric-core | Maven components, and `declarations-unread: N gradle`. Read plus unread should equal the declarations in its `build.gradle` files. |
| pantsbuild/example-django, StackStorm/st2 | Package names emitted both versioned and unversioned within one resolve. |
| waybill-test-fixtures `conan-project-medium` (`891f6342`) | Conan component count (was 38), lock cited. |

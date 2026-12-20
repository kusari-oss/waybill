# Contract: identities this spec changes

A consumer can observe each of these in all three formats: the CycloneDX `purl` and `version`, the SPDX 2.3 `externalRefs` PACKAGE-MANAGER purl and `versionInfo`, and the SPDX 3 `packageUrl` and `packageVersion`.

## Invariants (FR-015, FR-003a)

1. **No placeholders or ranges.** In the Maven, conan, vcpkg, Gradle and Python readers, no package URL contains `${`, and no version contains `[`, `]`, `<`, `>` or `,`. A component's version is never a vcpkg `version>=` floor.
2. **Namespaces never merge.** Two components whose package URLs differ in namespace are two components.
3. **One identity for a named package from git:** `pkg:pypi/<name>[@<version>]?vcs_url=<git source>`, from every reader that sees it.

## Shapes

| Case | Package URL | Version |
|---|---|---|
| Maven dependency `${project.groupId}:waybill-fixture-core:${project.version}`, group inherited | `pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT` | `1.4.0-SNAPSHOT` |
| vcpkg `{"name": "waybill-fixture-zlib", "version>=": "1.3"}` | `pkg:vcpkg/waybill-fixture-zlib` | empty; `waybill:requirement-ranges` = `>=1.3` |
| conan lock `waybill-fixture-ranged/1.3.1#1111…` | `pkg:conan/waybill-fixture-ranged@1.3.1?rrev=1111…` | `1.3.1` |
| conan lock `x/1.0@acme/stable#abcd%1700000000.0` | `pkg:conan/x@1.0?channel=stable&rrev=abcd&user=acme` | `1.0` |
| conan recipe `waybill-fixture-ranged/[>=1.2 <2]`, no lock | `pkg:conan/waybill-fixture-ranged` | empty; ranges = `[>=1.2 <2]` |
| Gradle `implementation boot.starterWeb`, `boot.starterWeb = "org.waybill.fixture:waybill-fixture-web:$fixtureWeb"`, `fixtureWeb=3.2.1` | `pkg:maven/org.waybill.fixture/waybill-fixture-web@3.2.1` | `3.2.1` |
| Pants lock git `waybill-fixture-gitpkg 0.4.0`, artifact `git+https://github.com/example/waybill-fixture-gitpkg.git@master` | `pkg:pypi/waybill-fixture-gitpkg@0.4.0?vcs_url=git%2Bhttps://github.com/example/waybill-fixture-gitpkg.git%40master` | `0.4.0` |
| uv lock git `Waybill_Fixture_Gitpkg 0.4.0`, `git = "…", rev = "<sha>"` | `pkg:pypi/waybill-fixture-gitpkg@0.4.0?vcs_url=git%2Bhttps://…%40<sha>` | `0.4.0` |

Qualifier order and percent-encoding are whatever `Purl::from_parts` produces (qualifiers sorted). The table shows intent, not byte layout; tests assert through `Purl::qualifier`.

## Source files after reconciliation

The reconciled component's `waybill:source-files` lists the lock and the `requirements.txt` that named it, in the existing sorted, deduplicated form.

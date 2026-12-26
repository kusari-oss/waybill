# Per-Reader Reason String Contract

**Milestone**: 236

Locked reason strings per reader. Byte-stable within a waybill build. Display-only per Q1 clarification — may be refined between releases without a semver-major bump.

## US1 — Top-5 ecosystems (P1)

| Reader | Reason string |
|---|---|
| **cargo** | `no matching entry in Cargo.lock` |
| **gem** | `no matching entry in Gemfile.lock` |
| **conan** (spec 1981) | `declared in conanfile; no conan.lock pins it` |
| **maven** | `no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback` |
| **vcpkg** (spec 1981) | `a version>= floor only; no override pins a version` |
| **npm/mod** | `no matching entry in package-lock.json / pnpm-lock.yaml / yarn.lock / bun.lock` |
| **npm/walk** | `workspace member; no lockfile-resolved version` |
| **pip** | `no version specifier in requirements.txt, and no lockfile in the scan pins it` |
| **pip/mod** (spec 1993, FR-007) | `declared in pyproject.toml; not in uv.lock` (or `poetry.lock`, `Pipfile.lock`): a lockfile beside the pyproject does not lock the name. Since spec 2012 (D5), a setuptools manifest's declaration names its own file (`declared in setup.py; …`, `declared in setup.cfg; …`) |
| **pip/pipfile** (spec 2012, #2125) | `declared in Pipfile; no Pipfile.lock`; `declared in Pipfile; not in Pipfile.lock` |
| **deno** (spec 2015, #2075) | `declared in deno.json; not in deno.lock`; `declared in deno.json; no deno.lock`; `declared in deno.json; deno.lock not read` |

## US2 — JVM + tool ecosystems (P2)

| Reader | Reason string |
|---|---|
| **kotlin_dsl/mod** | `Kotlin DSL declaration; --include-declared-deps enables emission; requires Gradle daemon for full resolution` |
| **kotlin_dsl/build_script** | `Kotlin DSL buildscript declaration; --include-declared-deps enables emission` |
| **scala** | `declared in build.sbt; no coursier-resolved lockfile` |
| **gradle_static** | `declared in build.gradle; US2 cache reader had no matching seed` |
| **helm** (spec 1993, FR-010: one per kind) | dependency `unrendered Chart.yaml dependency; the dependency chart is not fetched`; chart `Helm chart read from Chart.yaml; a deployment manifest, not an installed package`; template image `image reference in an unrendered chart template; --helm-render disabled or unavailable`; rendered image `image reference in the rendered chart; the image itself is not read`. Before spec 1993, every helm entry carried `unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable` |
| **yocto** | `recipe .bb declaration; no PV/PR resolution` |

## US3 — Long-tail ecosystems (P3)

| Reader | Reason string |
|---|---|
| **cocoapods** | `no matching entry in Podfile.lock` |
| **composer** | `no matching entry in composer.lock` |
| **dart** | `no matching entry in pubspec.lock` |
| **elixir** | `no matching entry in mix.lock` |
| **erlang** | `no matching entry in rebar.lock` |
| **haskell** (Stack-governed, no `stack.yaml.lock` governs it) | `declared in stack.yaml / .cabal; no stack.yaml.lock fallback` |
| **haskell** (a `stack.yaml.lock` governs it; spec 1678, #1790) | `declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read` |
| **haskell** (boot library under a lock whose compiler could not be established; spec 1678) | `supplied by the GHC the Stack snapshot names; compiler not established` |
| **haskell** (cabal-only) | `declared in .cabal / package.yaml; no cabal.project.freeze fallback` |
| **haskell** (freeze gave a range) | `declared in cabal.project.freeze as a version range, not a pin` |
| **pants_shell** | `pants shell tool pin without version specifier` |
| **pants_go** | `pants_go expected_version declared; no matching go corpus component` |

## Amendment — 2026-11-15 (issue #1517)

| Reader | Reason string |
|---|---|
| **cmake** (`FetchContent_Declare` / `ExternalProject_Add`) | `URL or GIT_TAG uses a CMake variable with no literal set() in the same file` |

Emitted when a `${VAR}` in `URL`, `GIT_REPOSITORY` or `GIT_TAG` has no single literal `set()` in the same file. Such a fetch was previously emitted as `pkg:generic/<name>@unknown`, a source-tier component with an invented version.

## Amendment — 2026-11-15 (issue #1520)

| Reader | Reason string |
|---|---|
| **cmake** (`find_package`) | `find_package() states a requirement; the version found at build time is not in source` |

Every `find_package` component is now design-tier, and a version argument is recorded as a range in `waybill:requirement-ranges` (`>=X`, `==X` with `EXACT`, `>=X, <=Y` or `>=X, <Y` for a CMake version range). Previously the highest declared minimum became the component version (milestone 155, Q1).

## Regression guard — NuGet (existing)

| Reader | Reason string (unchanged) |
|---|---|
| **nuget** | `no Version= on <PackageReference>, no CPM entry in Directory.Packages.props, no packages.lock.json entry` |

**FR-006 assertion**: this string is preserved verbatim across the milestone. Byte-identity test in `waybill-cli/tests/unresolved_reason_universal.rs` asserts the NuGet reader emits this exact string on the existing NuGet fixture pre/post merge.

## Milestone 670 — Python under-detection fix (reservations)

Reason strings reserved for milestone 670 (`670-pip-under-detection-fix`). Documentation-only reservations at T001; each string is source-inlined + registered in `unresolved_reason_universal.rs::locked_reason_strings()` when its owning PR lands.

| Reader | Reason string | Wired by |
|---|---|---|
| **pip/mod (pyproject_declared_deps)** | `declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback` | m670 PR-1 (m018 policy reversal) |
| **pip/setup_py** | `declared in setup.py install_requires; no uv.lock / poetry.lock / Pipfile.lock fallback` | m670 PR-2 (static var-indirection parser) |
| **pip/requirements_txt (direct-URL)** | `PEP 508 direct-URL entry; no rev extractable from URL` | m670 PR-3 (extended direct-URL handling) |

Notes:

- The existing pip row above (`no version specifier in requirements.txt, and no lockfile in the scan pins it`) remains authoritative for the unpinned-requirements-line case. The m670 additions cover distinct wire paths: manifest-declared, setup.py-declared, and PEP 508 direct-URL respectively.
- The m236 spec-Q2 lock at `unresolved_reason_universal.rs::m236_scope_matches_q2_clarification` (asserts `entries.len() == 17`) remains at 17 for the m236 milestone shipment. m670's source-side landings will introduce a separate assertion (or bump the count with a matching Q2 amendment) when PR-1/PR-2/PR-3 wire the strings in.

## Constraints

- Each string is ASCII English, <200 chars.
- No PII / paths / credentials (FR-010).
- Human-readable + boundary-naming (FR-002).
- Byte-stable within a build (FR-003).

## Verification

- **Per-reader unit test**: for each row above, a test in the reader's `mod tests` section asserts the exact string on a deterministic fixture (FR-009).
- **Cross-reader integration test**: `waybill-cli/tests/unresolved_reason_universal.rs` scans a directory containing all 18 fixtures (17 new + NuGet regression-guard) + asserts every design-tier component in every fixture's emitted SBOM carries the annotation with a non-empty string (SC-001).
- **Blacklist scan**: CI substring blacklist over the emission call-sites + emitted SBOM values (FR-010).

## Amendment — 2026-09-27 (issue #956)

Haskell shipped one string for three situations, and it named Stack in all of
them. A cabal-only project — no `stack.yaml`, none in its history, no versions
to be gained by adding one — was told its components were unresolved because
there was no `stack.yaml.lock` to fall back on. The remedy it actually needed,
`cabal freeze`, went unmentioned. A component emitted FROM a `cabal.project.freeze`
got the same string, which described the opposite of its situation: the lockfile
the message says is missing is the file the entry came out of.

The reason exists to tell an operator what to do. One string covering two
toolchains is wrong for one of them every time.

Which string a component gets is decided by path shape: a `stack.yaml` in the
`.cabal`'s own directory or an ancestor of it governs that package. A
`stack.yaml` elsewhere in the scan — a sibling project in a monorepo — does not,
which is the case that produced the wrong message.

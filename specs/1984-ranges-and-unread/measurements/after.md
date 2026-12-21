# After: the head against main `383eecb` (T023, 2026-12-21)

Same flags as `before.md` (offline, an empty `HOME`; the probes with `--include-declared-deps`; cpp-mongo with the quality harness's flags). Base documents are T001's.

## The probes

| Probe | Base | Head |
|---|---|---|
| `ranges-probe.sh` | 22 range or dynamic versions in eleven readers (20 flagged by the probe; Gradle's two `1.+` are written `%2B`) | 0. Every row is versionless with its requirement as written (`["1.+"]`, `["latest.release"]`, …), design tier, with C151. Every exact `1.4.0` control is byte-identical to main's. |
| `noversion-probe.sh` | 10 `@unspecified` (cocoapods, hex, pub); `[""]`/`["unspecified"]` requirements | 0 `unspecified`; no requirement recorded for a dependency that wrote none. Helm's versionless dependency still fails the cataloger (out of scope). |
| `exactforms-probe.sh` | `@=_1.4.0`, `@=1.4.0`, `@==1.4.0`, `@==_1.4.0`, `@[1.4.0]` (Maven, NuGet), `@1.4.0!!` | `@1.4.0` for each; `@r09` and `@v1.4.0` unchanged |

## Real trees

| Tree | Base | Head |
|---|---|---|
| dart-lang/http `3dff6d3` (no `pubspec.lock`) | 106 components, 75 with a range or `unspecified` version | 79 components, none. No (package, requirement), (package, file) or (package, role) pair of the base output is lost; the 27 fewer components are declarations of one package that now share a versionless package URL and merge (13 packages; for example `async`'s `^2.11.0`, `^2.5.0` and `^2.8.2` in three pubspecs), and a path dependency merged with the sibling project it names. |
| elixir-plug/plug `d3c95ac` (`mix.lock`) | 9 | 9, identical (the lockfile control) |
| quality corpus `cpp-mongo` `41a5752480dd` | 418 | 418; two package URLs change: `pkg:composer/google/auth@^v1.3.0` → `pkg:composer/google/auth`, and `pkg:cocoapods/gRPC-C++@unspecified` → `pkg:cocoapods/gRPC-C++` |

**Prediction miss:** the plan predicted one changed package URL in cpp-mongo (the composer range). Its census pattern did not include `unspecified`, so it missed the cocoapods placeholder. Both changes are this spec's, and the count is unchanged, so no quality band moves on their account.

## Found here, fixed before this record

Versionless, two declarations of one package (different ranges, different projects) share a package URL. Six readers dropped the second declaration as a duplicate, and Maven kept only the first range, losing requirements and declaring files that main had kept as separate components. An intermediate fix also dropped a sibling project whose versionless URL a path dependency shared. See spec.md (Session, implement); tests `us1_two_declarations_keep_both_requirements_and_files` and `us1_a_path_dependency_does_not_hide_the_project_it_names`; the loss check above was run on the final head.

# Wire contract: what a document says (spec 1993)

Every change is visible in the three formats; the CycloneDX form is given, with SPDX 2.3 and SPDX 3 carrying the same values through the existing annotation mapping.

## New and changed rows

| Row | Change |
|---|---|
| **C341** `waybill:unnamed-declarations` | two new `reason` values: `helm-image-templated` (a template image reference with `{{ … }}`), `helm-dependency-unreadable` (a `Chart.yaml` dependency entry that cannot be read). Both count as `declarations-unread: N helm` in C105 |
| **C105** | `declarations-unread` can name `helm` |
| **new row** `waybill:gem-platforms` | per-component property, a JSON array of strings: the `Gemfile.lock` platforms resolved for this gem name and version, as written there, in lock order. Absent when every line is `ruby` |
| **C289** `waybill:image-ref-raw`, **C290** `waybill:image-ref-unresolved` | not written since spec 1993: no component is built for a templated reference |
| **C151** `waybill:unresolved-reason` | helm: a reason per kind (chart dependency, chart, template image, rendered image); pip: `declared in pyproject.toml; not in <lockfile>` when a lockfile is there |
| **`waybill:source-files`** (helm dependency) | `["Chart.yaml"]` or `["Chart.lock"]`, not `[""]`; with a source, the dependency also gains what every sourced component has: C120 `waybill:workspace-member` (the source's directory, `["."]` at the root) and an `evidence.occurrences` entry with the file's hash (measured in the regenerated goldens, T013). A packaged subchart's dependency names the subchart's `Chart.yaml` as its chart component already does |

## Identity changes

| Before | After |
|---|---|
| `pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1__…` | no component; a C341 record |
| (chart lost: C104 `unknown`, `cataloger-failed: helm`) | the chart, its dependencies (`pkg:helm/<ns>/<name>` without `@` when versionless) and its images |
| `pkg:gem/ffi@1.17.2-arm64-darwin`, `…@1.17.2-x86_64-linux`, `…@1.17.2` | `pkg:gem/ffi@1.17.2` with `waybill:gem-platforms` |
| `pkg:pypi/zope.interface@7.0.3`, `pkg:pypi/a..b--c@1` | `pkg:pypi/zope-interface@7.0.3`, `pkg:pypi/a-b-c@1` |
| `pkg:generic/2@0.0.0-unknown` (archive member) | `pkg:generic/waybill-fixture-app@0.0.0-unknown`; `pkg:generic/waybill-fixture-a@1.0.0` for `waybill-fixture-a-1.0.0.tar.gz` |

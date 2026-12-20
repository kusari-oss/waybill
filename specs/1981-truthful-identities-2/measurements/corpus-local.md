# Local corpus diff (T027)

`scripts/corpus-diff-local.sh` on macOS (arm64), 2026-12-19: the working tree
(spec 1981, uncommitted) against its base `37f369eb0`. Six targets were NOT
COVERED locally (`hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`,
`hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`,
`nix-closure-slacklinker`); CI checks them. None reads Python, Maven, Gradle,
conan or vcpkg input.

Goldens that differ: three targets, all three formats each. Compared per
component (purl, version, properties), per metadata property, and per
dependency entry.

| Target | Predicted (R8) | Observed |
|---|---|---|
| `pants-example-django` | 12 unversioned `pkg:pypi/*` removed; their locked twins gain `requirements.txt`; edges retarget | 47 → 35 components: the 12 removed (ansicolors, django, django-debug-toolbar, django-stubs, gunicorn, protobuf, pytest, pytest-django, requests, setuptools, translate, types-requests); each locked twin gains `requirements.txt` in `waybill:source-files` and `.` in `waybill:workspace-member` (`["lockfiles"]` → `[".","lockfiles"]`); the root's edges retarget to the locked versions (**corrected:** 9 did, and 3 were lost, see close-out.md; the comparison printed only the first six edges and they were not counted); `waybill:cpe-coverage` follows the count. SPDX 2.3 48 → 36 packages, SPDX 3 494 → 386 elements. |
| `haskell-language-server` | the reason text on 4 components | exactly that: docutils, myst-parser, sphinx, sphinx-rtd-theme, `waybill:unresolved-reason` → `no version specifier in requirements.txt, and no lockfile in the scan pins it`. Nothing else. |
| `pants-example-python` | **not predicted** | 12 components before and after. `setuptools@56.2.0` and `types-setuptools@57.4.18` gain `requirements.txt` in `waybill:source-files`, and the root gains edges to both. |

**Why `pants-example-python` was missed, and why the change is right.** R8
counted names emitted twice. This target has none: its two range
requirements (`setuptools>=56.2.0,<57`, `types-setuptools>=56.2.0,<58`) were
already folded into their lock entries on main, but without citing
`requirements.txt` and without the root's edge. Its two `==` requirements
(`ansicolors`, `pytest`) had both on main, through the dedup of identical
purls. After the change, all four requirements are cited and depended on
alike (FR-011's citation). The prediction looked only for doubled names, not
for every requirement the reconciler matches. That is the spec 1973 lesson,
"a prediction reads only what emitters show", again.

Unchanged, as predicted: `maven-guice` (R1's effective self coordinate),
`image-postgres16` and every other target (the dedup key change, R2).

**Rerun after the `g:a` change** (real-trees.md): the same three targets
differ, and each of their nine head goldens is byte-identical to the first
run's. No corpus target has a Groovy `g:a` declaration without a version.

# After (T029): the probe on the head

Head = branch `1993-component-names` working tree after US1–US4 (debug build), against main `24eb73c` (`baselines.md`). `./probe.sh <waybill> <out>` on both; each document compared whole, key-sorted, with serials, content hashes, SPDX IDs and the trees' path masked, in all three formats. Two head runs gave identical rows; their documents differ only in the CycloneDX `serialNumber`.

## Masked diff lines, base → head (CycloneDX / SPDX 2.3 / SPDX 3)

| Tree | Lines | What changed |
|---|---|---|
| `gem-plain`, `pip-plain`, `archive-gem-meta`, `archive-requirements`, `archive-npm-noname` (controls) | 0 / 0 / 0 | nothing (SC-005) |
| `helm-literal` (control) | 4 / 4 / 4 | the two reason strings (chart, template image) only (FR-010) |
| `helm-withver` (control) | 18 / 20 / 24 | the three reason strings; the dependency's `source-files` `[""]` → `["Chart.yaml"]`, with the C120 `["."]` and the `Chart.yaml` occurrence that follow (FR-010) |
| `helm-nover` | 285 / 310 / 411 | C104 `unknown` (`cataloger-failed: helm`) → `partial` (`transitive-edges-unresolvable: docker, helm`); the chart, both dependencies (`pkg:helm/example.invalid/waybill-fixture-nover` without a version) and the image appear (FR-001, SC-001) |
| `helm-placeholder` | 151 / 182 / 224 | both `__PLACEHOLDER_` components gone; C341 lists the three references (`helm-image-templated`); C105 `…; declarations-unread: 3 helm`, `generic` leaves `transitive-edges-unresolvable` (FR-003, SC-001) |
| `gem-platform` | 131 / 128 / 187 | three variants → `pkg:gem/waybill-fixture-native@1.17.2` with `waybill:gem-platforms` `["ruby","arm64-darwin","x86_64-linux"]`; `user -> native@1.17.2`; no `dead-lockfile-entry`; C104 `partial` (`multi-ecosystem-partial-root: gem`) → `complete`, equal to `gem-plain` (FR-004, FR-005, SC-002) |
| `pip-pyproject` | 128 / 136 / 222 | both `@unresolved` twins gone; C104 `partial` (2 orphans) → `complete` (FR-006, SC-003) |
| `pip-requirements` | 88 / 88 / 117 | `pkg:pypi/waybill.fixture.dotted@5.0` merges into `pkg:pypi/waybill-fixture-dotted@5.0` (`source-files` `["requirements.txt","uv.lock"]`); the root's edge goes to it; C104 `partial` → `complete` (FR-006, SC-003) |
| `pip-unlocked` | 2 / 2 / 2 | the reason `…; no uv.lock / poetry.lock / Pipfile.lock fallback` → `declared in pyproject.toml; not in uv.lock` (FR-007) |
| `archive-gem-bare` | 24 / 112 / 90 | `pkg:generic/2@0.0.0-unknown` → `pkg:generic/waybill-fixture-app@0.0.0-unknown` (FR-008) |
| `archive-two`, `archive-three` | 132 / 160 / 178; 228 / 194 / 228 | `pkg:generic/<n>@0.0.0-unknown` → `waybill-fixture-a@1.0.0`, `waybill-fixture-b@2.0.0` (and `waybill-fixture-0@0.1.0`), the same in both trees (SC-004). **And an orphan count that falls by one; see below** |

## Not predicted: a stale root index, exposed by the new names

In `archive-two` and `archive-three`, the orphan count falls by one (2 → 1, 3 → 2) and one archive component (`waybill-fixture-b-2.0.0.tar.gz`) loses `unowned-archive`, though nothing links to it. Instrumented once (a debug print, reverted with `cp`): graph completeness runs twice, and the second time it is given **4** components while the root selection's `ResolvedRootSubject::MainModule(2)` was computed against **5**. The file-tier `Gemfile` component that sorted at index 0 was removed in between. So `component_root_seeds` (`bfs.rs` ~105) seeds `components[2]`, which is now the `waybill-fixture-b` archive, as a root, while the real subject is seeded separately as `target_ref`.

On main the same stale index was harmless by accident: `pkg:generic/1@…` sorted before `pkg:generic/file-tier…`, so the removal did not shift the subject's index. The defect predates this spec (a root index reused across a component list that changed); this spec's names only make it visible. It is drafted as a follow-up (T032) rather than fixed here. Its reach on main is **not measured**: any scan in which a component sorting before the subject is removed between root selection and the second completeness pass could seed the wrong component, archives or not.

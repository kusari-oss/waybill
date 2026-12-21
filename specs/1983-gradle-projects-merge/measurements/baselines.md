# Committed test baselines (spec 1983)

## Found by the suite, not by research M3 (US1 checkpoint, 2026-12-20)

M3 predicted which committed documents change by reading them for Gradle
components. That missed every tree whose `build.gradle` declares nothing, and
every tree a test writes at run time. The full suite is the complete census of
byte-compared baselines, and at the US1 checkpoint it failed three tests M3 did
not name. Each failure is the new `pkg:generic/jvmapp` project component, for a
`jvmapp/build.gradle` holding only `plugins { id 'java' }` (or, in `malformed`,
an unclosed `plugins {`):

With the `main-module` role then in place:

| Test | Baseline | Change |
|---|---|---|
| `catalog_facts_byte_identity::malformed_inputs_give_the_document_and_warnings_they_gave_before` | `catalog_facts/malformed.{cdx.json,warnings.txt}` | `jvmapp` added. The subject moved from the cabal package to the placeholder `pkg:generic/waybill-fixture-root@0.0.0`, and the log gained the selector's warning. |
| `document_facts::s1722_archive_members_combine_by_their_rules` | `document_facts/archive-members/o.*.json` | `jvmapp` added, with no edges: its `build.gradle` declares nothing, and its lockfile's entries are not declarations (out of scope: transitive edges). |
| `document_facts::s1722_every_split_document_carries_the_document_rows` | `document_facts/split/*` | `jvmapp` became a split boundary with its own document, `jvmapp.generic.*`. |

The subject change in `malformed` was what a Maven module in the same place
gives on main (`sibling-probe.sh`):

| Binary | `jvmapp/pom.xml` | `jvmapp/build.gradle` |
|---|---|---|
| base `543f447` | `tree@0.0.0` (placeholder) | `pkg:hackage/waybill-fixture-hs@1.0.0` |
| head, `main-module` | `tree@0.0.0` (placeholder) | `tree@0.0.0` (placeholder) |

The same checkpoint's real-tree measurement replaced the role with none
(`subject.md`). With no role, measured by regenerating every failing baseline
and running `check.py` (2026-12-20):

- **`malformed`:** `jvmapp` added; the subject stays the cabal package, and the
  warnings are unchanged. `jvmapp` is an orphan under it
  (`orphaned-components-detected: 1`).
- **`archive-members`:** `jvmapp` added, as above.
- **`split`:** no new document and an unchanged manifest; the other split
  documents differ only in `waybill:cpe-coverage`'s `unaddressable` count.
- **Consequence rows** across the predicted files: `compositions`,
  `waybill:cpe-coverage`, `waybill:workspaces-detected` (which loses `.`: the
  base cited the directory `jvmapp` as a file, so its parent `.` counted as a
  workspace, #1843), `waybill:graph-completeness-reason`, and `lifecycles`
  (`pre-build` joins `design` in `none.cdx.json`: the project component is
  source tier, as a Maven module is).

`check.py` reports `ok` for all of them except US2's two C151 cases
(`gradle.cdx.json`, `merged-archive.cdx.json`), and its 6 controls are
reported. The baselines were restored, to be regenerated together at T022.

## `--gradle-resolve` baselines (US3, 2026-12-20)

T014 removed `gradle_options_context.rs`'s replacement of the scan directory
by `<scan-dir>`. The five subprocess-tier documents (`daemon`,
`extra-configurations`, `resolve`, `resolve-buildscript`, `timeout`) then
change only in paths: `<scan-dir>/waybill-fixture-gradle` becomes
`build.gradle`, `<scan-dir>` becomes `.` (`waybill:workspace-member`,
`waybill:workspaces-detected`), and the occurrence's empty hash is filled.
`check.py` rewrites the base text that way and requires exact equality; a
control shows the unrewritten base differs. All 21 changed baselines then
reported `ok`, with 7 controls reported.

## T022: regenerated, checked, census (2026-12-20)

Regenerated with `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1` (test binaries
`catalog_facts_byte_identity`, `gradle_options_context`) and
`WAYBILL_UPDATE_DOCUMENT_FACTS=1` (`document_facts`). `git status` lists 21
changed baselines, every one predicted; `check.py` reports `ok` for all 21,
and its 7 controls are reported. `malformed.warnings.txt` is unchanged.

Invariant census (`census.sh`, research M2): C151 while not design tier, or
C122 while not optional, in every tracked `*.cdx.json`.

| Run | Documents | Violations |
|---|---|---|
| base `543f44708` (control) | 414 | 2: `catalog_facts/gradle.cdx.json`, `merged-archive.cdx.json` (#2064's `jvmapp`), as M2 found |
| working tree | 414 | 0 |
| C122 control: the `dedup` fixture scanned by the base binary | 1 | 1 (C122 on a runtime component) |
| the same, head binary | 1 | 0 |

M2 recorded 434 documents; this list is `git ls-files '*.cdx.json'`, and M2's
file list was not kept, so the 20 are not accounted for. Both lists find the
same two violations on the base.

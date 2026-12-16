# The ROCm SDK (T026)

`measure-full` in kusari-sandbox/waybill-fixture-therock-sdk, run 49898370558:
the branch at `99e836daf` against main `daf77d68`, three scans each.

- **CycloneDX:** `check_diff.py`'s three predictions applied to main's document
  give the branch's, with 0 unpredicted differences (serial and timestamp
  masked). Its control, a renamed component, is reported. The subject is TheRock's
  release root (`pkg:generic/rocm@7.14.0a20260612`), which already had its
  evidence. No `license.id` is unlisted in 1.6, and there is no Gradle or
  duplicated root, so nothing moves.
- **SPDX 2.3 and SPDX 3:** main against the branch differ in exactly the leaves
  two scans of main differ in: SPDX 2.3, 31,430 (`annotationDate` 31,405 + 24,
  `creationInfo.created` 1); SPDX 3, 1 (`created`). So nothing changes.

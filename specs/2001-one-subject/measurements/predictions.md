# Predictions (T005), written before the suite ran on the branch

Census over the committed documents under `waybill-cli/tests/fixtures`, each with a positive control through the same filter (the probe's own documents, which the filter flags):

| Fix | Candidates | Predicted |
|---|---|---|
| #1634/#1507: an SPDX subject that differs from CycloneDX's placeholder | **0** (control: the `zlib` tree, flagged in SPDX 2.3 and SPDX 3) | no document changes |
| #2060: an SPDX name `owner/repo` with no revision, on a repository subject with a commit | **0** (control: the `repo` tree, flagged) | no document changes |
| #2059 | a log line only | no document changes |
| #1804: a document named `image@sha256:<manifest hash>` | **1**: the `image-postgres16` corpus golden, a registry pull by digest | its SPDX 2.3 `name` becomes the reference (`docker.io/library/postgres@sha256:4c9405bd…`); SPDX values derived from the name (the 2.3 `documentNamespace`, and the SPDX 3 document name) may move with it; nothing else |

Tests: none in the repository asserts the `image@sha256:` name or the old warning text, by `git grep`. Quality: no image target, and the git targets are scanned with `--root-name`, so 0 of 18 should change. Bench: unchanged.

# Regenerated corpus goldens (T022)

`public-corpus.yml` with `regen_goldens=true`, run 50660998967, on the branch at `3dc42dad53f8e00fc0f033bfb9993666c71f8ec8`, the head when dispatched. The run's log checks out that SHA; the only other SHA in the log is the checkout action's own pin. It succeeded.

**Artifact `corpus-goldens-regen`:** 88 files: 87 goldens and one README.
- **Complete:** its 87 JSON paths are exactly the 87 committed goldens (0 paths in only one set).
- **Compared byte for byte** with the committed goldens: 84 identical, 3 differing. The 3 are `maven-guice`'s `cdx.json`, `spdx-2.3.json` and `spdx-3.json`, which is what the local corpus diff found (`corpus-local.md`).

The three were copied in with `cp`, and checked with `check.py`:

```text
ok   waybill-cli/tests/fixtures/public_corpus/maven-guice/cdx.json
ok   waybill-cli/tests/fixtures/public_corpus/maven-guice/spdx-2.3.json
ok   waybill-cli/tests/fixtures/public_corpus/maven-guice/spdx-3.json
# 3 changed files, 0 with unpredicted differences, 0 predicted but unchanged
```

All six `--controls` were reported.

In the committed `cdx.json`:
- `truth` and `error_prone_annotations` are runtime;
- `junit` is `excluded`, test;
- `asm` is `excluded`, optional.

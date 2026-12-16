# Corpus goldens (T027)

Per `docs/development/refreshing-corpus-goldens.md`.

- **Regeneration 1:** `public-corpus.yml` `regen_goldens`, run 49889491785, at
  `74758695f` (the three fixes, before the follow-on). Green; all 28 targets wrote
  their goldens.
- **`xtask corpus-diff`** of regeneration 1 against the committed goldens: 83 of
  84 pairs print `no semantic change after normalisation`. The one that differs
  is `image-postgres16/cdx.json`. Its `[56x] changed license.id` and
  `[32x] changed license.name` are corpus-diff pairing array entries by position
  after slots shift.
- **The prediction check** on `image-postgres16/cdx.json` (`check_diff.py`'s
  `check`, committed golden against regeneration 1): 0 unpredicted differences.
  Exactly 8 `Artistic-dist` and 2 `SMAIL-GPL` moved from `license.id` to
  `license.name`. Control (a renamed component) reported.
- **Regeneration 2:** run 49898314673, at `99e836daf` (after the follow-on),
  attempts 1 and 2. 27 targets wrote goldens byte-identical to regeneration 1
  (`diff -rq`), so the follow-on changes no corpus target and those 27 reproduce.
  `image-postgres16` wrote none, because Docker Hub refused the image pull:
  - attempt 1: `failed to fetch oauth token`;
  - attempt 2: `429 Too Many Requests`.

  Both are infrastructure failures, and the census runs failed the same way.
  - Why the follow-on cannot reach this target: it changes only a
    `MainModule` subject's evidence and role, and an image scan's subject is
    the image.
  - What checks it: the final read-only run with the PR is the check that this
    golden is reproduced at the current tree. It stands in for step 7's second
    regeneration, which Docker Hub prevented for this one target.
- **Installed:** `rsync -a --delete` of regeneration 1. Only
  `image-postgres16/cdx.json` changed.

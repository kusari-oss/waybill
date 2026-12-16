# The masked diff (T011)

Base `03e7381b`. Prediction `predicted.json` (written by `predict.py` from the base's tracked files).

## Committed documents

`python3 -I -B specs/1964-file-hash-technique/measurements/check_diff.py --skip-dir public_corpus`, after the 27 suites in `suites.md` were regenerated and re-run without their variables (all passing):

```
checked 471 files; 0 mismatches; skipped dirs: ['public_corpus']
```

- **Files changed:** 471 JSON documents, exactly the predicted set minus `public_corpus` (474 − 3). No unpredicted JSON file changed.
- **Fields changed:** in each, only the predicted ones. CycloneDX: 379 components, `evidence.identity[0]` to `hash-comparison` at 1.0. SPDX 2.3 and SPDX 3: 374 packages each, D1 to `{"confidence":1.0,"technique":"hash-match"}`. Every copy of a nested component is checked.
- **Everything else** in each document is equal to the base.
- **Controls** (`--self-test`): a changed component name, a predicted component left at `manifest-analysis`, and a changed unpredicted file are each reported.

## The one baseline that is not a document

`os_readers_on_trait/rpm.sha256` is a digest baseline: spec 1696 stores that case's documents as SHA-256 because they hold real package names, so `predict.py` could not see it. Checked by reversal:
1. the test's hashed texts were dumped through a temporary patch (the test file was restored with `cp` and checked with `cmp`);
2. each dump's SHA-256 equals the new digest, and parsing and re-serialising it reproduces it byte for byte (the control);
3. setting the one `file-sha256` component back to its old values (CycloneDX `manifest-analysis` at 0.85; SPDX D1 `package-database` at 0.85) reproduces the **old** digest for all three formats.

So the rpm case changed by one predicted component per format and nothing else. `warnings.txt`'s digest is unchanged.

## Merges

No merge outcome moved: a moved merge would change a component's presence, `also`, or occurrences, and the masked diff shows no difference outside the predicted fields. Research R3's prediction holds.

## Corpus goldens

Refreshed through `public-corpus.yml` with `regen_goldens: true` (run 49699798689, "scanned commit:" `d37e19dc`), never locally. Of the artifact's 28 targets (88 files), only `image-postgres16`'s three documents differ from the branch, as predicted. They were copied in (checked with `cmp`), and the full check over every predicted file passes:

```
checked 474 files; 0 mismatches; skipped dirs: []
```

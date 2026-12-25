# Predictions (T006), written before the full suite and the corpus run

## Method

Every directory under `waybill-cli/tests/fixtures` (two levels, 685 directories) was scanned with `main`'s binary (`--offline --no-deep-hash`), keeping the WARN lines that are one of this spec's sites (`sites.txt`, the in-scope messages).

## Suite

- **One fixture hits a site:** `pants_pex/corrupt_lockfile`, at pip's Pants-fallback `uv.lock` site (`uv_lock.rs:290`). A test asserting its C104 or C255 changes: C255 gains a `pip` `unreadable-entry` for the lock; a `complete` C104 becomes `partial`.
- **Trees built inline by integration tests** cannot be found this way. A test that writes a broken lockfile or manifest for one of the eight readers, and asserts `complete` or an exact C255/C341, will change. I can't predict which; the suite will name them, and each is listed below once it has run.
- **Unit tests that call a reader directly** have no sink open, so the records are dropped (`losses.rs`). Predicted unchanged.
- **Baselines:** none predicted.

## What the suite found

The full suite failed 2 of 11687, both in the inline-tree class predicted above, not by name:
- `cataloger_byte_identity::malformed_manifests_give_the_document_and_warnings_they_gave_before`: `cataloger_malformed/doc.cdx.json`;
- `catalog_facts_byte_identity::malformed_inputs_give_the_document_and_warnings_they_gave_before`: `catalog_facts/malformed.cdx.json`.

Both are frozen documents of deliberately malformed trees. Regenerated with `WAYBILL_UPDATE_CATALOGER_BASELINE=1` / `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1`, and `git diff -U6` read:
- C255 gains `unreadable-entry` for gradle's `jvmapp/gradle.lockfile` and pip's `3rdparty/python/default.lock` in one, and for composer's `php/composer.json` and dart's `dart/pubspec.yaml` in the other;
- C105 gains `cataloger-input-partial: …`;
- the root's own composition goes from `complete` to `incomplete`, and the subject's per-ecosystem `dependencies: complete` record moves into it, as spec 1994's partial losses do.

Nothing else changed. The `3rdparty/python/default.lock` entry comes from that test's own inline tree (`catalog_facts_byte_identity.rs:86`, a truncated Pex lock), through pip's Pants-fallback site. `pants_pex/corrupt_lockfile`, the one fixture the scan found, is used by `pants_pex_reader` and `pants_coursier_jvm_reader`, which both passed unchanged.

## Public corpus and quality

A site fires only on a broken or malformed input. The committed public-corpus goldens and the quality targets are scans of real repositories at pinned commits, and a scan of one already logs any such WARN. **Predicted unchanged**, to be checked by the local corpus diff, the quality comparison and the CI regeneration run.

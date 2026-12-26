# Predictions, written before the suite

Inference from the code, not yet measured. Each is checked in `after.md`.

## Probe (`probe.py`, 6 trees)

- **Without the profile:** all 18 documents (6 trees × 3 formats) are identical to the base, with serial number and times masked. Measured on the head while building: identical.
- **With the profile:**
  - C binary: `executable`, `no archive`, `unstructured`, with a `file-mtime` version.
  - Go binary: `structured` (its BuildInfo module), with a version.
  - Tar archive: `non-executable`, `archive`, `structured`, with a version. Its member `run.sh` gets a file-tier `executable` but no version (D3, an archive member).
  - File-tier script: `executable`, with a version.
  - npm package: `non-executable`, `archive`, `structured`, keeping `1.2.3`.
  - `Cargo.toml`'s file component: `non-executable`, `unstructured`, with a version.

## The suite

- **Spec 1712's `.bsi.` baselines** (`bsi_sha512_deployable_hash`, 5 cases × 3 formats, and `installed_tree_licences`'s `doc_text.bsi`) change:
  - each component D5 covers gains the three `bsi:component:*` properties (CycloneDX);
  - SPDX 3's distribution files and non-distributed packages gain `software_additionalPurpose` and §8.2's comment;
  - each versionless D2 file gains `2026-01-01T00:00:00Z` (the time `common::pin_mtimes` sets) and C350, in all three formats.

  Their plain baselines don't change.
- **Nothing else fails.** No other test passes `--profile`, except `pants_shell_reader`'s SHA-512 check and the corpus invariant `file_hash_present`, which read hashes, not versions or these properties.

## Corpora

- The public corpus and the quality corpus scan without the profile, so every target is unchanged, with no golden changed and no band moved.

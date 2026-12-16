# Data model: File-level components name the technique that identified them (spec 1964)

No new types. One rule over existing ones.

## The rule

For an entry converted to a component (`scan_fs/mod.rs`, and the Nix closure contents mirror):

| Entry | Technique | Confidence |
|---|---|---|
| package URL contains `?file-sha256=` | `HashMatch` | 1.0 |
| otherwise, with a binary evidence kind spec 1648 maps | that kind's technique (`BinaryAnalysis` or `PackageDatabase`) | 0.85 |
| otherwise | `PackageDatabase` | 0.85 |

The `file-sha256` row is checked first. No file-level builder sets an evidence kind (research R1), so the order changes nothing today, and it states the intent: a file named by its hash is identified by that hash.

## Unchanged

- **The file tier's components** (`HashMatch`, 1.0), built directly.
- **Components identified from a file's contents:** banners, symbol fingerprints, linkage stand-ins, embedded source paths.
- **Merges** (research R3): a `file-sha256` component can only merge with components carrying the same hash, the same name and the same parent. All of them change together, so the confidence sort and the `also` record are unchanged.

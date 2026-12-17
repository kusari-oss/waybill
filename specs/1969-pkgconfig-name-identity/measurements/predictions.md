# Predictions (T017), written before the census runs

From `census_before.json` (census-1963 run 49898353691) and the code at this branch.

## Committed documents and corpus goldens

No change: none has a pkg-config record whose `Name:` names a corpus library (research R5). The gate must pass with no baseline regenerated.

## Homebrew Cellar (`macos/waybill-brew-cellar.cdx.json`)

**LibreSSL 4.4.1:**
- **Renamed and merged:** `openssl@4.4.1`, `libcrypto@4.4.1` and `libssl@4.4.1` (pkg-config) become part of `pkg:generic/libressl@4.4.1`, merged with the banner identification already at that purl.
- **CPE and C336:** the merged component keeps `cpe:2.3:a:openbsd:libressl:4.4.1:…`, and its `manifest-analysis` method gains C336's three `Name:` lines.
- **No OpenSSL CPE:** `cpe:2.3:a:openssl:openssl:4.4.1:…` is gone.
- **The versionless `pkg:generic/libressl`** (symbols of `libssl.60.dylib`) **joins** `libressl@4.4.1`. `libssl.pc`'s record lists that file (`names_library` matches `libssl.<N>.dylib` against the module name `libssl`, which stays the module name). Now that the record is named `libressl`, a name only LibreSSL lists, spec 1965's `reconcile_fingerprints` joins it instead of counting it `ambiguous`.
- **`libtls@4.4.1`:** unchanged.

**OpenSSL 3.5.10 and 4.1.1:**
- **Merged:** `libcrypto@X` and `libssl@X` become part of `openssl@X`, which keeps `openssl:openssl` and gains C336, two lines.
- **Versionless symbol identifications:** a versionless `pkg:generic/openssl` whose file one of those records lists joins `openssl@X`, by the same reasoning as LibreSSL's. A versionless one whose file no record lists is unchanged.

**Edges:**
- `openssl@X → libssl@X` and `→ libcrypto@X` become self-edges, which were always dropped.
- `libssl → libcrypto` (`Requires.private`) does too.
- Any other module's edge to `libcrypto@X` or `libssl@X` now points at the merged component.

**Document scope:** C209's counts change by exactly the merged components' contribution. Every other component is unchanged.

## Strawberry Perl (`windows/waybill-strawberry.cdx.json`)

OpenSSL 3.3.0: `libcrypto@3.3.0` and `libssl@3.3.0` become part of `openssl@3.3.0`, as above. `names_library` has no `.dll` form, so no DLL is attributed to those records, and no symbol join changes.

## Correction after the first census (clarification 4)

The first branch census (run 49935709495, at `f10cac24e`) also changed the ROCm SDK. libnl's five sub-library modules merged into `pkg:generic/libnl@3.12.0` by their `Name:` prefix, which this file did not predict. The rule is narrowed so that a file name the corpus does not list decides nothing. The SDK is again predicted unchanged, and the census is re-run at the narrowed commit.

## Everything else

Byte-identical, apart from the per-scan serial and timestamp, and file hashes that differ between runs because the inputs differ (spec 1968's census found Alpine `scripts.tar` and Windows System32). This includes the ROCm SDK (`measure-full`).

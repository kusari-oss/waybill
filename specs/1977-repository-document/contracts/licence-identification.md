# Contract: identifying a licence file

`licence_files::text::classify(bytes)`, used for installed trees (spec 1713) and root licence files:
1. Not UTF-8: `Unread(NotUtf8)` (unchanged).
2. An `SPDX-License-Identifier:` header in the first 4 KiB: `Stated` (unchanged).
3. A Debian machine-readable copyright file: `Stated` (unchanged).
4. **New:** an exact body (`known::identify`): `Stated([id])`.
5. Otherwise `Text { LicenseRef-<16 base32 of SHA-256>, text }` (unchanged).

## Exact body

**Normalise:** lowercase; quote variants (`'` `` ` `` `‘` `’` `‚` `‛` `“` `”` `„` `″`) become `"`; dash variants (U+2010 to U+2015, U+2212) become `-`; `https://` becomes `http://`; each whitespace run becomes one space; trim.

For each known licence, in table order:
1. **Find** the start phrase, then the first end phrase after it. The text between, inclusive, is the body.
2. **Body:** its SHA-256 (lowercase hex of the UTF-8 bytes) must equal the table's.
3. **Before:** every line before the one the body starts on is blank, contains `copyright`, `(c)`, `©` or `all rights reserved` (ignoring case), or is a title of at most 80 characters containing `licen`.
4. **After:** nothing follows, except for Apache-2.0, where the rest may begin `appendix: how to apply`.

One match gives that identifier. No match, or more than one, falls through to step 5.

| Id | Start phrase | End phrase | SHA-256 of normalised body |
|---|---|---|---|
| Apache-2.0 | `apache license version 2.0, january 2004` | `end of terms and conditions` | `95cef6332b35354c12f9d666ab9ff47002e6f7ef937924896882b2e0cdb7a0d6` |
| MIT | `permission is hereby granted, free of charge,` | `or other dealings in the software.` | `56959050891f7b737ac4e803051170c7197f02df73d80bd9a78d968e305bf558` |
| BSD-2-Clause | `redistribution and use in source and binary forms` | `even if advised of the possibility of such damage.` | `a63ef1112ebbd402f4b08567180951af8e947e407c24ee835882c6ffa65195d0` |
| BSD-3-Clause | same | same | `e67a28b98bc45809b4963df778c62512492386503bfb2d148039abcf2d3525a7` |
| ISC | `permission to use, copy, modify, and` | `performance of this software.` | `adb32713ffc84150d6a957c34528233536ce29dd918e04322753d8856a2adfb4` |
| MPL-2.0 | `mozilla public license version 2.0` | `defined by the mozilla public license, v. 2.0.` | `90e024818361d7a2343eb595cc9deaa86a051550dcafa36d585e5665af28f0d5` |

The hashes come from SPDX license-list-data `v3.27.0` `text/` (`measurements/licence_bodies.py`). A test asserts the Apache-2.0 row against waybill's own `LICENSE`, which `licence_match.py` measured as an exact match.

## Root licence files

Root licence files are files directly under the scan root whose name, ignoring ASCII case, starts with `license`, `licence` or `copying`. The `licence_files` cataloger already receives them (the walker dispatches on base names). It returns them as the internal fact `ROOT_FILES` in path order, and C264 is unchanged.

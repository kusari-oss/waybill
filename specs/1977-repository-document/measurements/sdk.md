# Installed-tree licences on the ROCm SDK (T039)

The shared classifier's new step (an exact licence body, research R3) also applies to spec 1713's installed-tree licence files. It was measured on a local copy of the ROCm SDK (16 GB) with the base binary (`54bee123b`) and the branch binary, both debug builds, offline, same tree.

**Query** (`sdk_cmp.sh`, kept in the scratch directory): components whose CycloneDX licence carries a `license.url`, which is C263's native carrier, and their licence identifiers.

| | base | branch |
|---|---|---|
| components | 3,880 | 3,880 |
| components with a licence from a licence file | 35 | 35 |
| changed | | 24: 23 `LicenseRef-…` → `MIT`, 1 `LicenseRef-…` → `Apache-2.0` |

**Control:** 35 is the count spec 1713 measured on the SDK, and the first form of the query (a C263 property, which CycloneDX does not write) found 0 in both, so it was corrected before use.

**Cross-check:** every licence file behind an identified licence on the branch (25 distinct `(id, file)` pairs) was put through `licence_match.py`, the probe written at plan time, independently of the Rust code. All 25 match as the branch says: 24 MIT, 1 Apache-2.0.

Nothing else differed in licence for these components; the other 11 keep their `LicenseRef` with the file's text.

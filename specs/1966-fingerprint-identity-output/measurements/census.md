# The census and the SDK with this branch (T023, T025)

## Census

| | waybill | census-1963 run | roots |
|---|---|---|---|
| base | `807fe27` (spec 1965's head; its waybill code equals main's `0184a216`, later commits change only documentation and tests) | 49766343244 | 17 |
| head | `c0529c4` | 49791768636 | 17, every scan exit 0 |

**Contract check** (`identity_check.py`, base rows from `identity_kinds.py` on the base run, `--expect-range 'static|pkg:generic/openssl=vers:generic/>=3.5.0|<3.6.0'`): 17 documents, 86 base rows, **0 findings**.
- Every component that carried symbol evidence at the base is present at the head. Its purl identity entry concludes its purl, its `binary-analysis` method states the evidence, the confidences follow its kind, and no C283 property remains (SC-001).
- Manifest-sourced components: 18 with `binary-analysis` at 0.8 (symbols only), 15 at 0.85 (a version banner too; one method per technique at its strongest evidence, FR-002).
- Each joined component's primary technique and `waybill:evidence-kind` equal the base's: no merge winner changed (research R9).
- **Ranges:** exactly one, as predicted (R9). `static: pkg:generic/openssl` (`waybill-fixture-static-sha256`) has `vers:generic/>=3.5.0|<3.6.0`, with evidence `series 3.5: defines 179 of the 190 symbols it added, and none of the 144 known symbols it lacks`. No component with a version carries a range (SC-003).

**Identifications:** spec 1965's `census_compare.py`, base against head, per file by name (names at `9aa3669`): no change. This spec changes what is written, not what is found.

## SDK (`measure-full`, run 49791775650: main `0184a216` against `c0529c4`)

- **Contract check**, with `--triple` on the head's three formats: 0 findings. 12 manifest-sourced components at 0.8, and 5 at 0.85: zlib, expat, gmp, liblzma, ncurses, records that a banner also identified. SPDX 2.3 and 3's C283 equal the CycloneDX value's counts.
- **CycloneDX, field by field against main:** 3,988 components at both. Exactly the 17 with symbol evidence differ, each in `evidence` (the identity's conclusion and value, and the confidence where symbols are the only binary evidence) and in the removed C283 property. Nothing else differs; metadata, dependencies and compositions are equal. No range: the SDK has no versionless OpenSSL.
- **Timing:** main 37.8, 39.5, 38.4 s (median 38.4); branch 39.3, 37.7, 40.0 s (median 39.3). The ranges overlap: within the run-to-run spread.

## Found while checking

`identity_check.py` first expected `binary-analysis` at 0.8 on every manifest-sourced component. The SDK showed 5 at 0.85: records a banner also identified, where the one `binary-analysis` method is the banner's. That is the contract's per-technique rule, so the checker and `contracts/output.md` now name the case, and the checker counts both.

# The census and the SDK with this branch (T031, T033)

The branch's CPE data is `measurements/toml_to_cpe.py`'s output. It equals the corpus data PR's `cpe/` byte for byte (kusari-sandbox/waybill-fingerprints#11, `41d1f4f`/`86bd90e`; `rows_equal.txt`), so these results hold at the pin; only C332's commit differs.

## Census (`census-1963`, 17 roots)

| | waybill | run |
|---|---|---|
| main | `f7772d3b` | 49815540856 |
| head | `d16592e8` | 49815548933 |

`cpe_compare.py --expect expected_additions.tsv`, per document and package URL (cpe, `waybill:cpe-candidates`, `syft:cpe23`; C209): 17 documents, **7 expected additions, 0 findings**.
- `census-1963-linux/waybill-sdk.cdx.json`: `sqlite3@3.51.3` → `sqlite:sqlite`.
- `census-1963-macos/waybill-brew-cellar.cdx.json`: `sqlite3@3.54.1` → `sqlite:sqlite`; `libpcre2-8`, `-16`, `-32`, `-posix` `@10.49` → `pcre:pcre2`; `libtls@4.4.1` → `openbsd:libressl`.
- Each document's C209 moves by exactly its additions, from `unaddressable` to `with_candidates`.
- No other component's CPE, candidates or secondary CPEs change (SC-003).

## SDK (`measure-full`, run 49815556373: main `f7772d3b` against `d16592e8`)

- `cpe_compare.py`: 1 expected addition (`sqlite3@3.51.3` → `cpe:2.3:a:sqlite:sqlite:3.51.3`), 0 findings.
- **CycloneDX, field by field:** 3,988 components at both. Only `pkg:generic/sqlite3@3.51.3` differs, in `cpe`. Metadata differs only in C209: `unaddressable` 3,835 → 3,834, `with_candidates` 28 → 29. Dependencies and compositions are equal.
- **SPDX 2.3 and 3:** the head's `sqlite3` package carries the same CPE (`cpe23Type` reference; `cpe23` external identifier).
- **Timing:** main 56.3, 56.4, 57.4 s (median 56.4); branch 57.1, 56.5, 58.1 s (median 57.1). The ranges overlap: within the run-to-run spread (SC-006).

## Found while checking (not this spec's)

- **The comparer's first version was wrong.** It kept one component per package URL. The census's Homebrew Cellar document has two components with the same package URL, `pkg:maven/com.amazonaws/aws-lambda-java-core@1.2.0`, and the two scans list them in opposite orders, so it compared different components and reported a CPE change that did not happen. It now compares every component of a package URL as a sorted list, and its self-test has a reordering control.
- **On main, two components share one `bom-ref`** in that document: the Maven package above, named `com.amazonaws:aws-lambda-java-core` in one and `aws-lambda-java-core` in the other (both from an `aws-sam-cli` template tree). Also `pkg:gem/debug@0.0.0-unknown`, once at top level and once nested. CycloneDX requires a `bom-ref` to be unique.
- **The two copies' relative order is unstable between scans**; every other component of the 4,613 keeps its position.

Both predate this spec (present at `f7772d3b`) and are left for their own issue.

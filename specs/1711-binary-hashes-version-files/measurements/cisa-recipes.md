# CISA rows 12–13 recipes (spec 1711 T010)

The six recipes are in `docs/cisa-2026-coverage.md` Appendix A and in `cisa-recipes.tsv` (key, expression). Each was run with `jq -r`.

## Base SDK (`d26b5360`, `base.md`)

```
== cdx12
928 of 3982 components carry a hash
file-sha256: 824 of 2692
application: 0 of 1050
file: 108 of 308
library: 820 of 2624
== spdx12
928 of 3354 packages carry a checksum
file-sha256: 824 of 2692
APPLICATION: 0 of 1183
ARCHIVE: 4 of 4
FILE: 0 of 200
LIBRARY: 820 of 1439
NONE: 104 of 528
== spdx3_12
824 of 3250 packages carry a hash
file-sha256: 824 of 2692
application: 0 of 648
file: 0 of 198
library: 820 of 1408
none: 0 of 424
test: 4 of 572
== cdx13 / spdx13 / spdx3_13
file-sha256: 824 of 2692 (all three); SHA-256 928 / SHA256 928 / sha256 824
```

SPDX 3 counts fewer packages and hashes than the other two because the 104 file-tier components are `software_File` elements there, not `software_Package`.

## A document with no hash (zero case)

The branch binary on a one-binary tree with `--no-hashes`, 3 components: every recipe prints 0 lines. The matrix test's non-empty rule therefore still fails a document without hashes.

**Positive control:** the same tree without `--no-hashes` prints `1 of 3 … / file-sha256: 1 of 1` in every format.

## After (branch SDK scan, T023)

See `sdk-after.md`.

`cargo nextest run -p waybill --test cisa_2026_coverage_matrix`: 8 of 8 passed with the new recipes.

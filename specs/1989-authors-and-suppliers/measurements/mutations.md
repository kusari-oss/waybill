# Mutations (T037)

plan.md's decision points, one mutation each, with spec 1988's runner (`mutations/run.py`; reverted with `copy`, never `git checkout`). Each runs `authors_and_suppliers`, `cargo_host_reads`, `sbom_user_metadata`, `holistic_parity` and the touched unit tests.

- **Positive control:** the filter alone, unmutated: `159 tests run: 159 passed`.
- **23 of 23 KILLED**, none survived, no build error; the tree reverted cleanly after each.

| ID | Mutation | Tests failing |
|---|---|---|
| R01 | gem: an installed gemspec's authors are not set | 2 |
| R02 | gem: the authors array is joined into one | 3 |
| R03 | npm: a string author is not parsed (email and URL kept in the name) | 6 |
| R04 | npm: the maintainers fallback restored | 1 |
| R05 | pip: Author-email is not split | 2 |
| R06 | pip: a distribution's authors are not set | 1 |
| S01 | the own-package rule dropped | 5 |
| S02 | the own-package rule applied to every component | 8 |
| O01 | npm: the own package's author dropped | 2 |
| O02 | pypi: the own package's authors dropped | 2 |
| O03 | gem: the own package's authors dropped | 1 |
| O04 | nuget: Authors not read | 1 |
| O05 | cargo: the own crate's authors dropped | 2 |
| O06 | cargo: authors.workspace = true not resolved | 1 |
| O07 | CycloneDX: the promoted subject's authors dropped | 4 |
| W01 | SPDX 3: the author Person's email identifier dropped | 8 |
| C01 | contact() returns the whole name | 2 |
| C02 | CycloneDX: a Person creator's email dropped | 2 |
| C03 | CycloneDX: an Organization creator's email dropped | 2 |
| C04 | SPDX 2.3: a creator's email dropped | 2 |
| C05 | SPDX 3: a creator's email identifier dropped | 2 |
| P01 | A5's CycloneDX extractor ignores the email | 6 |
| P02 | G5's SPDX 2.3 extractor ignores the email | 2 |

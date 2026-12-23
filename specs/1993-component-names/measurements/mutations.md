# Mutations (T035)

`mutations/run.py <out>` applies each mutation in `mutations/mutations.py` to the branch at `4106f1e1e`, runs `cargo nextest run -p waybill --bins --test component_names` (plus `--test helm_reader` for H1 and H2), records the verdict and reverts the file by copy. `results.tsv` has every run.

**Round 1: 21 of 24 killed.** The three survivors, and what each one meant:

| Mutation | Why it survived | Resolution |
|---|---|---|
| H9: helm's unread declarations degrade the helm composition only, not docker and oci | the mapping changes no document. A scan of the four helm probe trees with it removed was byte-identical, because only the helm reader builds `pkg:docker`/`pkg:oci` package URLs and all at the design tier, so their compositions are `unknown` already | **the mapping was removed** (`compositions.rs` is main's), with the docs that described it (research R1). It had been added at analyze time (finding A2) and could not be observed |
| G4: `waybill:gem-platforms` written when there are two or more platforms, instead of when one is not `ruby` | no test had a gem with a single non-`ruby` platform | unit test: `["java"]` alone is written |
| P3: the covered set keys raw names | every covering entry in the fixtures already had a PEP 503 name (uv writes them so) | integration test `s1993_us3_coverage_by_a_differently_spelled_entry`: a `requirements.txt` pin spelled `Waybill_Fixture_Mixed==2.1` covers a `pyproject.toml` declaration of `waybill-fixture-mixed` |

**Round 2: G4 and P3 killed.** H9's code is gone, so it has nothing left to mutate. 23 of the 23 remaining decision points are killed.

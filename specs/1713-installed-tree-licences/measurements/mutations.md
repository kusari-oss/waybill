# Mutations (T026)

`mutate.py` applies each mutation alone, runs the named test with nextest, then restores the file with a copy and compares it byte for byte. Killed means the named test failed.

| | Mutation | Killed by | Result |
|---|---|---|---|
| (a) | fuzzy name matching (strip - and _) | `none_several_case_prefix_and_already` | KILLED |
| (b) | the <P> condition removed | `s1713_us1_a_prefix_and_letter_case` | KILLED |
| (c) | several components: attach anyway | `none_several_case_prefix_and_already` | KILLED |
| (d) | an existing licence overwritten | `s1713_us1_existing_licences_and_os_claims_are_left_alone` | KILLED |
| (e) | the OS-claim filter removed | `s1713_us1_existing_licences_and_os_claims_are_left_alone` | KILLED |
| (f) | DEP-5 replaced by the free-form heuristics | `s1713_dep5_licenses_agrees_with_read_copyright_and_skips_freeform` | KILLED |
| (g) | an invalid header accepted as an id | `s1713_us1_stated_licences_become_spdx_ids` | KILLED |
| (h) | SPDX 2.3 keeps the placeholder | `s1713_us1_text_licences_carry_their_text_and_file_in_every_format` | KILLED |
| (i) | SPDX 3 keeps the placeholder | `s1713_us1_text_licences_carry_their_text_and_file_in_every_format` | KILLED |
| (j) | a concluded licence set | `s1713_us1_concluded_only_by_the_operator` | KILLED |
| (k) | Homebrew any_of read as AND | `every_contract_form` | KILLED |
| (l) | an unsupported form accepted | `forms_not_read` | KILLED |
| (m) | the root rung accepts a nested manifest | `s1713_us3_operator_root_and_nested_manifest` | KILLED |
| (n) | C264 written when empty | `s1713_no_inputs` | KILLED |
| (o) | the claim check without symlink resolution | `s1713_us1_existing_licences_and_os_claims_are_left_alone` | KILLED (second run; first run survived, below) |
| (p) | a license inside a do block read | `forms_not_read` | KILLED |
| (q) | shipped packages not exempt from scope propagation | `s1713_a_package_with_a_shipped_file_is_not_development` | KILLED |

**17 of 17 killed**, (o) after one fixture change.

## (o): survived at first, and why

- **First run: survived.** `doc_dpkg` has a doc directory that is a symlink to another package's directory, the shape `base.md` found in `image-postgres16`.
- **No order of the link changes that.** A link sorting before its target and one sorting after both gave the real path, checked with a debug print in `collect`.
- **Cause.** The shared walker builds every child path from its directory's canonical path (`walk_registry/walker.rs`, `child_path = canonical.join(&name)`), so the file arrives under its real directory. dpkg records each listed path with its canonical form (`insert_claim_with_canonical_cached`). A symlinked directory is resolved on both sides before `collect` sees it.
- **Also not killed by** a list that names the file through the link: the claim already carries the canonical form.
- **What only the resolved comparison in `collect` adds** is an unlisted symlink *file* pointing at a claimed file. The new test tree `doc_dpkg_unlisted_link_tree` has one, and kills (o). Its control asserts the file is a symlink.
- **`base.md`'s T003 note was corrected.** Its probe followed link paths; waybill's walker does not.

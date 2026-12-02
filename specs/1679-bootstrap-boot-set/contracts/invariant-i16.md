# Contract: corpus invariant I16 (spec 1679)

**Catches** two problems in a `--nix-closure` document:
- a library of a bootstrap compiler's set that is not a component;
- a component labelled with a bootstrap compiler that lacks the non-runtime marker in any format.

**Kinds**:
- `bootstrap-boot-set-incomplete`: for a bootstrap compiler C219 marks `in-table`, a library with a version for C219's `system` whose purl no component holds (under any C218 label).
- `bootstrap-boot-set-runtime`: a component whose C218 is that bootstrap compiler's label carries no non-runtime marker in CycloneDX, SPDX 2.3 or SPDX 3. This overlaps I12 for present components; it is kept so I16 is self-contained over the components it requires to exist.

**Identified independently of the producer**, as I14 is:
- the bootstrap compilers come from C219's `compilers` keys with the `ghc-binary-` prefix, excluding C219's `project`;
- the set comes from the two committed tables, read as files: `ghc_boot_dependencies.tsv` rows, with versions from `ghc_boot_libraries.tsv` for `all` and the system family;
- C203 is never read to decide what should be there.

**Applicability**: closure documents only (C219 has no `source` key). On the corpus, these are the five `nix-closure-*` targets.

**Must pass**: all five closure targets after regeneration. Documented in `docs/reference/sbom-invariants.md` beside I12–I15, with "Catches", "Identified", "Why it matters" and "When it fires".

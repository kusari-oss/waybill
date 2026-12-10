# Contract: TheRock release root (US3)

**Precondition.** `<scan root>/share/therock/therock_manifest.json` parses, `the_rock_commit` is a 40-hex commit, `rocm_package_version` is present, and no root is named.

**Output in all three formats:**
- **The root** is `pkg:generic/rocm@<rocm_package_version>`, name `rocm`, version `<rocm_package_version>`.
- **Its source:** a `vcs` reference `git+https://github.com/ROCm/TheRock@<the_rock_commit>`, through the existing mapping (row A10):
  - CycloneDX `externalReferences[]` `type: "vcs"`;
  - SPDX 2.3 `externalRefs[]` category `OTHER`, type `vcs`;
  - SPDX 3 `software_sourceInfo`.
- **A dependency** on `pkg:github/rocm/therock@<the_rock_commit>`, TheRock's component as today, which keeps its commit as its version (spec 1705).
- **The root-selection record:** `waybill:root-selection-heuristic` = `{"confidence":0.95,"heuristic":"therock-release"}`. As for every rule, it is written only when other main modules competed (`RootSelectionResult::record`); on a tree where `rocm` is the only main module there is no record, as at base. The SDK has competing Python main modules, so its document carries it.

**With `--root-name`/`--root-purl`:** the operator's root is used. `rocm` is kept and demoted to a library with `waybill:demoted-from-main-module` (milestone 860).

**Manifest not at the scan root, or no `rocm_package_version`:** no `rocm` component, and output is unchanged.

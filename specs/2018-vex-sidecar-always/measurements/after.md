# After: spec 2018, measured

`base.txt` is main (`cff375610`); `head.txt` is this branch, the same commands with the head binary. The checks the scripts run (`make verify-local`, `make verify-pr`) are reported in the PR body, not here: a file committed after them would be a new head they did not check (`docs/development/verify.md`).

## Without statements (`base.txt`, `head.txt`)

| | main | head |
|---|---|---|
| A CycloneDX-only scan | `"vulnerabilities": []`, 9 top-level keys | no `vulnerabilities`, 8 keys |
| `--output openvex=` with CycloneDX only | exit 1 | exit 0; no sidecar, since there are no statements |
| All three formats | no sidecar | no sidecar |

## With statements (the Nix-stub tests, no `nix` needed)

- **SC-002, main against head:** the ignored control `nix_closure_backport_vex::mains_cyclonedx_claims_are_the_heads_sidecar_claims`, run with `WAYBILL_VEX_SIDECAR_MAIN_BIN` set to main's binary, passes for the backport closure and the same closure with a nixpkgs declaration. Main's CycloneDX `vulnerabilities[]` claims, as (component, CVE, status), equal the head's CycloneDX-only sidecar claims. Its controls: main carried claims, and wrote no sidecar.
  `PASS [   0.907s] (1/1) waybill::it nix_closure_backport_vex::mains_cyclonedx_claims_are_the_heads_sidecar_claims`
- **US1, US2:**
  - A CycloneDX-only scan writes `app.openvex.json` beside `app.cdx.json`, holding the statements a three-format scan writes.
  - The document's one `exploitability-statement` reference resolves to it and carries its SHA-256.
  - `--output openvex=vex/w.openvex.json` moves it, and the reference follows (`vex/w.openvex.json`).
- **The real-Nix test** (`nixpkgs_declarations::every_sidecar_statement_is_a_graded_vex_statement`, `nix` on this Mac): the CycloneDX-only scan writes no `vulnerabilities` and a sidecar whose statements each carry an evidence grade.
- **Near tests:**
  - 193 unit tests: `cyclonedx::vex`, `openvex`, `edit::`, `scan_cmd` sidecar, `parity`, builder;
  - 123 integration tests: the VEX files;
  - 205 corpus-harness tests, including the two masking tests.

  All passed.

## Against the predictions (`predictions.md`)

- **Census corrected before any golden changed:** 428 committed goldens carry `"vulnerabilities": []`, not 440. The first census walked the working tree and counted 12 git-ignored `*.actual.json` leftovers. The key was removed from the 428 as text: all 428 were written `,\n  "vulnerabilities": []`.
- **Not predicted (build):** `DocumentGraph::retained_main_module_purls` was read only by the removed CycloneDX VEX code. The compiler's dead-field warning found it, and it was removed.
- **Not predicted (scope):**
  - Keyless signing and `sbom edit` already write top-level CycloneDX `externalReferences` (`attestation`, `bom`), so the reference is appended to them, and the edit's removal keeps them.
  - Parity F1 for CycloneDX dropped its "C193 alone" clause. Both formats now write a reference under the same condition (D6, amended).

# Loss paths (FR-003)

Each prediction was written before the run. Runs use the base release binary (`waybill-base-1700`) on trees in the session scratch directory, with `--offline --no-deep-hash`; tars are made with the system `tar`.

| Path | Predicted | Observed | Whole or partial |
|---|---|---|---|
| No scratch directory (`TMPDIR` a directory with mode 0500) | C252 lists the tar `unreadable`; one WARN | As predicted. `[{"format":"tar","path":"…d3.tar","reason":"unreadable"}]`; completeness `partial`; the one WARN is "no scratch directory for archives; none is opened". **Nothing else in the scan warned**, so this can be a real baseline (`no-scratch`), not the unit-test fallback | whole for the descent, recorded |
| A tar cut to 700 bytes | C252 `unreadable` | As predicted, no WARN | partial (one archive), recorded |
| A member whose rescan fails (a `Cargo.lock` at `version = 99` inside the tar: a fatal cataloger error) | C252 `unreadable`; one WARN | As predicted. WARN "scan of an extracted archive failed" | partial, recorded |
| An unreadable file in the tree (mode 000) | C95 counts it | As predicted. `file-inventory-unreadable=1`; completeness `complete` | partial, recorded |
| **An unreadable scan root** (mode 000) | the scan fails, or an empty document flagged incomplete | **Mismatch.** Exit 0, a document with the root only, completeness `complete`, no C95, no C255. Every cataloger and both tiers see nothing, and nothing says so | whole for **every** part of the scan |
| `--exclude-path` naming the root | no file-tier component | As predicted (baseline `root-excluded-orphan`) | the operator's choice |
| `--file-inventory=off` | no file-tier component | As predicted (baseline `inventory-off`) | the operator's choice |
| A zero byte budget, a member budget, the depth limit | C252 `over-budget` / `nesting-depth` | As predicted (baselines `tar-budget-zero`, `tar-over-members`, `tar-over-bytes`, `tar-nested-too-deep`) | the operator's choice, recorded |
| `--no-binary-scan=all` or `--no-package-db` with a tar | no archive found, so no descent and no C252; the file tier reports the tar itself where it walks it | As predicted. Under `dist/` (a build directory, #934) the file tier does not walk it either (`no-binary-scan-all-tar`); at the top it reports `waybill-fixture-bundle.tar.gz` (`no-binary-scan-all-tar-top`) | the operator's choice |

## Result

**No whole loss of either tier is unrecorded, except the unreadable scan root.** That one is not specific to either tier: the whole scan sees nothing and claims `complete`. A record naming only the file tier would be wrong, and so would one naming every cataloger, because the dispatcher never sees a failure. It is found, not changed, and filed as its own issue (T044). FR-012 therefore adds no record in this spec, and no document changes on its account.

A panic in either part ends the scan, as it does today. It was not measured.

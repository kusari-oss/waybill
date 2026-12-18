# caliptra-sw after the change (T025)

The same tree as `caliptra.md`, scanned with the branch's debug binary: online without a configuration, then with the builder's three configurations, and with the ROM's configuration under `--offline`. The tree was unchanged after all four scans (`git status --porcelain`: 0 lines). `classify.py` compares the ROM's `--split` document with cargo's own reach for the ROM's configuration.

| Row (first cargo edge set reaching it) | Crates | No configuration | Builder's configuration | Same, `--offline` |
|---|---|---|---|---|
| image | 28 | runtime 28 | runtime 28 | runtime 28 |
| proc-macro and what only it uses | 10 | build 6, runtime 4 | build 10 | build 10 |
| build edges | 28 | build 26, runtime 2 | build 28 | build 28 |
| dev edges | 153 | development 123, build 19, runtime 11 | development 153 | development 153 |
| other targets | 10 | development 5, build 4, runtime 1 | not-needed 10 | not-needed 10 |
| other features, or not from the ROM | 73 | runtime 26, development 27, build 19, optional 1 | not-needed 73 | not-needed 73 |
| pinned only by another lockfile | 16 | **gone** | **gone** | **gone** |

- **The document:** 302 cargo components besides the ROM in every case; it was 318.
- **With the configuration, the document matches cargo exactly:** runtime = cargo's image (29 counting the ROM), build = 10 + 28, development = 153, and everything else the lockfile pins is `not-needed` with C61 `cargo-configuration` (SC-001). Applied the same way under `--offline` (SC-006, with rustup's auto-install off).
- **Without a configuration:** the walk is the lockfile's graph, which cargo resolves for the whole workspace with every member's features unified. So the scopes are the lockfile's, not one build's. 11 of the dev row stay runtime:
  - 9 are in `cargo metadata`'s unified normal reach from the ROM for the ROM's own target and features: `arrayvec`, `asn1`, `caliptra-dpe`, `caliptra-dpe-crypto`, `caliptra-dpe-platform`, `chrono`, `constant_time_eq`, `serde`, `serde_core`. That is feature unification: another member turns on a feature that gives one of the ROM's dependencies a normal edge to them.
  - 2 (`libc@0.2.186`, `once_cell@1.21.4`) are not reached there. That resolve was filtered to the RISC-V target, so other targets are the likely cause (inference, not measured).
  - SC-003 is restated accordingly: without a configuration, dev-only crates are development except where the lockfile's unified graph gives them a normal path. A configuration (cargo's per-crate resolution) removes those.

FMC and runtime with their configurations, against cargo (`cargo_reach.sh` sets): see the table below.

| Crate | cargo image (with itself) | runtime in its document | cargo normal+build | build in its document |
|---|---|---|---|---|
| `caliptra-rom` | 29 | 29 | 67 | 38 (= 67 - 29: True) |
| `caliptra-fmc` | 28 | 28 | 40 | 12 (= 40 - 28: True) |
| `caliptra-runtime` | 41 | 41 | 57 | 16 (= 57 - 41: True) |

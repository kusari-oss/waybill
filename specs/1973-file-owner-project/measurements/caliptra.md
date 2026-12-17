# caliptra-sw (T017, SC-001, SC-002)

`chipsalliance/caliptra-sw`, branch `caliptra-1.x` at `8a529ebc`, the checkout specs 1971 and 1972 measured. Scanned online at `bb641e843` with no flag and with `--root-purl pkg:generic/caliptra-sw@1.0.0` (`--no-deep-hash`, CycloneDX). Locks fetched by `fetch_locks.sh`, byte-identical to the checkout's.

| | main (`0269ec120`, spec 1972's final scan) | branch |
|---|---|---|
| flake edges right / wrong / missing (`flake_edges.py`, 17) | 11 / 6 / 0 | 17 / 0 / 0 |
| root targets, no flag / `--root-purl` | 73 / 73 | 79 / 79 |
| unreachable components | 82 | 70 |
| unexplained (invariant I7's sense) | 0 | 0 |
| flake components reachable | 0 of 12 | 12 of 12 |
| same reach and reason, both scans (`check_caliptra.py`) | 810 of 810 | 810 of 810 |

Owners, as predicted (research R5):
- `pkg:cargo/caliptra-fpga-boss@0.1.0` depends on its flake's 3 root inputs (`nixpkgs@30e2e28`, `flake-utils`, `rust-overlay@b22d5ee`);
- `pkg:golang/caliptra.org/github-runner` on its 2 (`nixpkgs@30e2e28`, `flake-utils`);
- the root flake (a cargo virtual workspace) and `host-runner` (no project) go to the subject: 6 new root edges, 73 → 79.

The 12 fewer unreachable components are the flake inputs. The rest (38 `unowned-binary`, 5 `unresolved-indirect-require`, 3 `stale-go-sum-entry`, 1 `unowned-archive`, 1 `test-data-binary`) are unchanged.

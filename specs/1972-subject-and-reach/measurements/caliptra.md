# caliptra-sw (T030, SC-003, SC-004)

`chipsalliance/caliptra-sw`, branch `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with submodules (the checkout spec 1971 measured). Scanned online, `--no-deep-hash`, CycloneDX, with no root flag and with `--root-purl pkg:generic/caliptra-sw@1.0.0`. Checked by `check_caliptra.py`.

## Main (`a5235dbcf`), from #2014

| | no flag (placeholder) | `--root-purl` |
|---|---|---|
| root targets | 107 | 73 |
| orphan reasons | 1 | 60 |

Wrong labels in the `--root-purl` document: all 12 flake inputs `unreferenced-lock-node`; 4 of 7 Go modules `stale-go-sum-entry`. `kr/pretty@v0.1.0` reachable in the no-flag document and still carrying `unresolved-indirect-require`.

## Branch (`b1e13756e`)

```
root targets: no flag 73, --root-purl 73
no flag: 810 components, 82 unreachable, 0 unexplained, reasons {'unowned-archive': 1, 'unowned-binary': 38, 'test-data-binary': 1, 'reachable-only-through-unemitted-package': 12, 'stale-go-sum-entry': 3, 'unresolved-indirect-require': 5}
--root-purl: 810 components, 82 unreachable, 0 unexplained, reasons {same}
same reach and reason for 810 of 810 shared components
flake inputs: 12, unreachable ones all reachable-only-through-unemitted-package: True
  pkg:golang/golang.org/x/crypto@v0.38.0: reachable=False reason=unresolved-indirect-require
  pkg:golang/golang.org/x/net@v0.40.0: reachable=False reason=unresolved-indirect-require
  pkg:golang/golang.org/x/sys@v0.33.0: reachable=False reason=unresolved-indirect-require
  pkg:golang/golang.org/x/text@v0.25.0: reachable=False reason=unresolved-indirect-require
  pkg:golang/github.com/kr/pretty@v0.1.0: reachable=False reason=unresolved-indirect-require
PASS
```

- **SC-003:** both documents reach the same components and give each the same reason.
- **SC-004:** the 12 flake inputs are `reachable-only-through-unemitted-package`; the 4 indirectly required modules are `unresolved-indirect-require`.
- **FR-006:** every unreachable component is explained. The 82 unreachable components include the 22 file-tier scripts, which the file tier explains.
- **`kr/pretty`:** now unreachable, so its reason is the classifier's own, not a reader's leftover.

## The two flake inputs the edges mislabelled

The first branch run (before the reader's `waybill:nix-lock-referenced` marker) left `nixpkgs@380be19` (root `flake.lock`) and `nixpkgs@18dd725` (`fpga-boss` and `host-runner` locks) `unreferenced-lock-node`. Each is referenced in its lock, but the reader records a node's inputs by bare name, so in a lock pinning two `nixpkgs` revisions both edges resolve to one of them. The marker is computed from the lock's own graph, so the label no longer depends on those edges. The edges themselves are a follow-up issue.

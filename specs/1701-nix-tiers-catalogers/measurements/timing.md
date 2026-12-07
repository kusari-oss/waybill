# Timing and `nix` calls (FR-006, FR-013)

`timing.sh --tree <dir> 3000` writes the closure suites' project and a synthetic 3,001-derivation `nix derivation show` closure. No committed closure is larger than 7 KB, and spec 1503's CI capture is no longer stored (run 43629708718 keeps only its summary).

`timing.sh A B 5 <dir>` alternates release builds through a stub `nix` that logs every call. The flags are `--nix-closure --no-deps-dev --no-clearly-defined`, never `--offline`, which refuses the tier. One check run confirmed the scan reads the closure: `components-emitted: 2999`, no C190.

## Base against base

| | min | median | max |
|---|---|---|---|
| A | 0.584 | 0.601 | 0.643 |
| B | 0.582 | 0.617 | 0.686 |

`nix` calls: A 87, B 87, identical as multisets.

## Base against branch (T032)

The branch's release build is B; the base is A. Load average about 6.6 to 7.0, so each comparison is within one alternating run.

| Run | A (base) | B | B's median in A's range? |
|---|---|---|---|
| base vs branch | 0.612 / 0.618 / 0.624 | 0.599 / **0.614** / 0.661 | yes |
| base vs base, same conditions | 0.601 / 0.612 / 0.624 | 0.588 / 0.606 / 0.620 | (spread) |

Min / median / max seconds, n = 5.

**`nix` calls:** base 87, branch 87, identical as multisets. Moving the read gives `nix` neither more work nor different work.

**FR-013 holds.**

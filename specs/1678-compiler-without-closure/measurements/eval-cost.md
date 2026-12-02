# Evaluation cost of the compiler attribute (T006)

Run 2026-12-01 with nix (Determinate Nix 3.20.0) 2.34.6 on an aarch64-darwin host, evaluating for `x86_64-linux`. Script: `eval_cost.py` (`python3 -I -B`).

- **Variable:** one, the added `compiler = tryEval pkgs.haskellPackages.ghc.version` attribute.
- **Arm A:** the expression `versions_expr` builds at base `d1c1380e`.
- **Arm B:** arm A plus that attribute.
- **Inputs:** `haskell-security-advisories`' pinned nixpkgs `567a49d1913ce81ac6e9582e3553dd90a955875f` and its 242 non-main Hackage names. These are the names the tier asks about, taken from the committed golden.
- **Run order:** arms alternate.

## Warm store, N = 5 per arm

```
names: 242; revision 567a49d1913ce81ac6e9582e3553dd90a955875f; system x86_64-linux; mode warm; runs 5 per arm
arm B compiler: 9.10.3
A: min 0.46 s, median 0.47 s, max 0.49 s (0.49, 0.46, 0.46, 0.47, 0.47)
B: min 0.46 s, median 0.46 s, max 0.50 s (0.47, 0.46, 0.46, 0.46, 0.50)
```

## Cold store, N = 3 per arm (fresh `--store <dir>` and `XDG_CACHE_HOME` per run; nixpkgs fetched each time)

```
names: 242; revision 567a49d1913ce81ac6e9582e3553dd90a955875f; system x86_64-linux; mode cold (fresh --store and XDG_CACHE_HOME per run); runs 3 per arm
arm B compiler: 9.10.3
A: min 4.58 s, median 4.91 s, max 5.40 s (5.40, 4.91, 4.58)
B: min 4.91 s, median 5.04 s, max 5.06 s (5.06, 4.91, 5.04)
```

## Reading

- **Warm:** the attribute costs nothing measurable. The medians are 0.47 s (A) and 0.46 s (B), and the ranges overlap.
- **Cold:** fetching the nixpkgs source dominates, at about 5 s per run. B's median is 0.13 s above A's, inside A's own spread (4.58–5.40 s), so no difference is resolved at N = 3.
- **Spec figure:** the spec quoted 0.49–0.73 s warm for `ghc.version` alone. It is consistent with these runs.
- **Result:** evaluating the compiler does not need a separate `nix eval`, and adding the attribute to the existing one adds no cost these runs can resolve (FR-005).

Each cold run's store was about 115 MB (695 MB for six) and was deleted after the run.

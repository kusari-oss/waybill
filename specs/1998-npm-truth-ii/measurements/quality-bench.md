# Corpus, quality and bench (T014)

macOS arm64, 2026-12-23, the branch's work tree on main `a1e1f7d`.

- **Corpus** (`scripts/corpus-diff-local.sh`): `no golden differs`, exit 0. NOT COVERED here: the three `hpack-hs-*` and three `nix-closure-*` targets. **npm-express is effectively not covered for this change:** the local scan gives 370 components, all versioned, and CI's golden 45, 35 of them versionless (`workspace member; …` 43 times in `cdx.json`). Locally no dependency reaches the design-tier path. Prediction for CI's regeneration: npm-express changes in all three formats by the reason string only (`workspace member` → `standalone project`). Nothing else changes.
- **Quality** (18 targets, compared whole against spec 1995's head scans, which main reproduces): **4 of 18 differ**, each by the reason string only, every changed line `workspace member` → `standalone project`:

  | Target | Lines each way | Predicted |
  |---|---|---|
  | npm-express | 43 | yes |
  | pnpm-vue-core | 3 | **no** |
  | cpp-mongo | 3 | **no** |
  | ruby-rails | 7 | **no** |

  The miss: T005 predicted from the targets that are npm projects, not from every target holding a standalone `package.json` (a nested one in a C++, Ruby or pnpm repository). The cause is the one predicted; the population was too small.
- **Bench:** no fixture holds two npm lockfiles in one directory (T003). The added work is at most four file-existence checks per npm project that read a lockfile. Prediction, not measured: no timing change outside noise.

## CI regeneration

`public-corpus.yml` `regen_goldens`, run 51474886545, `scanned commit: 1b57820abb30a279faf0bfd513554529360ef385`, `corpus targets: ran=28 ignored=0`, `test result: ok. 45 passed; 0 failed`. Changed: `npm-express` cdx, spdx-2.3, spdx-3 only. Each has 43 lines each way, 129 in all, and every one is the reason string `workspace member` → `standalone project`, as predicted. Every other regenerated golden is byte-identical to the committed one.

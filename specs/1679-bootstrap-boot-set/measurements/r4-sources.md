# Research R4 sources (fetched 2026-12-02)

Both files were fetched with `curl -fsSL` into a scratch directory and read with `grep`/`sed` only, never executed.

| file | URL | sha256 | lines used |
|---|---|---|---|
| `hadrian.cabal`, GHC 9.10.3 | `https://raw.githubusercontent.com/ghc/ghc/ghc-9.10.3-release/hadrian/hadrian.cabal` | `fad3513fac7135d72f22272ccac5724fd69ad783b3f75670f7827e729ae7939b` | 155: `build-depends: Cabal (>= 3.10 && < 3.11) \|\| (>= 3.12.1 && < 3.13)` |
| nixpkgs `generic-builder.nix` | `https://raw.githubusercontent.com/NixOS/nixpkgs/nixos-unstable/pkgs/development/haskell-modules/generic-builder.nix` | `2fd6f72a12e472d6fec73066e7e75d213ffcc704c1d9161f87da3dbd8cf0d6b2` | 293: `nativeGhc = buildHaskellPackages.ghc;` · 307–310: default `Setup.hs` (`import Distribution.Simple`) · 806: `${nativeGhcCommand} $setupCompileFlags --make -o Setup …` |

The nixpkgs file is the branch head on the fetch date, **not** any of the five targets' pinned revisions. Research R4 labels the per-revision claim as inference.

To re-check: fetch both URLs, then compare `shasum -a 256` and the quoted lines. A moved branch head changes the second sha256; the quoted lines are what matter.

# Research: A bootstrap GHC's boot libraries as build-only components

All measurements below are on main `21dbbe3b` (2026-12-02). Its closure goldens are byte-identical to the spec's base `f15877ad`, because #1795 changed no closure golden. Inputs are pinned by sha256 in `measurements/`.

## R1. Which bootstrap boot libraries are missing (spec 1a): measured

`measurements/boot_sets.py` produces `measurements/boot-sets.txt`. Every count in this section, and in R2, is a line of that output.
- Every closure golden is on `x86_64-linux` and names one bootstrap compiler, which is in the table.
- Of 183 table rows across the five targets:
  - 74 are components today, all `excluded` with C203 `bootstrap-compiler`. Spec 1671 counted the same 74.
  - 109 are absent.
  - 53 of the absent share a purl with a runtime boot library of the project compiler.
  - That leaves **56** to add: moat 10, openai 13, shellcheck 13, slack-web 6, slacklinker 14.

**Decision:** add the 56. The 53 shared purls stay as they are (FR-003). One version is one component, the closure's rule (`closure_identity::emit_declared_edges`, spec 1655 R1). Demoting a runtime component because a bootstrap compiler also ships that version would contradict spec 1674's evidence that it ships.

## R2. A version both compilers ship that no component holds: measured, decided

On shellcheck and slacklinker, 4 of the libraries to add are versions the project compiler's release also ships: `ghc-compact@0.1.0.0`, `haskeline@0.8.2.1`, `system-cxx-std-lib@1.0` and `xhtml@3000.2.2.1`. Those are the two targets where the project compiler's output is not in the runtime closure (spec 1674's measurement), so spec 1674 added nothing there. On the other three targets the overlap is 0.

**Decision:** label them with the bootstrap compiler (C218 `ghc-binary-9.8.4`), so spec 1671's role pass marks them build-only.
- **Rationale:** the component exists because the bootstrap compiler's set includes it, and nothing shows the project compiler's copy is in the artifact. If it were, spec 1674's pass would run first, hold the purl as a runtime component, and this pass would skip it (R5 ordering).
- **Alternative rejected:** label them with the project compiler. That is spec 1655's rule for a library a *present* one reaches. Here it would leave them with no presence decision, which makes them `required` in CycloneDX, a runtime claim with no evidence.

## R3. Where the bootstrap compiler sits in the closure (spec 1b): measured

- **Runtime closure:** no `ghc-binary-*` output is in any of the five runtime closures. Spec 1674 measured this on captures from run 46524391950 (`specs/1674-whole-boot-set/measurements/whole-set.md`, line 9); re-checked on the same artifacts for this spec.
- **Which derivations take it as input:** `measurements/closure_inputs.py` produces `measurements/closure-inputs.txt`. It reads the committed goldens, whose dependency edges project each derivation's `inputDrvs` (spec 1280). On the five targets, 26, 22, 26, 27 and 26 components list `pkg:generic/ghc-binary@<v>` as a dependency:
  - the project GHC (`ghc@9.10.3` / `9.6.6`), `ghc-platform`, `ghc-toolchain` and `ghc-settings-edit`;
  - **hadrian** and its Haskell dependency tree: `shake`, `extra`, `unordered-containers`, `hashable`, `filepattern`, `heaps`, `clock`, `random`, `splitmix`, `primitive`, `utf8-string`, `os-string`, `base16-bytestring`, `cryptohash-sha256`, `js-*`;
  - GHC's build tools: `alex`, `happy` (`happy-lib`) and `hscolour`;
  - on slack-web only, `jailbreak-cabal`.
- **Conclusion:** the bootstrap compiler builds about twenty Hackage packages, not only the project GHC. That is also why those packages exist twice in the closure (#1751, closed as accurate).

## R4. Does the bootstrap compiler's `Cabal` run (spec 1c): derived from measured inputs

- **Hadrian links it.**
  - `hadrian/hadrian.cabal` at tag `ghc-9.10.3-release` (sha256 `fad3513f…`) declares `build-depends: Cabal (>= 3.10 && < 3.11) || (>= 3.12.1 && < 3.13)`.
  - R3 shows hadrian built by `ghc-binary-9.8.4`. Its inputs list no Cabal component on any target (`closure-inputs.txt`), so `Cabal` comes from that compiler's global package database: `Cabal@3.10.3.0`, the version in the table.
  - Hadrian runs while the project GHC is built.
- **It runs at configure time of every package the bootstrap compiler builds.**
  - nixpkgs `pkgs/development/haskell-modules/generic-builder.nix` compiles each package's `Setup.hs` with `nativeGhc = buildHaskellPackages.ghc` (line 293). Read at nixos-unstable; **not** each target's pinned revision. URLs, sha256s and the quoted lines are in `measurements/r4-sources.md`.
  - The default `Setup.hs` is `import Distribution.Simple` (line 307), and the builder then runs `./Setup configure`.
  - `closure-inputs.txt` shows that no package the bootstrap compiler builds has a `Cabal` input that no compiler supplies (a component without C218). The only `Cabal` inputs at all are `jailbreak-cabal`'s on slack-web, and both are compilers' boot libraries: `Cabal@3.10.3.0` (C218 `ghc-binary-9.8.4`) and `Cabal@3.12.1.0` (C218 `ghc-9.10.3`). So `Distribution.Simple` resolves to a compiler's own `Cabal`, the bootstrap compiler's for the packages it builds.
- **Inference, not measured:** that each target's pinned nixpkgs builds `Setup.hs` the same way. The builder line is long-standing, but the five pinned revisions were not read.

HSEC-2026-0006 describes Cabal deleting source files during `configure`, so it is relevant to the build: about twenty configure runs per closure use the bootstrap `Cabal`. None of this changes the behaviour, which marks these components build-only either way (FR-002). It is recorded so the documentation states the relevance accurately.

## R5. Where the pass goes: code read

`resolve::boot_library_edges::apply_with` (scan_cmd.rs, closure-only) runs:
1. `close_reachable_set` (spec 1655);
2. `add_whole_set` (spec 1674);
3. the edge drawing and C247 for every C218 component.

`resolve::bootstrap_boot_scope::apply` (spec 1671) runs next. It marks every C218 component whose label is a bootstrap compiler `NotInArtifact` / `BootstrapCompiler`, unless the component already has a presence. `scan_fs::type_artifact_absent_edges` then types the edges into those components as build dependencies.

**Decision:** a new step `add_bootstrap_sets` goes after `add_whole_set` and before edge drawing.
- **What it adds:** for every compiler in `cc.seen` with `bootstrap && label != project`, and every library of that release in the dependency table's library list, it creates the component when (a) the boot table gives a version for the closure's system and (b) no component holds the purl.
- **How:** it uses `closure_identity::compiler_supplied_component(name, Some((release, &version)))`, as spec 1674 does. That gives tier `build` and C218 = the bootstrap label, so present and added components are indistinguishable.
- **What it leaves to the existing passes:**
  - scope and C203, set by spec 1671's pass, so a single rule covers both present and added components;
  - edges and C247, drawn by the existing step;
  - SPDX build typing, done by `type_artifact_absent_edges`.

**Alternative rejected:** set the scope inside the new step. That would duplicate spec 1671's rule, and the two could drift apart.

**Library list:** `boot_dependencies::table().libraries(release)`, which spec 1674's `add_whole_set` iterates, filtered by `boot_table::version_of(release, name, system)`.
- **Measured:** for 9.8.4 and 9.2.4, the dependency table's library list and the boot table's `all` + linux rows are the same set (37 and 35 names), with no name in only one of them. So the step adds exactly R1's libraries. `rts` is in both tables and is treated like any other library; on every target its purl is already held by the project compiler's runtime boot library (R1), so it is skipped.

## R6. Edges and graph completeness: code read and measured

- **Outward:** present bootstrap boot libraries already have edges to runtime components that hold a shared purl. On moat there are 10, for example `exceptions@0.10.7 → mtl@2.3.1`, by spec 1655's R1 rule. Added components get the same rule.
- **Inward:** the only edges into an added component come from the edge-drawing step, for components of the same bootstrap label (by label) or for a component whose release ships that version (by purl). A project-compiler library that depended on it would already have had it added, project-labelled, by `close_reachable_set` (step 1). So no component that is not build-only gains an edge to an added one.

**Spec amendment (FR-004):** "No component not marked build-only gains a dependency on an added component." The earlier "in either direction" wording contradicted spec 1655's existing outward edges, which this feature does not change.

**Orphans:** `generate::orphan_reason` treats any component carrying C218 as explained (the milestone 966 arm, `orphan_reason.rs:571`). Measured: all 74 present bootstrap boot libraries carry no orphan reason. So FR-007 holds by an existing rule.

The document-scope C190 reason `boot-library-edges-incomplete` counts C247 `incomplete`/`unknown`, so its numbers change. That is a predicted change.

## R7. A corpus invariant: decided

**Decision:** add I16 to the corpus invariant set. On a closure document, for every bootstrap compiler C219 marks `in-table`, every table library with a version for the closure's system is a component (by purl, any label), and each one labelled with that bootstrap compiler carries the non-runtime marker in all three formats.
- **Rationale:** I12 checks the marker on components that exist; only a completeness check catches a regression that silently stops adding them.

**Alternative rejected:** extend I12. I12 checks scope, not presence, and its declarations and must-pass rows are per invariant.

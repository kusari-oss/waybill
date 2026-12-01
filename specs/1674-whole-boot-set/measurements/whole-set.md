# Spec 1674 record: whole boot-library set (#1709)

Run 2026-11-30. Probe: `whole_set.py` (Python 3 stdlib, `-I -B`). Captures: `public-corpus.yml` `runtime-capture` job, run 46524391950 (x86_64-linux, `nostrip=true`, with `NEEDED` and undefined-symbol capture); earlier run 46487971150 (stripped) agrees on runtime-closure membership. Capture paths below are shown relative to the downloaded artifact.

## Outcome: C (revised, FR-011): add the project compiler's set, scoped by evidence

Deciding rows (from the runtime section below):

- The project GHC output is in the runtime closure of the three library targets: moat (`ghc-9.10.3`), openai (`ghc-9.6.6`) and slack-web (`ghc-9.10.3`), together with its `-doc` output. It is in neither executable target's closure (shellcheck, slacklinker). No bootstrap compiler (`ghc-binary-*`) is in any runtime closure.
- On those three targets, **every neither-group library is present-only**: in the shipped compiler output, with no shipped file outside it listing its `libHS*.so` as `NEEDED` or importing its symbols. moat 8, openai 6, slack-web 7.
- Link-evidence control: `base` is `NEEDED` by 24 (moat), 151 (openai) and 143 (slack-web) files outside the compiler output.
- Some spec 1655 libraries are linked (`ghc-boot-th`, `ghc-internal`, `ghc-bignum`), and 4 existing components per library target are present-only. Under FR-006 existing components are not changed by this spec; noted for follow-up.
- OSV (separate run, positive control passed): the only matches are HSEC-2026-0006 on Cabal 3.10.3.0 and 3.6.3.0, which are neither-group libraries of **bootstrap** compilers only. Recorded for a follow-up issue (FR-012); not in waybill output.

## Advisory ranges (T008)

`GET https://api.osv.dev/v1/vulns/HSEC-2026-0006`, fetched 2026-11-30T23:34:09Z, response sha256 `239854e0db003c5b88370a3bf0278e6c5d4660f9121323a7e483876fb1fd89e2`, `modified` 2026-11-28T12:15:02Z. Summary: "Cabal deletes project source files during configure". One `affected` entry, `pkg:hackage/Cabal`, range `ECOSYSTEM` introduced 2.2, fixed 3.18.1.0. Its `versions` list (29 entries) includes both matched versions, 3.10.3.0 and 3.6.3.0, so both matches stand.

The same range covers every Cabal in the five closure goldens, not only the neither-group ones. The project compilers' Cabal is already a component on all five targets, read from the goldens: `Cabal@3.12.1.0` (C218 `ghc-9.10.3`; moat, shellcheck, slack-web, slacklinker) and `Cabal@3.10.3.0` (C218 `ghc-9.6.6`; openai), each with no CycloneDX `scope`, so `required`. slack-web also holds the bootstrap compiler's `Cabal@3.10.3.0`, scope `excluded` (spec 1671). The probe queried only the neither and spec 1655 groups, so these already-component matches were not in the OSV run above. Here they come from the range, not from a query.

## Producer checks (T012, T014, T015)

Run 2026-11-30 against the branch, `cargo nextest run -p waybill -E 'test(/m1674/)'`: 9 tests, 9 passed. Three mutations of `resolve/boot_library_edges.rs`, each restored by file copy plus mtime and confirmed with `cmp`:

| mutation | tests that failed (of 9) |
|---|---|
| selection disabled (`add_whole_set` adds nothing) | unit `m1674_a_shipping_project_compiler_brings_its_whole_set`; integration `whole_boot_set::m1674_a_shipping_project_compiler_brings_its_whole_set` |
| join by name (`c.name == "ghc"`) instead of `project_members` | unit `m1674_a_component_merely_named_ghc_selects_nothing` |
| presence and evidence conditions removed | unit `m1674_role_only_evidence_adds_nothing`, `m1674_a_compiler_outside_the_artifact_adds_nothing`; integration `m1674_a_compiler_outside_the_runtime_closure_adds_nothing` |

Negative controls: `whole_boot_set::m1674_a_closure_without_the_compiler_member_is_unchanged` (a closure with no compiler derivation selects nothing even when the runtime listing names the compiler's path). A non-closure Haskell scan does not reach the pass, which runs only when the closure tier succeeded (`cli/scan_cmd.rs`); its byte-identity is checked on the regenerated goldens (T018), not by a test of its own.

I14 on main's goldens, before regeneration: `whole-boot-set-incomplete` on nix-closure-moat ×8, -openai ×6 and -slack-web ×7, the probe's present-only counts; -shellcheck and -slacklinker pass (their compiler member is `excluded`).

## Not measured

- **Static linking into executables.** The executables are stripped by Cabal's executable stripping at install time, which `dontStrip` does not disable: `nm --defined-only` found no symbols in `bin/shellcheck` or `bin/slacklinker` even with `nostrip=true`. This disproves the R3 inference that `dontStrip` is enough. It does not affect the outcome, since GHC is not in those closures and FR-011 does not apply to them; spec 1655/1671 behaviour stands there.
- shellcheck's `unit-ids.txt` is empty because its GHC was substituted, not built. The probe matches by z-encoded `name-version` plus any hash, so it does not need unit ids.

## Raw output
```
target	compiler	role	whole	component	spec1655	neither
nix-closure-moat	ghc-9.10.3	project	42	25	9	8
	spec1655: ghc-bignum ghc-boot ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline integer-gmp system-cxx-std-lib terminfo xhtml
nix-closure-moat	ghc-binary-9.8.4	bootstrap	37	12	10	15
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc integer-gmp parsec system-cxx-std-lib terminfo text xhtml
nix-closure-moat	distinct spec1655=17	distinct neither=18
nix-closure-openai	ghc-9.6.6	project	37	26	5	6
	spec1655: ghc-boot ghc-boot-th ghci hpc rts
	neither: ghc-compact haskeline libiserv system-cxx-std-lib terminfo xhtml
nix-closure-openai	ghc-binary-9.2.4	bootstrap	35	15	5	15
	spec1655: ghc-bignum ghc-boot-th ghc-prim pretty rts
	neither: Cabal exceptions ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc libiserv parsec stm terminfo text xhtml
nix-closure-openai	distinct spec1655=9	distinct neither=19
nix-closure-shellcheck	ghc-9.10.3	project	42	27	8	7
	spec1655: ghc-boot-th ghc-internal ghc-platform ghci hpc os-string rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-shellcheck	ghc-binary-9.8.4	bootstrap	37	14	10	13
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc parsec system-cxx-std-lib terminfo xhtml
nix-closure-shellcheck	distinct spec1655=17	distinct neither=16
nix-closure-slack-web	ghc-9.10.3	project	42	27	8	7
	spec1655: ghc-boot ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-slack-web	ghc-binary-9.8.4	bootstrap	37	15	12	10
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl parsec pretty rts stm text time
	neither: ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc system-cxx-std-lib terminfo xhtml
nix-closure-slack-web	distinct spec1655=19	distinct neither=13
nix-closure-slacklinker	ghc-9.10.3	project	42	28	7	7
	spec1655: ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-slacklinker	ghc-binary-9.8.4	bootstrap	37	13	10	14
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc parsec system-cxx-std-lib terminfo text xhtml
nix-closure-slacklinker	distinct spec1655=16	distinct neither=17

# runtime
nix-closure-moat	built nostrip=true /nix/store/j1yg6ni8fjnr7vs2h4flvxpnaywjz05k-moat-0.1	runtime-paths=116	compiler-outputs-in-runtime=['k493jzz83044mqayvlb6247l35780kxy-ghc-9.10.3', 'n36vfz6wsiv35jxmfybic39cpqq38vyi-ghc-9.10.3-doc']
	control base: needed=24 imported=0 defined=0
	ghc-9.10.3	component	Cabal@3.12.1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal-syntax@3.12.1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	array@0.5.8.0	linked	needed=19 imported=0 defined=0
	ghc-9.10.3	component	base@4.20.2.0	linked	needed=24 imported=0 defined=0
	ghc-9.10.3	component	binary@0.8.9.3	linked	needed=12 imported=1 defined=0
	ghc-9.10.3	component	bytestring@0.12.2.0	linked	needed=13 imported=5 defined=0
	ghc-9.10.3	component	containers@0.7	linked	needed=13 imported=5 defined=0
	ghc-9.10.3	component	deepseq@1.5.0.0	linked	needed=19 imported=4 defined=0
	ghc-9.10.3	component	directory@1.3.8.5	linked	needed=3 imported=0 defined=0
	ghc-9.10.3	component	exceptions@0.10.9	linked	needed=8 imported=0 defined=0
	ghc-9.10.3	component	filepath@1.5.4.0	linked	needed=8 imported=0 defined=0
	ghc-9.10.3	component	ghc@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-bignum@1.3	linked	needed=24 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot-th@9.10.3	linked	needed=18 imported=1 defined=0
	ghc-9.10.3	neither	ghc-compact@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-experimental@9.1003.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-heap@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-internal@9.1003.0	linked	needed=24 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-platform@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-prim@0.12.0	linked	needed=24 imported=0 defined=0
	ghc-9.10.3	neither	ghc-toolchain@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghci@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	haskeline@0.8.2.1	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	hpc@0.7.0.2	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	integer-gmp@1.1	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	mtl@2.3.1	linked	needed=10 imported=2 defined=0
	ghc-9.10.3	component	os-string@2.0.7	linked	needed=8 imported=1 defined=0
	ghc-9.10.3	component	parsec@3.1.18.0	linked	needed=2 imported=1 defined=0
	ghc-9.10.3	component	pretty@1.1.3.6	linked	needed=18 imported=2 defined=0
	ghc-9.10.3	component	process@1.6.26.1	linked	needed=3 imported=1 defined=0
	ghc-9.10.3	spec1655	rts@1.0.2	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	semaphore-compat@1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	stm@2.5.3.1	linked	needed=8 imported=1 defined=0
	ghc-9.10.3	neither	system-cxx-std-lib@1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	template-haskell@2.22.0.0	linked	needed=18 imported=0 defined=0
	ghc-9.10.3	neither	terminfo@0.4.1.7	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	text@2.1.3	linked	needed=12 imported=9 defined=0
	ghc-9.10.3	component	time@1.12.2	linked	needed=4 imported=0 defined=0
	ghc-9.10.3	component	transformers@0.6.1.1	linked	needed=14 imported=3 defined=0
	ghc-9.10.3	component	unix@2.8.7.0	linked	needed=3 imported=1 defined=0
	ghc-9.10.3	neither	xhtml@3000.2.2.1	present-only	needed=0 imported=0 defined=0
	summary {"component": {"linked": 21, "present-only": 4}, "neither": {"present-only": 8}, "spec1655": {"linked": 3, "present-only": 6}}
nix-closure-openai	built nostrip=true /nix/store/xpznlip2hl4p1qaqm4kmi9sb5414z1rr-openai-2.5.4	runtime-paths=365	compiler-outputs-in-runtime=['4b0ycfpi0fi7za3nhd407dgv6pnk0q3j-ghc-9.6.6', 'hh783czjqlddq96zxhzijcqv92rb132r-ghc-9.6.6-doc']
	control base: needed=151 imported=0 defined=0
	ghc-9.6.6	component	Cabal@3.10.3.0	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	Cabal-syntax@3.10.3.0	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	array@0.5.6.0	linked	needed=130 imported=7 defined=0
	ghc-9.6.6	component	base@4.18.2.1	linked	needed=151 imported=0 defined=0
	ghc-9.6.6	component	binary@0.8.9.1	linked	needed=69 imported=7 defined=0
	ghc-9.6.6	component	bytestring@0.11.5.3	linked	needed=100 imported=70 defined=0
	ghc-9.6.6	component	containers@0.6.7	linked	needed=85 imported=39 defined=0
	ghc-9.6.6	component	deepseq@1.4.8.1	linked	needed=125 imported=2 defined=0
	ghc-9.6.6	component	directory@1.3.8.5	linked	needed=30 imported=9 defined=0
	ghc-9.6.6	component	exceptions@0.10.7	linked	needed=74 imported=12 defined=0
	ghc-9.6.6	component	filepath@1.4.300.1	linked	needed=71 imported=13 defined=0
	ghc-9.6.6	component	ghc@9.6.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	ghc-bignum@1.3	linked	needed=151 imported=0 defined=0
	ghc-9.6.6	spec1655	ghc-boot@9.6.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	spec1655	ghc-boot-th@9.6.6	linked	needed=119 imported=0 defined=0
	ghc-9.6.6	neither	ghc-compact@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	ghc-heap@9.6.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	ghc-prim@0.10.0	linked	needed=151 imported=0 defined=0
	ghc-9.6.6	spec1655	ghci@9.6.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	neither	haskeline@0.8.2.1	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	spec1655	hpc@0.6.2.0	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	integer-gmp@1.1	linked	needed=14 imported=1 defined=0
	ghc-9.6.6	neither	libiserv@9.6.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	mtl@2.3.1	linked	needed=78 imported=12 defined=0
	ghc-9.6.6	component	parsec@3.1.16.1	linked	needed=13 imported=3 defined=0
	ghc-9.6.6	component	pretty@1.1.3.6	linked	needed=119 imported=6 defined=0
	ghc-9.6.6	component	process@1.6.19.0	linked	needed=17 imported=5 defined=0
	ghc-9.6.6	spec1655	rts@1.0.2	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	stm@2.5.1.0	linked	needed=79 imported=3 defined=0
	ghc-9.6.6	neither	system-cxx-std-lib@1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	template-haskell@2.20.0.0	linked	needed=119 imported=0 defined=0
	ghc-9.6.6	neither	terminfo@0.4.1.6	present-only	needed=0 imported=0 defined=0
	ghc-9.6.6	component	text@2.0.2	linked	needed=68 imported=41 defined=0
	ghc-9.6.6	component	time@1.12.2	linked	needed=46 imported=12 defined=0
	ghc-9.6.6	component	transformers@0.6.1.0	linked	needed=98 imported=27 defined=0
	ghc-9.6.6	component	unix@2.8.4.0	linked	needed=42 imported=8 defined=0
	ghc-9.6.6	neither	xhtml@3000.2.2.1	present-only	needed=0 imported=0 defined=0
	summary {"component": {"linked": 22, "present-only": 4}, "neither": {"present-only": 6}, "spec1655": {"linked": 1, "present-only": 4}}
nix-closure-shellcheck	built nostrip=true /nix/store/43vrw6xll4w50zl3as8wn2b030jwpxla-shellcheck-0.11.0	runtime-paths=28	compiler-outputs-in-runtime=none
	control base: needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal@3.12.1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal-syntax@3.12.1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	array@0.5.8.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	base@4.20.2.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	binary@0.8.9.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	bytestring@0.12.2.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	containers@0.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	deepseq@1.5.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	directory@1.3.8.5	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	exceptions@0.10.9	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	filepath@1.5.4.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-bignum@1.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-boot@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot-th@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-compact@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-experimental@9.1003.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-heap@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-internal@9.1003.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-platform@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-prim@0.12.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-toolchain@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghci@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	haskeline@0.8.2.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	hpc@0.7.0.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	integer-gmp@1.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	mtl@2.3.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	os-string@2.0.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	parsec@3.1.18.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	pretty@1.1.3.6	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	process@1.6.26.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	rts@1.0.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	semaphore-compat@1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	stm@2.5.3.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	system-cxx-std-lib@1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	template-haskell@2.22.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	terminfo@0.4.1.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	text@2.1.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	time@1.12.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	transformers@0.6.1.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	unix@2.8.7.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	xhtml@3000.2.2.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	summary {"component": {"absent": 27}, "neither": {"absent": 7}, "spec1655": {"absent": 8}}
nix-closure-slack-web	built nostrip=true /nix/store/08cmg32kksqw5wb65ax5nv699scw967f-slack-web-2.4.0.0	runtime-paths=353	compiler-outputs-in-runtime=['6xdv0kj7ycq56l9sqip2hmxp237j78h4-ghc-9.10.3', 'fggv6nijg6kb8142jzpnhp343gp07sly-ghc-9.10.3-doc']
	control base: needed=143 imported=0 defined=0
	ghc-9.10.3	component	Cabal@3.12.1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal-syntax@3.12.1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	array@0.5.8.0	linked	needed=123 imported=6 defined=0
	ghc-9.10.3	component	base@4.20.2.0	linked	needed=143 imported=0 defined=0
	ghc-9.10.3	component	binary@0.8.9.3	linked	needed=68 imported=8 defined=0
	ghc-9.10.3	component	bytestring@0.12.2.0	linked	needed=92 imported=60 defined=0
	ghc-9.10.3	component	containers@0.7	linked	needed=84 imported=38 defined=0
	ghc-9.10.3	component	deepseq@1.5.0.0	linked	needed=117 imported=11 defined=0
	ghc-9.10.3	component	directory@1.3.8.5	linked	needed=18 imported=3 defined=0
	ghc-9.10.3	component	exceptions@0.10.9	linked	needed=62 imported=9 defined=0
	ghc-9.10.3	component	filepath@1.5.4.0	linked	needed=60 imported=3 defined=0
	ghc-9.10.3	component	ghc@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-bignum@1.3	linked	needed=143 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot-th@9.10.3	linked	needed=110 imported=0 defined=0
	ghc-9.10.3	neither	ghc-compact@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-experimental@9.1003.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-heap@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-internal@9.1003.0	linked	needed=143 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-platform@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-prim@0.12.0	linked	needed=143 imported=0 defined=0
	ghc-9.10.3	neither	ghc-toolchain@0.1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghci@9.10.3	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	haskeline@0.8.2.1	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	hpc@0.7.0.2	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	integer-gmp@1.1	linked	needed=9 imported=1 defined=0
	ghc-9.10.3	component	mtl@2.3.1	linked	needed=66 imported=14 defined=0
	ghc-9.10.3	component	os-string@2.0.7	linked	needed=60 imported=4 defined=0
	ghc-9.10.3	component	parsec@3.1.18.0	linked	needed=10 imported=4 defined=0
	ghc-9.10.3	component	pretty@1.1.3.6	linked	needed=110 imported=6 defined=0
	ghc-9.10.3	component	process@1.6.26.1	linked	needed=12 imported=4 defined=0
	ghc-9.10.3	spec1655	rts@1.0.2	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	semaphore-compat@1.0.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	stm@2.5.3.1	linked	needed=68 imported=4 defined=0
	ghc-9.10.3	neither	system-cxx-std-lib@1.0	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	template-haskell@2.22.0.0	linked	needed=110 imported=0 defined=0
	ghc-9.10.3	neither	terminfo@0.4.1.7	present-only	needed=0 imported=0 defined=0
	ghc-9.10.3	component	text@2.1.3	linked	needed=66 imported=37 defined=0
	ghc-9.10.3	component	time@1.12.2	linked	needed=29 imported=10 defined=0
	ghc-9.10.3	component	transformers@0.6.1.1	linked	needed=90 imported=31 defined=0
	ghc-9.10.3	component	unix@2.8.7.0	linked	needed=20 imported=4 defined=0
	ghc-9.10.3	neither	xhtml@3000.2.2.1	present-only	needed=0 imported=0 defined=0
	summary {"component": {"linked": 23, "present-only": 4}, "neither": {"present-only": 7}, "spec1655": {"linked": 2, "present-only": 6}}
nix-closure-slacklinker	built nostrip=true /nix/store/gqcsp7ac99a9ls229h25b5dsn1jbc7in-slacklinker-0.0.0	runtime-paths=31	compiler-outputs-in-runtime=none
	control base: needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal@3.12.1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	Cabal-syntax@3.12.1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	array@0.5.8.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	base@4.20.2.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	binary@0.8.9.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	bytestring@0.12.2.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	containers@0.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	deepseq@1.5.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	directory@1.3.8.5	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	exceptions@0.10.9	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	filepath@1.5.4.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-bignum@1.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-boot@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-boot-th@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-compact@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-experimental@9.1003.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-heap@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-internal@9.1003.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghc-platform@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	ghc-prim@0.12.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	ghc-toolchain@0.1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	ghci@9.10.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	haskeline@0.8.2.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	hpc@0.7.0.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	integer-gmp@1.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	mtl@2.3.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	os-string@2.0.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	parsec@3.1.18.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	pretty@1.1.3.6	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	process@1.6.26.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	rts@1.0.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	spec1655	semaphore-compat@1.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	stm@2.5.3.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	system-cxx-std-lib@1.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	template-haskell@2.22.0.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	terminfo@0.4.1.7	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	text@2.1.3	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	time@1.12.2	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	transformers@0.6.1.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	component	unix@2.8.7.0	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	ghc-9.10.3	neither	xhtml@3000.2.2.1	absent (compiler output not in runtime closure; link evidence not-measured)	needed=0 imported=0 defined=0
	summary {"component": {"absent": 28}, "neither": {"absent": 7}, "spec1655": {"absent": 7}}

# inputs
ac4982dbc5531b2823f4f2ed9a46e48a29bf42f1c261a9b30d4b5f6f1f29420a  moat.links.txt
2a7bb7bd8dcc6d06c7d3164a64430afa7fa0d5f03a15d02b08955deb7ebe1339  moat.nm.txt
4cafac31b69aaadfdc7c92a439956a24bfcc88e12d5a25967a009ffa5d97527f  moat.path-info.json
1fdaa846abbe3396218d7a50adf239c0331f82c2e8ee65b0669d262514758570  moat.status
88c0dad262e15ab9bf60d9bffc33e2f0d7500d438c27aaee9a056b44f1a040c2  moat.unit-ids.txt
155f8ac76334003a6b4c9d93980eb85cbecc53b8029440e4552e4cf7ce85eb33  openai.links.txt
068cb75df38bfd50ec1c8159afaa8a3bdad9ba136839bb33c0c937daedcc3301  openai.nm.txt
187f43eaf6ccdc61b7f1ec693283dac07e006b93464070ce838e104fe1010393  openai.path-info.json
60cc3ee0f7db4460b657555d28fbdd58a810e6a2a44fe32414a808610a3432c2  openai.status
e7d0a80d6374188364cb228b216536582c3d6167ca51c66bfeed8e68ec2bba21  openai.unit-ids.txt
99d0e8c164501ddbd5897a8c1f206d39b152a2ef07fa8adee27d499a5910f00e  shellcheck.links.txt
fddec6f81a8bc657e50feae414beb1238231cd34977b9ebd8ee5326f54288f53  shellcheck.nm.txt
19e5065544dac66cc9e20e61018461738d19ae515f43513eaf22925c725dedcf  shellcheck.path-info.json
6cf289023ff39cbf4d95b053490cc0a4c9849ce39f26fe52fbac6ad04ba89184  shellcheck.status
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  shellcheck.unit-ids.txt
2596047622ad42694c51ba662a46bbc41ec37662cd126b9668789bdc29e743d8  slack-web.links.txt
9f56591bebb1fafc9d16b1314dba4278f146b4dc35917c70950622a2887a8993  slack-web.nm.txt
c7dff0a4dbdd9bab20ca4ecd8efdd8d951c12da6fa450dd668f580c61911637d  slack-web.path-info.json
f9af8ecf181be0fcb6681997ac9b9a80b47c06e4ebd4d928f3f8dff1cb29f370  slack-web.status
dde98bc574c92f2676b51939bc8b4d5c46fa188a6f64bf930d0061d6b8f1de87  slack-web.unit-ids.txt
f93e0fd2b9e1cb0073ec3e9a0dffa5ad68793fc997081631d20b0d55cc1e866d  slacklinker.links.txt
1a6fc26752c5f993aac2c73f2f0903af3203b51591d7680730e7448e3b91a23f  slacklinker.nm.txt
104a0408e826f7904c67e78ef6d505f17708927723c33213bbd507e35af6b923  slacklinker.path-info.json
1a22c098cb0f00168837407ea9f185ad2e601e7069027b8fabf7635867f4986c  slacklinker.status
6fd7da7ea19373a10483265d9d647d13d50f4c73ce8d4bf91c76d2baca0633fc  slacklinker.unit-ids.txt
8fde9add9c6d0f6f6b57242a0df9b2c45f2b0f10dd96036b3b08155e8c97b992  waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_dependencies.tsv
de1b9260ea0821dea1c9ad6240637bce6509349196d84d3fa199ed06ab7b8754  waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv
b5bbad41dc01c325f66b6711654cb1908fe30eb8300966e1341e40bba1cab90b  waybill-cli/tests/fixtures/public_corpus/nix-closure-moat/cdx.json
6e2a0c3f96bcf0b60f2e8580e3cbdb26909a3da43a12438895f2e5c43d4e00d6  waybill-cli/tests/fixtures/public_corpus/nix-closure-openai/cdx.json
7ff0c47e1d97163d1f9c954c96539d3621e93d98440c289a74496f89fcfc0d4a  waybill-cli/tests/fixtures/public_corpus/nix-closure-shellcheck/cdx.json
2d73d4359c719f435bf8524d82b1b2ed621c2fb699209158ed34f9e2018ff6cc  waybill-cli/tests/fixtures/public_corpus/nix-closure-slack-web/cdx.json
5f94f87699b1af6aa21a8c9b819039b6527d703895c0e0f8f257042332eb7901  waybill-cli/tests/fixtures/public_corpus/nix-closure-slacklinker/cdx.json
```

## OSV run (raw)

```
target	compiler	role	whole	component	spec1655	neither
nix-closure-moat	ghc-9.10.3	project	42	25	9	8
	spec1655: ghc-bignum ghc-boot ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline integer-gmp system-cxx-std-lib terminfo xhtml
nix-closure-moat	ghc-binary-9.8.4	bootstrap	37	12	10	15
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc integer-gmp parsec system-cxx-std-lib terminfo text xhtml
nix-closure-moat	distinct spec1655=17	distinct neither=18
nix-closure-openai	ghc-9.6.6	project	37	26	5	6
	spec1655: ghc-boot ghc-boot-th ghci hpc rts
	neither: ghc-compact haskeline libiserv system-cxx-std-lib terminfo xhtml
nix-closure-openai	ghc-binary-9.2.4	bootstrap	35	15	5	15
	spec1655: ghc-bignum ghc-boot-th ghc-prim pretty rts
	neither: Cabal exceptions ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc libiserv parsec stm terminfo text xhtml
nix-closure-openai	distinct spec1655=9	distinct neither=19
nix-closure-shellcheck	ghc-9.10.3	project	42	27	8	7
	spec1655: ghc-boot-th ghc-internal ghc-platform ghci hpc os-string rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-shellcheck	ghc-binary-9.8.4	bootstrap	37	14	10	13
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc parsec system-cxx-std-lib terminfo xhtml
nix-closure-shellcheck	distinct spec1655=17	distinct neither=16
nix-closure-slack-web	ghc-9.10.3	project	42	27	8	7
	spec1655: ghc-boot ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-slack-web	ghc-binary-9.8.4	bootstrap	37	15	12	10
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl parsec pretty rts stm text time
	neither: ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc system-cxx-std-lib terminfo xhtml
nix-closure-slack-web	distinct spec1655=19	distinct neither=13
nix-closure-slacklinker	ghc-9.10.3	project	42	28	7	7
	spec1655: ghc-boot-th ghc-internal ghc-platform ghci hpc rts semaphore-compat
	neither: ghc-compact ghc-experimental ghc-toolchain haskeline system-cxx-std-lib terminfo xhtml
nix-closure-slacklinker	ghc-binary-9.8.4	bootstrap	37	13	10	14
	spec1655: array directory ghc-bignum ghc-boot-th ghc-prim mtl pretty rts stm time
	neither: Cabal Cabal-syntax ghc ghc-boot ghc-compact ghc-heap ghci haskeline hpc parsec system-cxx-std-lib terminfo text xhtml
nix-closure-slacklinker	distinct spec1655=16	distinct neither=17

# osv
positive-control ids (no version): base=['HSEC-2023-0007', 'HSEC-2024-0006'] process=['HSEC-2024-0003']
queries=118 pages=1
neither	pkg:hackage/Cabal-syntax@3.10.3.0	by-name=[]	by-purl=[]
neither	pkg:hackage/Cabal@3.10.3.0	by-name=['HSEC-2026-0006']	by-purl=['HSEC-2026-0006']
neither	pkg:hackage/Cabal@3.6.3.0	by-name=['HSEC-2026-0006']	by-purl=['HSEC-2026-0006']
neither	pkg:hackage/exceptions@0.10.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-boot@9.2.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-boot@9.8.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-compact@0.1.0.0	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-experimental@9.1003.0	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-heap@9.2.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-heap@9.8.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc-toolchain@0.1.0.0	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc@9.2.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghc@9.8.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghci@9.2.4	by-name=[]	by-purl=[]
neither	pkg:hackage/ghci@9.8.4	by-name=[]	by-purl=[]
neither	pkg:hackage/haskeline@0.8.2	by-name=[]	by-purl=[]
neither	pkg:hackage/haskeline@0.8.2.1	by-name=[]	by-purl=[]
neither	pkg:hackage/hpc@0.6.1.0	by-name=[]	by-purl=[]
neither	pkg:hackage/hpc@0.7.0.0	by-name=[]	by-purl=[]
neither	pkg:hackage/integer-gmp@1.1	by-name=[]	by-purl=[]
neither	pkg:hackage/libiserv@9.2.4	by-name=[]	by-purl=[]
neither	pkg:hackage/libiserv@9.6.6	by-name=[]	by-purl=[]
neither	pkg:hackage/parsec@3.1.15.0	by-name=[]	by-purl=[]
neither	pkg:hackage/parsec@3.1.17.0	by-name=[]	by-purl=[]
neither	pkg:hackage/stm@2.5.0.2	by-name=[]	by-purl=[]
neither	pkg:hackage/system-cxx-std-lib@1.0	by-name=[]	by-purl=[]
neither	pkg:hackage/terminfo@0.4.1.5	by-name=[]	by-purl=[]
neither	pkg:hackage/terminfo@0.4.1.6	by-name=[]	by-purl=[]
neither	pkg:hackage/terminfo@0.4.1.7	by-name=[]	by-purl=[]
neither	pkg:hackage/text@1.2.5.0	by-name=[]	by-purl=[]
neither	pkg:hackage/text@2.1.1	by-name=[]	by-purl=[]
neither	pkg:hackage/xhtml@3000.2.2.1	by-name=[]	by-purl=[]
spec1655	pkg:hackage/array@0.5.8.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/directory@1.3.8.5	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-bignum@1.2	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-bignum@1.3	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot-th@9.10.3	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot-th@9.2.4	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot-th@9.6.6	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot-th@9.8.4	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot@9.10.3	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-boot@9.6.6	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-internal@9.1003.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-platform@0.1.0.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-prim@0.11.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghc-prim@0.8.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghci@9.10.3	by-name=[]	by-purl=[]
spec1655	pkg:hackage/ghci@9.6.6	by-name=[]	by-purl=[]
spec1655	pkg:hackage/hpc@0.6.2.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/hpc@0.7.0.2	by-name=[]	by-purl=[]
spec1655	pkg:hackage/mtl@2.3.1	by-name=[]	by-purl=[]
spec1655	pkg:hackage/os-string@2.0.7	by-name=[]	by-purl=[]
neither	pkg:hackage/parsec@3.1.17.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/pretty@1.1.3.6	by-name=[]	by-purl=[]
spec1655	pkg:hackage/rts@1.0.2	by-name=[]	by-purl=[]
spec1655	pkg:hackage/semaphore-compat@1.0.0	by-name=[]	by-purl=[]
spec1655	pkg:hackage/stm@2.5.3.1	by-name=[]	by-purl=[]
neither	pkg:hackage/text@2.1.1	by-name=[]	by-purl=[]
spec1655	pkg:hackage/time@1.12.2	by-name=[]	by-purl=[]

# inputs
8fde9add9c6d0f6f6b57242a0df9b2c45f2b0f10dd96036b3b08155e8c97b992  waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_dependencies.tsv
de1b9260ea0821dea1c9ad6240637bce6509349196d84d3fa199ed06ab7b8754  waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv
b5bbad41dc01c325f66b6711654cb1908fe30eb8300966e1341e40bba1cab90b  waybill-cli/tests/fixtures/public_corpus/nix-closure-moat/cdx.json
6e2a0c3f96bcf0b60f2e8580e3cbdb26909a3da43a12438895f2e5c43d4e00d6  waybill-cli/tests/fixtures/public_corpus/nix-closure-openai/cdx.json
7ff0c47e1d97163d1f9c954c96539d3621e93d98440c289a74496f89fcfc0d4a  waybill-cli/tests/fixtures/public_corpus/nix-closure-shellcheck/cdx.json
2d73d4359c719f435bf8524d82b1b2ed621c2fb699209158ed34f9e2018ff6cc  waybill-cli/tests/fixtures/public_corpus/nix-closure-slack-web/cdx.json
5f94f87699b1af6aa21a8c9b819039b6527d703895c0e0f8f257042332eb7901  waybill-cli/tests/fixtures/public_corpus/nix-closure-slacklinker/cdx.json
```

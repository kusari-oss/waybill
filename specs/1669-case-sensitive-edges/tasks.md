# Tasks: Dependency edges keep names that differ only in case

**Input**: specs/1669-case-sensitive-edges/: spec, plan, research R1–R4, data-model, contracts/edges.md
**Tests**: required (spec SC-001–SC-004).

## Phase 1: Setup

- [X] T001 Write `specs/1669-case-sensitive-edges/measurements/fixture.sh <waybill> <out>`. It builds these `waybill-fixture-*` trees in tempdirs and scans each with `--offline` in all three formats:
  - (a) `.cabal`: `build-depends: waybill-fixture-QuickCheck >=2, waybill-fixture-quickcheck <3, waybill-fixture-Text, waybill-fixture-text`;
  - (b) the same four names in hpack `package.yaml`;
  - (c) negative control: one name in one case only;
  - (d) fold-only: a declared name whose only matching component differs in case, plus a third casing declared with both forms present. First find how such a match arises on `main` (for Haskell every declared name creates its own component, so it may not be buildable there). Use the first ecosystem where it does, and record which ecosystem and why in `measurements/main.md`;
  - (e) one case-differing pair for each R2 ecosystem marked Exact or "to decide", in that ecosystem's manifest or lockfile format, where the format allows declaring both.

  Record per tree in `<out>/summary.tsv`: every component PURL, and every main-module (or declaring-component) edge, per format. Run it with a `main` build into `measurements/main/`. Expected on `main`: (a) and (b) 4 components, 2 edges, different pairs dropped. Record what (d) and (e) do; note any (e) format that cannot declare a pair.
- [X] T002 [P] Write `measurements/corpus.sh <golden-root> <label>`: for every `public_corpus/<target>/{cdx,spdx-2.3,spdx-3}.json`, list each pair of components in one target whose PURL type and namespace are equal and whose names differ only in case, with every edge to each. Write `<label>/corpus.tsv`. Run as `main` over the committed goldens.
- [X] T003 [P] Probe registry uniqueness for the R2 rows marked "probe" or "to decide" (cargo, nuget, cocoapods, npm, rpm, swift, maven, golang): for each, query the public registry for one known name in two casings (e.g. crates.io `/api/v1/crates/<Name>` vs `<name>`; NuGet flat-container; npm registry `JSONStream` vs `jsonstream`; Go proxy `!`-escaped paths) and record whether the two casings are the same package, different packages, or one is rejected. Save the script and raw responses in `measurements/probes/`, and state each decision in `research.md` R2, replacing every "prediction".

## Phase 2: Foundational

- [X] T004 Confirm T001 reproduces #1686 and R1 (2 edges on `main`), that R3 describes what (d) does on `main`, and that T003 settles every R2 row. Record T002's population. If anything differs, amend spec and research before code changes.

## Phase 3: US1, every declared Hackage dependency has its edge (P1)

**Independent test**: `waybill-cli/tests/case_sensitive_edges.rs`, plus unit tests in `scan_fs/mod.rs`.

- [X] T005 [US1] In `waybill-cli/src/scan_fs/mod.rs` add unit tests: `case_rule` returns R2's decision for every listed type and `Fold` for an unknown type; `normalize_dep_name("hackage", "QuickCheck")` is `QuickCheck`; pypi and every Fold type return the same value as before (assert against literal expected strings); the existing `m867_*` and cargo `name version` tests pass unchanged.
- [X] T006 [US1] Implement `enum CaseRule { Exact, Fold, Pep503 }` and `fn case_rule(ecosystem: &str) -> CaseRule` (exhaustive `match`, default `Fold`) in `scan_fs/mod.rs`, and make `normalize_dep_name` dispatch on it. Run T005 green.
- [X] T007 [US1] In the index build (~line 940–1013) of `scan_fs/mod.rs`, for `Exact` ecosystems also insert each key's lowercased form into `folded_name_to_purl` and `folded_scoped_name_to_purl` (same insertion order as today). In the lookup (~line 1427) try scoped-exact, scoped-folded, flat-exact, flat-folded, only for `Exact` ecosystems (R3); a scoped hit of either form beats every flat hit (#910). Fold and Pep503 ecosystems take today's path unchanged.
- [X] T008 [US1] Create `waybill-cli/tests/case_sensitive_edges.rs`:
  - `cabal_case_pair_both_edges`: fixture (a); 4 components, 4 main-module edges; `common::parity::assert_parity`;
  - `hpack_case_pair_matches_cabal`: fixture (b); edges equal (a)'s;
  - `single_case_unchanged`: fixture (c) equals T001's `main` record;
  - `fold_only_still_resolves`: fixture (d) equals T001's `main` record for the fold-only and third-casing declarations;
  - `scoped_beats_flat_across_case`: two resolves, the declaring resolve holding only a case-differing name and the other holding the exact name; the edge stays in the declaring resolve.

## Phase 4: US2, each ecosystem keys edges by its own rule (P2)

- [X] T009 [US2] Add to `case_sensitive_edges.rs` one test per ecosystem T003 decided Exact and T001 (e) could declare a pair for: both edges present, parity holds. Include a case-differing pair in each key form an Exact ecosystem uses: golang and npm `name version`, maven `group:artifact`. Add one test for a Fold ecosystem (e.g. a decided-Fold one from T003) asserting its (e) result equals `main`.
- [X] T010 [US2] Re-run `generate/cross_ecosystem_edges` tests unchanged; record in `measurements/branch.md` that it delegates to `normalize_dep_name` and what, if anything, changed for it.

## Phase 5: US3, corpus changes only where explained (P3)

- [X] T011 [US3] After the PR is open: `gh workflow run public-corpus.yml -f branch=1669-case-sensitive-edges -f regen_goldens=true`, then `gh run download <id> -n corpus-goldens-regen`. Run `corpus.sh` as `branch` and `fixture.sh` into `measurements/branch/`; compare with `main` using a normalized, sorted diff; explain every difference in `measurements/branch.md`; commit only explained goldens, excluding the #1738 stray `Organization "Microsoft"` element.

## Phase 6: Polish

- [X] T012 Mutation-test with `measurements/mutate.py` (revert with `copyfile` then `os.utime(src)` to now, check with `cmp`, rebuild; include an unmutated control run):
  - M1: `case_rule("hackage")` returns `Fold`;
  - M2: a decided-Fold ecosystem returns `Exact`;
  - M3: the folded fallback lookup is removed;
  - M4: the flat exact index is consulted before the scoped folded one.

  Each must fail at least one test. Record in `measurements/mutations.md`.
- [X] T013 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Confirm `GATE_RESULT=pass` and the Summary line.
- [X] T014 Commit with the trailer `Assisted-by: Claude:claude-opus-5-5` and open the PR with "Refs #1686, #943".
- [X] T015 Update the `CLAUDE.md` Recent Changes line (added at plan time) to the measured result. Tick each task only after checking its claim.

## Dependencies

- T001–T004 before any code change; T003 decides which T009 tests exist.
- T005 → T006 → T007 → T008; T009 needs T007.
- T011 needs the PR (T014). T012 needs T008 and T009.

## Parallel

- T001, T002, T003 run together.
- T005–T008 touch `scan_fs/mod.rs` or depend on it; sequential.

## MVP

US1 (T005–T008) closes #1686.

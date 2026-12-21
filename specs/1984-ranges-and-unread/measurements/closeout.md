# Close-out (T030, 2026-12-21)

## The regenerated goldens

`public-corpus.yml` with `regen_goldens`, run 50718207880, scanned `4961aa2` (the branch head when the PR opened): "None — every regenerated golden is byte-identical to the committed one." Checked independently: the artifact holds the same 88 files as `waybill-cli/tests/fixtures/public_corpus/` (28 targets, the 3 hpack and 3 Nix closure targets the local diff could not cover included), and `cmp` finds 0 of 88 differing. Nothing to commit (SC-003).

## Success criteria

| SC | Evidence |
|---|---|
| SC-001 | `ranges-probe.sh` with the head: each of main's 22 range or dynamic rows is versionless, with its requirement and C151 (checked row by row) |
| SC-002 | Exact controls byte-identical to main's; the 7 explicitly exact forms in `exactforms-probe.sh` give `@1.4.0`; the 5 lockfile-control fixtures (`composer-lock`, `pub-lock`, `gradle-lock`, `mix-lock`, `cocoapods-lock`) give the same package URLs with main's binary and the head's, as does elixir-plug/plug |
| SC-003 | Regenerated goldens identical (above); `corpus-local.md` |
| SC-004 | `conan-txt`: 3 of 3 on the head (2 on main), `t@2.0.0` test scope; `conan-py`: `a`, `r` and the `test_requires` attribute's `t` (1 on main) |
| SC-005 | `pip-unread`: `partial; declarations-unread: 2 pip` (main: `complete`) |
| SC-006 | 12 committed baselines changed, all predicted (`baselines.md`, `check.py`); no golden, band or bench number changed (`nightly.md`). Not predicted, and outside SC-006's list: cpp-mongo's second package URL and dart-lang/http's 27 merged components (`after.md`) |
| SC-007 | 0 `unspecified` in `noversion-probe.sh` and in dart-lang/http with the head (10 and 8 on main) |

## Ticked tasks, against the diff

- **T006(f)** said `same_identities_in_all_formats` runs for every tree; it ran only for the range trees. `scan()` now runs it for every tree the suite scans (12 tests, all pass).
- **T002** names helpers (`by_purl`, `one`, `tier`, `c151`) that the suite spells differently (`by_base`, `assert_versionless`, `assert_version`); every check they describe is made.
- **Counts:** the spec, the test comment and the PR said 21 pub declarations were lost on dart-lang/http before the merge fix; it was 27 (106 components on main, 79 before the fix, the same names). Corrected.
- **Helm's partial version:** the spec and research R1 claimed T005 verified that Helm's library reads `1.2` as `1.2.x`; it did not (the README does not settle it, and the library was not run). Both now give the decision's real ground.
- **T029** left one gap, closed: whitespace as a range's only mark (R06; `mutations.md`).
- The rest match the diff: each reader's `exact` call (mutations D01–D07 kill), the two C151 strings (T01, T02), conan's section, attribute and list reader (C01–C03), the count and `pypi` mapping (N01, N02), and the unit tables T004 lists.

## Follow-ups, drafted for Mike (not filed)

1. helm: a `Chart.yaml` dependency with no `version` loses the whole chart (recorded as `CatalogerFailed`).
2. helm: a scan from a charts repository's root reads no chart's dependencies (prometheus-community/helm-charts `79b0dfc`).
3. helm: kube-prometheus-stack gives five `pkg:generic/__PLACEHOLDER_…__` components.
4. pip: `-e ../outside` (an editable path outside the scan root) leaves no C341 record and no count; the plain path is recorded and counted.
5. npm: an exact version with no lockfile is versionless.

Each was measured with main's binary and the head's; the same on both.

# Quickstart: verifying spec 1683

## Synthetic fixtures (built at test time)

`waybill-cli/tests/common/archives.rs` builds each tree in a `tempfile::TempDir` with the `tar` and `flate2` crates. No archive bytes are committed. Names are `waybill-fixture-*`.

| Fixture | Contents | Asserts |
|---|---|---|
| `plain` | `waybill-fixture-devel.tar`: `lib/libwaybill-fixture.so.1` (ELF, built by `tests/common/installed_lib.rs`), `lib/libwaybill-fixture.so` → `.so.1` (symlink member), `lib/pkgconfig/waybill-fixture.pc`, `lib/cmake/waybill-fixture/waybill-fixtureConfigVersion.cmake` | US2 AS1: binary, pkg-config and CMake components, each with `waybill-fixture-devel.tar!/…`. The archive is a component with role `Archive` and no C252 |
| `gzip` | the same as `.tar.gz` | US2 AS2: the same components; only the archive's name and hash differ |
| `beside` | `plain`, plus the same files extracted next to it | US2 AS3: one component per file, listing both paths |
| `extracted` | the members only, no archive | SC-002: compared with `plain`, the same components apart from paths |
| `over-budget` | `plain`, scanned with `--archive-max-bytes` below its size | US1 AS2: `over-budget` in C252, and no member component |
| `nested` | a tar in a tar in a tar …, one level deeper than `max_depth` | US3 AS1: the innermost is `nesting-depth`, and the levels above are scanned |
| `escape` | members `../waybill-fixture-x`, `/tmp/waybill-fixture-y`, and a symlink to `../../outside` | US3 AS2: nothing is written outside scratch, and the counters say so |
| `unsupported` | a stream whose compression is not read (R3) | US1 AS1: `unsupported-compression` |
| `zip` | `waybill-fixture.zip` | Clarifications Q2: `not-supported-format` |
| `truncated` | `plain` cut off in the middle of its last member | Edge case: earlier members are scanned, and the archive is `unreadable` |
| `single-gz` | `waybill-fixture.1.gz` holding text | Edge case: no component, no C252 |
| `none` | a tree with no archive | US1 AS4: byte-identical to a scan at `main` (FR-012) |

Every fixture runs in all three formats through `assert_parity`. Scratch removal (US3 AS3) is checked by pointing `TMPDIR` at a per-test directory and asserting it is empty after the scan.

## Commands

```sh
cargo nextest run -p waybill --test archives --color never
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

## Mutations (SC-006)

Each mutation is applied to a copy, the named test is run, and the copy is restored with `cp`. Results go in `measurements/mutations.md`.

| Mutation | Expected to fail |
|---|---|
| budget check removed (`>` → never) | `over_budget_is_reported` |
| depth limit off by one | `nesting_beyond_limit_is_reported` |
| C252 not emitted | `unsupported_compression_is_reported`, `zip_is_not_supported_format` |
| occurrence path loses `!/` | `members_carry_occurrence_paths` |

## Measurement after the change

All of these run in CI only. Nothing about the SDK or the wheel is fetched locally.
- **SDK:** `measure-full` with `waybill_ref` set to the branch.
- **Devel wheel:** `census-containers`, with `base_ref` set to the branch and the wheel's sha256 pinned from R1.
- **Corpus:** goldens are regenerated only through the `public-corpus.yml` dispatch. The log's `scanned commit:` must be checked against the branch head, and the diff against R2's predictions.

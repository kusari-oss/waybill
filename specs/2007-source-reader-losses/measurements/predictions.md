# Spec 2007: predictions, written before the full suite and the corpus runs

## Fixture directories

`fixture-diff.py <main binary> <branch binary> waybill-cli/tests/fixtures <out>` scans every directory two levels deep (685) with both binaries and compares C104, C255 and C341. The differences are in `fixture-diff.txt`. Seven change, every one of them a pants fixture, and each changes only by the new record:

| Directory | C104 | C255 |
|---|---|---|
| `pants_coursier_jvm/corrupt_lockfile` | `complete` → `partial` | + `pants_jvm` `3rdparty/jvm/default.lock` |
| `pants_coursier_jvm/malformed_pants_toml` | `complete` → `partial` | + `pants_jvm` `pants.toml` |
| `pants_pex/corrupt_lockfile` | `partial` | `pip` → `pants`, same file (D3) |
| `pants_pex/malformed_pants_toml` | `complete` → `partial` | + `pants` `pants.toml` |
| `pants_shell` (both trees below) | `complete` → `partial` | + both entries below |
| `pants_shell/malformed_build_partial` | `complete` → `partial` | + `pants_shell` `scripts/BUILD` |
| `pants_shell/missing_source_file` | `complete` → `partial` | + `pants_shell` `scripts/waybill-fixture-nonexistent.sh` |

Tests that assert on these fixtures (`pants_pex_reader.rs`, `pants_coursier_jvm_reader.rs`, `pants_shell_reader.rs`) fail where they assert `complete` or no C255.

## Trees built inside tests

These are not in the scan above.

**`catalog_facts/malformed.cdx.json`** (`catalog_facts_byte_identity.rs` `malformed_tree`). The tree has:
- a broken `pants.toml`;
- a Pex lock that does not parse;
- a coursier lock with no Pants header;
- a `*.cabal` holding a NUL;
- a broken `package.yaml`.

Prediction:
- C255's `pip` entry for `3rdparty/python/default.lock` becomes `pants` (D3).
- `pants` and `pants_jvm` each add `pants.toml`, since each found a lockfile (FR-006).
- The coursier lock without a header stays an info-level skip.
- The `*.cabal` reads, and the `package.yaml` is milestone 1273's.
- The C105 code's catalogers become `gradle, pants, pants_jvm`, and the compositions follow.

**`cataloger_malformed/doc.cdx.json`** (`cataloger_byte_identity.rs`). Of this spec's readers, only elixir has inputs there:
- `mix.exs` does not change, because its parse fails only on a read.
- **Unsure:** whether the broken `mix.lock` (`%{` then an unterminated entry) tokenizes to zero entries. If it does, elixir adds C255 `elixir/mix.lock`. If not, nothing changes.

## Tests that encode the old rule

None known besides the reader tests above.

## Quality targets (18)

The census `quality-warn-census.txt` scans each with main's binary and keeps the warnings that are this spec's sites. One target hits a site: `gradle-bitwarden-android`, which has 70 `kotlin_dsl: dep declaration could not be resolved`. They are `libs.` aliases whose catalog entries the reader drops (`libs.versions.toml entry dropped`).

Prediction for `gradle-bitwarden-android`:
- 70 C341 `form-not-read` items from `kotlin_dsl`, each naming its build file;
- C105's `declarations-unread` gains `kotlin_dsl`;
- C104 stays as it is (`partial` on the base).

The other 17 targets are identical: their only matching lines are a Swift manifest without a lock, an existing C341 reason, and solr's `dependency declaration not read`, which is also existing C341.

## Corpus

The census `corpus-warn-census.txt` scans each cached corpus checkout with main's binary and keeps the warnings from this spec's readers. The image targets are not cached as trees, so it does not scan them. Two kinds of line appear:
- Hpack's generated `*.cabal` notice, and pants-go's `target parse error` (`pants_go` 400, X under D4). Neither records, so nothing changes.
- `haskell: skipping git-source stack extra-dep`, 3 times, in the checkout behind `hpack-hs-opentelemetry` and `hpack-hs-opentelemetry-no-generated-cabal` *(inference: the checkout's `prepared-no-generated-cabal` variant names it)*.

Prediction:
- Both of those targets gain 3 C341 `form-not-read` items from `haskell`, each naming its git URL and `stack.yaml.lock`. C105's `declarations-unread` gains `haskell`.
- The local corpus diff does not cover these two (NOT COVERED), so only the CI regeneration run shows them.
- Every other corpus target is unchanged. Not predicted: the `image-*` targets, which the census could not scan. A JAR nested past maven's depth or size cap there would add a `limit-reached` entry.

## The full suite, against these predictions

`cargo nextest run --workspace --no-fail-fast` on the branch: `Summary [ 198.238s] 11723 tests run: 11720 passed, 3 failed, 63 skipped`.
- **`catalog_facts_byte_identity` malformed baseline:** as predicted. C255's `pip` entry became `pants`, `pants` and `pants_jvm` added `pants.toml`, and C105 reads `gradle, pants, pants_jvm`. The compositions did not change, contrary to the prediction above.
- **`cataloger_byte_identity` malformed baseline:** the unsure case resolved to yes. Elixir added `elixir/mix.lock`, whose tokens are empty, and C105 gained `elixir`.
- **`cataloger_reachability::every_failure_reason_is_in_the_catalog_row`:** C255's mapping row did not yet list `limit-reached`. T008 adds it.

Both baselines were regenerated, each by its own test alone, and read. Each changed in two lines: C255 and C105. None of the pants reader tests failed: they do not assert `complete` on those fixtures.

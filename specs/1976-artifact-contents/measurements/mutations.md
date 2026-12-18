# Mutations (T028)

`mutations.py <log> [ids...]` breaks each decision point in turn, runs the named tests (the `artifact_contents` suite and the touched modules' unit tests), and restores the source byte for byte.

| id | decision point | result |
|---|---|---|
| m01 | a member's dev section → dev kind | killed (5 of 5) |
| m02 | build section → build kind (made dev) | killed (1 of 2) |
| m03 | the edge loop types a dev kind | killed (5 of 19) |
| m04 | an edge into a proc-macro is a build edge | killed (3 of 3) |
| m05 | the derivation's lockfile context: leaving only through the context's lockfile | killed (1 of 26) |
| m06 | a main module clears the context | killed (1 of 26) |
| m07 | the projection's lockfile context | killed (2 of 25) |
| m08 | a configured root's image is runtime | killed (2 of 2) |
| m09 | outside the configuration → C60 `not-needed` | killed (1 of 22) |
| m10 | proc-macro members are build roots in the whole document | killed (1 of 1) |
| m11 | a split document derives scopes from its subject | killed (3 of 41) |
| m12 | `cargo-configuration` targets are not typed `TEST_DEPENDENCY_OF` | survived (0 of 32), then killed (1 of 33); see below |
| m13 | rustup's "not installed" → `toolchain-not-installed` | killed (2 of 2) |
| m14 | cargo's offline download error → `cache-incomplete` | killed (2 of 2) |
| m15 | no `cargo` → `cargo-not-found` | killed (1 of 1) |
| m16 | `pass:cargo-scopes` runs before edge typing | killed (1 of 2) |
| m17 | `--target all` is refused | killed (1 of 1) |
| m18 | "outside" compares against the walk without configurations | killed (2 of 23) |

**m12 survived the first run.** The `TEST_DEPENDENCY_OF` typing it guards against only runs for a target with no lifecycle scope. The reader gives every crate a member's `[dependencies]` reach `Runtime`, and the derivation leaves a crate the configured walk does not reach as the reader set it. So in the suite's fixtures the guard never decides anything. It does decide when the reader assigns no scope (no member has a `[dependencies]` table, #2020's smaller case). A unit test now pins that case, `s1976_a_crate_a_cargo_configuration_leaves_out_is_not_a_test_dependency`, and m12 fails it.

**Not mutated:** `RUSTUP_AUTO_INSTALL=0` on the `cargo tree` runs. Every toolchain the suite needs is installed, so no test can see it; `measurements/rustup_probe.sh` is its evidence.

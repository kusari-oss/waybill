# Spec 1717 T002: the BUILD-file fallback walk, at the base

**Binary:** `target/release/waybill-base-1717`, which is `e361764e`'s production code plus one DEBUG event in `pants_go::enrich`. The event names `source` (`cataloger` when a list was passed in, `fallback` when `discover_build_files` ran), `found` and `elapsed_ms`. It changes no document.

**Run:** `RUST_LOG=waybill::pants_go::enrich=debug waybill --offline sbom scan --path <tree> --format cyclonedx-json`. The script is `scratchpad/s1717/scripts/probe.sh`, re-runnable on any binary.

**Positive control** (`tests/fixtures/pants_go`):
- **Default:** `source=cataloger found=9`.
- **`--catalogers=-pants_go`:** `source=fallback found=9`. This is #1889: the fallback recreates the deselected cataloger's input.

So FR-007's stop condition is read on **default** scans, where `pants_go` ran: a fallback there that finds a file means the cataloger missed one.

## The probe set (FR-007)

The fallback can only find a file in a tree that contains one, so the set is every tree containing a file named `BUILD`, plus the corpus and the SDK.

**Committed fixtures containing `BUILD`:** `find waybill-cli/tests/fixtures -name BUILD` finds 17 files, in `pants_go` (9) and `pants_shell` (8). Tests scan their sub-fixtures as roots, so each sub-fixture was probed as its own root.

**Trees tests build with `BUILD`:** a search of `waybill-cli/tests/*.rs` and `src/` for `"BUILD"` finds 3 integration tests.

| Test | Tree | Note |
|---|---|---|
| `five_readers.rs` | `pants.toml` plus `3rdparty/go/{go.mod, go.sum, BUILD}` | rebuilt from its `pants_go_tree` writes |
| `pants_go_reader.rs` | `pants_go/minimal_3rdparty_go` with `3rdparty/go/BUILD` renamed `_BUILD_DISABLED` | its second pass |
| `nix_allow_ifd.rs` | none | `"BUILD"` there is a search string, not a file |

The matches under `src/` are unit tests that call `enrich` and the pants readers directly. They produce no documents.

## Results

| Tree | `BUILD` files | source | found | elapsed_ms |
|---|---|---|---|---|
| `pants_go/explicit_third_party_targets` | 1 | cataloger | 1 | 0 |
| `pants_go/go_binary_first_party` | 2 | cataloger | 2 | 0 |
| `pants_go/malformed_build_partial` | 1 | cataloger | 1 | 0 |
| `pants_go/minimal_3rdparty_go` | 1 | cataloger | 1 | 0 |
| `pants_go/missing_import_path` | 1 | cataloger | 1 | 0 |
| `pants_go/multi_go_mod_layout` | 2 | cataloger | 2 | 0 |
| `pants_go/with_toolchain_pin` | 1 | cataloger | 1 | 0 |
| `pants_go` (whole directory) | 9 | cataloger | 9 | 0 |
| `pants_shell/dupe_target_owners` | 1 | cataloger | 1 | 0 |
| `pants_shell/glob_sources` | 1 | cataloger | 1 | 0 |
| `pants_shell/malformed_build_partial` | 1 | cataloger | 1 | 0 |
| `pants_shell/minimal_scripts` | 1 | cataloger | 1 | 0 |
| `pants_shell/missing_source_file` | 1 | cataloger | 1 | 0 |
| `pants_shell/shell_command_ignored` | 1 | cataloger | 1 | 0 |
| `pants_shell/shunit2_dev_scope` | 1 | cataloger | 1 | 0 |
| `pants_shell/with_shell_setup` | 1 | cataloger | 1 | 0 |
| `pants_shell` (whole directory) | 8 | cataloger | 8 | 0 |
| `five_readers` Pants tree | 1 | cataloger | 1 | 0 |
| `pants_go_reader` second pass | 0 | fallback | 0 | 0 |

**Corpus, cached clones** (one row per clone; some clones serve two targets):

| Targets | Pin | source | found | elapsed_ms |
|---|---|---|---|---|
| maven-guice | `b0e1d0fab016` | cataloger | 64 | 0 |
| pants-example-javascript | `da76d5dbb407` | cataloger | 2 | 0 |
| pants-example-golang | `048c22e53f0f` | cataloger | 6 | 0 |
| pants-example-jvm | `675ee75d36f2` | cataloger | 9 | 0 |
| pants-example-python | `e8cfd79b5e26` | cataloger | 4 | 0 |
| pants-example-django | `7da716ffb9af` | cataloger | 16 | 0 |
| pants-clojure-polyglot | `e068ffbaa61c` | cataloger | 11 | 0 |
| haskell-aeson | `682162c66d26` | fallback | 0 | 5 |
| nix-closure-moat | `d06905558ba6` | fallback | 0 | 4 |
| go-cobra | `a655097faf7d` | fallback | 0 | 1 |
| go-opentelemetry | `55899e389dcb` | fallback | 0 | 20 |
| haskell-language-server | `1b4b3c6bdd2b` | fallback | 0 | 22 |
| python-flask | `80be49be88b5` | fallback | 0 | 3 |
| rust-ripgrep | `0e8390a66fbc` | fallback | 0 | 2 |
| hpack-lootbox, hpack-lootbox-no-generated-cabal | `2cd7b1e0fde3` | fallback | 0 | 4 |
| npm-express | `e99649895f71` | fallback | 0 | 48 |
| haskell-security-advisories | `4dc0b9b921bd` | fallback | 0 | 4 |
| image-postgres16 (cached layers, as a directory) | `sha256-4c940` | fallback | 0 | 0 |

**Corpus, uncached git targets:** a blobless fetch of the pinned commit, then `git ls-tree -r --name-only`. In each, the number of files named `BUILD` is **0**, so no run is needed:
- `nix-closure-shellcheck`, `nix-closure-slack-web`, `nix-closure-openai`, `nix-closure-slacklinker`;
- `hpack-hs-opentelemetry` and its variant;
- `hpack-hs-temporal-sdk`;
- `hpack-ogmios` and its variant.

**The image and the SDK:**

| Tree | source | found | elapsed_ms |
|---|---|---|---|
| `image-postgres16`, scanned by digest as the harness does | fallback | 0 | 67 |
| ROCm SDK (gfx1150 `7.14.0a20260612`) | fallback | 0 | 351 |

## Verdict

**FR-007's gate: clear.**
- No default scan found a BUILD file through the fallback.
- On every tree containing BUILD files, the cataloger found all of them; `found` equals the count in every row.
- The fallback ran only where the cataloger found none, and found none itself.

**SC-004's starting figure:** of the 39 runs above, excluding the `ls-tree` rows, the fallback ran on 14 and found nothing on any of them. It runs, in general, on every scan where the cataloger's list is empty, which includes every committed baseline tree without a BUILD file. It cost 351 ms on the SDK and 67 ms on the postgres image.

**Prediction for T021:** removing the walk takes about 0.35 s of wall time off an SDK scan. That is inside the run-to-run spread spec 1716 measured (wall 59–65 s), so SC-006 expects "within noise" rather than a visible gain.

## After (T017), with `waybill-after-1717`

The same probe set, through the same script. Joined with the base by tree: **all 31 runs have the same `found` count and exit status.** The only sources are `cataloger`, and `listed` for the `ls-tree` rows.

- **SC-004 holds: 0 fallback walks, from 14.** The base's 14 fallback scans now read `pants_go`'s own fact, present and empty, as `source=cataloger found=0`; `pants_go` always returns its fact when it runs.
- **Each Pants sub-fixture** reports `source=cataloger` with the same count as at the base.
- **The walk is gone from the code.** `cataloger_reachability.rs::s1717_pants_go_does_not_walk_the_tree_for_build_files` asserts it, with the base call line as its control.

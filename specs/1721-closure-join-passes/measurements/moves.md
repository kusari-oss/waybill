# The join's network passes against their base lines (T017)

`moves.py` is spec 1720's script, extended to the join. It reads `7aa8cc3`'s `scan_cmd.rs` and takes each of the three network steps' lines. To those lines it applies a fixed set of renames, from `execute`'s locals and `args` to the state's fields, outside string literals. It drops comments and the `target: "waybill::cli::scan_cmd"` the moved log calls gained. It then compares the token streams with each pass's body in `cli/pre_join_passes.rs`, after that body's guard (the base's `match` arm). Its output is saved in `moves.txt`.

| Pass | Base lines | Differences |
|---|---|---|
| `closure-identity` | 4541–4610 | 0 |
| `closure-ecosystem-identity` | 4645–4651 | 1 token: a trailing `,` inside `Some(…)`, after `.await` |
| `closure-contents` | 4660–4668 | 0 |

**The one difference** is punctuation: `Some(x.await,)` is `Some(x.await)`.

**One rename is not a local's.** In the base, the identity pass's package-set lookup bound the nixpkgs-haskell summary as `|s|`. The pass's state is `s`, so the closure parameter is `|summary|`. The script renames that one call.

**Asking (SC-004).** In-process tests check what each pass asks:
- **Hackage:** the binary-level baselines `closure-hackage-online` (3 requests, the same 3 at the base) and `closure-hackage-opted-out` (0).
- **deps.dev:** the unit test `s1721_the_join_confirmation_passes_ask_only_when_enabled_and_online`, over milestone 1366's and 1378's fixtures, with a store holding the contents fixture's Go program. Both passes ask only when deps.dev is enabled and the scan is online. In the other cases each records `disabled`, which is what the base's `None` source gave. An offline source would ask nothing either, so the record is what tells the two apart.

No askable member had to be faked, and SC-004 needs no amendment (T016's fallback was not used).

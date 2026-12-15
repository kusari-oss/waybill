# Contract: commands and flags (spec 1962)

## `waybill corpus update [--rev <commit>]`

- **Without `--rev`:** asks the corpus repository for its newest commit and date; fetches that commit's `libraries/` into the cache; writes `current.json`; prints `identity corpus: <old12> → <new12> (<date>)`. Exit 0.
- **With `--rev <commit>`** (full or short SHA): the same, for that commit.
- **Unchanged commit:** prints `identity corpus: <commit12> is current (<date>)`; nothing written.
- **Refused:** under `--offline` (exit 1, nothing changed), on any network failure, an unknown commit, or a corpus format version this waybill cannot read (exit 1, `current.json` unchanged, the message names the cause).
- It is the only command that fetches corpus data by itself.

## `waybill corpus status [--json]`

Prints the commit in use, its date, its origin (`embedded`, `cache`), its age in days, and the cache directory. `--json` prints `{commit, date, origin, age_days, cache_dir}`. Never touches the network.

## `sbom scan` flags

| Flag | Env | Meaning |
|---|---|---|
| `--corpus-rev <commit>` | `WAYBILL_CORPUS_REV` | scan with that commit's entries; fetch it if it is not cached (the operator asked); never changes `current.json`. Under `--offline` and not cached: exit 1 before reading anything, naming `waybill corpus update --rev <commit>`. |
| `--corpus-source <DIR>` (repeatable) | `WAYBILL_CORPUS_SOURCES` (`:`-separated, `;` on Windows) | layer a local directory of entries (same layout as the repository's `libraries/`), in order. Refusals end the scan before reading anything, naming the source and the entry. |

Environment only: `WAYBILL_CORPUS_STALE_DAYS` (default 90, `0` turns the note off), `WAYBILL_IDENTITY_CACHE_DIR`.

Milestone 110's `--fingerprints-*` flags are unchanged (clarify 3).

## Messages

- **Staleness (INFO, scan):** `identity corpus <commit12> is <n> days old; \`waybill corpus update\` fetches newer data`.
- **Fallback (WARN, scan):** `identity corpus cache at <dir> is unusable (<reason>); using the embedded snapshot <commit12>`.

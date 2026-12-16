# Contract: the old fingerprint flags and commands (spec 1965)

Design section 8, as implemented. "One warning" means exactly one `WARN` line per invocation on stderr, naming the replacement (or saying there is none). Each lasts one release; their removal is a later change.

## `sbom scan` flags

| Flag (variable) | Behaviour | Warning names |
|---|---|---|
| `--fingerprints-rev <SHA>` (`WAYBILL_FINGERPRINTS_REV`) | Exactly `--corpus-rev <SHA>` (`WAYBILL_CORPUS_REV`). Given together with a different `--corpus-rev`: refused, exit 1, before anything is read. Same value: accepted. | `--corpus-rev` |
| `--fingerprints-corpus` (`WAYBILL_FINGERPRINTS_CORPUS`) | No effect. The embedded snapshot always carries the symbol sets. | nothing replaces it; milestone 109's CMake attribution is gone (Decision 9) |
| `--fingerprints-source <URL>` (`WAYBILL_FINGERPRINTS_SOURCES`) | No effect. | `--corpus-source <DIR>`: fetch the tarball, pass the extracted directory |
| `--fingerprints-source-no-default` (`WAYBILL_FINGERPRINTS_NO_DEFAULT`) | No effect. | nothing replaces it: a source can add and override, never disable (spec 1962) |

The documents a scan writes with a deprecated flag are byte-identical to the same scan with its replacement, or with no flag where there is none.

## `waybill fingerprints` commands

| Command | Behaviour | Warning names |
|---|---|---|
| `fetch [--corpus-rev <SHA>]` (its existing flag) | Exactly `waybill corpus update [--rev <SHA>]`: same output, same exit status, `--offline` honoured | `waybill corpus update` |
| `list` | Prints nothing else; exit 0 | `waybill corpus status` |
| `cache-clear [--keep-rev]` | Removes nothing; `--keep-rev` accepted and ignored; exit 0 | nothing replaces it; the identity cache is a plain directory (`WAYBILL_IDENTITY_CACHE_DIR`, default `~/.cache/waybill/identity`), and `~/.cache/waybill/fingerprints/` can be deleted by hand |

## No longer read

`WAYBILL_FINGERPRINTS_CACHE_DIR`, `WAYBILL_FINGERPRINTS_CORPUS_SHA`, `WAYBILL_FINGERPRINTS_NETWORK_TESTS`, `~/.cache/waybill/fingerprints/`, `tests/fingerprints.rev`. No warning: nothing an operator sets by hand.

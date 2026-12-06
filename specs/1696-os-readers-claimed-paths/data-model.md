# Data model

## ClaimKind (new)

`None` | `Os` | `Other`. What a cataloger declares it claims. Default `None`.

## PathClaims (existing)

Paths, and on Unix the (device, inode) pairs of the same files.

## CatalogOutput (changed)

| Field | Before | After |
|---|---|---|
| claims | one `PathClaims` | `os: PathClaims`, `other: PathClaims` |

Built with `with_os_claims` or `with_claims`. An output whose non-empty claims do not match its cataloger's declared kind is discarded (R9).

## Cataloger (changed)

| Method | Default | Meaning |
|---|---|---|
| `claims()` | `ClaimKind::None` | the kind of claims this cataloger returns |
| `reads_claims()` | `false` | whether `finalize` is handed the claims of earlier catalogers |

## CatalogContext (changed)

| Field | Meaning |
|---|---|
| `claims: &PathClaims` | union of every earlier cataloger's claims; empty unless the cataloger reads claims |
| `os_id: Option<&str>` | lowercased `os-release` `ID` |

## CatalogOutputs (changed)

Holds the running unions `os_claims` and `all_claims`. `take_claims()` returns both. Invariant: `os_claims ⊆ all_claims`.

## Reason (changed)

Adds `UnreadableInput` (`unreadable-input`): not a known gap; always carries a file.

## Internal facts (new; never serialised)

| Fact | Producer | Type | Rule | Read by |
|---|---|---|---|---|
| `opkg::SCAN_AMBIGUITY` | opkg | the ambiguity reason | KeepFirst | `read_all` |
| `maven::SCAN_TARGET_COORD` | maven | `ScanTargetCoord` | KeepFirst | `read_all` |
| `go_binary::MAIN_MODULES` | go_binary | set of module paths | KeepFirst | `read_all` |
| `pip::RECORD_OWNERS` | pip | `RecordOwners` | KeepFirst | go_binary (input), `read_all` |

## Reader identifiers (new)

`dpkg`, `apk`, `alpm`, `brew`, `opkg`, `rpm`. `maven` and `go_binary` exist.

## Declarations of the moved readers

| Cataloger | covers | claims | reads claims | inputs |
|---|---|---|---|---|
| dpkg | deb | Os | no | |
| apk | apk | Os | no | |
| alpm | alpm | Os | no | |
| brew | brew | None | no | |
| opkg | opkg | Os | no | |
| rpm | rpm | Os | no | |
| ipk_file (already moved) | opkg | Other | no | |
| go_binary | golang | None | yes | pip: RECORD_OWNERS |
| maven | maven | None | yes | |

## Failure record (C255, existing shape)

| Case | cataloger | reason | file | input |
|---|---|---|---|---|
| database unreadable | the OS reader | `unreadable-input` | the database path | |
| reader ran without a lost producer's claims | maven or go_binary | `input-unavailable` | | the producer |
| claims reader listed before a producer | the reader | `registration-failed` | | |
| claims returned without a declaration | the cataloger | `undeclared-fact` | | |
